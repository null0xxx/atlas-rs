"""Take finished sessions through review, git apply and check on disposable projects.

A local stand-in replaces the Claude CLI, so no provider is contacted.
Usage: check_review.py KERNEL"""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_schedule import bodies, calls, install

kernel = Path(sys.argv[1]).resolve(strict=True)
env = dict(os.environ, ATLAS_RECOVERY_OWNER='review-check',
           GIT_CONFIG_GLOBAL='/dev/null', GIT_CONFIG_SYSTEM='/dev/null')


def digest(value):
    text = json.dumps(value, separators=(',', ':'), ensure_ascii=False)
    return list(hashlib.sha256(b'atlas-kernel/v1\0'+text.encode()).digest())


def state(root):
    return {str(p.relative_to(root)): (p.read_bytes(), p.stat().st_mode)
            for p in root.rglob('*') if p.is_file() and '.git' not in p.parts}


def content(files):
    """git apply keeps the executable bit and takes the other permissions from the umask."""
    return {name: (data, bool(mode & 0o100)) for name, (data, mode) in files.items()}


class Job:
    """One finished session. `inside` puts the project below the root of a Git repository."""
    def __init__(self, tmp, name, values=(1, 2), inside=False):
        self.folder = folder = tmp/name
        folder.mkdir()
        script = bodies([[], []], values)
        install(folder/'cli', dict(delay=dict(default=.05), bodies=script))
        self.project = project = folder/'repo/sub' if inside else folder/'project'
        (project/'scripts').mkdir(parents=True)
        (project/'tests').mkdir()
        if inside:
            subprocess.run(['git', 'init', '--quiet', folder/'repo'], check=True, env=env)
        (project/'scripts/__init__.py').touch()
        source = 'def amount():\n    return 0'
        (project/'scripts/unit0.py').write_text('# ქართული\n'+source+'\n\n\ndef other():\n    return 9\n')
        (project/'scripts/unit1.py').write_text(source)  # no final newline
        (project/'scripts/unit1.py').chmod(0o755)
        (project/'README').write_text('text\n')
        (project/'tests/test_base.py').write_text(
            'import unittest\nclass Base(unittest.TestCase):\n'
            '    def test_base(self):\n        self.assertEqual(1+1, 2)\n')
        self.session = folder/'session'
        self.start = state(project)
        self.approval = json.loads(subprocess.check_output(
            [kernel, 'ask', 'claude', project, self.session, folder/'cli/claude'], timeout=30,
            input=b'Fix the amounts\nunit0.amount() -> 1\nunit1.amount() -> 2'))['approval']

    def run(self, action, *args, code=0):
        r = subprocess.run([kernel, action, self.session, *args], capture_output=True, env=env, timeout=90)
        assert r.returncode == code, (action, r.returncode, r.stdout[-300:], r.stderr[-300:])
        return r

    def review(self):
        return json.loads(self.run('review').stdout)

    def refused(self, reason, action='review'):
        r = self.run(action, code=2)
        assert not r.stdout and reason in r.stderr, r.stderr[-300:]

    def check(self, verdict):
        out = json.loads(self.run('check', code=0 if verdict == 'Matches' else 1).stdout)
        assert out['verdict'] == verdict, out
        return out

    def git(self, *args):
        subprocess.run(['git', 'apply', *args, self.session/'candidate.patch'], cwd=self.project,
                       check=True, env=env)


