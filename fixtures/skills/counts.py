
class TallyLimits(unittest.TestCase):
    def test_overlong(self):
        for n in [10,5000]:
            self.assertEqual(runsignal.count("Tests: "+"9"*n+" passed", ("jest",)), (0,False))

    def test_multiple_counts(self):
        for text in ["Tests: 1 passed, 2 passed", "Test Suites: 1 failed, 0 failed\nTests: 3 passed", "Test Suites: 1 passed, 2 passed\nTests: 3 passed"]:
            self.assertEqual(runsignal.count(text, ("jest",)), (0,False))
