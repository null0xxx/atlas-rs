"""Exercise the Linux CLI in a disposable project. Requires systemd and bubblewrap."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile


def verify(kernel, source, reason, active):
    with tempfile.TemporaryDirectory() as tmp:
        tests = Path(tmp) / 'tests'
        tests.mkdir()
        (tests / 'test_counts.py').write_text('import unittest\n' + source)
        run = subprocess.run([kernel, 'verify', tmp, 'test_counts.py', '256', '10'],
                             capture_output=True, timeout=30)
        result = json.loads(run.stdout)
        receipt = result['receipt']
        observation = receipt['observation']
        got = (observation['reason'], observation['active'], run.returncode)
        if got != (reason, active, int(reason != 'TestSignal')):
            raise AssertionError((source, got, reason, active))
        if not receipt['group_empty'] or result['applied']:
            raise AssertionError('verification changed state or left running tasks')


DUPLICATE = """class Case(unittest.TestCase):
    def test_one(self): pass

def load_tests(loader, tests, pattern):
    return unittest.TestSuite([Case("test_one"), Case("test_one")])
"""

if __name__ == '__main__':
    verify(sys.argv[1], DUPLICATE, 'Unconfirmed', None)
    for n in (1, 2, 4):
        verify(sys.argv[1], f"""class Case(unittest.TestCase):
    def test_one(self): pass
    def test_optional(self):
        for i in range({n}):
            with self.subTest(i=i):
                self.skipTest('optional')
""", 'TestSignal', 1)
    verify(sys.argv[1], """class Case(unittest.TestCase):
    def test_a(self): self._outcome.result.stop()
    def test_b(self): self.fail('never reached')
""", 'Unconfirmed', None)
    verify(sys.argv[1], """class Case(unittest.TestCase):
    def test_a(self): pass
    def test_b(self): self.fail('silently omitted')
class Partial(unittest.TestSuite):
    def run(self, result, debug=False):
        list(self)[0](result)
        return result
def load_tests(loader, tests, pattern):
    return Partial([Case('test_a'),Case('test_b')])
""", 'Unconfirmed', None)
    verify(sys.argv[1], 'class Empty(unittest.TestCase): pass\n', 'NoTests', 0)
    verify(sys.argv[1], 'raise SystemExit(5)\n', 'Unconfirmed', None)
    for success, stop in [('other', 'self'), ('self', 'other')]:
        verify(sys.argv[1], f"""class Case(unittest.TestCase):
    def test_one(self): pass
    def run(self, result):
        other = Case("test_one")
        result.startTest(self)
        result.addSuccess({success})
        result.stopTest({stop})
        return result
""", 'Unconfirmed', None)
