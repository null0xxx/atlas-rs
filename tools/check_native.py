"""Exercise native skill bindings and MCP without launching model processes."""
from pathlib import Path
import json
import subprocess
import sys
import tempfile

kernel, source = (Path(a).resolve(strict=True) for a in sys.argv[1:])
cases = json.loads((Path(__file__).resolve().parents[1] / 'docs/native-results.json').read_bytes())
assert subprocess.check_output(['git', '-C', source, 'rev-parse', 'HEAD']).decode().strip() == cases['source']
results = {}
with tempfile.TemporaryDirectory() as tmp:
    for host, case in cases['runs'].items():
        root = Path(tmp) / ('atlas ' + host)
        subprocess.run(['git', 'clone', '--quiet', '--no-hardlinks', source, root], check=True)
        def call(action, *args, data='', status=0):
            r = subprocess.run([kernel, 'native', action, host, root, *args], input=data,
                               capture_output=True, text=True, timeout=120)
            assert r.returncode == status, r.stderr[-500:]
            return r.stdout
        info = json.loads(call('install'))
        expected = case['host_tool']
        pat = expected['pattern']
        params = dict(name='atlas_verify', arguments=dict(pattern=pat))
        rpc = [('initialize', {'protocolVersion':'2025-06-18'}), ('tools/call', params), ('tools/call', params)]
        data = ''.join(json.dumps(dict(jsonrpc='2.0', id=i, method=m, params=p))+'\n'
                       for i, (m,p) in enumerate(rpc))
        responses = list(map(json.loads, call('serve', pat, data=data).splitlines()))
        assert responses[-1]['error']['code'] == -32602
        tool = json.loads(responses[1]['result']['content'][0]['text'])
        direct = json.loads(call('verify', pat))
        assert direct['unit'] != tool['unit']
        assert direct == dict(tool, unit=direct['unit'])
        assert direct['active'] == expected['active'] and direct['verdict'] == 'TestSignal'
        assert direct['host'] == host and not direct['applied']
        assert json.loads(call('verify', 'test_no_such_suite_987.py', status=1))['verdict'] == 'Unverified'
        call('remove')
        assert not Path(info['skill']).exists()
        assert not subprocess.check_output(['git', '-C', root, 'status', '--porcelain'])
        results[host] = direct['active']
print(json.dumps(results))
