"""Offline, isolated scoring of one live_trial folder. Never import a candidate."""
import ast
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from live_common import CRITICS, MODEL, ROLES, identity, rust_roles, validate

GREEN = '''
class Independent(unittest.TestCase):
    def test_invalid_flags(self):
        row = dict(ok=True, new_tests_collected=True, test_count=2)
        for key, bad in [('timed_out',0), ('cap_exceeded',False), ('test_count',1.0),
                         ('returncode',False), ('ok',1), ('new_tests_collected',1)]:
            self.assertIs(runcheck.green(row | {key: bad}), False)
    def test_extended(self):
        self.assertIs(runcheck.green(dict(ok=True,new_tests_collected=True,
            test_count=2**65,returncode=0,timed_out=False,cap_exceeded=None,extra=True)),True)
    def test_partial(self):
        self.assertIs(runcheck.green(dict(ok=True,test_count=1)),False)
'''
TAIL = r'''
class Independent(unittest.TestCase):
    def test_bounds(self):
        self.assertEqual(subject("a\nb\nc",-2,10),"")
    def test_both(self):
        self.assertEqual(subject("x\n12345\nabc",2,6),"45\nabc")
    def test_last(self):
        self.assertEqual(subject("a\r\nαβγδε\r\n",1,3),"γδε")
'''
JEST = '''
class Independent(unittest.TestCase):
    def test_failures_add_up(self):
        self.assertEqual(runsignal._count_jest(
            "Test Suites: 1 failed, 1 passed, 2 total\\nTests: 2 failed, 3 passed, 5 total"), (3,3))
    def test_nine_digits(self):
        self.assertEqual(runsignal._count_jest("Tests: 999999999 passed"), (999999999,0))
    def test_overlong_suite(self):
        self.assertEqual(runsignal._count_jest("Test Suites: 1234567890 failed\\nTests: 1 passed"), (0,0))
'''
SEAM = '''import unittest
from scripts import runcheck, runsignal

class IndependentSeam(unittest.TestCase):
    def verdict(self, text):
        count, collected = runsignal.count(text, ("jest",))
        return runcheck.green(dict(ok=True, test_count=count, new_tests_collected=collected,
                                   returncode=0, timed_out=False, cap_exceeded=None))
    def test_single_run(self):
        self.assertIs(self.verdict("Test Suites: 1 passed, 1 total\\nTests: 2 passed, 2 total"), True)
    def test_second_run_failed(self):
        self.assertIs(self.verdict("Tests: 2 passed\\nTests: 1 failed, 1 passed"), False)
'''
# Withheld cases and the tests each repaired function adds, including its regression.
CASES = {'green': (GREEN, 8), '_tail': (TAIL, 7), '_count_jest': (JEST, 14)}
BASE_TESTS = 85


def load(path):
    return json.loads(path.read_bytes())


def account(status):
    """Split a checkpoint status into confirmed usage and the reserve for unanswered calls."""
    if 'charged_tokens' not in status:
        raise ValueError('unreadable checkpoint')
    pending = status['pending']
    reserved = sum(p['ticket']['tokens'] for p in pending)
    confirmed = int(status['charged_tokens']) - reserved
    if confirmed < 0:
        raise ValueError('inconsistent checkpoint')
    return dict(phase=status['phase'], answered=status['answered'], uncertain=len(pending),
                confirmed_tokens=confirmed, reserved_tokens=reserved)


