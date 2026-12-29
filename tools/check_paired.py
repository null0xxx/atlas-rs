"""Compare actual CLI verification on trusted v5 sources. No model calls.
Usage: python3 -I tools/check_paired.py KERNEL ATLAS_V5 [REPEATS]
"""
import ast
import hashlib
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

BASE = Path(__file__).resolve().parents[1]
PIN = 'd66321e6041818658060c9a20f03aeaf040b6032'
SUITES = {'plandag': 52, 'resume': 38, 'verdict': 37,
          'activation_contract': 61, 'runsignal': 85}
CONTROLS = {
    'empty': ('', 'NoTests', 0),
    'skip': ('    @unittest.skip("optional")\n    def test_one(self): pass', 'NoTests', 0),
    'xfail': ('    @unittest.expectedFailure\n    def test_one(self): self.fail()', 'NoTests', 0),
    'mixed': ('    def test_one(self): pass\n    def test_two(self): self.skipTest("optional")',
              'TestSignal', 1),
    'subtests': ('''    def test_one(self): pass
    def test_two(self):
        for i in range(2):
            with self.subTest(i=i): self.skipTest("optional")''', 'TestSignal', 1),
    'duplicate': ('''    def test_one(self): pass
def load_tests(loader, tests, pattern):
    return unittest.TestSuite([Case("test_one"), Case("test_one")])''', 'Unconfirmed', None),
    'early_stop': ("""    def test_a(self): self._outcome.result.stop()
    def test_b(self): self.fail('not reached')""", 'Unconfirmed', None),
    'import_error': ('    raise ImportError("control")', 'Unconfirmed', None),
    'assertion': ('    def test_one(self): print("OK"); self.fail()', 'TestFailure', None),
}
TAIL = '''import unittest
from scripts.runcheck import _tail
class Tail(unittest.TestCase):
    def test_zero_lines(self): self.assertEqual(_tail("abc", 0, 10), "")
    def test_negative_chars(self): self.assertEqual(_tail("abc", 1, -1), "")
    def test_preserve(self): self.assertEqual(_tail("a\\nbc", 1, 2), "bc")
'''


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def population(root):
    return {str(f.relative_to(root)): digest(f) for f in root.rglob('*') if f.is_file()}


def invoke(which, root, pattern, kernel, atlas):
    if which == 'legacy':
        cmd = shlex.join(['python3', '-B', '-m', 'unittest', 'discover', '-s', 'tests', '-p', pattern])
        args = ['python3', '-B', '-m', 'scripts.runcheck', '--cwd', root, '--cmd', cmd,
                '--mem-limit-mb', '256', '--timeout-s', '85']
    else:
        profile = 'verify-bash' if pattern == 'test_activation_contract.py' else 'verify'
        args = [kernel, profile, root, pattern, '256', '85']
    start = time.monotonic_ns()
    p = subprocess.run(args, cwd=atlas, capture_output=True, timeout=105,
                       env=dict(os.environ, PYTHONDONTWRITEBYTECODE='1'))
    ms = round((time.monotonic_ns() - start) / 1e6, 1)
    require(p.returncode in (0, 1), (which, pattern, p.returncode, p.stderr[-300:]))
    raw = json.loads(p.stdout)
    if which == 'legacy':
        require(raw['mem_backend'] == 'cgroup' and not raw['timed_out']
                and not raw['cap_exceeded'], 'legacy resource mismatch')
        row = dict(passed=p.returncode == 0, reported=raw['test_count'], exit=raw['returncode'])
        if pattern == 'test_validation_probe.py':
            tail = raw['stderr_tail']
            ran = re.findall(r'^Ran (\d+) tests? in ', tail, re.M)
            row.update(ran=int(ran[0]) if len(ran) == 1 else None,
                       failed='FAILED (failures=' in tail)
    else:
        receipt = raw['receipt']
        obs = receipt['observation']
        require(receipt['group_empty'] and not raw['applied'], 'cleanup or mutation')
        row = dict(passed=p.returncode == 0, active=obs['active'], reason=obs['reason'])
    return row, ms


