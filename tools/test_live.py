"""Run with python3 -IB tools/test_live.py. No CLI or provider required."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from score_live import read_trial
from live_common import MODEL, ROLES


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
        self.assertEqual(read_trial(self.root)[1]['tokens'], 70)

    def test_wrong_roles(self):
        (self.root/'security-critic.json').rename(self.root/'extra.json')
        with self.assertRaises(ValueError):
            read_trial(self.root)

    def test_failed_turn(self):
        for change in [dict(is_error=True), dict(modelUsage={'other':{}}),
                       dict(stop_reason='max_tokens'), dict(subtype='failed')]:
            with self.subTest(change=change):
                (self.root/'integration-critic.json').write_text(json.dumps(self.answer | change))
                with self.assertRaises(ValueError):
                    read_trial(self.root)


if __name__ == '__main__':
    unittest.main()