def path(tmp, inside):
    job = Job(tmp, 'inside' if inside else 'plain', inside=inside)
    patch = job.session/'candidate.patch'
    job.run('approve', job.approval, '3', code=3)
    job.refused(b'no finished candidate')
    job.refused(b'no finished candidate', 'check')
    job.run('continue', job.approval, '5')
    made = len(calls(job.folder/'cli'))
    seen = job.review()
    assert not patch.is_symlink() and patch.stat().st_mode & 0o777 == 0o600
    assert seen['patch']['sha256'] == hashlib.sha256(patch.read_bytes()).hexdigest()
    assert seen['files'] == ['scripts/unit0.py', 'scripts/unit1.py'] and not seen['applied']
    assert seen['tests'] == 3 and len(seen['regressions']) == 2
    assert [len(f['issues']) for f in seen['findings']] == [0, 0, 1, 0]
    assert job.review() == seen, 'review must be repeatable'
    # Atlas itself never touches the project.
    assert state(job.project) == job.start
    job.check('NotApplied')
    job.git('--check')
    job.git()
    now = state(job.project)
    old, new = content(job.start), content(now)
    assert new.keys() == old.keys() and {k for k in new if new[k] != old[k]} == set(seen['files'])
    assert all(new[k][1] == old[k][1] for k in new)
    assert job.check('Matches')['tests'] == 3
    job.refused(b'project changed since the run')
    assert state(job.project) == now
    # Anything beyond the candidate is reported, in a repaired file or elsewhere.
    for name in ('README', 'scripts/unit0.py', 'scripts/new.py'):
        file = job.project/name
        before = file.read_bytes() if file.exists() else None
        file.write_bytes((before or b'')+b'# later\n')
        job.check('Differs')
        file.unlink() if before is None else file.write_bytes(before)
    unit = job.project/'scripts/unit1.py'
    done = unit.read_bytes()
    unit.write_bytes(job.start['scripts/unit1.py'][0])
    job.check('Partial')
    unit.write_bytes(done)
    job.check('Matches')
    job.git('-R')
    assert content(state(job.project)) == content(job.start)
    job.check('NotApplied')
    assert len(calls(job.folder/'cli')) == made == 8, 'a review must not call a provider'
    return job


def forged(job):
    """A checkpoint edited by hand, with its checksum repaired, proves nothing."""
    file = job.session/'state/checkpoint.json'
    original = file.read_bytes()

    def forge(change, reason):
        frame = json.loads(original)
        change(frame['state']['terminal']['result'])
        frame['head'] = digest(frame['state'])
        file.write_bytes(json.dumps(frame, separators=(',', ':'), ensure_ascii=False).encode())
        for action in ('review', 'check'):
            job.refused(reason, action)
        file.write_bytes(original)

    def edit(card):
        card['edits'][0]['replacement'] = 'def amount():\n    return 1 + 0'

    def drop(card):
        card['edits'].pop()

    def head(card):
        card['head'][0] ^= 1

    def tests(card):
        card['checks'][3]['observation']['active'] = 4

    def finding(card):
        report = next(e for e in card['history'] if 'Review' in str(e))
        report['action']['Report']['finding']['Review']['high'] = 1

    # An edited replacement is caught by the tree in the event history.
    for change, reason in ((edit, b'candidate'), (drop, b'candidate'), (head, b'history'),
                           (tests, b'tests'), (finding, b'history')):
        forge(change, reason)
    job.review()
    return 5


def refusals(tmp):
    blocked = Job(tmp, 'blocked', values=(1, 7))
    blocked.run('approve', blocked.approval, '8', code=1)
    blocked.refused(b'not Ready')
    blocked.refused(b'not Ready', 'check')
    assert not (blocked.session/'candidate.patch').exists()

    moved = Job(tmp, 'moved')
    moved.run('approve', moved.approval, '8')
    (moved.project/'README').write_text('drift\n')
    moved.refused(b'project changed since the run')
    assert not (moved.session/'candidate.patch').exists()
    (moved.project/'README').write_text('text\n')
    # The same content at another place is another project.
    old = moved.project.rename(moved.folder/'old')
    shutil.copytree(old, moved.project)
    moved.refused(b'another project')
    shutil.rmtree(moved.project)
    old.rename(moved.project)
    # Never write the patch through a link.
    victim = moved.folder/'victim'
    victim.write_text('keep')
    (moved.session/'candidate.patch').symlink_to(victim)
    moved.review()
    assert victim.read_text() == 'keep' and not (moved.session/'candidate.patch').is_symlink()
    return 4


with tempfile.TemporaryDirectory() as name:
    tmp = Path(name)
    report = {}
    for inside in (False, True):
        job = path(tmp, inside)
        report['below_repository' if inside else 'without_repository'] = 'applied, checked and reversed'
    report['forgeries_refused'] = forged(job)
    report['refusals'] = refusals(tmp)
print(json.dumps(report))
