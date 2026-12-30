"""Local Atlas replay plus a synthetic four-node fork/join with controlled host faults."""
from pathlib import Path
import hashlib,json,os,select,subprocess,sys,tempfile
trial,atlas=(Path(v).resolve(strict=True) for v in sys.argv[1:])
kernel=trial.parents[1]/'atlas-kernel'
root=Path(__file__).resolve().parents[1]
fx=root/'fixtures/weave/transcript'
def read(p):
    return json.loads(p.read_text())
def digest(s):
    return list(hashlib.sha256(s.encode()).digest())
def git(*args):
    return subprocess.check_output(['git','-C',atlas,*args]).decode().strip()
assert git('rev-parse','HEAD')=='d66321e6041818658060c9a20f03aeaf040b6032' and not git('status','--porcelain')
live=read(root/'docs/weave-live.json')
assert live['live'] and not live['applied']
workers=[]
for i,c in enumerate(live['result']['calls'],1):
    rec=read(fx/f'{i}.json')
    assert c['response']==digest(rec['body']) and c['prompt_hash']==rec['prompt'] and c['session']==rec['session']
    assert rec['models']==['claude-sonnet-5-6'] and c['role']==rec['role']
    w=rec['worker']
    assert w['start_us']<w['end_us'] and 0<w['peak_bytes']<=w['limit_mib']*1048576
    assert (w['limit_mib'],w['swap_bytes'],w['tasks_max'])==(1024,0,96)
    workers.append(w)
assert len(set(w['unit'] for w in workers))==8
x,y=workers[2:4]
overlap=min(x['end_us'],y['end_us'])-max(x['start_us'],y['start_us'])
assert overlap>0
replay=json.loads(subprocess.check_output([trial,'--weave',atlas,fx],timeout=180))
assert not replay['live'] and not replay['applied']
for item in [live,replay]:
    r=item['result']
    assert r['eligible_waves']==[[0,1]] and r['phase']=='Ready'
    assert [o['observation']['active'] for o in r['checks']]==[85,None,None,101,11,5]
    assert r['checks'][3]['tree']==live['result']['checks'][3]['tree']
    assert len(set(bytes(c['session']) for c in r['calls']))==8
    assert len(item['ledger']['attempts'])==8
report={'live':dict(local_overlap_us=overlap,coder_peak_bytes=[v['peak_bytes'] for v in [x,y]],active=101,charged=int(live['ledger']['charged_tokens']),same_tree_on_replay=True)}
def project(folder):
    src=folder/'src'
    (src/'scripts').mkdir(parents=True)
    (src/'tests').mkdir()
    (src/'scripts/__init__.py').write_text('')
    (src/'tests/test_runsignal_base.py').write_text('import unittest\nclass Base(unittest.TestCase):\n    def test_base(self): self.assertEqual(1+1,2)\n')
    regions=[]
    for i in range(4):
        name=f'unit{i}.py'
        old='def amount():\n    return 0'
        (src/'scripts'/name).write_text(old+'\n')
        test=f'import unittest\nfrom scripts.unit{i} import amount\nclass Test(unittest.TestCase):\n    def test_value(self): self.assertEqual(amount(),{i+1})\n'
        regions.append(dict(file=name,original=old,criterion=f'return {i+1}',context='nonnegative integers',regression=test))
    facts=dict(kind='bugfix',intent='settled',resume=False,needs_external_fact=False,interface_change=False,terminology_change=False,domain_excerpt='',approved_paths=['scripts/'+r['file'] for r in regions])
    job=dict(run=digest('synthetic'),goal='Restore four amounts',regions=regions,suite='test_runsignal*.py',min_tests=1,max_calls=10,max_prompt_bytes=120000)
    policy=read(root/'fixtures/router/claude.json')
    policy['profiles'][0].update(model='local-test',family='synthetic',calls=10)
    policy.update(max_calls=10,max_tokens=150000)
    (folder/'policy').write_text(json.dumps(policy))
    (folder/'job').write_text(json.dumps(dict(job=job,facts=facts)))
    return src
