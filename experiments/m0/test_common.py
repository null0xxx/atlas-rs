"""The verdict must preserve other answers and refuse unsupported or private evidence."""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import common


class VerdictTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.addCleanup(setattr, common, 'RESULTS', common.RESULTS)
        common.RESULTS = Path(folder.name) / 'results.json'

    def test_rejects_unknown_answer(self):
        with self.assertRaises(ValueError):
            common.verdict('usage', 'maybe', {}, [])

    def test_partly_needs_a_limit(self):
        with self.assertRaises(ValueError):
            common.verdict('usage', 'partly', {'n': 1}, [])

    def test_refuses_home_paths(self):
        with self.assertRaises(ValueError):
            common.verdict('usage', 'yes', {'items': [str(Path.home() / 'x')]}, [])
        self.assertFalse(common.RESULTS.exists())

    def test_keeps_other_questions(self):
        common.verdict('a', 'yes', {'n': 1}, [])
        common.verdict('b', 'no', {'n': 2}, [])
        self.assertEqual(set(common.load()), {'a', 'b'})
        self.assertEqual(common.load()['a']['evidence'], {'n': 1})


if __name__ == '__main__':
    unittest.main()
