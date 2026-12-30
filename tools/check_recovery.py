"""No model calls. Real process kills, journal I/O and repeated sandbox runs."""
import hashlib,json,os,select,subprocess,sys,tempfile,time
from pathlib import Path
trial,src=[Path(x).resolve(strict=True) for x in sys.argv[1:]]
kernel=trial.parents[1]/'atlas-kernel'
root=Path(__file__).resolve().parents[1]
policy=root/'fixtures/router/claude.json'
def read(p): return json.loads(p.read_bytes())
def digest(b):return list(hashlib.sha256(b).digest())
def clean():
    def git(*args):return subprocess.check_output(['git','-C',src,*args]).strip()
    assert git('rev-parse','HEAD')==b'd66321e6041818658060c9a20f03aeaf040b6032' and not git('status','--porcelain')
clean()
recs=[read(root/f'fixtures/recovery/{i}.json') for i in range(1,9)]
live=read(root/'docs/recovery-live.json')
first=read(root/'docs/recovery-paused.json')['checkpoint']
assert first['phase']=='paused' and first['answered']==4 and first['run']==live['checkpoint']['run']
assert live['result']['live'] and not live['result']['applied']
card=live['result']['result']
for c,r in zip(card['calls'],recs,strict=True):
    assert c['session']==r['session'] and c['prompt_hash']==r['prompt']
    assert c['response']==digest(r['body'].encode())
def usage(n):return str(sum(sum(x['usage'].values()) for x in recs[:n]))
assert usage(4)==first['charged_tokens'] and usage(8)==live['checkpoint']['charged_tokens']
env=dict(os.environ,ATLAS_RECOVERY_OWNER='recovery-test')
env.pop('ATLAS_EXPECT_HEAD',None)
def invoke(*args,code=0,data='',**variables):
    p=subprocess.run([kernel,*args],env=env|variables,input=data,capture_output=True,text=True,timeout=90)
    assert p.returncode==code,(args,p.returncode,p.stderr[-480:])
    if code==2:assert not p.stdout
    return p
