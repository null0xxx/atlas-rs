# Fixed, isolated Python unittest adapter. Before importing any workspace module,
# compare namespaces with those of the outer Rust worker.
import os
import sys

def check(condition):
    if not condition:
        raise SystemExit(125)

for kind, parent in zip(('user','pid','mnt','net','ipc','uts'), sys.argv[2:], strict=True):
    check(os.readlink('/proc/self/ns/' + kind) != parent)
with open('/proc/self/status') as stream:
    status = dict(line.split(':', 1) for line in stream if ':' in line)
check(int(status['NoNewPrivs']) == 1)
for name in ('CapEff', 'CapPrm', 'CapAmb','CapBnd'):
    check(int(status[name],16)==0)
for path in ('/', '/src', '/usr/lib'):
    check(os.statvfs(path).f_flag & os.ST_RDONLY)
check(os.getcwd() == '/src' and not os.path.exists('/run/user'))
check(not (os.statvfs('/tmp').f_flag & os.ST_RDONLY))
import unittest
import hashlib
import json

class AtlasResult(unittest.TextTestResult):
    # Bound per-module manifests. Only digests cross into Rust.
    def startTestRun(self):
        super().startTestRun()
        self.passed_ids = {}
        self.id_count = 0

    def addSuccess(self, test):
        super().addSuccess(test)
        identity = test.id()
        self.id_count += 1
        check(isinstance(identity, str) and len(identity) <= 4096 and self.id_count <= 65536)
        group = self.passed_ids.setdefault(type(test).__module__, [])
        check(len(self.passed_ids) <= 512)
        group.append(hashlib.sha256(identity.encode()).hexdigest())

    def stopTestRun(self):
        super().stopTestRun()
        groups = []
        for module, identities in sorted(self.passed_ids.items()):
            payload = json.dumps([module, sorted(identities)], separators=(',', ':'))
            groups.append(hashlib.sha256(payload.encode()).hexdigest())
        self.stream.writeln()
        self.stream.writeln("ATLAS-TESTS-1 " + json.dumps([self.id_count, groups], separators=(',', ':')))

class AtlasRunner(unittest.TextTestRunner):
    resultclass = AtlasResult

pattern=sys.argv[1]
sys.path.insert(0, '/src')
sys.argv=['unittest','discover','-s','tests','-p',pattern]
unittest.main(module=None, testRunner=AtlasRunner)
