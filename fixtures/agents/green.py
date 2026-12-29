import unittest
from scripts import runcheck, runsignal

class Green(unittest.TestCase):
    def test_old_record(self):
        self.assertTrue(runcheck.green(dict(ok=True,test_count=1,new_tests_collected=True)))

    def test_disagreement(self):
        row = dict(ok=True,test_count=2,new_tests_collected=True)
        for change in (dict(returncode=2),dict(timed_out=True),dict(cap_exceeded="memory"),
                       dict(ok=1),dict(test_count=True),dict(test_count="2"),
                       dict(test_count=-1),dict(new_tests_collected="false")):
            self.assertFalse(runcheck.green(row | change))

    def test_success(self):
        row = dict(ok=True,test_count=2,new_tests_collected=True,returncode=0,
                   timed_out=False,cap_exceeded=None)
        self.assertTrue(runcheck.green(row))

    def test_seam(self):
        n, col = runsignal.count("Ran 4 tests in 1.0s\nOK (skipped=4)\n", ("unittest",))
        self.assertFalse(runcheck.green(dict(ok=True,test_count=n,new_tests_collected=col)))