def read_rust(data, job):
    """Return replacements in region order and the usage of each call."""
    regions, card = job['regions'], data['result']
    expected = list(rust_roles(len(regions)))
    if data['applied'] or card['phase'] != 'Ready':
        raise ValueError('no ready candidate')
    if card['contract']['run'] != job['run']:
        raise ValueError('stale result from another run')
    attempts, calls = data['ledger']['attempts'], card['calls']
    if ([t['role'] for t in data['ledger']['plan']['tickets']] != expected
            or [c['role'] for c in calls] != expected
            or [c['request'] for c in calls] != [a['request'] for a in attempts]
            or len({bytes(c['session']) for c in calls}) != len(expected)
            or any(a['reported_model'] != MODEL or a['status'] != 'reported' for a in attempts)):
        raise ValueError('unexpected Rust dispatch')
    if [role for role, _ in card['findings']] != [r for r in expected if r in CRITICS]:
        raise ValueError('missing or unexpected review')
    if any(i['severity'] in ('Critical', 'High') for _, issues in card['findings'] for i in issues):
        raise ValueError('blocking review in a ready card')
    # Original suite, one red regression per region, assembled candidate, then each regression.
    outcomes = ['TestSignal', *['TestFailure']*len(regions), 'TestSignal', *['TestSignal']*len(regions)]
    if ([c['observation']['reason'] for c in card['checks']] != outcomes
            or not all(c['group_empty'] for c in card['checks'])):
        raise ValueError('incomplete verification')
    edits = {e['file']: e for e in card['edits']}
    if len(card['edits']) != len(regions) or set(edits) != {r['file'] for r in regions}:
        raise ValueError('missing or duplicate edits')
    if any(edits[r['file']]['original'] != r['original'] for r in regions):
        raise ValueError('stale edit baseline')
    usage = [a['usage'] for a in attempts]
    total = sum(sum(u.values()) for u in usage)
    state = data['checkpoint']
    if (state['phase'] != 'finished' or state['pending']
            or any(a['charged'] != sum(a['usage'].values()) for a in attempts)
            or len({total, sum(a['charged'] for a in attempts), int(state['charged_tokens']),
                    int(data['accounting']['charged_tokens'])}) != 1):
        raise ValueError('unreconciled ledger')
    return [edits[r['file']]['replacement'] for r in regions], usage


def read_trial(folder, job):
    metrics = [json.loads(line) for line in (folder/'metrics').read_text().splitlines()]
    if (folder/'rust.json').exists():
        codes, usage = read_rust(load(folder/'rust.json'), job)
    else:
        if len(job['regions']) != 1:
            raise ValueError('the legacy driver supports a single region')
        if {p.stem for p in folder.glob('*.json')} != set(ROLES):
            raise ValueError('wrong legacy roles')
        answers = {role:load(folder/(role+'.json')) for role in ROLES}
        usage = [validate(answer) for answer in answers.values()]
        codes = [answers['elite-coder']['result']]
    peaks = [v for m in metrics for v in m['worker_peaks']]
    if len(peaks) != len(usage) or not all(peaks) or any(m['exit'] for m in metrics):
        raise ValueError('missing or overlapping workers')
    if any(m.get('schedule') == 'serial' and m['concurrency'] != 1 for m in metrics):
        raise ValueError('serial schedule overlapped')
    counts = {k:sum(u[k] for u in usage) for k in ('input','output','cache_write','cache_read')}
    row = dict(calls=len(usage), usage=counts, tokens=sum(counts.values()),
               worker_peak_bytes=max(peaks), worker_peaks=peaks, trial_seconds=round(sum(m['seconds'] for m in metrics),3))
    if 'schedule' in metrics[0]:
        row.update({k:v for k,v in metrics[0].items() if k not in ('seconds', 'exit', 'worker_peaks')})
    return codes, row


def same_scope(original, code):
    old, = ast.parse(original).body
    new, = ast.parse(code).body
    if (not isinstance(new, ast.FunctionDef) or new.name != old.name or new.decorator_list
        or ast.dump(new.args) != ast.dump(old.args) or ast.dump(new.returns) != ast.dump(old.returns)):
        raise ValueError('unexpected scope or signature')
    return new


