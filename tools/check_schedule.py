"""Compare serial and parallel schedules offline through the real kernel and live driver.

A local stand-in replaces the Claude CLI, so no provider is contacted. Runs share one
worker pool and therefore execute one after another.
Usage: check_schedule.py KERNEL ATLAS_V5 [graphs|conflict|interrupt|single|workspace|joint|independent ...]"""
import atexit
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from live_common import MODEL, PIN
from live_trial import BASE, SLICE, rust, spans
from score_live import account, evaluate, load, read_trial

FIXTURES = BASE/'fixtures/hosts'
TOOLS = BASE/'tools'
os.environ['ATLAS_RECOVERY_OWNER'] = 'schedule-check'
for key in ('ATLAS_EXPECT_HEAD', 'ATLAS_WORKER_MIB', 'ATLAS_RESOURCE_TRACE'):
    os.environ.pop(key, None)


def install(folder, script):
    """Place the stand-in, its script and a registry pinned to it in a new folder."""
    folder.mkdir()
    cli = folder/'claude'
    shutil.copyfile(TOOLS/'replay_claude.py', cli)
    cli.chmod(0o700)
    (folder/'replay.json').write_text(json.dumps(script))
    subprocess.run([sys.executable, '-IB', TOOLS/'register_hosts.py', folder/'hosts.json',
                    '--claude', cli], check=True)


