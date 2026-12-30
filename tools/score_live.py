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
LEASES = '''
class Independent(unittest.TestCase):
    def test_oversized_integer(self):
        for value in (10**400, -10**400):
            try:
                got = leaseclock.expired({"a": {"deadline": value}}, 5)
            except OverflowError:
                self.fail("raised for an oversized deadline")
            self.assertEqual(got, ["a"])
    def test_text_infinity(self):
        for value in ("inf", "Infinity", "-inf", "1e999", float("-inf")):
            self.assertEqual(leaseclock.expired({"a": {"deadline": value}}, 5), ["a"])
    def test_mixed_rows_stay_sorted(self):
        leases = {"z": {"deadline": float("nan")}, "m": {"deadline": "9000"}, "b": None,
                  "a": {"deadline": float("inf")}, "k": {"deadline": 10**12}}
        copy = {k: dict(v) if v else v for k, v in leases.items() if k != "z"}
        self.assertEqual(leaseclock.expired(leases, 5), ["a", "b", "z"])
        self.assertEqual({k: v for k, v in leases.items() if k != "z"}, copy)
'''
PATHS = '''
class Independent(OutsideRoot):
    test_parent_escape = test_absolute_outside = test_inside_stays_verified = None
    test_context_stays_verified = None
    def test_symlink_out_and_in(self):
        os.symlink("../secret.txt", os.path.join(self.root, "out.txt"))
        os.symlink("lib/a.py", os.path.join(self.root, "in.py"))
        self.assertEqual(self.flagged("`out.txt` `in.py`"), ["out.txt"])
    def test_symlinked_root(self):
        link = self.root + "-link"
        os.symlink(self.root, link)
        self.assertEqual([d["location"] for d in pathcheck.cross_check(
            "`lib/a.py` `../secret.txt`", {}, link)], ["../secret.txt"])
    def test_missing_directory(self):
        self.assertEqual(self.flagged("`ghost/../lib/a.py`"), ["ghost/../lib/a.py"])
    def test_absolute_inside(self):
        self.assertEqual(self.flagged("`" + self.root + "/lib/a.py`"), [])
    def test_similar_prefix(self):
        os.mkdir(self.root + "2")
        open(self.root + "2/b.py", "w").close()
        self.assertEqual(self.flagged("`../repo2/b.py`"), ["../repo2/b.py"])
    def test_shape_and_ids(self):
        found = pathcheck.cross_check("`lib/a.py` `../secret.txt` `../secret.txt`", {}, self.root)
        self.assertEqual([(d["id"], d["severity"], d["category"]) for d in found],
                         [("P1", "CRITICAL", "CORRECTNESS")])
'''
DIFFS = '''
class Independent(unittest.TestCase):
    def check(self, diff, expected):
        self.assertEqual(reqcoverage._changed_paths(diff), expected)
    def test_truncated_hunk(self):
        self.check("diff --git a/x.py b/x.py\\n--- a/x.py\\n+++ b/x.py\\n@@ -1,9 +1,9 @@\\n a\\n"
                   "diff --git a/y.py b/y.py\\n--- a/y.py\\n+++ b/y.py\\n@@ -1 +1 @@\\n-a\\n+b\\n",
                   ["x.py", "y.py"])
    def test_no_newline_marker(self):
        self.check("+++ b/x.py\\n@@ -1 +1 @@\\n-a\\n\\\\ No newline at end of file\\n+++ b\\n"
                   "\\\\ No newline at end of file\\n--- a/y.py\\n+++ b/y.py\\n", ["x.py", "y.py"])
    def test_several_hunks(self):
        self.check("+++ b/x.py\\n@@ -1 +1,2 @@ def f():\\n a\\n+++ p\\n@@ -9,0 +11,2 @@\\n+++ q\\n+r\\n"
                   "+++ b/y.py\\n", ["x.py", "y.py"])
    def test_deleted_and_tab(self):
        self.check("--- a/x.py\\n+++ /dev/null\\n@@ -1 +0,0 @@\\n-a\\n"
                   "--- a/y z.py\\t1\\n+++ b/y z.py\\t2\\n@@ -0,0 +1 @@\\n+a\\n", ["y z.py"])
    def test_other_separators_in_content(self):
        self.check("+++ b/x.py\\n@@ -1 +1 @@\\n-a\\n+b\\f+++ c\\u2028+++ d\\n+++ b/y.py\\n", ["x.py", "y.py"])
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
CASES = {'green': (GREEN, 8), '_tail': (TAIL, 7), '_count_jest': (JEST, 14),
         'expired': (LEASES, 7), 'cross_check': (PATHS, 10), '_changed_paths': (DIFFS, 9)}
# The benchmark suite does not cover these modules, so their existing test files run as well.
OWN = {'expired': ('test_leaseclock.py', 19), 'cross_check': ('test_pathcheck.py', 10),
       '_changed_paths': ('test_reqcoverage.py', 13)}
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


def evaluate(kernel, atlas, job, codes, withheld=True):
    """Verify replacements on a disposable copy. Returns the row and whether every expected test passed.

    Without the withheld cases only the visible regressions and existing tests run."""
    regions = job['regions']
    trees = [same_scope(r['original'], code) for r, code in zip(regions, codes, strict=True)]
    row = dict(lines=sum(len(code.splitlines()) for code in codes),
               documented=all(ast.get_docstring(tree) for tree in trees))
    probes = [r['regression'] for r in regions]
    count = BASE_TESTS
    if withheld:
        probes = [text+'\n'+CASES[tree.name][0] for text, tree in zip(probes, trees)]
        count += sum(CASES[tree.name][1] for tree in trees)
    else:
        count += sum(text.count('    def test_') for text in probes)
    if {'green', '_count_jest'} <= {tree.name for tree in trees}:
        probes.append(SEAM)
        count += 2
    for tree in trees:
        if tree.name in OWN:
            name, tests = OWN[tree.name]
            probes.append((atlas/'tests'/name).read_text())
            count += tests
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