def files(src):
    return {str(p.relative_to(src)):p.read_bytes() for p in src.rglob('*') if p.is_file()}
def scenario(folder,src,mode):
    before=files(src)
    p=subprocess.Popen([kernel,'weave-host',src,folder/'policy',folder/'job'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    seen=[]
    batches=[]
    result=None
    try:
        while True:
            assert select.select([p.stdout],[],[],65)[0],mode
            line=p.stdout.readline()
            if not line:break
            msg=json.loads(line)
            if msg['type']=='atlas.result.v1':
                result=msg
                break
            items=msg['items'] if msg['type']=='atlas.wave.v1' else [msg]
            answers=[]
            slots=[]
            for item in items:
                role=item['ticket']['role']
                seen.append(role)
                data=json.loads(item['prompt'].split('\nDATA\n',1)[1])
                if role=='context-scout':body={'selected':[0,1,2,3]}
                elif role=='planner':body={'nodes':[dict(slot=i,after=a) for i,a in [(0,[]),(2,[0]),(1,[0]),(3,[1,2])]]}
                elif role=='elite-coder':
                    i=data['slot']['slot']
                    slots.append(i)
                    assert [d['file'] for d in data['prerequisites']]==[f'unit{j}.py' for j in [[],[0],[0],[1,2]][i]]
                    value=99 if i==2 and mode=='bad_edit' else i+1
                    body={'replacement':f'def amount():\n    return {value}'}
                    if i==1 and mode=='schema':body['file']='other.py'
                else:body={'examined':[0,1,2,3],'issues':[]}
                answers.append(dict(host='claude',model='local-test',request=item['request'],session=digest(f'session{len(seen)}'),usage=dict(input=4,output=1,cache_read=0,cache_write=0),body=json.dumps(body)))
            if slots:batches.append(slots)
            if len(items)>1 and not slots:
                assert seen[-3:]==['correctness-critic','code-quality-critic','security-critic']
                if mode=='reverse':answers.reverse()
            elif len(items)>1:
                assert slots==[1,2]
                if mode=='duplicate':answers[0]=answers[1]
                if mode=='disconnect':
                    p.stdin.close()
                    break
                if mode=='reverse':answers.reverse()
            p.stdin.write(''.join(json.dumps(a)+'\n' for a in answers).encode())
            p.stdin.flush()
        rc=p.wait(timeout=25)
        err=p.stderr.read().decode()
        assert files(src)==before
        if mode in ('duplicate','schema','disconnect'):
            assert rc==2 and result is None and len(seen)==5 and batches==[[0],[1,2]],(mode,err[-350:],seen)
            ledger=json.loads(err.splitlines()[0])['ledger']
            assert len(ledger['attempts'])==5
            return dict(status='refused',batches=batches,calls=len(seen))
        assert result and not result['applied'],err[-320:]
        card=result['result']
        assert card['eligible_waves']==batches==[[0],[1,2],[3]]
        if mode=='bad_edit':
            assert rc==1 and card['phase']=='Blocked' and len(seen)==6
        else:
            assert rc==0 and card['phase']=='Ready' and len(seen)==10
        return dict(status=card['phase'],calls=len(seen),batches=batches,tree=bytes(card['checks'][5]['tree']).hex())
    finally:
        if p.poll() is None:
            p.kill()
            p.wait()
with tempfile.TemporaryDirectory() as temp:
    folder=Path(temp)
    src=project(folder)
    for mode in ('ordered','reverse','schema','duplicate','disconnect','bad_edit'):
        report[mode]=scenario(folder,src,mode)
        print(mode,report[mode]['status'],file=sys.stderr)
    assert report['ordered']==report['reverse']
assert not git('status','--porcelain')
print(json.dumps(report,indent=2))
