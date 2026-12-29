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

def test_digest(test):
    identity = test.id()
    check(isinstance(identity, str) and 0 < len(identity) <= 4096)
    return hashlib.sha256(identity.encode()).hexdigest()


def collect_ids(suite, pending):
    for item in suite:
        if isinstance(item, unittest.TestSuite):
            collect_ids(item, pending)
        else:
            digest = test_digest(item)
            check(len(pending) < 65536 and digest not in pending)
            pending.add(digest)


class AtlasResult(unittest.TextTestResult):
    # Bound per-module manifests. Only digests cross into Rust.
    def startTestRun(self):
        super().startTestRun()
        self.passed_ids = {}
        self.id_count = 0
        self.current = None
        self.skipped_parents = 0

    def startTest(self, test):
        digest = test_digest(test)
        check(digest in self.pending)
        self.pending.remove(digest)
        check(self.current is None)
        self.current = test
        self.parent_skipped = False
        self.current_digest = digest
        super().startTest(test)

    def addSkip(self, test, reason):
        # A fixture can skip without starting a test. A single parent
        # can also report several skipped subtests.
        if self.current is not None and not self.parent_skipped:
            self.parent_skipped = True
            self.skipped_parents += 1
        super().addSkip(test, reason)

    def stopTest(self, test):
        check(self.current is test and test is not None)
        self.current = None
        self.current_digest = None
        super().stopTest(test)

    def addSuccess(self, test):
        super().addSuccess(test)
        self.id_count += 1
        check(self.current is test and not self.parent_skipped and self.current_digest is not None)
        group = self.passed_ids.setdefault(type(test).__module__, [])
        check(len(self.passed_ids) <= 512)
        group.append(self.current_digest)
        self.current_digest = None

    def stopTestRun(self):
        super().stopTestRun()
        groups = []
        for module, identities in sorted(self.passed_ids.items()):
            payload = json.dumps([module, sorted(identities)], separators=(',', ':'))
            groups.append(hashlib.sha256(payload.encode()).hexdigest())
        self.stream.writeln()
        check(self.current is None)
        # Preserve real failure diagnostics. Only a positive verdict
        # requires completion of every discovered identity.
        if self.wasSuccessful():
            check(not self.shouldStop and not self.pending)
        counts = [self.id_count, groups, len(self.skipped), self.skipped_parents]
        self.stream.writeln("ATLAS-TESTS-2 " + json.dumps(counts, separators=(',', ':')))

class AtlasRunner(unittest.TextTestRunner):
    resultclass = AtlasResult

    def run(self, test):
        self.pending = set()
        collect_ids(test, self.pending)
        return super().run(test)

    def _makeResult(self):
        result = super()._makeResult()
        result.pending = self.pending
        return result

pattern=sys.argv[1]
sys.path.insert(0, '/src')
sys.argv=['unittest','discover','-s','tests','-p',pattern]
unittest.main(module=None, testRunner=AtlasRunner)
