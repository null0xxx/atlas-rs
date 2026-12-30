"""Exercise the real scheduler with recorded host replies and real Atlas tests."""
import hashlib
import json
import os
from pathlib import Path
import select
import subprocess
import sys
import tempfile

kernel, project = [Path(v).resolve(strict=True) for v in sys.argv[1:]]
root = Path(__file__).resolve().parents[1]
fixtures = root / 'fixtures/hosts'
records = json.loads((fixtures / 'joint.replay.json').read_bytes())
expected = json.loads((root / 'docs/hosts-results.json').read_bytes())['runs']['joint']
env = dict(os.environ, ATLAS_RECOVERY_OWNER='governor-check', ATLAS_RESOURCE_TRACE='1')
env.pop('ATLAS_EXPECT_HEAD', None)


def run(state, grant, budget, indices, code, *, task=fixtures / 'joint.task.json',
        replies=records, reference=expected):
    cmd = [kernel, 'resume' if state.exists() else 'start', project,
           fixtures / 'joint.policy.json', task, state, str(grant)]
    batches = []
    pending = list(indices)
    with subprocess.Popen(cmd, env=dict(env, ATLAS_WORKER_MIB=str(budget)),
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as p:
        try:
            while pending:
                assert select.select([p.stdout], [], [], 90)[0]
                line = p.stdout.readline()
                assert line, p.stderr.read()[-500:]
                packet = json.loads(line)
                items = packet.get('items', [packet])
                batches.append(len(items))
                for item in items:
                    rec = replies[pending.pop(0)]
                    assert hashlib.sha256(item['prompt'].encode()).hexdigest() == rec['prompt']
                    assert item['ticket']['host'] == rec['host']
                    assert item['ticket']['role'] == rec['role']
                    assert item['ticket']['model'] == rec['requested']
                    assert hashlib.sha256(rec['body'].encode()).hexdigest() == rec['response']
                    answer = dict(host=rec['host'], model=rec['requested'], usage=rec['usage'],
                                  request=item['request'], session=list(bytes.fromhex(rec['session'])),
                                  body=rec['body'])
                    p.stdin.write((json.dumps(answer)+'\n').encode())
                    p.stdin.flush()
            out, err = p.communicate(timeout=90)
            assert p.returncode == code, err[-550:]
            if code == 0:
                final = json.loads(out)
                card = final['result']
                assert not final['applied'] and card['phase'] == 'Ready'
                assert final['checkpoint']['charged_tokens'] == str(reference['tokens'])
                assert bytes(card['checks'][3]['tree']).hex() == reference['tree']
                assert card['checks'][3]['observation']['active'] == 101
            else:
                assert not out
                if code == 2:
                    assert b'insufficient Weave headroom' in err
                else:
                    assert b'local allowance exhausted' in err
            return batches
        finally:
            if p.poll() is None:
                p.kill()


with tempfile.TemporaryDirectory() as tmp:
    state = Path(tmp) / 'quota'
    def status():
        return json.loads(subprocess.check_output([kernel, 'status', state], env=env))
    run(state, 8, 0, [], 2)
    assert not status()['pending'] and status()['charged_tokens'] == '0'
    assert run(state, 3, 3072, range(3), 3) == [1]*3
    paused = status()
    assert paused['answered'] == 3 and not paused['pending'] and paused['phase'] == 'paused'
    assert int(paused['charged_tokens']) == sum(sum(r['usage'].values()) for r in records[:3])
    assert run(state, 0, 0, [], 3) == []
    assert status()['charged_tokens'] == paused['charged_tokens']
    # This budget admits two workers: one coder is left, then the four critics.
    assert run(state, 5, 3072, range(3, 8), 0) == [1, 2, 2]
    serial = run(Path(tmp) / 'serial', 8, 1536, range(8), 0)
    assert serial == [1]*8
    # Force the live run's parallel pair to execute in distinct batches.
    live = json.loads((root / 'docs/governor-results.json').read_bytes())['live']
    folder = root / 'fixtures/governor'
    recent = json.loads((folder / 'live.replay.json').read_bytes())
    assert run(Path(tmp) / 'live', 8, 1536, range(8), 0,
               task=folder / 'live.task.json', replies=recent, reference=live) == [1]*8
    print(json.dumps(dict(live_serial_tree=live['tree'], denied_tokens=0, split=[3, 0, 5], review_batches=[2, 2], serial=serial,
                          active=101, tree=expected['tree'], tokens=expected['tokens'])))