def compare(kernel, atlas, repeats):
    rows = {}

    def check_source():
        def git(*args):
            return subprocess.check_output(['git', '-C', atlas, *args], text=True).strip()
        require(git('rev-parse', 'HEAD') == PIN and not git('status', '--porcelain'),
                'supply the clean pinned Atlas v5 checkout')

    def pair(label, root, pattern, reason, count, rounds):
        before = population(root)
        rows[label] = row = dict(pattern=pattern, expected_reason=reason, expected_active=count)
        for i in range(rounds):
            order = ['legacy', 'rust']
            if (i + len(rows)) % 2:
                order.reverse()
            for engine in order:
                result, ms = invoke(engine, root, pattern, kernel, atlas)
                data = row.setdefault(engine, dict(result=result, wall_ms=[]))
                require(result == data['result'], (label, engine, 'unstable verdict'))
                data['wall_ms'].append(ms)
                require(population(root) == before, (label, engine, 'changed source'))
        for engine in order:
            row[engine]['median_ms'] = statistics.median(row[engine]['wall_ms'])
        require(row['rust']['result'] == dict(passed=reason == 'TestSignal', reason=reason,
                                             active=count), (label, row))
        if label.startswith(('suite/', 'repair/')):
            legacy = row['legacy']['result']
            passed = reason == 'TestSignal'
            require(legacy['passed'] == passed and legacy['exit'] == int(not passed),
                    (label, 'legacy verdict changed', legacy))
            if passed:
                require(legacy['reported'] == count, (label, 'legacy count', legacy))
            if label.startswith('repair/'):
                expected = {'_count_jest': 11, 'green': 5, '_tail': 3}[label.split('/')[1]]
                require(legacy['ran'] == expected and legacy['failed'] == (not passed),
                        (label, 'legacy regression did not complete', legacy))
        print(label, row['legacy']['result'], row['rust']['result'], file=sys.stderr, flush=True)

    check_source()
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp) / 'atlas'
        shutil.copytree(atlas, root, symlinks=True,
                        ignore=shutil.ignore_patterns('.git', '__pycache__', '*.pyc'))
        for name, count in SUITES.items():
            pattern = 'test_runsignal*.py' if name == 'runsignal' else f'test_{name}.py'
            pair('suite/' + name, root, pattern, 'TestSignal', count, repeats)
        regions = json.loads((BASE/'fixtures/hosts/joint.task.json').read_bytes())['job']['regions']
        edits = {}
        for case in ['multi', 'tail']:
            for reply in json.loads((BASE/'fixtures/intent'/f'{case}.json').read_bytes()):
                if reply['role'] == 'elite-coder':
                    text = json.loads(reply['body'])['replacement']
                    edits[ast.parse(text).body[0].name] = text
        jest_file = root/"scripts/runsignal.py"
        jest_original = jest_file.read_text()
        probe = root/'tests/test_validation_probe.py'
        require(not probe.exists(), 'probe already exists')
        for module, name, tests, count in [
            ('runsignal', '_count_jest', regions[0]['regression'], 11),
            ('runcheck', 'green', regions[1]['regression'], 5),
            ('runcheck', '_tail', TAIL, 3),
        ]:
            src = root/'scripts'/f'{module}.py'
            original = src.read_text()
            definition, = [n for n in ast.parse(original).body
                           if isinstance(n, ast.FunctionDef) and n.name == name]
            old = ast.get_source_segment(original, definition)
            require(original.count(old) == 1, 'ambiguous edit')
            probe.write_text(tests)
            pair(f'repair/{name}/before', root, probe.name, 'TestFailure', None, 1)
            src.write_text(original.replace(old, edits[name]))
            if name == '_count_jest':
                jest_fixed = src.read_text()
            if name == 'green':
                # The fifth group includes a cross-module seam. Both fixes are needed.
                pair('repair/green/alone', root, probe.name, 'TestFailure', None, 1)
                jest_file.write_text(jest_fixed)
            pair(f'repair/{name}/after', root, probe.name, 'TestSignal', count, 1)
            if name == 'green':
                jest_file.write_text(jest_original)
            src.write_text(original)
        for name, (body, reason, count) in CONTROLS.items():
            probe.write_text('import unittest\nclass Case(unittest.TestCase):\n    pass\n' + body + '\n')
            pair('control/'+name, root, probe.name, reason, count, 1)
    check_source()
    return dict(atlas=PIN, kernel_sha256=digest(kernel), suite_repeats=repeats,
                provider_calls=0, rows=rows)


if __name__ == '__main__':
    times = int(sys.argv[3]) if len(sys.argv) > 3 else 3
    require(1 <= times <= 20, 'expected 1..20 repeats')
    print(json.dumps(compare(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), times),
                     indent=2))