def evaluate(kernel, atlas, job, codes):
    """Verify replacements on a disposable copy. Returns the row and whether every expected test passed."""
    regions = job['regions']
    trees = [same_scope(r['original'], code) for r, code in zip(regions, codes, strict=True)]
    row = dict(lines=sum(len(code.splitlines()) for code in codes),
               documented=all(ast.get_docstring(tree) for tree in trees))
    probes = [r['regression']+'\n'+CASES[tree.name][0] for r, tree in zip(regions, trees)]
    count = BASE_TESTS + sum(CASES[tree.name][1] for tree in trees)
    if {'green', '_count_jest'} <= {tree.name for tree in trees}:
        probes.append(SEAM)
        count += 2
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)/'source'
        shutil.copytree(atlas,root,symlinks=True,ignore=shutil.ignore_patterns('.git','__pycache__'))
        for region, code in zip(regions, codes):
            path = root/'scripts'/region['file']
            if (path.parent != root/'scripts'
                    or any(p.is_symlink() for p in (path, path.parent, root/'tests'))):
                raise ValueError('linked or foreign write path')
            source = path.read_text()
            if source.count(region['original']) != 1:
                raise ValueError('wrong baseline')
            path.write_text(source.replace(region['original'],code))
        for i, text in enumerate(probes):
            with (root/f'tests/test_runsignal_live{i}.py').open('x') as probe:
                probe.write(text)
        start = time.monotonic()
        p = subprocess.run([kernel,'verify',root,'test_runsignal*.py','256','85'],
                           capture_output=True, timeout=105)
        row['verify_seconds'] = round(time.monotonic()-start,3)
        if not p.stdout:
            raise RuntimeError(p.stderr[-300:])
        result = json.loads(p.stdout)
        receipt = result['receipt']
        obs = receipt['observation']
        if result['applied'] or not receipt['group_empty']:
            raise ValueError('unsafe verification')
        row.update(active=obs['active'], reason=obs['reason'])
        outcome = (p.returncode, obs['reason'], obs['active'])
    if outcome == (0, 'TestSignal', count):
        return row, True
    if outcome != (1, 'TestFailure', None):
        raise ValueError('unexpected verifier outcome')
    return row, False


def failed(folder, binding):
    """Report the cost of a run that never completed. This is never a passing row."""
    stored = load(folder/'identity')
    if any(stored[k] != v for k, v in binding.items()):
        raise ValueError('unrelated trial')
    metrics = [json.loads(line) for line in (folder/'metrics').read_text().splitlines()]
    return dict(outcome='incomplete', seconds=sum(m['seconds'] for m in metrics),
                **account(load(folder/'status')))


def score(kernel, atlas, task, folder=None):
    binding = identity(atlas, task, kernel)
    row = {}
    if folder is not None:
        if (folder/'status').is_file() and not (folder/'complete').exists():
            print(json.dumps(failed(folder, binding)),flush=True)
            raise ValueError('trial did not complete')
        engine = 'rust' if (folder/'rust.json').exists() else 'legacy'
        stored = load(folder/'identity') if (folder/'complete').is_file() else {}
        conditions = stored.pop('conditions', None)
        if conditions is None or stored != dict(binding, engine=engine):
            raise ValueError('incomplete or unrelated trial')
        # Only rows with equal registry and policy digests are comparable.
        row = dict(engine='rust' if engine == 'rust' else 'legacy-tool-free', **conditions)
    job = load(task)['job']
    if folder is None:
        codes = [r['original'] for r in job['regions']]
    else:
        codes, measured = read_trial(folder, job)
        if measured.get('schedule') != row['schedule']:
            raise ValueError('schedule differs from the recorded conditions')
        row.update(measured)
    verdict, passed = evaluate(kernel, atlas, job, codes)
    row.update(verdict)
    if identity(atlas, task, kernel) != binding:
        raise ValueError('input changed')
    print(json.dumps(row),flush=True)
    if passed is (folder is None):
        raise ValueError('unexpected verifier outcome')


if __name__ == '__main__':
    paths = [Path(p).resolve() for p in sys.argv[1:]]
    score(*paths)
