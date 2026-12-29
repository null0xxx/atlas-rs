"""Verify recorded CLI output through the NDJSON bridge, no remote invocations."""
import hashlib,json,select,subprocess,sys,tempfile
from pathlib import Path
binfile,project=(Path(v).resolve(strict=True) for v in sys.argv[1:])
root=Path(__file__).resolve().parents[1]
fx=root/'fixtures/hosts'
def git(*args):
    return subprocess.check_output(['git','-C',project,*args]).strip()
def read(p):return json.loads(p.read_bytes())
def digest(text):return hashlib.sha256(text.encode()).hexdigest()
assert git('rev-parse','HEAD')==b'd66321e6041818658060c9a20f03aeaf040b6032' and not git('status','--porcelain')
stats=read(root/'docs/hosts-results.json')
for kind in ['claude','codex','agy','opencode','joint']:
    case=stats['runs'][kind]
    calls=read(fx/(kind+'.replay.json'))
    assert len(calls)==case['calls']
    assert len({x['session'] for x in calls})==len(calls)
    assert {x['host'] for x in calls}==(set(stats['versions']) if kind=='joint' else {kind})
    with subprocess.Popen([binfile,'weave-host',project,fx/(kind+'.policy.json'),fx/(kind+'.task.json')],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE) as p:
        queue=[]
        try:
            for rec in calls:
                if not queue:
                    assert select.select([p.stdout],[],[],90)[0]
                    packet=json.loads(p.stdout.readline())
                    queue=list(packet.get('items',[packet]))
                item=queue.pop(0)
                t=item['ticket']
                assert (t['host'],t['role'],t['model'])==(rec['host'],rec['role'],rec['requested'])
                assert digest(item['prompt'])==rec['prompt'] and digest(rec['body'])==rec['response']
                answer=dict(host=t['host'],model=t['model'],request=item['request'],session=list(bytes.fromhex(rec['session'])),usage=rec['usage'],body=rec['body'])
                p.stdin.write((json.dumps(answer)+'\n').encode())
                p.stdin.flush()
            out,err=p.communicate(timeout=100)
            assert p.returncode in (0,1),err[-400:]
        finally:
            if p.poll() is None:p.kill()
    result=json.loads(out)
    card=result['result']
    assert card['phase']==case['phase'] and not result['applied']
    assert result['accounting']['charged_tokens']==str(case['tokens'])
    n=len(card['edits'])
    test=card['checks'][1+n]
    assert bytes(test['tree']).hex()==case['tree'] and test['observation']['active']==case['active']
    assert card["findings"]==case["findings"] and card["eligible_waves"]==case["eligible_waves"]
print(json.dumps({name:case["active"] for name,case in stats["runs"].items()}))
assert not git('status','--porcelain')
