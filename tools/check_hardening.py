"""Boundary regressions. Uses a disposable task, no provider calls."""
from pathlib import Path
import hashlib,shutil,json,os,subprocess,sys,tempfile,select
trial,project=[Path(x).resolve(strict=True) for x in sys.argv[1:3]]
kernel=trial.parents[1]/'atlas-kernel'
root=Path(__file__).resolve().parents[1]
policy=root/'fixtures/router/claude.json'
env=dict(os.environ,ATLAS_RECOVERY_OWNER='boundary-test')
env.pop('ATLAS_EXPECT_HEAD',None)
def read(p):return json.loads(p.read_bytes())
def git(*args):return subprocess.check_output(['git','-C',project,*args]).strip()
assert git('rev-parse','HEAD')==b'd66321e6041818658060c9a20f03aeaf040b6032' and not git('status','--porcelain')
job=json.loads(subprocess.check_output([trial,'--export-job',project,'-']))
records=[read(root/f'fixtures/recovery/{i}.json') for i in range(1,9)]
def exercise(case):
    with tempfile.TemporaryDirectory() as tmp:
        task=Path(tmp)/'task.json'
        state=Path(tmp)/'checkpoint'
        task.write_text(json.dumps(job))
        args=[kernel,'start',project,policy,task,state,'8']
        if case=='rebuild':
            args[0]=shutil.copy2(kernel,Path(tmp)/'worker')
        with subprocess.Popen(args,env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE) as p:
            issued=0
            try:
                while issued<4:
                    assert select.select([p.stdout],[],[],90)[0]
                    msg=json.loads(p.stdout.readline())
                    for item in msg.get('items',[msg]):
                        rec=records[issued]
                        issued+=1
                        assert rec['role']==item['ticket']['role']
                        body=rec['body']
                        if case=='timeout' and issued==4:
                            body=json.dumps({'replacement':'def green(result: dict) -> bool:\n    import time\n    time.sleep(35)\n    return True\n'})
                        if case=='rebuild' and issued==4:
                            Path(args[0]).unlink()
                        usage=None if case=='partial' and issued==3 else rec['usage']
                        answer=dict(host='claude',model=rec['models'][0],usage=usage,session=rec['session'],request=item['request'],body=body)
                        p.stdin.write((json.dumps(answer)+'\n').encode())
                        p.stdin.flush()
                out,err=p.communicate(timeout=90)
            finally:
                if p.poll() is None:p.kill()
        status=json.loads(subprocess.check_output([kernel,'status',state],env=env))
        print(case,p.returncode,status['phase'],status['answered'],file=sys.stderr)
        if case=='timeout':
            assert p.returncode==2 and not out and b'verification timeout' in err,(err[-300:],out[:100])
            assert status['answered']==4 and status['phase']=='open'
        elif case=='rebuild':
            assert p.returncode==2 and not out and b'supervisor binary changed' in err
            assert status['answered']==4 and status['phase']=='open'
        elif case=='partial':
            assert p.returncode==2 and not out and status['phase']=='uncertain'
            assert status['answered']==3 and len(status['pending'])==1
            assert int(status['charged_tokens'])==16000+sum(sum(records[i]['usage'].values()) for i in (0,1,3))
        return dict(phase=status['phase'],confirmed=status['answered'],charged=status['charged_tokens'])

assert not git('status','--porcelain')

