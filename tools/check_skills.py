"""Read-only comparison against a trusted pinned Atlas checkout and offline job replays."""
from pathlib import Path
import hashlib
import itertools
import json
import subprocess
import sys

bin_dir, root = (Path(v).resolve(strict=True) for v in sys.argv[1:])
base=Path(__file__).resolve().parents[1]
def git(*args):
    return subprocess.check_output(['git','-C',root,*args]).decode().strip()
def read(path):
    return json.loads(path.read_text())
def sha(data):
    return hashlib.sha256(data).hexdigest()
def verify_clean():
    assert git('rev-parse','HEAD')=='d66321e6041818658060c9a20f03aeaf040b6032'
    assert not git('status','--porcelain')
verify_clean()
sys.dont_write_bytecode=True
sys.path.insert(0,str(root))
from scripts import activation_contract as ac
ref=root/'references/upstream-skills'
provenance=read(ref/'provenance.json')
payload=provenance['files']
assert len(payload)==provenance['file_count']==15
for item in payload:
    data=(ref/item['path']).read_bytes()
    assert len(data)==item['bytes'] and sha(data)==item['sha256']
    assert data==(root/'dist/antigravity/references/upstream-skills'/item['path']).read_bytes()
files=git('ls-files','*SKILL.md').splitlines()
inventory={}
for path in files:
    p=root/path
    inventory.setdefault(p.parent.name,[]).append(dict(path=path,sha256=sha(p.read_bytes()),bytes=p.stat().st_size))
assert len(files)==29 and len(inventory)==10
skills=sorted(x.name for x in ref.iterdir() if (x/'SKILL.md').is_file())
assert len(skills)==7
for skill in skills:
    assert ac.resolve_skill_load(skill,'inspection')['status']=='LOADED'
stages=['CLARIFY','GROUNDED','CODED','REFINE','VERIFIED','OTHER']
roles=['root','planner','context-scout','elite-coder','correctness-critic','code-quality-critic','security-critic','integration-critic','unknown']
kinds=['bugfix','feature','refactor','test']
hosts=['claude','codex','antigravity','opencode','unknown']
targets=[None,[],['GLOSSARY.md'],['CONTEXT.md'],['glossary-map.md'],['docs/adr/'],['adr'],['src/a/GLOSSARY.md'],['packages/a/docs/adr/001.md']]
cases=[]
for stage,role,kind,host in itertools.product(stages,roles,kinds,hosts):
    for fileset,question in (itertools.product(targets,[None,'version?']) if (stage,role)==('GROUNDED','context-scout') else [(None,None)]):
        for interactive,ambiguous in (itertools.product([False,True],repeat=2) if (stage,role)==('CLARIFY','root') else [(True,True)]):
            cases.append(dict(role=role,stage=stage,archetype=kind,host=host,target_files=fileset,interactive=interactive,has_ambiguity=ambiguous,external_fact_question=question))
def matrix(rows,*args):
    lines=''.join(json.dumps(row)+'\n' for row in rows)
    output=subprocess.check_output([bin_dir/'skill_matrix',*args],input=lines,text=True,timeout=20)
    return [json.loads(line) for line in output.splitlines()]
rust=matrix(cases)
expected=[[dict(skill=r['skill'],status=r['status']) for r in ac.get_contract_entries(**case)] for case in cases]
assert len(rust)==len(cases)
for q,a,b in zip(cases,rust,expected):
    assert a==b,(q,a,b)
assert {r['skill'] for rows in rust for r in rows}==set(skills)
facts=dict(kind='bugfix',intent='settled',resume=False,needs_external_fact=False,interface_change=False,terminology_change=False,domain_excerpt='',approved_paths=[])
scenarios=[('one',1,{},None),('combined',2,{},None),('resume',1,dict(resume=True),'ResumeNeedsLedger'),('ambiguous',1,dict(intent='interactive-question'),'AskUser'),('headless',1,dict(intent='headless-question'),'HeadlessAmbiguity'),('fact',1,dict(needs_external_fact=True),'ResearchNeedsEvidence'),('refactor',1,dict(kind='refactor'),'UnsupportedRefactor'),('test',1,dict(kind='test'),'UnsupportedTestOnly'),('adr',1,dict(approved_paths=targets[-1]),'MissingDomainContext'),('terms',1,dict(approved_paths=targets[-2],domain_excerpt='Unit denotes one task.'),None),('design',1,dict(kind='feature',interface_change=True),None),('escape',1,dict(approved_paths=['../x']),'InvalidPath')]
plans=matrix([[facts|delta,n] for _,n,delta,_ in scenarios],'--native')
assert len(plans)==len(scenarios)
native={}
for (label,n,_,stop),p in zip(scenarios,plans):
    assert p['stop']==stop
    native[label]=p
