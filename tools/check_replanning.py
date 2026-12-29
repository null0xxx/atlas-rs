"""Offline regression harness, no default provider access."""
import hashlib,json,os,select,subprocess,sys,tempfile
from pathlib import Path
trial,src=[Path(x).resolve(strict=True) for x in sys.argv[1:3]]
kernel=trial.parents[1]/'atlas-kernel'
root=Path(__file__).resolve().parents[1]
def read(path):return json.loads(path.read_bytes())
def digest(data):return list(hashlib.sha256(data.encode()).digest())
def clean():
    def git(*args):return subprocess.check_output(['git','-C',src,*args]).strip()
    assert git('rev-parse','HEAD')==b'd66321e6041818658060c9a20f03aeaf040b6032' and not git('status','--porcelain')
clean()
env=dict(os.environ,ATLAS_RECOVERY_OWNER='replanning-test')
env.pop('ATLAS_EXPECT_HEAD',None)
records=[read(root/f'fixtures/recovery/{i}.json') for i in range(1,9)]
job=json.loads(subprocess.check_output([trial,'--export-job',src,'-']))
job['job'].update(max_calls=11,max_prompt_bytes=300000)
policy=read(root/'fixtures/router/replanning.json')
def mutate(body):
    assert 'label in counts or ' in body
    return body.replace('label in counts or ','')
def fresh(index,item):
    return read(root/f'fixtures/replanning/{index}.json')
def run(folder,cmd,grant,indices,rc,case='two_red'):
    state=folder/'state'
    task=folder/'job'
    config=folder/'policy'
    if cmd=='start':
        task.write_text(json.dumps(job))
        config.write_text(json.dumps(policy))
    args=[kernel,cmd,src,config,task,state,str(grant)]
    with subprocess.Popen(args,env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE) as p:
        queue=[]
        try:
            for i in indices:
                if not queue:
                    assert select.select([p.stdout],[],[],90)[0]
                    raw=p.stdout.readline()
                    assert raw,p.stderr.read()[-500:]
                    msg=json.loads(raw)
                    assert 'result' not in msg,(case,msg['result']['phase'],msg['result']['remediation']['decision'])
                    queue=list(msg.get('items',[msg]))
                item=queue.pop(0)
                prompt=item['prompt']
                data=json.loads(prompt.split('\nDATA\n')[1])
                assert 'test_conflicting_counts_on_one_line' not in prompt
                rec=records[i-1] if i<=4 or case=='clean' else fresh(i,item)
                assert rec['role']==item['ticket']['role']
                if case in ('two_red','clean'):
                    assert rec['prompt']==digest(prompt),(case,i)
                body=rec['body']
                linked=case in ('retain','remove','producer')
                if linked and i==2:
                    body=chain
                if i==3 and not linked and case!='clean':body=mutate(body)
                if i==4 and case!='clean':body=body.replace('test_count <= 0','test_count == 0')
                if i==5 and case in ('add','retain','producer'):body=chain
                if i==5 and case=='cycle':
                    body=json.dumps(dict(nodes=[dict(slot=0,after=[1]),dict(slot=1,after=[0])]))
                if i==6 and case in ('retain','producer'):
                    assert data['slot']['slot']==1
                    assert data['prerequisites'][0]['replacement']==json.loads(records[2]['body'])['replacement']
                    body=records[3]['body']
                if i==7 and case=='add':
                    assert data['prerequisites'][0]['replacement']==json.loads(fresh(6,None)['body'])['replacement']
                if case=='same' and i in (6,7):
                    body=mutate(records[2]['body']) if i==6 else records[3]['body'].replace('test_count <= 0','test_count == 0')
                answer=dict(host='claude',model=rec['models'][0],request=item['request'],usage=rec['usage'],session=rec['session'],body=body)
                p.stdin.write((json.dumps(answer)+'\n').encode())
                p.stdin.flush()
            out,err=p.communicate(timeout=90)
            assert p.returncode==rc,(case,p.returncode,err[-500:],out[:120])
            return json.loads(out) if out else None
        finally:
            if p.poll() is None:p.kill()
chain=json.dumps(dict(nodes=[dict(slot=0,after=[]),dict(slot=1,after=[0])]))
summary={}
with tempfile.TemporaryDirectory() as tmp:
    folder=Path(tmp)
    run(folder,'start',4,[1,2,3,4],3)
    run(folder,'resume',1,[5],3)
    run(folder,'resume',2,[6,7],3)
    result=run(folder,'resume',4,[8,9,10,11],0)
    live=read(root/'docs/replanning-trial.json')
    card=result['result']
    assert card['phase']=='Ready' and not result['applied']
    assert card['checks'][3]['tree']==live['result']['checks'][3]['tree']
    assert card['checks'][3]['observation']['active']==101
    assert card['remediation']['replan']==live['result']['remediation']['replan']
    assert result['accounting']==live['accounting'] and result['checkpoint']['answered']==11
    assert len(card['remediation']['diagnostics'])==4
    summary.update(issued=[4,1,2,4],active=101,phase='Ready',same_tree=True,charged=result['accounting']['charged_tokens'],new_tokens=sum(sum(fresh(i,None)['usage'].values()) for i in range(5,12)))
# Scripted model envelopes for alternate graph paths. Re-execute the actual suite.
base=job['job']['regions'][1]['regression']
for case,indices,decision in [
    ('add',range(1,12),'verification_repeated'),
    ('retain',[1,2,3,4,5,6,8,9,10,11],'verification_repeated'),
    ('producer',range(1,7),'verification_repeated'),
    ('remove',range(1,6),'removed_dependency'),
    ('cycle',range(1,6),'invalid_graph'),
    ('same',range(1,8),'no_progress'),
    ('budget',range(1,5),'branch_limit'),
    ('clean',range(1,9),'no_repair')]:
    policy['replan_slots']=1 if case=='budget' else 2
    job['job']['regions'][1]['regression']=base
    if case=='producer':
        job['job']['regions'][1]['regression']+="""
class ProducerContract(unittest.TestCase):
    def test_unmet_producer(self):
        self.assertEqual(runsignal._count_jest('Tests: 1 passed'), (2,0))
"""
    with tempfile.TemporaryDirectory() as tmp:
        ready=case in ('add','retain','clean')
        out=run(Path(tmp),'start',11,indices,0 if ready else 1,case)
        card=out['result']
        log=card['remediation']
        assert card['phase']==('Ready' if ready else 'Blocked') and not out['applied']
        assert log['decision']==decision and len(card['calls'])==len(indices),(case,log)
        if case=='add':assert log['replan']['waves']==[[0],[1]]
        if case=='retain':
            assert log['replan']['retained']==[0] and log['replan']['rebuild']==[1]
            assert out['accounting']['unattempted_tokens']==16000
        if case=='clean':assert out['accounting']['unattempted_tokens']==42000
        summary[case]=[card['phase'],decision,len(indices)]
clean()
print(json.dumps(summary,indent=2))
