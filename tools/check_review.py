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
env = dict(os.environ, ATLAS_RECOVERY_OWNER='review-check')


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
    """One finished session. `inside` names a project directory below a Git repository root."""
    def __init__(self, tmp, name, values=(1, 2), inside=None):
        self.folder = folder = tmp/name
        folder.mkdir()
        script = bodies([[] for _ in values], values)
        # A trailing blank, which apply.whitespace=fix would remove.
        script['EliteCoder0']['replacement'] += ' '
        install(folder/'cli', dict(delay=dict(default=.05), bodies=script))
        self.project = project = folder/'repo'/inside if inside else folder/'project'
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
        self.decoy = folder/'repo/scripts/unit0.py' if inside == 'scripts' else None
        if self.decoy:
            # Without -p1, git apply would strip too much and change this file instead.
            shutil.copy(project/'scripts/unit0.py', self.decoy)
        self.session = folder/'the session'
        self.start = state(project)
        examples = [f'unit{i}.amount() -> {i+1}' for i in range(len(values))]
        command = [kernel, 'ask', 'claude', project, self.session, folder/'cli/claude']
        text = '\n'.join(['Fix the amounts', *examples])
        if len(values) == 1:
            (folder/'examples').write_text(json.dumps(examples))
            command[1] = 'draft'
            command.append(folder/'examples')
            text = 'The first amount must be one.'
        self.approval = json.loads(subprocess.check_output(command, timeout=30, input=text.encode()))['approval']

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

    def shell(self, command):
        """Run a printed command as a person would, elsewhere and with hostile Git settings."""
        config = self.folder/'gitconfig'
        config.write_text('[core]\n\tautocrlf = true\n[apply]\n\twhitespace = fix\n')
        subprocess.run(['/bin/sh', '-c', command], cwd='/', check=True,
                       env=dict(env, GIT_CONFIG_GLOBAL=str(config)))


def path(tmp, inside):
    job = Job(tmp, f'inside {inside}' if inside else "it's plain", inside=inside)
    decoy = job.decoy and job.decoy.read_bytes()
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
    job.shell(seen['apply'])
    assert not decoy or job.decoy.read_bytes() == decoy, 'a file outside the project changed'
    now = state(job.project)
    old, new = content(job.start), content(now)
    assert new.keys() == old.keys() and {k for k in new if new[k] != old[k]} == set(seen['files'])
    assert all(new[k][1] == old[k][1] for k in new)
    assert job.check('Matches')['tests'] == 3
    job.refused(b'already applied')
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
    (job.project/'README').write_text('more\n')
    job.check('Differs')
    (job.project/'README').write_text('text\n')
    unit.write_bytes(done)
    job.check('Matches')
    job.shell(seen['undo'])
    assert content(state(job.project)) == content(job.start)
    job.check('NotApplied')
    assert len(calls(job.folder/'cli')) == made == 8, 'a review must not call a provider'
    return job


def forged(job):
    """A checkpoint edited by hand, with its checksum repaired, proves nothing."""
    file = job.session/'state/checkpoint.json'
    original = file.read_bytes()
    cases = 0

    def forge(change, reason, review=None):
        frame = json.loads(original)
        change(frame['state']['terminal']['result'])
        frame['head'] = digest(frame['state'])
        file.write_bytes(json.dumps(frame, separators=(',', ':'), ensure_ascii=False).encode())
        job.refused(review or reason)
        job.refused(reason, 'check')
        file.write_bytes(original)
        nonlocal cases
        cases += 1

    def edit(card):
        card['edits'][0]['replacement'] = 'def amount():\n    return 0 + 1'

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
    for change, reason in ((edit, b'edits differ'), (drop, b'edits differ'),
                           (head, b'history differs'), (tests, b'candidate tests differ'),
                           (finding, b'invalid history')):
        forge(change, reason)
    job.review()
    # The same forgery stays refused when the forged code is what the project holds.
    names = ('scripts/unit0.py', 'scripts/unit1.py')
    before = {name: (job.project/name).read_bytes() for name in names}
    for name, code in zip(names, (b'return 0 + 1', b'return 2')):
        (job.project/name).write_bytes(before[name].replace(b'return 0', code))
    forge(edit, b'edits differ', review=b'already applied')
    for name in names:
        (job.project/name).write_bytes(before[name])
    return cases


