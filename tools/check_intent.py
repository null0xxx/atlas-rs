"""Compile all recorded requests anew and replay only the agent answers. No providers."""
import json
import os
import select
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_schedule import bodies, calls, install

kernel, project = [Path(a).resolve(strict=True) for a in sys.argv[1:]]
base = Path(__file__).resolve().parents[1]
report = json.loads((base / 'docs/intent-results.json').read_bytes())
assert subprocess.check_output(['git','-C',project,'rev-parse','HEAD']).decode().strip() == report['source']
assert not subprocess.check_output(['git','-C',project,'status','--porcelain'])
summary = {}
env = dict(os.environ, ATLAS_RECOVERY_OWNER='intent-audit')
env.pop('ATLAS_EXPECT_HEAD', None)


def exits():
    """Each way an approved run can end keeps its exit code and leaves no project copy."""
    codes = {}
    # The candidate returns `value`, but the approved example requires 1.
    for name, value, end in (('ready', 1, 0), ('blocked', 2, 1)):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            install(folder/'cli', dict(delay=dict(default=.05), bodies=bodies([[]], [value])))
            source = folder/'project'
            (source/'scripts').mkdir(parents=True)
            (source/'tests').mkdir()
            (source/'scripts/__init__.py').touch()
            (source/'scripts/unit0.py').write_text('def amount():\n    return 0\n')
            (source/'tests/test_runsignal_base.py').write_text(
                'import unittest\nclass Base(unittest.TestCase):\n'
                '    def test_base(self):\n        self.assertEqual(1+1, 2)\n')
            # A unique name finds copies of this project only.
            marker = f'marker-{folder.name}'
            (source/marker).touch()
            session = folder/'session'
            draft = json.loads(subprocess.check_output(
                [kernel, 'ask', 'claude', source, session, folder/'cli/claude'],
                input=b'Fix the amount\nunit0.amount() -> 1', timeout=30))

            def run(action, grant, code):
                def copies():
                    return list(Path(f'/tmp/atlas-rs-copies-{os.getuid()}').glob(f'atlas-rs-snapshot*/{marker}'))

                with (folder/'out').open('w+b') as out, (folder/'err').open('w+b') as err:
                    child = subprocess.Popen([kernel, action, session, draft['approval'], str(grant)],
                                             stdout=out, stderr=err, env=env)
                    try:
                        seen, limit = False, time.monotonic()+90
                        while child.poll() is None:
                            assert time.monotonic() < limit, 'run did not finish'
                            seen = seen or bool(copies())
                            time.sleep(.002)
                    finally:
                        if child.poll() is None:
                            child.kill()
                            child.wait()
                out, err = (folder/'out').read_bytes(), (folder/'err').read_bytes()
                assert child.returncode == code, (name, action, child.returncode, err[-300:])
                # Without this, a renamed or moved copy would make the next check pass.
                assert seen or not grant, 'the running copy was never found'
                assert not copies(), f'{name}: exit {code} left {copies()}'
                return out, err

            _, err = run('approve', 0, 3)
            assert json.loads(err.splitlines()[-1])['reason'] == 'local allowance exhausted'
            run('approve', 0, 2)
            card = json.loads(run('continue', 6, end)[0])['result']
            assert card['phase'].lower() == name
            reason = card['checks'][-1]['observation']['reason']
            assert reason == ('TestSignal' if name == 'ready' else 'TestFailure'), reason
            codes[name] = dict(exit=end, calls=len(calls(folder/'cli')))
            assert codes[name]['calls'] == (6 if name == 'ready' else 3)
    return dict(codes, paused=3, refused=2, copies_left=0)


summary['exits'] = exits()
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
