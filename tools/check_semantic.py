"""Offline discovery regression on trusted, clean reference checkouts. Never imports project code."""
import ast
import collections
import hashlib
import json
import pathlib
import subprocess
import sys

kernel, atlas, *others = (pathlib.Path(x).resolve(strict=True) for x in sys.argv[1:])


def query(*args):
    def run():
        return subprocess.check_output([kernel, *args], timeout=90)
    result = run()
    assert result == run(), "unstable index"
    return json.loads(result)


for root in [atlas, *others]:
    result = query('discover', root)
    units = result['units']
    symbols = compiled = rejected = common = expected = observed = 0
    for unit in units:
        path = unit['path']
        source = (root / path).read_bytes()
        assert hashlib.sha256(source).hexdigest() == unit['sha256']
        symbols += len(unit['symbols'])
        if unit['language'] != 'python':
            continue
        try:
            compile(source, path, 'exec')
        except (SyntaxError, ValueError):
            rejected += 1
            continue
        compiled += 1
        definitions = {(n.name, n.lineno) for n in ast.walk(ast.parse(source))
                       if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef))}
        found = {(n['name'], n['line']) for n in unit['symbols']}
        expected += len(definitions)
        observed += len(found)
        common += len(definitions & found)
    rev = subprocess.check_output(['git', '-C', root, 'rev-parse', 'HEAD'], text=True).strip()
    print(root.name, rev, result['languages'], 'symbols', symbols, 'excluded', result['excluded'],
          'issues', collections.Counter(x[1] for x in result['issues']), 'compiled/rejected',
          compiled, rejected, 'intersection/ast/index', common, expected, observed, flush=True)
    if root == atlas:
        assert common == observed == expected and compiled and not rejected and not result['partial']

impact = query('impact', atlas, 'scripts/runcheck.py', 'green')
calls = [(u['path'], c['line'], c['basis']) for u in impact['units'] for c in u['calls']]
assert ('scripts/runcheck.py', 371, 'same_file') in calls
assert ('scripts/floorsynth.py', 208, 'import_spelling') in calls
print('green', len(calls), collections.Counter(c[2] for c in calls))

graph = query('affected', atlas, 'scripts/runcheck.py', 'green', '3')
assert {(graph['nodes'][str(e['caller'])]['path'], e['line'])
        for e in graph['edges'] if e['callee'] == graph['seed']} == {(p, line) for p, line, _ in calls}
print('reverse', len(graph['edges']), collections.Counter(n['distance'] for n in graph['nodes'].values()),
      'depth_limited', graph['depth_limited'], 'unresolved', graph['unresolved_calls_in_scan'])
