"""Aggregate only recorded per-model totals. No provider calls."""
import json
import sys
from collections import Counter
from decimal import Decimal
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from common import verdict

SOURCE = 'references/host-evidence/b11/482ab76/summary.json'
MODELS = ('claude-sonnet-5-5', 'claude-opus-5-5')
FIELDS = ('inputTokens', 'outputTokens', 'cacheReadInputTokens', 'cacheCreationInputTokens')


def aggregate(runs):
    profiles = {}
    for profile in ('new', 'old'):
        rows = [r for r in runs if r['profile'] == profile]
        tasks = Counter(r['task'] for r in rows)
        if len(tasks) != 4 or len(rows) != 4:
            raise ValueError('expected four different tasks per profile')
        tokens, cost = Counter(), Counter()
        for row in rows:
            usage = row['tokens']['model_usage']
            if set(usage) != set(MODELS):
                raise ValueError('unexpected model mix')
            for model, data in usage.items():
                tokens[model] += sum(data[k] for k in FIELDS)
                cost[model] += Decimal(str(data['costUSD']))
        def share(values):
            return round(float(100 * values[MODELS[0]] / sum(values.values())), 1)
        profiles[profile] = dict(tokens=dict(tokens), cost_usd={m: str(v) for m, v in cost.items()},
                                 root_and_scout_tokens_pct=share(tokens),
                                 root_and_scout_cost_pct=share(cost))
    return profiles


if __name__ == '__main__':
    data = json.loads((Path(sys.argv[1]) / SOURCE).read_text(), parse_float=Decimal)
    evidence = aggregate(data['runs'])
    verdict('root_usage', 'partly', evidence, ["The scout is included in the root's share"])
    print(evidence)
