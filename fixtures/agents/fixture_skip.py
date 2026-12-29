import io
import unittest
from scripts import runsignal

class Probe(unittest.TestCase):
    def test_positive_with_skipped_fixture(self):
        class Good(unittest.TestCase):
            def test_ok(self):
                pass
        class Absent(Good):
            @classmethod
            def setUpClass(cls):
                raise unittest.SkipTest('fixture unavailable')
        stream=io.StringIO()
        suite=unittest.TestSuite([Good('test_ok'),Absent('test_ok')])
        result=unittest.TextTestRunner(stream=stream).run(suite)
        self.assertEqual((result.testsRun, len(result.skipped)),(1,1))
        self.assertTrue(result.wasSuccessful())
        self.assertEqual(runsignal.count(stream.getvalue(),('unittest',)),(1,True))
