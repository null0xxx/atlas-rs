import unittest
from scripts import runsignal

class JestEvidence(unittest.TestCase):
    def check(self, text, expected):
        self.assertEqual(runsignal.count(text, ("jest",)), expected)
    def test_pass_then_fail(self):
        self.check("Tests: 3 passed\nTests: 1 failed", (0,False))
    def test_fail_then_pass(self):
        self.check("Tests: 1 failed\nTests: 3 passed", (0,False))
    def test_duplicate_suites(self):
        self.check("Test Suites: 1 passed\nTests: 3 passed\nTest Suites: 1 failed", (0,False))
    def test_zero_and_skipped(self):
        self.check("Tests: 3 skipped, 3 total", (0,False))
        self.check("Tests: 0 passed", (0,False))
    def test_failed_suite(self):
        self.check("Test Suites: 1 failed\nTests: 3 passed", (3,False))
    def test_no_match(self):
        self.check("LOG: Tests: 3 passed", (0,False))
    def test_plain(self):
        self.check("Tests: 3 passed, 1 skipped, 4 total", (3,True))
    def test_duplicate_same(self):
        self.check("Tests: 2 passed\nTests: 2 passed", (0,False))
