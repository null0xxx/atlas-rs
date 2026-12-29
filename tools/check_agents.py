"""Offline simulation with actual sandboxed Atlas test runs. No model calls."""
import io
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

binary, root = (Path(x).resolve(strict=True) for x in sys.argv[1:])
fixtures = Path(__file__).resolve().parents[1] / 'fixtures/agents/transcript'
def clean():
    assert subprocess.check_output(['git','-C',root,'rev-parse','HEAD']).strip()==b'd66321e6041818658060c9a20f03aeaf040b6032'
    assert not subprocess.check_output(['git','-C',root,'status','--porcelain'])

def trial(name, slot=0, change=None, refusal=None, phase='Ready', calls=8):
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)/'responses'
        shutil.copytree(fixtures, folder)
        if slot:
            path = folder / f'{slot}.json'
            item = json.loads(path.read_text())
            body = json.loads(item['body'])
            change(item, body)
            item['body'] = json.dumps(body)
            path.write_text(json.dumps(item))
        p = subprocess.run([binary,'--simulate',root,folder],capture_output=True,text=True,timeout=180)
        if refusal:
            assert p.returncode and refusal in p.stderr and not p.stdout, p.stderr
            return refusal
        assert p.returncode==0, p.stderr
        doc = json.loads(p.stdout)
        assert not doc['live'] and not doc['applied']
        result = doc['result']
        assert result['phase']==phase and len(result['calls'])==calls and result['correlated'], name
        counts=[r['observation']['active'] for r in result['checks']]
        if phase=='Ready':
            assert counts==[85,None,None,97,8,4], counts
            assert [r['observation']['reason'] for r in result['checks']][1:3]==['TestFailure']*2
        return dict(phase=phase,calls=calls,active=counts)

class Good(unittest.TestCase):
    def test_ok(self): pass
class FixtureSkip(Good):
    @classmethod
    def setUpClass(cls): raise unittest.SkipTest('skip class')
class OrdinarySkip(Good):
    @unittest.skip('skip method')
    def test_ok(self): pass

def summary(*classes):
    suite=unittest.TestSuite(c('test_ok') for c in classes)
    log=io.StringIO()
    unittest.TextTestRunner(stream=log).run(suite)
    return re.sub(r'in [0-9.]+s','in Ds',log.getvalue().split('Ran ')[-1]).strip()

clean()
first=summary(Good, FixtureSkip)
second=summary(OrdinarySkip)
assert first==second and 'skipped=1' in first
rows={'ambiguous_summary':first,'actual_passes':[1,0]}
rows['recorded']=trial('recorded')
rows['cycle']=trial('cycle',2,lambda i,b:b['nodes'][0].update(after=[1]),'unsatisfied dependency')
rows['path']=trial('path',3,lambda i,b:b.update(file='tests/x.py'),'invalid EliteCoder schema')
rows['session']=trial('session',2,lambda i,b:i.update(session=json.loads((fixtures/'1.json').read_text())['session']),'reused session')
rows['bad_code']=trial('bad_code',4,lambda i,b:b.update(replacement='def green(result):\n    return True'),phase='Blocked',calls=4)
rows['veto']=trial('veto',7,lambda i,b:b.update(issues=[dict(slot=1,severity='High',evidence='Synthetic dissent for policy test')]),phase='Blocked')
clean()
print(json.dumps(rows,indent=2))
