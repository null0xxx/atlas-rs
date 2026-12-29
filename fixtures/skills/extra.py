
class AmbiguousTally(unittest.TestCase):
    def test_conflicting_counts_on_one_line(self):
        self.assertEqual(runsignal.count("Tests: 1 failed, 0 failed, 2 passed, 3 total", ("jest",)), (0,False))
