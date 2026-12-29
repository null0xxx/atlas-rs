"""No API calls. Run with agent_trial, atlas-kernel and pinned Atlas checkout."""
from pathlib import Path
import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
import tiktoken

trial, kernel, atlas = (Path(v).resolve(strict=True) for v in sys.argv[1:])
base = Path(__file__).resolve().parents[1]
fixtures = base/'fixtures/agents'
def check_clean():
    assert subprocess.check_output(['git','-C',atlas,'rev-parse','HEAD']).strip()==b'd66321e6041818658060c9a20f03aeaf040b6032'
    assert not subprocess.check_output(['git','-C',atlas,'status','--porcelain'])
def run(mode, folder):
    return json.loads(subprocess.check_output([trial,mode,atlas,fixtures/folder],timeout=180))
def read(path):
    return json.loads(path.read_text())
def dump(data):
    return json.dumps(data,ensure_ascii=False,separators=(',',':'),sort_keys=True)
def digest(data):
    return list(hashlib.sha256(data).digest())
check_clean()
paired=run('--measure','transcript')
live=read(base/'docs/context-live.json')['result']
prior=read(base/'docs/agent-live.json')['result']
sim=run('--simulate-compact','compact')
assert not sim['live'] and not sim['applied']
assert sim['result']['phase']==live['phase']=='Ready'
assert sim['result']['edits']==live['edits']
assert [r['observation']['active'] for r in sim['result']['checks']]==[85,None,None,97,8,4]
enc=tiktoken.get_encoding('o200k_base')
stats={}
usage={}
rows=[]
for n,s in enumerate(paired['samples'],1):
    for folder,card in [('compact',live),('transcript',prior)]:
        answer=read(fixtures/folder/f'{n}.json')
        call=card['calls'][n-1]
        assert answer['session']==call['session'] and digest(answer['body'].encode())==call['response']
        if folder=='compact':
            for k,v in answer['usage'].items():
                usage[k]=usage.get(k,0)+v
    assert len(s['original'].encode())==prior['calls'][n-1]['prompt_bytes']
    head,raw=s['original'].split('\nDATA\n',1)
    obj=json.loads(raw)
    for k in ['changes','prerequisites']:
        for edit in obj.get(k,[]):
            assert len(edit.pop('preimage'))==32
    prefix=head+'\nDATA\n'
    assert prefix+dump(obj)==s['compact']
    decisions=s['decisions']
    broadcast=[]
    selected=[]
    for d in decisions:
        span=(atlas/'scripts'/d['file']).read_bytes()[d['start']:d['end']]
        assert digest(span)==d['hash']
        part={'file':d['file'],'start':d['start'],'text':span.decode()}
        broadcast.append(part)
        if d['reason']=='included':
            selected.append(part)
    if selected:
        obj['public_source']=selected
    assert prefix+dump(obj)==s['ranked']
    if broadcast:
        obj['public_source']=broadcast
    s['broadcast']=prefix+dump(obj)
    row={'role':s['role'],'selected':[[d['file'],d['start']] for d in selected]}
    for key in ['original','compact','ranked','broadcast']:
        st=stats.setdefault(key,{'bytes':0,'o200k_tokens':0})
        row[key]=len(enc.encode_ordinary(s[key]))
        st['bytes']+=len(s[key].encode())
        st['o200k_tokens']+=row[key]
    rows.append(row)
assert len(rows)==8 and rows[4]['selected']==[['runsignal.py',32596]] and rows[7]['selected']==[['runcheck.py',14129]]
assert stats['compact']['o200k_tokens'] < stats['original']['o200k_tokens']
def challenge(card):
    with tempfile.TemporaryDirectory() as tmp:
        root=Path(tmp)/'atlas'
        shutil.copytree(atlas,root,symlinks=True,ignore=shutil.ignore_patterns('.git','__pycache__'))
        for edit in card['edits']:
            assert edit['file'] in ('runsignal.py','runcheck.py')
            p=root/'scripts'/edit['file']
            assert p.resolve().parent==root/'scripts' and digest(p.read_bytes())==edit['preimage']
            old=p.read_text()
            assert old.count(edit['original'])==1
            p.write_text(old.replace(edit['original'],edit['replacement']))
        path=root/'tests/test_fixture_skip_probe.py'
        assert not path.exists()
        path.write_text((fixtures/'fixture_skip.py').read_text())
        r=subprocess.run([kernel,'verify',root,path.name,'256','20'],capture_output=True,text=True,timeout=60)
        assert r.returncode==1 and json.loads(r.stdout)['receipt']['observation']['reason']=='TestFailure',r
        return 'TestFailure'
blocked=run('--challenge','compact')['result']
assert blocked['phase']=='Blocked' and len(blocked['calls'])==4
assert blocked['checks'][-1]['observation']['reason']=='TestFailure'
assert blocked['edits']==live['edits']
out={'challenge':{'phase':blocked['phase'],'calls':len(blocked['calls'])},'paired_prompt_totals':stats,'proxy_tokens_by_call':rows,'memory':paired['stats'],'live_cli_usage':usage,
    'fixture_skip_probe':{'previous':challenge(prior),'compact':challenge(live)}}
check_clean()
print(json.dumps(out,indent=2))
