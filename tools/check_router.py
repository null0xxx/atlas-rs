"""Local-only protocol tests using recorded Claude responses and real Atlas test execution."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import select

trial,atlas=(Path(x).resolve(strict=True) for x in sys.argv[1:])
root=Path(__file__).resolve().parents[1]
fx=root/'fixtures/router'
kernel=trial.parents[1]/'atlas-kernel'
def load(p):
    return json.loads(p.read_text())
def git(*args):
    return subprocess.check_output(['git','-C',atlas,*args]).decode().strip()
assert git('rev-parse','HEAD')=='d66321e6041818658060c9a20f03aeaf040b6032' and not git('status','--porcelain')
live=load(root/'docs/router-live.json')
assert live['live'] and not live['applied']
records=[load(fx/'transcript'/f'{i}.json') for i in range(1,9)]
def validate(card,hosts):
    r=card['result']
    assert not card['applied'] and r['phase']=='Ready'
    assert [x['observation']['active'] for x in r['checks']]==[85,None,None,101,11,5]
    assert r['eligible_waves']==[[0,1]] and r['edits']==live['result']['edits']
    l=card['ledger']
    assert l['plan']['reserved']==112000 and l['plan']['review_reserve']==60000
    assert len(l['attempts'])==len(r['calls'])==len(l['plan']['tickets'])==8
    assert not l['identity_attested']
    assert [a['reported_host'] for a in l['attempts']]==hosts
    for row,t,c,rec in zip(l['attempts'],l['plan']['tickets'],r['calls'],records):
        assert row['request']==c['request'] and row['prompt_hash']==c['prompt_hash']==rec['prompt']
        assert row['reported_model']==t['model'] and row['status']=='reported'
        assert t['role']==c['role']==rec['role'] and row['charged']==sum(rec['usage'].values())
        assert bytes(c['response'])==hashlib.sha256(rec['body'].encode()).digest()
        assert c['session']==rec['session']
    return dict(hosts=hosts,phase=r['phase'],tokens=sum(a['charged'] for a in l['attempts']),waves=r['eligible_waves'],active=101)
summary={'live_claude':validate(live,['claude']*8)}
def run(pool,folder,env):
    p=load(fx/'claude.json')
    p['mode']={'only':pool[0]} if len(pool)==1 else {'shared':pool}
    expected=pool*8 if len(pool)==1 else ['agy','codex','claude','claude','codex','agy','codex','agy']
    p['profiles']=[dict(host=h,model='sim-'+h,family='recorded-claude',weight=1,calls=expected.count(h),
                     grants=sorted({r['role'] for r,x in zip(records,expected) if x==h})) for h in pool]
    path=folder/'policy.json'
    path.write_text(json.dumps(p))
    job=folder/'job.json'
    job.write_bytes(subprocess.check_output([trial,'--export-job',atlas,'-'],env=env))
    dry=json.loads(subprocess.check_output([kernel,'route',path,'2'],env=env))
    assert [t['host'] for t in dry['tickets']]==expected
    child=subprocess.Popen([kernel,'host',atlas,path,job],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)
    try:
        for rec,h in zip(records,expected):
            assert select.select([child.stdout],[],[],90)[0]
            line=child.stdout.readline()
            assert line,child.stderr.read(1200)
            msg=json.loads(line)
            assert msg['type']=='atlas.dispatch.v1' and msg['ticket']['host']==h
            assert msg['ticket']['role']==rec['role'] and msg['ticket']['model']=='sim-'+h
            assert hashlib.sha256(msg['prompt'].encode()).digest()==bytes(rec['prompt'])
            answer={k:rec[k] for k in ('usage','body','session')}
            answer.update(host=h,model=msg['ticket']['model'],request=msg['request'])
            child.stdin.write((json.dumps(answer)+'\n').encode())
            child.stdin.flush()
        out,err=child.communicate(timeout=45)
        assert child.returncode==0,err[:1200]
        final=json.loads(out)
        assert final['type']=='atlas.result.v1'
        assert final['ledger']['plan']['reviewer_shares_coder_family']
        assert final['ledger']['plan']['distinct_review_families']==1
        return validate(final,expected)
    finally:
        if child.poll() is None:
            child.kill()
            child.wait()
with tempfile.TemporaryDirectory() as td:
    folder=Path(td)
    for name in ['claude','codex','agy','opencode']:
        x=folder/name
        x.write_text('#!/bin/sh\necho invoked >> "$ATLAS_PROBE"\nexit 1\n')
        x.chmod(0o700)
    marker=folder/'attempt'
    env=dict(os.environ,PATH=td+':'+os.environ['PATH'],ATLAS_PROBE=str(marker))
    replay=json.loads(subprocess.check_output([trial,'--router',atlas,fx/'transcript'],env=env,timeout=180))
    assert not replay['live']
    summary['offline_replay']=validate(replay,['claude']*8)
    for h in ['claude','codex','agy','opencode']:
        summary['sim_'+h]=run([h],folder,env)
    summary['sim_pool']=run(['claude','codex','agy'],folder,env)
    assert not marker.exists()
    summary['offline_cli_invocations']=0
assert not git('status','--porcelain')
print(json.dumps(summary,indent=2))
