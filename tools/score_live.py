"""Offline, isolated scoring of one live_trial folder. Never import a candidate."""
import ast
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from live_common import MODEL, ROLES, identity, validate

GREEN = '''
class Independent(unittest.TestCase):
    def test_invalid_flags(self):
        row = dict(ok=True, new_tests_collected=True, test_count=2)
        for key, bad in [('timed_out',0), ('cap_exceeded',False), ('test_count',1.0),
                         ('returncode',False), ('ok',1), ('new_tests_collected',1)]:
            self.assertIs(runcheck.green(row | {key: bad}), False)
    def test_extended(self):
        self.assertIs(runcheck.green(dict(ok=True,new_tests_collected=True,
            test_count=2**65,returncode=0,timed_out=False,cap_exceeded=None,extra=True)),True)
    def test_partial(self):
        self.assertIs(runcheck.green(dict(ok=True,test_count=1)),False)
'''
TAIL = r'''
class Independent(unittest.TestCase):
    def test_bounds(self):
        self.assertEqual(subject("a\nb\nc",-2,10),"")
    def test_both(self):
        self.assertEqual(subject("x\n12345\nabc",2,6),"45\nabc")
    def test_last(self):
        self.assertEqual(subject("a\r\nαβγδε\r\n",1,3),"γδε")
'''


def load(path):
    return json.loads(path.read_bytes())


def read_trial(folder):
    metrics = [json.loads(line) for line in (folder/'metrics').read_text().splitlines()]
    if (folder/'rust.json').exists():
        data = load(folder/'rust.json')
        if data['applied'] or data['result']['phase'] != 'Ready':
            raise ValueError('no ready candidate')
        tickets = data['ledger']['plan']['tickets']
        attempts = data['ledger']['attempts']
        if ([t['role'] for t in tickets] != list(ROLES[:-1]) or len(attempts) != 6
                or any(a['reported_model'] != MODEL or a['status'] != 'reported' for a in attempts)):
            raise ValueError('unexpected Rust dispatch')
        edit, = data['result']['edits']
        code = edit['replacement']
        usage = [a['usage'] for a in data['ledger']['attempts']]
        if sum(sum(u.values()) for u in usage) != int(data['accounting']['charged_tokens']):
            raise ValueError('unreconciled ledger')
    else:
        if {p.stem for p in folder.glob('*.json')} != set(ROLES):
            raise ValueError('wrong legacy roles')
        answers = {role:load(folder/(role+'.json')) for role in ROLES}
        usage = [validate(answer) for answer in answers.values()]
        code = answers['elite-coder']['result']
    peaks = [v for m in metrics for v in m['worker_peaks']]
    if len(peaks) != len(usage) or not all(peaks) or any(m['exit'] for m in metrics):
        raise ValueError('missing or overlapping workers')
    counts = {k:sum(u[k] for u in usage) for k in ('input','output','cache_write','cache_read')}
    return code, dict(calls=len(usage), usage=counts, tokens=sum(counts.values()),
                      worker_peak_bytes=max(peaks), trial_seconds=round(sum(m['seconds'] for m in metrics),3))


def score(kernel, atlas, task, folder=None):
    binding = identity(atlas, task, kernel)
    if folder is not None:
        engine = 'rust' if (folder/'rust.json').exists() else 'legacy'
        if not (folder/'complete').is_file() or load(folder/'identity') != dict(binding, engine=engine):
            raise ValueError('incomplete or unrelated trial')
    job = load(task)['job']
    region, = job['regions']
    original = region['original']
    code, row = (original, {}) if folder is None else read_trial(folder)
    old, = ast.parse(original).body
    new, = ast.parse(code).body
    if (not isinstance(new, ast.FunctionDef) or new.name != old.name or new.decorator_list
        or ast.dump(new.args) != ast.dump(old.args) or ast.dump(new.returns) != ast.dump(old.returns)):
        raise ValueError('unexpected scope or signature')
    cases, count = {'green':(GREEN,93), '_tail':(TAIL,92)}[old.name]
    row.update(lines=len(code.splitlines()), documented=bool(ast.get_docstring(new)))
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)/'source'
        shutil.copytree(atlas,root,symlinks=True,ignore=shutil.ignore_patterns('.git','__pycache__'))
        path = root/'scripts/runcheck.py'
        if any(p.is_symlink() for p in (path, path.parent, root/'tests')):
            raise ValueError('linked write path')
        source = path.read_text()
        if source.count(original) != 1:
            raise ValueError('wrong baseline')
        path.write_text(source.replace(original,code))
        with (root/'tests/test_runsignal_live.py').open('x') as probe:
            probe.write(region['regression']+'\n'+cases)
        start = time.monotonic()
        p = subprocess.run([kernel,'verify',root,'test_runsignal*.py','256','85'],
                           capture_output=True, timeout=105)
        row['verify_seconds'] = round(time.monotonic()-start,3)
        if not p.stdout:
            raise RuntimeError(p.stderr[-300:])
        result = json.loads(p.stdout)
        receipt = result['receipt']
        obs = receipt['observation']
        if result['applied'] or not receipt['group_empty']:
            raise ValueError('unsafe verification')
        row.update(active=obs['active'], reason=obs['reason'])
        if identity(atlas, task, kernel) != binding:
            raise ValueError('input changed')
        print(json.dumps(row),flush=True)
        expected = (1,'TestFailure',None) if folder is None else (0,'TestSignal',count)
        if (p.returncode,obs['reason'],obs['active']) != expected:
            raise ValueError('unexpected verifier outcome')


if __name__ == '__main__':
    paths = [Path(p).resolve() for p in sys.argv[1:]]
    score(*paths)
