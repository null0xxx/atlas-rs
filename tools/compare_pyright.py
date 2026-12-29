"""Opt-in experiment only. Use the trusted pinned Atlas v5 checkout and Pyright 1.1.414."""
import json
from pathlib import Path
import subprocess
import sys

kernel, checkout, server = (Path(x).resolve(strict=True) for x in sys.argv[1:])
assert subprocess.check_output(['git', '-C', checkout, 'rev-parse', 'HEAD']).strip() == b'd66321e6041818658060c9a20f03aeaf040b6032'
assert not subprocess.check_output(['git', '-C', checkout, 'status', '--porcelain'])
source = checkout / 'scripts/runcheck.py'
doc = dict(uri=source.as_uri())


def measure(files):
    p = subprocess.Popen([server, '--stdio'], stdin=subprocess.PIPE, stdout=subprocess.PIPE)

    def send(**message):
        body = json.dumps(dict(jsonrpc='2.0', **message)).encode()
        p.stdin.write(b'Content-Length: %d\r\n\r\n' % len(body) + body)
        p.stdin.flush()

    def request(index, method, **params):
        send(id=index, method=method, params=params)
        while True:
            header = p.stdout.readline(1024)
            assert header.startswith(b'Content-Length:')
            length = int(header.split(b':')[1])
            assert 0 < length <= 8_388_608
            while p.stdout.readline(1024).strip():
                pass
            msg = json.loads(p.stdout.read(length))
            if 'method' in msg:
                if 'id' in msg:
                    send(id=msg['id'], result=None)
            elif msg.get('id') == index:
                return msg['result']

    try:
        request(1, 'initialize', rootUri=checkout.as_uri(), processId=None, capabilities={},
                workspaceFolders=[dict(uri=checkout.as_uri(), name='atlas')])
        send(method='initialized', params={})
        for f in [source, *files]:
            document = dict(uri=f.as_uri(), text=f.read_text(), version=1, languageId='python')
            send(method='textDocument/didOpen', params=dict(textDocument=document))
            if f == source:
                request(2, 'textDocument/documentSymbol', textDocument=doc)
        line = next(i for i, s in enumerate(source.read_text().splitlines()) if s.startswith('def green('))
        refs = request(3, 'textDocument/references', textDocument=doc,
                       position=dict(line=line, character=5), context=dict(includeDeclaration=False))
        request(4, 'shutdown')
        send(method='exit', params={})
        return {(x['uri'].removeprefix(checkout.as_uri() + '/'), x['range']['start']['line'] + 1)
                for x in refs}
    finally:
        p.terminate()
        p.wait(timeout=5)


report = json.loads(subprocess.check_output([kernel, 'impact', checkout, 'scripts/runcheck.py', 'green']))
sites = {(u['path'], c['line']) for u in report['units'] for c in u['calls']}
additional = [f for folder in ['scripts', 'tests'] for f in sorted((checkout / folder).glob('*.py'))
              if f != source and 'green(' in f.read_text()]
for files in [[], additional]:
    responses = measure(files)
    print(dict(opened=1 + len(files), pyright=len(responses), atlas=len(sites), common=len(responses & sites)))
