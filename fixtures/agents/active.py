import unittest
from scripts import runsignal

class Active(unittest.TestCase):
    def check(self, n, result, expected):
        text = f"Ran {n} tests in 0.003s\n\n{result}\n"
        self.assertEqual(runsignal.count(text, ("unittest",)), expected)

    def test_none_active(self):
        self.check(1,"OK (skipped=1)",(0, False))

    def test_partially_active(self):
        self.check(7,"OK (skipped=2, expected failures=1)",(4, True))

    def test_no_expected_failures_counted(self):
        self.check(2,"OK (expected failures=2)",(0, False))

    def test_plain(self):
        self.check(2,"OK",(2, True))

    def test_failed(self):
        self.check(4,"FAILED (failures=1, skipped=2)",(1, False))

    def test_unexpected_success(self):
        self.check(2,"FAILED (unexpected successes=1)",(1, False))

    def test_invalid(self):
        self.check(1,"OK (skipped=2)",(0,False))
        self.check(1,"OK (skipped=no)",(0,False))

    def test_no_verdict(self):
        self.check(2,"",(0,False))
