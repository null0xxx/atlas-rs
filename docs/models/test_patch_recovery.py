"""Exercise the D6 model only. No real patch or Git operation is performed."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from patch_recovery import attempt, examine


class PatchRecovery(unittest.TestCase):
    def test_no_repair_for_an_unvalidated_first_attempt(self):
        # Path 0 already happens to match the candidate before Atlas writes.
        for step in ('record', 'check0', 'check1', 'validate'):
            r = attempt('apply', 'no', crash=step)
            self.assertEqual(r.outcome, 'interrupted')
            self.assertEqual(r.report, 'no')
            self.assertEqual(r.offers, ())
            self.assertEqual(r.saved, '')
            undo = attempt('undo', r.files, saved=r.saved)
            self.assertEqual(undo.files, 'no')
            self.assertEqual(undo.writes, [])

    def test_interruption_before_repair_preserves_prior_authorization(self):
        for action in ('finish', 'undo'):
            r = attempt(action, 'no', crash='record', saved='oo')
            self.assertEqual(r.offers, ('finish', 'undo'))
            self.assertEqual(r.saved, 'oo')

    def test_recover_then_recheck_protection(self):
        r = attempt('apply', 'oo', crash='write0')
        self.assertEqual(r.offers, ('finish', 'undo'))
        for action in r.offers:
            for gate in ('protected', 'ignored protection'):
                retry = attempt(action, r.files, saved=r.saved, gate=gate)
                self.assertEqual(retry.outcome, 'refused')
                self.assertEqual(retry.files, 'no')
                self.assertEqual(retry.writes, [])

    def test_undo_names_what_was_skipped(self):
        r = attempt('undo', 'xn')
        self.assertEqual(r.writes, [1])
        self.assertEqual(r.skipped, {0: 'x'})
        self.assertEqual(r.report, 'xo')
        self.assertEqual(r.comparison, 'inspect')

    def test_valid_protocol_and_late_loss(self):
        counts, violations = examine()
        self.assertEqual(violations, {})
        for action in ('apply', 'finish', 'undo'):
            self.assertGreater(counts['late loss ' + action], 0)
        self.assertGreater(counts['interruptions'], 0)

    def test_faults(self):
        for fault, rule in {
            'omit skipped': 'named skipped paths',
            'omit offer': 'repair offered',
            'early backup': 'no premature repair',
            'stale gate': 'fresh gates',
            'false success': 'terminal outcome',
            'damage sibling': 'file contents',
            'trust bad backup': 'fresh gates',
            'offer without backup': 'no premature repair',
            'silent': 'warning first',
            'no backup': 'saved originals',
            'replace backup': 'saved originals',
            'stale report': 'fresh recovery',
            'no intent': 'recognizable',
            'no caveat': 'report warning',
            'claim authorship': 'no attribution',
            'ignore protection': 'fresh gates',
            'skip finish gates': 'fresh gates',
            'undo foreign': 'allowed writes',
            'stale path': 'allowed writes',
            'skip validation': 'checks before write',
            'forbid late loss': 'late loss reachable',
        }.items():
            with self.subTest(fault=fault):
                self.assertIn(rule, examine(fault)[1])

    def test_repair_after_first_write(self):
        interrupted = attempt('apply', 'oo', crash='write0')
        self.assertEqual(interrupted.report, 'no')
        self.assertEqual(interrupted.saved, 'oo')
        self.assertEqual(attempt('finish', interrupted.files, saved=interrupted.saved).files, 'nn')
        self.assertEqual(attempt('undo', interrupted.files, saved=interrupted.saved).files, 'oo')


    def test_after_reporting_never_use_a_stale_classification(self):
        for action in ('finish', 'undo'):
            with self.subTest(action=action):
                r = attempt(action, 'no', edit=('record', 0))
                self.assertEqual(r.files, 'xo')
                self.assertEqual(r.writes, [])
                if action == 'finish':
                    self.assertEqual(r.outcome, 'refused')
                else:
                    self.assertEqual(r.report, 'xo')

    def test_repair_keeps_the_backup_across_another_crash(self):
        for action in ('finish', 'undo'):
            r = attempt(action, 'no', crash='compare', edit=('compare', 0))
            self.assertEqual(r.saved, 'oo')
            self.assertEqual(r.report, r.files)
            self.assertEqual(r.report[0], 'x')
            self.assertEqual(r.outcome, 'interrupted')
            self.assertTrue(r.caveat)
            self.assertEqual(r.intent, action)

    def test_missing_or_corrupt_backup_cannot_authorize_either_repair(self):
        for action in ('finish', 'undo'):
            for saved in ('', 'ox', 'no'):
                with self.subTest(action=action, saved=saved):
                    r = attempt(action, 'no', saved=saved)
                    self.assertEqual(r.outcome, 'refused')
                    self.assertEqual(r.files, 'no')
                    self.assertEqual(r.writes, [])
                    interrupted = attempt(action, 'no', saved=saved, crash='record')
                    self.assertEqual(interrupted.outcome, 'interrupted')
                    self.assertEqual(interrupted.offers, ())
                    self.assertEqual(interrupted.report, 'no')

    def test_interrupted_write_preserves_the_other_path(self):
        for action, initial, after in (('apply', 'oo', 'no'), ('finish', 'on', 'nn'),
                                       ('undo', 'nx', 'ox')):
            with self.subTest(action=action):
                r = attempt(action, initial, crash='write0')
                self.assertEqual(r.files, after)
                self.assertEqual(r.report, after)


if __name__ == '__main__':
    unittest.main()
