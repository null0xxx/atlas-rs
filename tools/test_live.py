"""Run with python3 -IB tools/test_live.py. No CLI or provider required."""
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
from live_trial import measured, spans
from score_live import account, read_trial
from live_common import MODEL, ROLES

JOB = dict(run=[7]*32, regions=[dict(file='runcheck.py', original='old')])


class PlantedFault(unittest.TestCase):
    def test_planted(self):
        self.assertEqual(len('atlas'), 6)


class Legacy(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.answer = dict(result='patch', subtype='success', is_error=False, num_turns=1,
                           modelUsage={MODEL:{}}, stop_reason='end_turn',
                           usage=dict(input_tokens=2, output_tokens=1,
                                      cache_read_input_tokens=4, cache_creation_input_tokens=3))
        for role in ROLES:
            (self.root/(role+'.json')).write_text(json.dumps(self.answer))
        (self.root/'metrics').write_text('{"worker_peaks":[1],"seconds":1,"exit":0}\n'*7)

    def test_complete(self):
        self.assertEqual(read_trial(self.root, JOB)[1]['tokens'], 70)

    def test_wrong_roles(self):
        (self.root/'security-critic.json').rename(self.root/'extra.json')
        with self.assertRaises(ValueError):
            read_trial(self.root, JOB)

    def test_failed_turn(self):
        for change in [dict(is_error=True), dict(modelUsage={'other':{}}),
                       dict(stop_reason='max_tokens'), dict(subtype='failed')]:
            with self.subTest(change=change):
                (self.root/'integration-critic.json').write_text(json.dumps(self.answer | change))
                with self.assertRaises(ValueError):
                    read_trial(self.root, JOB)

    def test_multiple_regions_unsupported(self):
        with self.assertRaisesRegex(ValueError, 'single region'):
            read_trial(self.root, dict(JOB, regions=JOB['regions']*2))


class RustMulti(unittest.TestCase):
    """Two regions need eight calls, including the integration critic."""
    ORDER = ['context-scout', 'planner', 'elite-coder', 'elite-coder', 'correctness-critic',
             'code-quality-critic', 'security-critic', 'integration-critic']

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.job = dict(run=[7]*32, regions=[dict(file='a.py', original='old a'),
                                             dict(file='b.py', original='old b')])
        usage = dict(input=2, output=1, cache_read=4, cache_write=3)
        self.data = dict(
            applied=False,
            ledger=dict(plan=dict(tickets=[dict(role=r, tokens=100) for r in self.ORDER]),
                        attempts=[dict(request=[i]*32, status='reported', reported_model=MODEL,
                                       usage=dict(usage), charged=10) for i in range(1, 9)]),
            accounting=dict(charged_tokens='80'),
            checkpoint=dict(phase='finished', pending=[], charged_tokens='80'),
            result=dict(phase='Ready', contract=dict(run=[7]*32),
                        calls=[dict(role=r, request=[i]*32, session=[i+50]*32)
                               for i, r in enumerate(self.ORDER, 1)],
                        # Dependency order can differ from region order.
                        edits=[dict(file='b.py', original='old b', replacement='new b'),
                               dict(file='a.py', original='old a', replacement='new a')],
                        findings=[[r, []] for r in self.ORDER[4:]],
                        checks=[dict(group_empty=True, observation=dict(reason=reason, active=n))
                                for reason, n in [('TestSignal', 85), ('TestFailure', None),
                                                  ('TestFailure', None), ('TestSignal', 101),
                                                  ('TestSignal', 11), ('TestSignal', 5)]]))
        self.metric = dict(seconds=2, exit=0, worker_peaks=[5]*8)

    def read(self):
        (self.root/'rust.json').write_text(json.dumps(self.data))
        (self.root/'metrics').write_text(json.dumps(self.metric)+'\n')
        return read_trial(self.root, self.job)

    def refused(self, reason):
        with self.assertRaisesRegex(ValueError, reason):
            self.read()

    def test_replacements_follow_region_order(self):
        codes, row = self.read()
        self.assertEqual(codes, ['new a', 'new b'])
        self.assertEqual((row['calls'], row['tokens'], row['usage']['cache_read']), (8, 80, 32))

    def test_missing_integration_review(self):
        self.data['result']['findings'].pop()
        self.refused('review')

    def test_blocking_finding_in_a_ready_card(self):
        self.data['result']['findings'][3][1] = [dict(slot=0, severity='Critical', evidence='x')]
        self.refused('review')

    def test_missing_or_failed_receipts(self):
        checks = self.data['result']['checks']
        for bad in ([], checks[:4], checks[:3]+[checks[1]]+checks[4:]):
            with self.subTest(count=len(bad)):
                self.data['result']['checks'] = bad
                self.refused('verification')

    def test_charges_swapped_between_calls(self):
        attempts = self.data['ledger']['attempts']
        attempts[0]['charged'], attempts[1]['charged'] = 9, 11
        self.refused('ledger')

    def test_wrong_role_for_a_call(self):
        self.data['result']['calls'][7]['role'] = 'security-critic'
        self.refused('dispatch')

    def test_reused_session(self):
        self.data['result']['calls'][3]['session'] = self.data['result']['calls'][2]['session']
        self.refused('dispatch')

    def test_reply_bound_to_another_request(self):
        self.data['result']['calls'][3]['request'] = [99]*32
        self.refused('dispatch')

    def test_result_from_another_run(self):
        self.data['result']['contract']['run'] = [8]*32
        self.refused('stale')

    def test_edit_against_another_baseline(self):
        self.data['result']['edits'][0]['original'] = 'older b'
        self.refused('stale')

    def test_missing_and_duplicate_edits(self):
        self.data['result']['edits'][0] = self.data['result']['edits'][1]
        self.refused('edits')

    def test_charge_without_matching_usage(self):
        self.data['checkpoint']['charged_tokens'] = '90'
        self.refused('ledger')

    def test_unanswered_request(self):
        self.data['checkpoint']['pending'] = [dict(ticket=dict(tokens=100))]
        self.refused('ledger')

    def test_serial_arm_that_overlapped(self):
        self.metric.update(schedule='serial', concurrency=2)
        self.refused('serial')

    def test_observed_concurrency_is_reported(self):
        self.metric.update(schedule='parallel', concurrency=2)
        self.assertEqual(self.read()[1]['concurrency'], 2)


class Spans(unittest.TestCase):
    def test_overlap(self):
        self.assertEqual(spans([(0, 4), (3, 6), (3.5, 5)]), (3, 2))

    def test_separate_workers(self):
        self.assertEqual(spans([(0, 1), (1.025, 2)]), (1, 0))

    def test_worker_seen_in_one_sample(self):
        self.assertEqual(spans([(0, 4), (2, 2)])[0], 2)
        self.assertEqual(spans([(1, 1)])[0], 1)

    def test_operator_cap_is_never_replaced(self):
        with tempfile.TemporaryDirectory() as tmp:
            marker = Path(tmp)/'ran'
            with mock.patch.dict(os.environ, ATLAS_WORKER_MIB='0'):
                with self.assertRaisesRegex(ValueError, 'ATLAS_WORKER_MIB'):
                    measured(['touch', marker], Path(tmp), 'out', 'none', schedule='parallel')
            self.assertFalse(marker.exists())


class Accounting(unittest.TestCase):
    def test_uncertain_reserve_is_not_reported_usage(self):
        status = dict(phase='uncertain', answered=3, charged_tokens='32030',
                      pending=[dict(ticket=dict(role='elite-coder', tokens=32000))])
        self.assertEqual(account(status), dict(phase='uncertain', answered=3, uncertain=1,
                                               confirmed_tokens=30, reserved_tokens=32000))

    def test_inconsistent_status(self):
        with self.assertRaises(ValueError):
            account(dict(phase='uncertain', answered=0, charged_tokens='5',
                         pending=[dict(ticket=dict(tokens=10))]))

    def test_unreadable_checkpoint_is_not_free(self):
        with self.assertRaises(ValueError):
            account(dict(phase='reload_required'))


if __name__ == '__main__':
    unittest.main()