def calls(folder):
    path = folder/'calls'
    return [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []


def peak(log, kind):
    """Most calls of one kind that ran at once, by the stand-in's own clock."""
    return spans([(c['start'], c['end']) for c in log if kind in c['name']])[0]


def synthetic(folder, after, values, limit=None):
    """A small project with one module per slot. `limit` bounds the sum of all modules."""
    n = len(after)
    source = folder/'src'
    (source/'scripts').mkdir(parents=True)
    (source/'tests').mkdir()
    (source/'scripts/__init__.py').write_text('')
    original = 'def amount():\n    return 0'
    base = 'import unittest\nclass Base(unittest.TestCase):\n    def test_base(self):\n'
    if limit is None:
        base += '        self.assertEqual(1+1, 2)\n'
    else:
        base += ''.join(f'        from scripts import unit{i}\n' for i in range(n))
        base += f'        self.assertLess({"+".join(f"unit{i}.amount()" for i in range(n))}, {limit})\n'
    (source/'tests/test_runsignal_base.py').write_text(base)
    regions = []
    for i, value in enumerate(values):
        (source/f'scripts/unit{i}.py').write_text(original+'\n')
        regions.append(dict(file=f'unit{i}.py', original=original, criterion=f'return {value}',
                            context='nonnegative integers', regression=(
                                f'import unittest\nfrom scripts.unit{i} import amount\n'
                                'class Test(unittest.TestCase):\n    def test_value(self):\n'
                                f'        self.assertEqual(amount(), {value})\n')))
    facts = dict(load(FIXTURES/'joint.task.json')['facts'],
                 approved_paths=[f'scripts/unit{i}.py' for i in range(n)])
    job = dict(run=list(hashlib.sha256(str(folder).encode()).digest()), goal='Restore the amounts',
               regions=regions, suite='test_runsignal*.py', min_tests=1, max_calls=12,
               max_prompt_bytes=180000)
    (folder/'cli/task.json').write_text(json.dumps(dict(job=job, facts=facts)))
    return source, folder/'cli/task.json', job


def bodies(after, values):
    slots = list(range(len(after)))
    review = dict(examined=slots, issues=[])
    remark = dict(examined=slots, issues=[dict(slot=0, severity='Low', evidence='stand-in remark')])
    out = {f'EliteCoder{i}': dict(replacement=f'def amount():\n    return {v}')
           for i, v in enumerate(values)}
    return out | dict(ContextScout=dict(selected=slots),
                      Planner=dict(nodes=[dict(slot=i, after=a) for i, a in enumerate(after)]),
                      CorrectnessCritic=review, CodeQualityCritic=review, SecurityCritic=remark,
                      IntegrationCritic=review)


def graph(kernel, tmp, name, after, delay, schedule, values=None, limit=None):
    folder = tmp/f'{name}-{schedule}'
    folder.mkdir()
    values = values or [i+1 for i in range(len(after))]
    install(folder/'cli', dict(delay=delay, bodies=bodies(after, values)))
    source, task, job = synthetic(folder, after, values, limit)
    out = folder/'out'
    out.mkdir()
    return folder, source, task, job, out


def compare(kernel, tmp):
    """Matched schedules for independent, dependent and mixed graphs."""
    delay = dict(default=.1, EliteCoder=1)
    shapes = dict(two=[[], []], three=[[], [], []], six=[[]]*6, chain=[[], [0]],
                  diamond=[[], [0], [0], [1, 2]])
    widths = dict(two=2, three=3, six=3, chain=1, diamond=2)
    report = {}
    for index, (name, after) in enumerate(shapes.items()):
        rows = {}
        for schedule in ('serial', 'parallel')[::1 if index % 2 else -1]:
            folder, source, task, job, out = graph(kernel, tmp, name, after, delay, schedule)
            result = rust(kernel, source, task, out, schedule)
            _, row = read_trial(out, job)
            log = calls(folder/'cli')
            assert len(log) == len({c['prompt'] for c in log}) == row['calls'], (name, schedule)
            finished = {c['name']: c['end'] for c in log}
            started = {c['name']: c['start'] for c in log}
            assert all(finished[f'EliteCoder{j}'] <= started[f'EliteCoder{i}']
                       for i, needs in enumerate(after) for j in needs)
            tree = bytes(result['result']['checks'][1+len(after)]['tree']).hex()
            rows[schedule] = dict(row, tree=tree, coders=peak(log, 'Coder'), critics=peak(log, 'Critic'),
                                  findings=result['result']['findings'])
        assert rows['serial']['concurrency'] == rows['serial']['coders'] == rows['serial']['critics'] == 1
        assert rows['parallel']['coders'] == widths[name] and rows['parallel']['critics'] == 3, (name, rows)
        assert rows['serial']['findings'] == rows['parallel']['findings']
        assert [len(issues) for _, issues in rows['serial']['findings']] == [0, 0, 1, 0]
        assert rows['serial']['tree'] == rows['parallel']['tree']
        assert rows['serial']['tokens'] == rows['parallel']['tokens']
        report[name] = {k: {f: r[f] for f in ('calls', 'trial_seconds', 'coders', 'critics', 'concurrency',
                        'overlap_seconds', 'worker_ceilings_mib', 'pool_sampled_bytes',
                        'worker_peak_bytes', 'verifier_peak_bytes')} for k, r in rows.items()}
        print(name, {k: r['trial_seconds'] for k, r in rows.items()}, file=sys.stderr)
    return report


def verify(kernel, source, job, values, slots):
    """Verify a copy with only some slots repaired. All tests of repaired slots are active."""
    with tempfile.TemporaryDirectory() as name:
        root = Path(name)/'src'
        shutil.copytree(source, root, ignore=shutil.ignore_patterns('__pycache__'))
        for i in slots:
            (root/f'scripts/unit{i}.py').write_text(f'def amount():\n    return {values[i]}\n')
            (root/f'tests/test_runsignal_unit{i}.py').write_text(job['regions'][i]['regression'])
        p = subprocess.run([kernel, 'verify', root, job['suite'], '256', '85'],
                           capture_output=True, timeout=105)
    return json.loads(p.stdout)['receipt']['observation']['reason']


def conflict(kernel, tmp):
    """Each edit passes alone. Together they break a shared invariant."""
    report = {}
    for schedule in ('serial', 'parallel'):
        folder, source, task, job, out = graph(kernel, tmp, 'conflict', [[], []],
                                               dict(default=.1), schedule, [2, 3], 4)
        try:
            rust(kernel, source, task, out, schedule)
        except RuntimeError:
            card = load(out/'rust.json')
        else:
            raise AssertionError('conflict accepted')
        assert card['result']['phase'] == 'Blocked' and not card['applied']
        assert card['result']['checks'][3]['observation']['reason'] == 'TestFailure'
        assert not card['result']['findings'] and len(calls(folder/'cli')) == 4
        try:
            read_trial(out, job)
        except ValueError:
            pass
        else:
            raise AssertionError('blocked candidate scored')
        report[schedule] = dict(verdict=card['result']['phase'], **account(json.loads((out/'status').read_bytes())))
    for slots, reason in (([0], 'TestSignal'), ([1], 'TestSignal'), ([0, 1], 'TestFailure')):
        assert verify(kernel, source, job, [2, 3], slots) == reason, slots
    return report


def workers():
    return list(SLICE.glob('atlas-rs-weave-*.service'))


def wait(condition, seconds, message):
    end = time.monotonic()+seconds
    while not condition():
        assert time.monotonic() < end, message
        time.sleep(.025)


def interrupt(kernel, tmp):
    """Kill the coordinator with one reply of a wave confirmed and its siblings still running."""
    coder = dict(default=.1, EliteCoder0=.3, EliteCoder1=4)
    critic = dict(default=.1, CorrectnessCritic=.3, CodeQualityCritic=4, SecurityCritic=4)
    return dict(coders=killed(kernel, tmp, 'coders', coder, 3, ['EliteCoder1']),
                critics=killed(kernel, tmp, 'critics', critic, 5, ['CodeQualityCritic', 'SecurityCritic']))


def copies():
    """Private project copies and their records."""
    return set(Path(f'/tmp/atlas-rs-copies-{os.getuid()}').glob('atlas-rs-snapshot*'))


def killed(kernel, tmp, name, delay, answered, slow):
    folder, source, task, job, out = graph(kernel, tmp, name, [[], []], delay, 'parallel')
    state, cli = out/'state', folder/'cli'
    args = [source, FIXTURES/'claude.multi.policy.json', task, state, '8', cli/'hosts.json']

    def status():
        return account(json.loads(subprocess.check_output([kernel, 'status', state])))

    before = copies()
    with (out/'first').open('wb') as sink:
        child = subprocess.Popen([kernel, 'local-start', *args], stdout=sink, stderr=sink)
        try:
            wait(lambda: len(calls(cli)) == answered, 30, 'first reply of the wave missing')
            # The other workers keep the pool busy, so their units are the only ones left.
            wait(lambda: len(workers()) == len(slow), 3, 'siblings not isolated')
            time.sleep(.2)
        finally:
            child.kill()
            child.wait()
    kept = copies()-before
    left = [p for p in kept if p.is_dir()]
    assert left, 'expected abandoned snapshots'
    assert kept == {*left, *(p.with_name(p.name+'.record') for p in left)}, 'copy without a record'
    # A folder that only has a similar name belongs to someone else, however old it is.
    foreign = Path(tempfile.mkdtemp(prefix='atlas-rs-snapshot', dir='/tmp'))
    atexit.register(shutil.rmtree, foreign, ignore_errors=True)
    (foreign/'work').touch()
    os.utime(foreign, (0, 0))
    for path in left:
        os.utime(path, (0, 0))
    stopped = status()
    assert (stopped['phase'], stopped['answered'], stopped['uncertain']) == ('uncertain', answered, len(slow))
    assert stopped['confirmed_tokens'] == 3*answered and stopped['reserved_tokens'] == 32000*len(slow)

    def resume():
        return subprocess.run([kernel, 'local-resume', *args], capture_output=True, timeout=90)

    def refuse():
        refused = resume()
        assert refused.returncode == 2 and not refused.stdout, refused.stderr[-300:]

    survived = bool(workers())
    refuse()
    wait(lambda: not workers(), 10, 'orphaned worker')
    refuse()
    assert status() == stopped
    log = calls(cli)
    lost = {c['prompt']: c for c in log[answered:]}
    assert sorted(c['name'] for c in lost.values()) == slow, 'lost reply not recorded'
    for entry in json.loads(subprocess.check_output([kernel, 'status', state]))['pending']:
        # Every single receipt is needed before the run may continue.
        refuse()
        reply = lost.pop(bytes(entry['prompt_hash']).hex())
        receipt = dict(host='claude', model=MODEL, request=entry['request'], usage=reply['usage'],
                       session=list(hashlib.sha256(reply['session'].encode()).digest()), body=reply['body'])
        subprocess.run([kernel, 'receipt', state], input=(json.dumps(receipt)+'\n').encode(),
                       stdout=subprocess.DEVNULL, check=True)
    assert not lost and status()['uncertain'] == 0
    assert status()['confirmed_tokens'] == 3*(answered+len(slow))
    final = resume()
    assert final.returncode == 0, final.stderr[-400:]
    assert not [p for p in kept if p.exists()], 'abandoned snapshots kept'
    assert (foreign/'work').exists(), 'foreign folder removed'
    card = json.loads(final.stdout)
    log = calls(cli)
    assert card['result']['phase'] == 'Ready' and len(log) == len({c['prompt'] for c in log}) == 8
    assert card['checkpoint']['charged_tokens'] == '24'
    assert {e['file']: e['replacement'] for e in card['result']['edits']} == {
        f'unit{i}.py': f'def amount():\n    return {i+1}' for i in range(2)}
    joined = card['result']['checks'][3]['observation']
    assert (joined['reason'], joined['active']) == ('TestSignal', 3)
    return dict(stopped, sibling_survived=survived, reply_recovered=True, total_calls=8,
                snapshots_removed=len(left))


def prepared(atlas, tmp, name, script):
    """Prepare a clean Atlas clone, a task and the stand-in for one Atlas job."""
    folder = tmp/name
    # The scorer refuses ignored files. Leave the reference checkout alone and use a clean clone.
    clone = tmp/f'atlas-{name}'
    subprocess.run(['git', 'clone', '--quiet', '--no-hardlinks', atlas, clone], check=True)
    subprocess.run(['git', '-C', clone, 'checkout', '--quiet', '--detach', PIN], check=True)
    install(folder, script)
    task = folder/'task.json'
    subprocess.run([sys.executable, '-IB', TOOLS/'new_host_task.py', FIXTURES/f'{name}.task.json',
                    task], check=True)
    return folder, clone, task


def recorded(atlas, tmp, name, delay):
    """Use the recorded replies of an earlier live run."""
    records = load(FIXTURES/f'{name}.replay.json')
    return prepared(atlas, tmp, name, dict(delay=delay,
                    recorded={r['prompt']: r['body'] for r in records},
                    usage={r['prompt']: r['usage'] for r in records}))


def tool(name, *args):
    return subprocess.run([sys.executable, '-IB', TOOLS/name, *args], check=True,
                          capture_output=True, timeout=180).stdout


def single(kernel, atlas, tmp):
    """The v0.20 single-region route keeps six calls and its original test count."""
    folder, atlas, task = recorded(atlas, tmp, 'claude', dict(default=.1))
    tool('live_trial.py', 'rust', kernel, atlas, task, folder/'out')
    row = json.loads(tool('score_live.py', kernel, atlas, task, folder/'out'))
    assert (row['calls'], row['active'], row['schedule']) == (6, 93, None)
    return row


def workspace(kernel, tmp):
    """Every Claude worker sees one empty read-only directory. A changed one stops before any charge."""
    path = Path(f'/run/user/{os.getuid()}/atlas-rs-workspace')
    folder, source, task, job, out = graph(kernel, tmp, 'workspace', [[], []], dict(default=.1), 'parallel')
    rust(kernel, source, task, out, 'parallel')
    seen = {(c['cwd'], c['mode'], tuple(c['found'])) for c in calls(folder/'cli')}
    assert seen == {(str(path), 0o500, ())}, seen
    def clear():
        if path.is_dir():
            path.chmod(0o700)
            (path/'left').unlink(missing_ok=True)
            path.chmod(0o500)

    report = dict(directories=1)
    # Before the run nothing is charged. During the scout call its paid reply is kept.
    for name, answered in (('before', 0), ('alter', 1), ('remove', 1)):
        folder, source, task, job, out = graph(kernel, tmp, name, [[], []], dict(default=.1), 'parallel')
        replay = folder/'cli/replay.json'
        replay.write_text(json.dumps(dict(load(replay), **{name: 'ContextScout'})))
        try:
            if name == 'before':
                path.chmod(0o700)
                (path/'left').touch()
                path.chmod(0o500)
            rust(kernel, source, task, out, 'parallel')
        except RuntimeError:
            stopped = account(json.loads((out/'status').read_bytes()))
        else:
            raise AssertionError(f'directory change accepted: {name}')
        finally:
            clear()
        assert b'worker directory altered' in (out/'rust.json.log').read_bytes()
        assert len(calls(folder/'cli')) == stopped['answered'] == answered, (name, stopped)
        assert stopped['uncertain'] == stopped['reserved_tokens'] == 0
        assert stopped['confirmed_tokens'] == 3*answered
        report[name] = stopped
    return report


def joint(kernel, atlas, tmp):
    """Replay the recorded two-file repair through both schedules and the scorer CLI."""
    folder, atlas, task = recorded(atlas, tmp, 'joint', dict(default=.1, EliteCoder=.6))
    report = dict(original=json.loads(tool('score_live.py', kernel, atlas, task)))
    for schedule in ('parallel', 'serial'):
        tool('live_trial.py', 'rust-'+schedule, kernel, atlas, task, folder/schedule)
        report[schedule] = json.loads(tool('score_live.py', kernel, atlas, task, folder/schedule))
    for key in ('registry', 'policy', 'tokens', 'active'):
        assert report['serial'][key] == report['parallel'][key], key
    # A failed run yields its cost and no passing row.
    broken = tmp/'broken'
    install(broken, dict(delay=dict(default=.1), recorded={}))
    shutil.copyfile(task, broken/'task.json')
    for name, args in (('live_trial.py', ['rust-parallel']), ('score_live.py', [])):
        p = subprocess.run([sys.executable, '-IB', TOOLS/name, *args, kernel, atlas,
                            broken/'task.json', broken/'out'], capture_output=True, timeout=90)
        assert p.returncode == 1, p.stderr[-300:]
    report['failed'] = json.loads(p.stdout)
    assert report['failed']['uncertain'] == 1 and report['failed']['confirmed_tokens'] == 0
    job = load(task)['job']
    codes, _ = read_trial(folder/'serial', job)
    assert codes == read_trial(folder/'parallel', job)[0]
    # A partial repair must fail, whichever file it covers.
    for i, region in enumerate(job['regions']):
        partial = [r['original'] for r in job['regions']]
        partial[i] = codes[i]
        row, passed = evaluate(kernel, atlas, job, partial)
        assert not passed and row['reason'] == 'TestFailure'
        report['only_'+region['file']] = row['reason']
    return report


def independent(kernel, atlas, tmp):
    """Three separate defects. Each repair stands alone and only all three complete the job."""
    job = load(FIXTURES/'independent.task.json')['job']
    regions = job['regions']
    reference = load(FIXTURES/'independent.reference.json')
    codes = [reference[r['file']] for r in regions]
    script = bodies([[]]*len(regions), codes)
    script |= {f'EliteCoder{i}': dict(replacement=code) for i, code in enumerate(codes)}
    folder, atlas, task = prepared(atlas, tmp, 'independent',
                                   dict(delay=dict(default=.1, EliteCoder=1), bodies=script))
    report = dict(original=json.loads(tool('score_live.py', kernel, atlas, task)))
    # Every proper subset of the repairs leaves the job failing.
    for mask in range(1, 2**len(regions)-1):
        chosen = [code if mask >> i & 1 else r['original'] for i, (r, code) in enumerate(zip(regions, codes))]
        row, passed = evaluate(kernel, atlas, job, chosen)
        assert not passed and row['reason'] == 'TestFailure', mask
    report['partial_repairs_failed'] = 2**len(regions)-2
    # A plausible repair that satisfies the visible regression misses a withheld case.
    shortcuts = {'leaseclock.py': (', OverflowError', ''),
                 'pathcheck.py': ('cited.exists()', 'cited.resolve().exists()'),
                 'reqcoverage.py': ('if line.startswith("diff --git ")', 'if line is None')}
    report['alone'] = {}
    for region, code in zip(regions, codes):
        only = dict(job, regions=[region])
        row, passed = evaluate(kernel, atlas, only, [code])
        assert passed, region['file']
        report['alone'][region['file']] = row['active']
        old, new = shortcuts[region['file']]
        assert code.count(old) == 1
        shortcut = [code.replace(old, new)]
        assert evaluate(kernel, atlas, only, shortcut, withheld=False)[1], region['file']
        assert not evaluate(kernel, atlas, only, shortcut)[1], region['file']
    report['shortcuts_failed'] = len(shortcuts)
    for schedule in ('serial', 'parallel'):
        tool('live_trial.py', 'rust-'+schedule, kernel, atlas, task, folder/schedule)
        report[schedule] = json.loads(tool('score_live.py', kernel, atlas, task, folder/schedule))
        coders = peak(calls(folder)[-len(regions)-6:], 'Coder')
        assert coders == (3 if schedule == 'parallel' else 1), (schedule, coders)
    for key in ('registry', 'policy', 'tokens', 'active', 'calls'):
        assert report['serial'][key] == report['parallel'][key], key
    return report


if __name__ == '__main__':
    kernel, atlas = (Path(p).resolve(strict=True) for p in sys.argv[1:3])
    parts = dict(graphs=lambda tmp: compare(kernel, tmp), conflict=lambda tmp: conflict(kernel, tmp),
                 interrupt=lambda tmp: interrupt(kernel, tmp), single=lambda tmp: single(kernel, atlas, tmp),
                 workspace=lambda tmp: workspace(kernel, tmp),
                 joint=lambda tmp: joint(kernel, atlas, tmp),
                 independent=lambda tmp: independent(kernel, atlas, tmp))
    report = dict(offline=True)
    with tempfile.TemporaryDirectory() as name:
        for part in sys.argv[3:] or parts:
            report[part] = parts[part](Path(name))
    print(json.dumps(report, indent=2))