def single(tmp):
    """One region through draft: three critics and no integration critic."""
    job = Job(tmp, 'single', values=(1,))
    job.run('approve', job.approval, '6')
    seen = job.review()
    assert seen['files'] == ['scripts/unit0.py'] and seen['tests'] == 2 and len(seen['findings']) == 3
    job.shell(seen['apply'])
    job.check('Matches')
    return seen['tests']


def unflushed(job):
    """The disk fails while the patch is saved. A power cut could then still take it back."""
    if not shutil.which('strace'):
        return 'NOT RUN: strace is not installed'
    patch = job.session/'candidate.patch'
    job.review()
    new = patch.read_bytes()
    earlier = b'an earlier patch\n'
    # Opening the record flushes a file and a folder. The third flush is the new patch, before
    # it gets its name. The flush of the session folder comes after that.
    for option, left in ((['-e', 'inject=fsync:error=EIO:when=3'], earlier),
                         (['-P', job.session, '-e', 'inject=fsync:error=EIO'], new)):
        patch.write_bytes(earlier)
        r = subprocess.run(['strace', '-o', job.folder/'strace', '-e', 'trace=fsync', *option,
                            kernel, 'review', job.session], capture_output=True, env=env, timeout=90)
        assert r.returncode == 2 and not r.stdout, (r.returncode, r.stdout[-300:], r.stderr[-300:])
        assert b'the patch was not saved' in r.stderr, r.stderr[-300:]
        assert patch.read_bytes() == left, 'another patch is left than expected'
    job.review()
    return 'refused, with a whole patch left'


def refusals(tmp):
    blocked = Job(tmp, 'blocked', values=(1, 7))
    blocked.run('approve', blocked.approval, '8', code=1)
    blocked.refused(b'not Ready')
    blocked.refused(b'not Ready', 'check')
    assert not (blocked.session/'candidate.patch').exists()

    moved = Job(tmp, 'moved')
    moved.run('approve', moved.approval, '8')
    moved.review()
    (moved.project/'README').write_text('drift\n')
    moved.refused(b'project changed since the run')
    # An earlier patch stays, because it may be needed to reverse the change.
    assert (moved.session/'candidate.patch').exists()
    (moved.project/'README').write_text('text\n')
    # Never write into the project, not even below a directory that snapshots skip.
    hidden = moved.project/'.atlas/session'
    hidden.parent.mkdir()
    outside, moved.session = moved.session, moved.session.rename(hidden)
    moved.refused(b'session inside the project')
    moved.session = hidden.rename(outside)
    hidden.parent.rmdir()
    # The same content at another place is another project.
    old = moved.project.rename(moved.folder/'old')
    shutil.copytree(old, moved.project)
    moved.refused(b'another project')
    shutil.rmtree(moved.project)
    old.rename(moved.project)
    # Never write the patch through a link.
    victim = moved.folder/'victim'
    victim.write_text('keep')
    (moved.session/'candidate.patch').unlink()
    (moved.session/'candidate.patch').symlink_to(victim)
    moved.review()
    assert victim.read_text() == 'keep' and not (moved.session/'candidate.patch').is_symlink()


with tempfile.TemporaryDirectory() as name:
    tmp = Path(name)
    report = {}
    for inside in (None, 'sub', 'scripts'):
        job = path(tmp, inside)
        report[f'below a repository as {inside}' if inside else 'without a repository'] = (
            'applied, checked and reversed')
    report['forgeries_refused'] = forged(job)
    report['single_region_tests'] = single(tmp)
    refusals(tmp)
    report['failed_flush_of_the_patch'] = unflushed(job)
print(json.dumps(report))
