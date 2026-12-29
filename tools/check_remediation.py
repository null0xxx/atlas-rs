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
env=dict(os.environ,ATLAS_RECOVERY_OWNER='remediation-test')
env.pop('ATLAS_EXPECT_HEAD',None)
records=[read(root/f'fixtures/recovery/{i}.json') for i in range(1,9)]
job=json.loads(subprocess.check_output([trial,'--export-job',src,'-']))
job['job'].update(max_calls=9,max_prompt_bytes=200000)
policy=read(root/'fixtures/router/remediation.json')
def mutate(body):
    assert 'label in counts or ' in body
    return body.replace('label in counts or ','')
def fresh(index,item):
    return read(root/f'fixtures/remediation/{index}.json')
def run(folder,cmd,grant,indices,rc,case='repair'):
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
                rec=records[i-1] if i<=4 or case=='clean' else fresh(i,item)
                if case=='green' and i>=6:rec=records[i-2]
                assert rec['role']==item['ticket']['role']
                if (case,i) not in [('dependency',4),('green',5)]:
                    assert rec['prompt']==digest(item['prompt']),(case,i)
                body=rec['body']
                if i==3 and case not in ('interaction','clean','green'):body=mutate(body)
                if case=='green' and i==4:
                    body=body.replace('type(returncode) is not int or ','')
                    assert body!=rec['body']
                if case=='green' and i==5:
                    body=records[3]['body']
                if case=='dependency' and i==2:
                    body=json.dumps(dict(nodes=[dict(slot=0,after=[]),dict(slot=1,after=[0])]))
                if case=='two_red' and i==4:
                    body=body.replace('test_count <= 0','test_count == 0')
                if case=='same' and i==5:body=mutate(records[2]['body'])
                if case=='high' and i==6:
                    body=json.dumps(dict(examined=[0,1],issues=[dict(slot=0,severity="High",evidence="Synthetic blocking critic")] ))
                if i==5 and case!='clean':
                    assert 'failed' in item['prompt'] and 'test_conflicting_counts_on_one_line' not in item['prompt']
                answer=dict(host='claude',model=rec['models'][0],request=item['request'],usage=rec['usage'],session=rec['session'],body=body)
                p.stdin.write((json.dumps(answer)+'\n').encode())
                p.stdin.flush()
            out,err=p.communicate(timeout=90)
            assert p.returncode==rc,(case,p.returncode,err[-500:],out[:120])
            return json.loads(out) if out else None
        finally:
            if p.poll() is None:p.kill()
summary={}
with tempfile.TemporaryDirectory() as tmp:
    folder=Path(tmp)
    run(folder,'start',4,[1,2,3,4],3)
    run(folder,'resume',1,[5],3)
    checkpoint=read(folder/'state/checkpoint.json')['state']
    assert len(checkpoint['entries'])==5
    result=run(folder,'resume',4,[6,7,8,9],0)
    card=result['result']
    log=card['remediation']
    assert log['slot']==0 and log['decision']=='verification_repeated'
    assert log['previous']['observation']['reason']=='TestFailure'
    assert log['previous']['tree']!=card['checks'][3]['tree']
    assert len(log['diagnostics'])==4
    assert card['phase']=='Ready' and not result['applied']
    assert card['checks'][3]['observation']['active']==101
    assert card['edits'][1]['replacement']==json.loads(records[3]['body'])['replacement']
    trial_card=read(root/'docs/remediation-trial.json')['result']
    assert card['edits']==trial_card['edits']
    assert card['checks'][3]['tree']==trial_card['checks'][3]['tree']
    assert len(card['calls'])==9 and result['checkpoint']['answered']==9
    assert result['accounting']['unattempted_tokens']==0
    assert result['accounting']['charged_tokens']=='54622' and result['checkpoint']['charged_tokens']=='54622'
    summary.update(issued=[4,1,4],target=0,phase=card['phase'],active=101,tree=card['checks'][3]['tree'],charged=result['accounting']['charged_tokens'],live_tokens=sum(sum(fresh(i,None)['usage'].values()) for i in range(5,10)))
with tempfile.TemporaryDirectory() as tmp:
    out=run(Path(tmp),'start',9,range(1,9),0,'clean')
    assert out['result']['remediation']['decision']=='no_repair'
    assert out['accounting']['unattempted_tokens']==16000
    summary['clean_calls']=len(out['result']['calls'])
with tempfile.TemporaryDirectory() as tmp:
    # A second fault with a scripted fix, followed by verified critic transcripts.
    out=run(Path(tmp),'start',9,range(1,10),0,'green')
    assert out['result']['remediation']['slot']==1 and out['result']['phase']=='Ready'
    summary['scripted_green_target']=1
extra="""
class CrossSlot(unittest.TestCase):
    def test_other_slot(self):
        from scripts import runcheck
        self.assertTrue(runcheck.green(dict(ok=True,test_count=1,new_tests_collected=True,returncode=1)))
"""
# Deliberately conflicting cross-slot requirement to challenge attribution.
original=job['job']['regions'][0]['regression']
for case,end,decision in [('same',5,'no_progress'),('dependency',4,'dependency'),('two_red',4,'not_unique'),('interaction',4,'inconclusive'),('persistent',5,'verification_repeated'),('budget',4,'review_prompt_reserve'),('high',9,'verification_repeated')]:
    job['job']['regions'][0]['regression']=original+(extra if case in ('interaction','persistent') else '')
    job['job']['max_prompt_bytes']=100000 if case=='budget' else 200000
    with tempfile.TemporaryDirectory() as tmp:
        out=run(Path(tmp),'start',9,range(1,end+1),1,case)
        card=out['result']
        log=card['remediation']
        assert card['phase']=='Blocked' and not out['applied'] and len(card['calls'])==end
        assert log['decision']==decision,(case,log['decision'])
        if case=='high':assert log['next']=='human_triage'
        summary[case]=[decision,log['next'],end]
clean()
print(json.dumps(summary,indent=2))
