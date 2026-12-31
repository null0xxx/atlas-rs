"""A cache field counted twice or an unexpected model must not pass unnoticed."""
import sys
import unittest
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from usage import aggregate, MODELS


class UsageTests(unittest.TestCase):
    def test_split_uses_totals_and_counts_cache_creation_once(self):
        rows = []
        for profile in ('new', 'old'):
            for i in range(4):
                usage = {m: dict(inputTokens=1, outputTokens=1, cacheReadInputTokens=1,
                                 cacheCreationInputTokens=n, cacheCreationEphemeral5mInputTokens=n,
                                 costUSD=cost) for m, n, cost in zip(MODELS, (3, 1), (1, 3))}
                rows.append(dict(profile=profile, task=str(i), tokens=dict(model_usage=usage)))
        new = aggregate(rows)['new']
        self.assertEqual(new['root_and_scout_tokens_pct'], 60)
        self.assertEqual(new['root_and_scout_cost_pct'], 25)
        rows[0]['tokens']['model_usage']['unexpected'] = {}
        with self.assertRaises(ValueError):
            aggregate(rows)


if __name__ == '__main__':
    unittest.main()
