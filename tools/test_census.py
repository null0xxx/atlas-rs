"""Run with python3 -IB tools/test_census.py. Needs no v5 checkout."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from census import ROOT, faults, known, read

INVENTORY = ['a.py', 'b.py', 'c.py']
PLACES = [('a.py', 'V1,N1', 'does one thing'), ('b.py', 'internal', 'test help'),
          ('c.py', 'dropped', 'retired host')]


class Census(unittest.TestCase):
    def check(self, places, *expected):
        self.assertEqual(faults(INVENTORY, places, {'V1', 'N1'}), list(expected))

    def test_complete(self):
        self.check(PLACES)

    def test_missing_entry(self):
        self.check(PLACES[:2], 'without a place: c.py')

    def test_entry_without_a_place(self):
        self.check(PLACES[:2] + [('c.py', '', 'why')], 'without a place: c.py')

    def test_twice(self):
        self.check(PLACES + PLACES[:1], 'named twice: a.py')

    def test_not_in_v5(self):
        self.check(PLACES + [('d.py', 'internal', 'new')], 'not in the inventory: d.py')

    def test_unknown_row(self):
        self.check([('a.py', 'V1,V9', 'x')] + PLACES[1:], 'unknown place V9: a.py')

    def test_no_reason(self):
        self.check(PLACES[:2] + [('c.py', 'dropped', ' ')], 'without a reason: c.py')

    def test_rows_come_from_the_table(self):
        notes = ('## 1. Where\n\n| v5 | RS | M |\n| --- | --- | --- |\n| One | x | 1 |\n| Two | x | 2 |\n'
                 '\n### Added\n\n| | v5 |\n| --- | --- |\n| N1 | a |\n| W2 | b, see N7 |\n'
                 '\n## 2. Other\n| N3 | x |\n')
        self.assertEqual(known(notes), {'V1', 'V2', 'N1', 'W2'})

    def test_repository(self):
        self.assertEqual(faults(*read(ROOT)), [])


unittest.main()
