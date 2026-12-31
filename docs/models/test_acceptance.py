"""M1-06. Exercise the finite acceptance model, never the caller's Git checkout."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from acceptance import explore


class Acceptance(unittest.TestCase):
    def test_valid_model_and_required_counterexample(self):
        result = explore()
        self.assertEqual(result.violations, {})
        self.assertTrue(result.late_loss)
        self.assertTrue(result.recovered_match)
        self.assertTrue(result.recovered_difference)
        self.assertTrue(result.refusal)


    def test_each_planted_fault_has_a_witness(self):
        for fault, rule in {
            'silent': 'D4 warning',
            'forget': 'D5 durable intention',
            'drop refusal': '5.4 durable refusal',
            'skip path': '5.4 checked files',
            'skip validation': 'D4 validation before write',
            'skip branch': 'D4 branch binding',
            'skip base': 'D4 original commit',
            'ignore files': 'D5 fresh comparison',
            'ignore branch': 'D5 fresh comparison',
            'ignore commit': 'D5 fresh comparison',
            'attribute': 'D5 fresh comparison',
            'reuse': 'D5 fresh comparison',
            'omit warning': 'D5 warning',
            'forbid late loss': 'old 5.4',
        }.items():
            with self.subTest(fault=fault):
                witnesses = explore(fault).violations
                self.assertIn(rule, witnesses)
                self.assertTrue(witnesses[rule])
                if fault == 'skip validation':
                    self.assertEqual(witnesses[rule][-2:], ('check1', 'write0'))
                    self.assertNotIn('validate', witnesses[rule])


if __name__ == '__main__':
    unittest.main()