def status():return json.loads(invoke('status',store).stdout)
def args(command,n):return [command,src,policy,job,store,str(n)]
def spawn(command,n):
    return subprocess.Popen([kernel,*args(command,n)],env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
def get(proc):
    assert select.select([proc.stdout],[],[],90)[0]
    line=proc.stdout.readline()
    assert line,proc.stderr.read()[-700:]
    return json.loads(line)
def answer(item,index):
    rec=recs[index-1]
    assert item['ticket']['role']==rec['role'] and digest(item['prompt'].encode())==rec['prompt']
    return dict(host='claude',model=rec['models'][0],request=item['request'],usage=rec['usage'],session=rec['session'],body=rec['body'])
def line(value):return json.dumps(value)+'\n'
def send(proc,a):
    proc.stdin.write(line(a).encode())
    proc.stdin.flush()
def batch(msg):
    return msg['items'] if msg['type']=='atlas.wave.v1' else [msg]
def play(command,n,indices,rc):
    with spawn(command,n) as p:
        remaining=list(indices)
        while remaining:
            msg=get(p)
            for item in batch(msg):
                assert remaining
                send(p,answer(item,remaining.pop(0)))
        out,err=p.communicate(timeout=90)
        assert p.returncode==rc,(p.returncode,err[-600:])
        if rc==3:
            assert not out and b'local allowance exhausted' in err
            return None
        return json.loads(out)
with tempfile.TemporaryDirectory() as tmp:
    folder=Path(tmp)
    store=folder/'run'
    job=folder/'task.json'
    job.write_bytes(subprocess.check_output([trial,'--export-job',src,'-']))
    play('start',2,[1,2],3)
    paused=status()
    assert paused['answered']==2 and not paused['pending'] and paused['phase']=='paused' and paused['charged_tokens']==usage(2)
    assert 'owner mismatch' in invoke('status',store,code=2,ATLAS_RECOVERY_OWNER='foreign').stderr
    assert 'head mismatch' in invoke('status',store,code=2,ATLAS_EXPECT_HEAD='00'*32).stderr
    invoke('status',store,ATLAS_EXPECT_HEAD=bytes(paused['head']).hex())
    task=read(job)
    task['job']['regions'][0]['regression']+='\n# drift'
    altered=folder/'altered.json'
    altered.write_text(json.dumps(task))
    bad=invoke('resume',src,policy,altered,store,'6',code=2)
    assert 'frozen context changed' in bad.stderr
    assert status()==paused
    with spawn('resume',6) as p:
        try:
            msg=get(p)
            assert msg['type']=='atlas.wave.v1' and len(msg['items'])==2
            a,b=[answer(v,i) for v,i in zip(msg['items'],[3,4],strict=True)]
            assert 'busy' in invoke(*args('resume',6),code=2).stderr
            send(p,b)
            deadline=time.monotonic()+5
            while True:
                frame=read(store/'checkpoint.json')['state']
                if frame['entries'][3]['answer'] is not None:break
                assert time.monotonic()<deadline
                time.sleep(.01)
        finally:
            p.kill()
            p.wait(timeout=5)
    uncertain=status()
    assert uncertain['phase']=='uncertain' and uncertain['answered']==3 and len(uncertain['pending'])==1
    assert uncertain['pending'][0]['request']==a['request']
    assert int(uncertain['charged_tokens'])==int(usage(2))+sum(b['usage'].values())+16000
    assert 'uncertain request' in invoke(*args('resume',6),code=2).stderr
    invoke('receipt',store,code=2,data=line(b))
    invoke('receipt',store,code=2,data=line(a|dict(model='other')))
    assert status()==uncertain
    invoke('receipt',store,data=line(a))
    assert status()['charged_tokens']==usage(4)
    invoke('receipt',store,code=2,data=line(a))
    # Successes stay usable even across two distinct, bounded invocations.
    play('resume',2,[5,6],3)
    assert status()['charged_tokens']==usage(6)
    done=play('resume',2,[7,8],0)
    assert done['checkpoint']['answered']==8 and done['checkpoint']['phase']=='finished'
    assert done['checkpoint']['charged_tokens']==usage(8)==done['accounting']['charged_tokens']
    assert done['result']['edits']==card['edits'] and done['result']['phase']=='Ready'
    assert done['result']['checks'][3]['tree']==card['checks'][3]['tree']
    assert [x['observation']['active'] for x in done['result']['checks']]==[85,None,None,101,11,5]
    assert not done['applied']
    assert 'finished run' in invoke(*args('resume',8),code=2).stderr
    assert json.loads(invoke('result',store).stdout)['result']==done['result']
    file=store/'checkpoint.json'
    original=file.read_bytes()
    corrupt=json.loads(original)
    corrupt['state']['entries'][0]['answer']['reply']['body']='{}'
    for data in [original[:50],json.dumps(corrupt).encode(),b'x'*(2097152+1)]:
        file.write_bytes(data)
        invoke('status',store,code=2)
    file.write_bytes(original)
    assert status()==done['checkpoint']
    store=folder/'quota'
    with spawn('start',1) as p:
        try:
            old=get(p)
        finally:
            p.kill()
            p.wait()
    proof=dict(request=old['request'],host='claude',model=old['ticket']['model'],executed=False,charged_tokens=0,evidence=digest(b'controlled-host-no-send'))
    path=folder/'proof'
    for invalid in [dict(executed=True),dict(charged_tokens=1)]:
        path.write_text(json.dumps(proof|invalid))
        invoke('quota-refusal',store,path,code=2)
    path.write_text(json.dumps(proof))
    invoke('quota-refusal',store,path)
    invoke('quota-refusal',store,path,code=2)
    assert status()['charged_tokens']=='0' and status()['phase']=='paused'
    invoke('receipt',store,code=2,data=line(answer(old,1)))
    with spawn('resume',1) as p:
        new=get(p)
        assert new['request']!=old['request']
        send(p,answer(new,1))
        out,err=p.communicate(timeout=90)
        assert p.returncode==3,(p.returncode,err[-400:])
    assert status()['charged_tokens']==usage(1) and status()['confirmed_no_charge']==1
    # The fourth refusal of one call is accepted too, and a fifth attempt never starts.
    store=folder/'refused'
    for n in range(4):
        with spawn('resume' if n else 'start',1) as p:
            try:
                old=get(p)
            finally:
                p.kill()
                p.wait()
        path.write_text(json.dumps(proof|dict(request=old['request'],evidence=digest(b'no-send-%d'%n))))
        invoke('quota-refusal',store,path)
    ended=status()
    assert ended['phase']=='refused' and ended['charged_tokens']=='0' and ended['confirmed_no_charge']==4
    assert 'no attempt is left' in ended['refused'][0]['reason']
    stopped=invoke(*args('resume',1),code=2)
    assert 'no attempt left' in stopped.stderr and status()==ended
    print(json.dumps(dict(simulated_quota_retry_new_id=True,live_calls=[4,4],live_usage=[int(usage(4)),int(usage(8))-int(usage(4))],new_requests_per_process=[2,2,2,2],confirmed_at_crash=3,uncertain_at_crash=1,automatic_reissues=0,reconciled_original=1,active=101,phase='Ready',same_tree=True,charged=int(usage(8))),indent=2))
clean()
