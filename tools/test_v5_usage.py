"""Check the pinned B11 example and reject partial usage or a false green."""
import copy
import json
import sys
import unittest
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from v5_usage import summary, SOURCE


class Measurement(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.record = json.loads((ROOT / SOURCE).read_text())

    def test_full_task(self):
        row = summary(self.record)
        self.assertEqual(row['tokens'], 1706237)
        self.assertEqual(row['hidden_calls'], 8)
        self.assertEqual(row['cost_usd'], 0.850354)

    def test_bad_records(self):
        for fault in ('missing model', 'root only', 'hidden failure', 'cost', 'fake', 'output'):
            with self.subTest(fault=fault):
                data = copy.deepcopy(self.record)
                r = next(x for x in data['runs'] if x['profile']=='new' and x['task']=='subtract')
                t = r['tokens']
                if fault == 'missing model':
                    del t['model_usage']['claude-opus-5-5']
                elif fault == 'root only':
                    t['model_usage_sum']['outputTokens'] = t['fields']['output_tokens']
                elif fault == 'hidden failure':
                    r['hidden']['mismatched_calls'] = [1]
                elif fault == 'cost':
                    t['fields']['total_cost_usd'] = 0
                elif fault == 'fake':
                    data['fake'] = True
                else:
                    r['final_status_detail']['log_output_verdict'] = 'FAIL'
                with self.assertRaises(ValueError):
                    summary(data)


if __name__ == '__main__':
    ROOT = Path(sys.argv.pop(1))
    unittest.main()
