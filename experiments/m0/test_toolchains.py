"""Milestone 0 Task 3. Exercise real runners on generated inputs only."""
from pathlib import Path
import os
import sys
import subprocess
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from toolchains import control, junit, libtest
from common import scratch


class Controls(unittest.TestCase):
    def test_incomplete_and_conflicting_reports(self):
        report = ('<testsuites><testsuite tests="1" failures="0" errors="0" skipped="0">'
                  '<testcase name="test_double"/></testsuite></testsuites>')
        self.assertEqual(junit(report, 0, 'correct', 'pytest'), 'test_double')
        for broken in (report.replace('tests="1"', 'tests="2"'),
                       report.replace('failures="0"', 'failures="1"'),
                       report.replace('test_double', 'other'),
                       report.replace('/>', '><skipped/></testcase>'),
                       report.replace('</testsuite>', '<failure/></testsuite>')):
            with self.subTest(broken=broken), self.assertRaises(ValueError):
                junit(broken, 0, 'correct', 'pytest')
        with self.assertRaises(ValueError):
            junit('<testsuites/>', 5, 'empty', 'pytest')
        with self.assertRaises(ValueError):
            junit(report, 1, 'wrong', 'pytest')
        with self.assertRaises(ValueError):
            libtest('running 1 test\ntest test_double ... ok', 0, 'correct')
        with self.assertRaises(ValueError):
            libtest('', 101, 'wrong')

    def test_default_command_cannot_claim_q2(self):
        cmd = [sys.executable, "-IB", Path(__file__).with_name("toolchains.py")]
        result = subprocess.run(cmd, capture_output=True, text=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Q2 not measured", result.stderr)

    def test_traceback_source_is_not_a_failed_comparison(self):
        with scratch() as root:
            (root / 'test_calc.py').write_text(
                'import pytest\ndef double(x): raise RuntimeError("unrelated")\n'
                'def test_double(): assert double(3) == pytest.approx(6), "wrong double result"\n')
            result = subprocess.run(
                [os.environ.get('PYTHON', sys.executable), '-IB', '-m', 'pytest',
                 '--junitxml=report.xml', 'test_calc.py'], cwd=root, capture_output=True,
                env=dict(os.environ, PYTEST_DISABLE_PLUGIN_AUTOLOAD='1', PYTEST_ADDOPTS=''))
            self.assertEqual(result.returncode, 1)
            report = (root / 'report.xml').read_bytes()
            self.assertIn(b'wrong double result', report)
            self.assertIn(b'RuntimeError: unrelated', report)
            with self.assertRaises(ValueError):
                junit(report, 1, 'wrong', 'pytest')

    def test_typescript(self):
        self.assertEqual(control("typescript"), ("test_double", "test_double", None, "test_double"))

    def test_rust(self):
        self.assertEqual(control("rust"), ("test_double", "test_double", None, "test_double"))

    def test_python(self):
        self.assertEqual(control('python'), ('test_double', 'test_double', None, 'test_double'))


if __name__ == '__main__':
    unittest.main()