assert native['terms']['domain'] and native['design']['design'] and native['combined']['workflow']=='atlas-weave'
def simulate(mode):
    result=json.loads(subprocess.check_output([bin_dir/'agent_trial',mode,root,base/'fixtures/skills'/('fixed' if mode=='--skills-fixed' else 'transcript')],timeout=180))
    assert not result['applied'] and not result['live']
    return result
original=read(base/'docs/skills-live.json')
assert original['live'] and not original['applied']
live=original['result']
sim=simulate('--skills')
replay=sim['result']
assert replay['edits']==live['edits'] and replay['phase']==live['phase']=='Ready'
for card in (replay,live):
    assert [r['observation']['active'] for r in card['checks']]==[85,None,None,98,8,5]
    assert [r['observation']['reason'] for r in card['checks']][1:3]==['TestFailure','TestFailure']
    assert len(card['calls'])==8
    for i,c in enumerate(card['calls'],1):
        resp=read(base/f'fixtures/skills/transcript/{i}.json')
        assert c['role']==resp['role'] and c['prompt_hash']==resp['prompt'] and c['session']==resp['session']
        assert bytes(c['response']).hex()==sha(resp['body'].encode())
        assert c['skills']['compliance']=='not_assessed'
        assert c['skills']['guidance']==(['diagnosing-bugs'] if c['role']=='elite-coder' else [])
        assert c['skills']==live['calls'][i-1]['skills']
challenge=simulate('--skills-challenge')['result']
assert challenge['edits']==live['edits'] and challenge['phase']=='Blocked' and len(challenge['calls'])==4
assert challenge['checks'][-1]['observation']['reason']=='TestFailure'
fixed=read(base/'docs/skills-fixed.json')
assert fixed['live'] and not fixed['applied']
fixed_replay=simulate('--skills-fixed')['result']
fixed=fixed['result']
assert fixed_replay['phase']==fixed['phase']=='Ready'
assert fixed_replay['edits']==fixed['edits'] and fixed['edits']!=live['edits']
for card in [fixed_replay,fixed]:
    assert [r['observation']['active'] for r in card['checks']]==[85,None,None,101,11,5]
    assert [r['observation']['reason'] for r in card['checks']][1:3]==['TestFailure','TestFailure']
    assert len(card['calls'])==8
    for i,c in enumerate(card['calls'],1):
        resp=read(base/f'fixtures/skills/fixed/{i}.json')
        assert c['role']==resp['role'] and c['prompt_hash']==resp['prompt'] and c['session']==resp['session']
        assert bytes(c['response']).hex()==sha(resp['body'].encode())
        assert c['skills']==live['calls'][i-1]['skills']
assert len({bytes(c['session']) for card in [live,fixed] for c in card['calls']})==16
old={k:len(ac.render_skill_injection(k,host='claude').encode()) for k in ['tdd','diagnosing-bugs']}
assert len(sim['offline_guidance'])==2
verify_clean()
print(json.dumps(dict(revision=git('rev-parse','HEAD'),inventory=inventory,verified_payloads=len(payload),legacy_cases=len(cases),mismatches=0,native=native,legacy_rendered_bytes_per_coder=old,added_guidance_bytes=[x['added_bytes'] for x in sim['offline_guidance']],live_prompt_bytes=sum(c['prompt_bytes'] for c in live['calls']),active=[85,98],challenge='Blocked',revised_active=[85,101],revised_prompt_bytes=sum(c['prompt_bytes'] for c in fixed['calls'])),indent=2))