# The same number of tests pass, but a different method runs in the combined suite.
def substitution():
    j=json.loads(json.dumps(job))
    j['job']['regions'][0]['regression']+="""
import sys
class Alternating(unittest.TestCase):
    def test_a(self):
        if 'test_runsignal_atlas_1' in sys.modules: self.skipTest('combined')
    def test_b(self):
        if 'test_runsignal_atlas_1' not in sys.modules: self.skipTest('alone')
"""
    with tempfile.TemporaryDirectory() as tmp:
        task=Path(tmp)/'task'
        task.write_text(json.dumps(j))
        with subprocess.Popen([kernel,'weave-host',project,policy,task],stdout=subprocess.PIPE,stdin=subprocess.PIPE,stderr=subprocess.PIPE) as p:
            count=0
            try:
                while True:
                    assert select.select([p.stdout],[],[],90)[0]
                    line=p.stdout.readline()
                    assert line,p.stderr.read()[-350:]
                    packet=json.loads(line)
                    if 'result' in packet:break
                    for item in packet.get('items',[packet]):
                        rec=records[count]
                        count+=1
                        answer=dict(host='claude',model=rec['models'][0],usage=rec['usage'],session=rec['session'],request=item['request'],body=rec['body'])
                        p.stdin.write((json.dumps(answer)+'\n').encode())
                        p.stdin.flush()
                p.wait(timeout=10)
            finally:
                if p.poll() is None:p.kill()
        card=packet['result']
        counts=[v['observation']['active'] for v in card['checks']]
        print('swapped test',card['phase'],counts,count,file=sys.stderr)
        assert counts==[85,None,None,102,12,5]
        assert count==4 and p.returncode==1 and card['phase']=='Blocked'
        return dict(phase=card['phase'],counts=counts,calls=count)
def context_roundtrip():
    # Public bytes before the first non-ASCII section. No access to added tests.
    span=(project/'scripts/runsignal.py').read_bytes().splitlines(keepends=True)[0]
    spec=dict(file='runsignal.py',start=0,end=len(span),hash=list(hashlib.sha256(span).digest()),roles=['planner'])
    ctx=dict(spans=[spec],queries={'planner':'recognizer'},cache_bytes=512,extra_per_call=1024,extra_total=1024)
    with tempfile.TemporaryDirectory() as tmp:
        task=Path(tmp)/'task'
        state=Path(tmp)/'state'
        def save():task.write_text(json.dumps(dict(job,context=ctx)))
        save()
        def command(cmd,grant):return [kernel,cmd,project,policy,task,state,str(grant)]
        def part(cmd,indices,code):
            with subprocess.Popen(command(cmd,len(indices)),env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE) as p:
                queue=[]
                try:
                    for i in indices:
                        if not queue:
                            assert select.select([p.stdout],[],[],90)[0]
                            raw=p.stdout.readline()
                            assert raw,p.stderr.read()[-400:]
                            event=json.loads(raw)
                            queue=list(event.get('items',[event]))
                        item=queue.pop(0)
                        rec=records[i-1]
                        assert rec['role']==item['ticket']['role']
                        data=json.loads(item['prompt'].split('\nDATA\n',1)[1])
                        if i==2:
                            assert data['public_source']==[dict(file='runsignal.py',start=0,text=span.decode())]
                        else:assert 'public_source' not in data
                        assert 'test_conflicting_counts_on_one_line' not in item['prompt']
                        answer=dict(host='claude',model=rec['models'][0],usage=rec['usage'],session=rec['session'],request=item['request'],body=rec['body'])
                        p.stdin.write((json.dumps(answer)+'\n').encode())
                        p.stdin.flush()
                    out,err=p.communicate(timeout=90)
                    assert p.returncode==code,err[-320:]
                    if out:return json.loads(out)
                finally:
                    if p.poll() is None:p.kill()
        part('start',[1,2],3)
        for changed,reason in [('query',b'frozen context changed'),('hash',b'stale or invalid span')]:
            if changed=='hash':spec['hash'][0]^=1
            else:ctx['queries']['planner']='other'
            save()
            r=subprocess.run(command('resume',6),env=env,input=b'',capture_output=True,timeout=90)
            assert r.returncode==2 and not r.stdout and reason in r.stderr,r.stderr[-250:]
            if changed=='hash':spec['hash'][0]^=1
            else:ctx['queries']['planner']='recognizer'
        save()
        result=part('resume',range(3,9),0)
        card=result['result']
        assert card['phase']=='Ready' and card['memory']['extra_bytes']>0 and not result['applied']
        assert card['calls'][1]['context'][0]['reason']=='included'
        return dict(phase=card['phase'],extra_bytes=card['memory']['extra_bytes'],grants=[2,6],rejected_drift=['query','hash'])
summary={'substitution':substitution(),'context':context_roundtrip()}
summary.update({k:exercise(k) for k in ('timeout','partial','rebuild')})
print(json.dumps(summary,indent=2))
