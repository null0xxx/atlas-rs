"""Compile all recorded requests anew and replay only the agent answers. No providers."""
import json
import os
import select
import subprocess
import sys
import tempfile
from pathlib import Path

kernel, project = [Path(a).resolve(strict=True) for a in sys.argv[1:]]
base = Path(__file__).resolve().parents[1]
report = json.loads((base / 'docs/intent-results.json').read_bytes())
assert subprocess.check_output(['git','-C',project,'rev-parse','HEAD']).decode().strip() == report['source']
assert not subprocess.check_output(['git','-C',project,'status','--porcelain'])
summary = {}
env = dict(os.environ, ATLAS_RECOVERY_OWNER='intent-audit')
env.pop('ATLAS_EXPECT_HEAD', None)
for case, live in report['runs'].items():
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        session = folder / 'session'
        cmd = [kernel, 'draft' if live['examples'] else 'ask', 'claude', project, session, '/usr/bin/false']
        if live['examples']:
            (folder/'examples').write_text(json.dumps(live['examples']))
            cmd.append(folder/'examples')
        if case != 'multi':
            cmd.append('test_runsignal*.py')
        request = live.get('original_request', live['request'])
        result = json.loads(subprocess.check_output(cmd, input=request.encode(), timeout=30))
        p = result['preview']
        assert p['task']['job']['goal'] == request
        assert p['task']['facts']['approved_paths'] == live['paths']
        assert p['skills']['workflow'] == live['workflow']
        assert p['policy']['max_calls'] == live['calls']
        def paused(action, code):
            r = subprocess.run([kernel,action,session,result['approval'],'0'], capture_output=True,
                               env=env,timeout=90)
            assert r.returncode == code and b'Atlas dispatch' not in r.stderr,r.stderr[-300:]
            if code == 3:
                cp = json.loads(r.stderr.splitlines()[-1])['checkpoint']
                assert cp['answered'] == 0 and cp['charged_tokens'] == '0'
        paused('approve',3)
        paused('approve',2)
        paused('continue',3)
        for key in ['policy','task']:
            (folder/key).write_text(json.dumps(p[key]))
        records = json.loads((base/'fixtures/intent'/f'{case}.json').read_bytes())
        with subprocess.Popen([kernel,'weave-host',project,folder/'policy',folder/'task'],
                              stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE) as child:
            queue = []
            try:
                for rec in records:
                    if not queue:
                        assert select.select([child.stdout],[],[],90)[0]
                        raw = child.stdout.readline()
                        assert raw,child.stderr.read()[-350:]
                        pkt = json.loads(raw)
                        queue = list(pkt.get('items',[pkt]))
                    item = queue.pop(0)
                    t = item['ticket']
                    assert (t['host'],t['role'],t['model']) == ('claude',rec['role'],report['model'])
                    ans = dict(host='claude',model=t['model'],request=item['request'],
                               session=list(bytes.fromhex(rec['session'])),body=rec['body'],usage=rec['usage'])
                    child.stdin.write((json.dumps(ans)+'\n').encode())
                    child.stdin.flush()
                out,err = child.communicate(timeout=90)
                assert not queue and child.returncode == 0,err[-350:]
            finally:
                if child.poll() is None:
                    child.kill()
        x=json.loads(out)
        c=x['result']
        assert c['phase']==live['phase']=='Ready' and not x['applied']
        assert c['findings']==live['findings'] and c['eligible_waves']==live['waves']
        assert [r['observation']['active'] for r in c['checks']]==live['checks']
        assert int(x['accounting']['charged_tokens']) == live['tokens']
        tree=bytes(c['checks'][1+len(c['edits'])]['tree']).hex()
        # The live free-text project also contained the machine-specific native skill.
        if case!='natural':
            assert tree==live['tree']
        summary[case]=dict(active=live['checks'][1+len(c['edits'])],tree=tree)
assert not subprocess.check_output(['git','-C',project,'status','--porcelain'])
print(json.dumps(summary))
