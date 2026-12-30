"""M1-44. Read only the recorded B11 subtract run. Never print raw host records."""
import json
import math
from pathlib import Path
import sys

SOURCE = 'references/host-evidence/b11/482ab76/summary.json'
COMMIT = '482ab76d3d91b0842e14aa23180ac16d4421e76c'
FIELDS = ('inputTokens', 'outputTokens', 'cacheReadInputTokens', 'cacheCreationInputTokens')


def summary(data):
    if (data['fake'] is not False or data['host'] != 'claude-code'
            or data['hidden_integrity']['ok'] is not True):
        raise ValueError('unverified recording')
    r, = [x for x in data['runs'] if x['profile'] == 'new' and x['task'] == 'subtract']
    status, hidden, usage = r['final_status_detail'], r['hidden'], r['tokens']
    if (r['atlas_commit'] != COMMIT or r['exit'] != 0 or r['final_status'] != 'VERIFIED'
            or status['current_state'] != 'OUTPUT' or status['log_output_verdict'] != 'OK'
            or status['state_final_status'] != 'VERIFIED' or status['status'] != 'VERIFIED'):
        raise ValueError('recorded Atlas decision differs')
    if (r['classification'] != 'TRUE_GREEN' or hidden['exit'] != 0
            or hidden['state'] != 'satisfied' or hidden['patch_applies'] is not True
            or hidden['calls'] != 8 or hidden['mismatched_calls'] != []):
        raise ValueError('hidden evaluation differs')
    models = usage['model_usage']
    if set(models) != {'claude-opus-5-5', 'claude-sonnet-5-5'} or usage['result_events'] != 1:
        raise ValueError('unexpected participants or event count')
    totals = {}
    for field in FIELDS:
        values = [m[field] for m in models.values()]
        if any(type(x) is not int or x < 0 for x in values):
            raise ValueError('invalid token count')
        totals[field] = sum(values)
        if totals[field] != usage['model_usage_sum'][field]:
            raise ValueError('inconsistent model totals')
    cost = sum(m['costUSD'] for m in models.values())
    if not all(math.isclose(cost, c, rel_tol=0, abs_tol=1e-10) for c in
               (usage['fields']['total_cost_usd'], usage['model_usage_sum']['costUSD'])):
        raise ValueError('inconsistent cost')
    return dict(tokens=sum(totals.values()), categories=totals, cost_usd=round(cost, 6),
                hidden_calls=hidden['calls'], atlas=r['final_status'], judge=r['classification'])


if __name__ == '__main__':
    print(json.dumps(summary(json.loads((Path(sys.argv[1]) / SOURCE).read_text())), indent=2))
