"""Q3. Destructive commands here operate only on newly created throwaway repositories."""
import os
from pathlib import Path
import shutil
import sys
import time
sys.path.insert(0, str(Path(__file__).resolve().parent))
from common import run, scratch, verdict


# Do not inherit a parent repository, hooks, index, filters or worktree.
GIT_ENV = dict(PATH=os.defpath, LC_ALL='C', GIT_CONFIG_NOSYSTEM='1',
               GIT_CONFIG_GLOBAL=os.devnull, GIT_ATTR_NOSYSTEM='1')


def git(repo, *args, **kw):
    kw.setdefault('env', GIT_ENV)
    return run(['git', '-C', str(repo), *args], **kw)


def must(repo, *args):
    p = git(repo, *args)
    if p.returncode:
        raise RuntimeError('fixture failed: ' + args[0])
    return p.stdout.strip()


def fixture(repo):
    repo.mkdir()
    must(repo, 'init', '-q', '-b', 'main')
    must(repo, 'config', 'user.name', 'null0xxx')
    must(repo, 'config', 'user.email', '13431572+null0xxx@users.noreply.github.com')
    must(repo, 'config', 'commit.gpgsign', 'false')
    must(repo, 'commit', '--allow-empty', '-qm', 'ancestor')
    (repo / 'data').write_text('base\n')
    (repo / '.gitignore').write_text('ignored\n')
    must(repo, 'add', '.')
    must(repo, 'commit', '-qm', 'base')
    base = must(repo, 'rev-parse', 'HEAD')
    must(repo, 'branch', 'other')
    (repo / 'data').write_text('candidate\n')
    (repo / 'added').write_text('new\n')
    (repo / 'ignored').write_text('new\n')
    must(repo, 'add', '-f', 'data', 'added', 'ignored')
    must(repo, 'commit', '-qm', 'candidate')
    tip = must(repo, 'rev-parse', 'HEAD')
    must(repo, 'reset', '--hard', base)
    return base, tip


def experiments(root):
    repo = root / 'seed'
    base, tip = fixture(repo)
    def fresh(name):
        r = shutil.copytree(repo, root / name)
        must(r, 'update-index', '--refresh')  # copied files have different inodes
        return r
    r = fresh('clean')
    assert deliver(r, base, tip, 'main') == 'merged'
    assert not must(r, 'status', '--porcelain') and not must(r, 'fsck', '--no-dangling')
    assert must(r, 'rev-parse', 'HEAD') == tip
    for path in ('data', 'added', 'ignored'):
        r = fresh('edited-' + path)
        (r / path).write_text('mine')
        assert deliver(r, base, tip, 'main').startswith('refused')
        assert (r / path).read_text() == 'mine'
    def snapshot(r):
        files = {p.name: p.read_bytes() for p in r.iterdir() if p.is_file()}
        return (must(r,'rev-parse','HEAD'), must(r,'symbolic-ref','HEAD'),
                must(r,'ls-files','--stage'), files)
    for label, args in [('back', ('reset','--hard','HEAD^')), ('forward', ('reset','--hard',tip)), ('switch', ('switch','other'))]:
        r = fresh(label)
        must(r, *args)
        before = snapshot(r)
        assert deliver(r, base, tip, 'main').startswith('refused')
        assert before == snapshot(r)
    results = {}
    commands = {'add':['add','data'], 'commit':['commit','--allow-empty','-m','race'],
                'switch':['switch','other'], 'reset':['reset','--hard',base],
                'merge':['merge','--ff-only',tip]}
    for step in ('locked','files','index','ref'):
        for command, args in commands.items():
            r = fresh(step + command)
            row = {}
            def compete(at):
                if at == step:
                    row['exit'] = git(r, *args).returncode
            row['delivery'] = deliver(r, base, tip, 'main', compete)
            row['head_is_tip'] = must(r,'rev-parse','HEAD') == tip
            row['clean'] = not must(r,'status','--porcelain')
            results[step + '-' + command] = row
    return results


def deliver(repo: Path, base: str, commit: str, branch: str, pause=lambda step: None) -> str:
    """Plan's private-index control. Never call on a real checkout."""
    index = repo / '.git/index'
    lock = repo / '.git/index.lock'
    temporary = repo / '.git/trial-index'
    ref = 'refs/heads/' + branch
    try:
        fp = lock.open('xb')
    except FileExistsError:
        return 'refused: busy'
    owns_lock = True
    try:
        with fp:
            pause('locked')
            if (must(repo,'symbolic-ref','HEAD') != ref or must(repo,'rev-parse',ref) != base or
                    must(repo,'status','--porcelain')):
                return 'refused: changed'
            for name in must(repo,'diff','--diff-filter=A','--name-only',base,commit).splitlines():
                if os.path.lexists(repo/name):
                    return 'refused: occupied'
            shutil.copyfile(index, temporary)
            def update(old, new):
                return git(repo,'read-tree','-m','-u',old,new,
                           env=dict(GIT_ENV, GIT_INDEX_FILE=str(temporary))).returncode
            if update(base, commit):
                return 'refused: files'
            pause('files')
            fp.write(temporary.read_bytes())
            fp.flush()
            pause('index')
            if git(repo,'update-ref',ref,commit,base).returncode:
                return 'refused: rollback failed' if update(commit, base) else 'refused: ref'
            pause('ref')
        os.replace(lock,index)
        owns_lock = False
        if must(repo,'symbolic-ref','HEAD') != ref or must(repo,'rev-parse',ref) != commit:
            return 'refused: ref changed after writing'
        return 'merged'
    finally:
        temporary.unlink(missing_ok=True)
        if owns_lock:
            lock.unlink(missing_ok=True)


def real_merge(root):
    """Pause Git itself with a checkout filter, before it writes the candidate."""
    import subprocess
    rows = {}
    for action in ('add', 'commit', 'reset', 'switch', 'merge', 'symbolic', 'update', 'write'):
        r = root / ('real-' + action)
        base, tip = fixture(r)
        (r/'.git/info/attributes').write_text('data filter=hold\n')
        must(r, 'config', 'filter.hold.smudge',
             'touch .git/entered; while ! test -f .git/go; do sleep 0.02; done; cat')
        merge = ['git','merge','--ff-only','--no-overwrite-ignore',tip]
        with subprocess.Popen(merge, cwd=r, env=GIT_ENV, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as proc:
            try:
                for _ in range(500):
                    if (r/'.git/entered').exists():
                        break
                    if proc.poll() is not None:
                        raise RuntimeError('merge ended before filter')
                    time.sleep(.01)
                else:
                    raise TimeoutError('filter did not run')
                commands = {'add':['add','data'], 'commit':['commit','--allow-empty','-m','race'],
                            'reset':['reset','--hard',base], 'switch':['switch','other'],
                            'merge':['merge','--ff-only',tip], 'symbolic':['symbolic-ref','HEAD','refs/heads/other'],
                            'update':['update-ref','refs/heads/main',tip,base]}
                if action == 'write':
                    (r/'data').write_text('editor\n')
                    status = 0
                else:
                    status = git(r, *commands[action], timeout=5).returncode
            finally:
                (r/'.git/go').touch()
                proc.communicate(timeout=10)
        rows[action] = dict(competing_exit=status, merge_exit=proc.returncode,
                            branch=must(r,'branch','--show-current'),
                            main_at_tip=must(r,'rev-parse','main') == tip,
                            clean=not must(r,'status','--porcelain'),
                            data=(r/'data').read_text().strip())
    r = root / 'unchecked'
    base, tip = fixture(r)
    # Observe the absence of a checkout, then let a switch win before the CAS.
    assert must(r,'branch','--show-current') == 'main'
    must(r,'switch','other')
    rc = git(r,'update-ref','refs/heads/other',tip,base).returncode
    rows['unchecked_branch'] = dict(update_exit=rc, head_at_tip=must(r,'rev-parse','HEAD') == tip,
                                    clean=not must(r,'status','--porcelain'))
    return rows


def interrupted(root):
    import signal
    results = {}
    for step in ('locked', 'files', 'index', 'ref'):
        repo = root / ('crash-' + step)
        base, tip = fixture(repo)
        pid = os.fork()
        if not pid:
            def stop(at):
                if at == step:
                    os.kill(os.getpid(), signal.SIGKILL)
            deliver(repo, base, tip, 'main', stop)
            os._exit(2)
        _, status = os.waitpid(pid, 0)
        assert os.waitstatus_to_exitcode(status) == -signal.SIGKILL
        lock = repo / '.git/index.lock'
        assert lock.exists()
        results[step] = dict(lock=True, head_at_tip=must(repo,'rev-parse','HEAD') == tip,
                             status=git(repo,'status','--porcelain').stdout.splitlines(),
                             data=(repo/'data').read_text().strip())
        # Only these synthetic fixtures have no other writer, no valuable edits
        # and a parent that has already reaped the sole lock owner.
        lock.unlink()
        (repo/'.git/trial-index').unlink(missing_ok=True)
        if step in ('files', 'index'):
            for name in ('added', 'ignored'):
                assert (repo / name).read_text() == 'new\n'
                (repo / name).unlink()
        must(repo, 'reset', '--hard', 'HEAD')
        assert not must(repo, 'status', '--porcelain')
        assert (repo/'data').read_text().strip() == ('candidate' if step == 'ref' else 'base')
    return results


def race_controls(root):
    rows = {}
    for action in ('update', 'symbolic', 'editor'):
        repo = root / ('control-' + action)
        base, tip = fixture(repo)
        other = must(repo, 'commit-tree', 'HEAD^{tree}', '-p', base, '-m', 'concurrent')
        def intervene(step):
            if step != 'files':
                return
            if action == 'update':
                must(repo,'update-ref','refs/heads/main',other,base)
            elif action == 'symbolic':
                must(repo,'symbolic-ref','HEAD','refs/heads/other')
            else:
                (repo/'data').write_text('editor\n')
        before = {p.name: p.read_bytes() for p in repo.iterdir() if p.is_file()}
        outcome = deliver(repo, base, tip, 'main', intervene)
        if action == 'update':
            assert before == {p.name: p.read_bytes() for p in repo.iterdir() if p.is_file()}
            assert must(repo, 'rev-parse', 'main') == other
            assert must(repo, 'write-tree') == must(repo, 'rev-parse', 'HEAD^{tree}')
        rows[action] = dict(delivery=outcome, data=(repo/'data').read_text().strip(),
                            other_update_kept=must(repo,'rev-parse','main') == other,
                            branch=must(repo,'branch','--show-current'),
                            clean=not must(repo,'status','--porcelain'))
    return rows


if __name__ == '__main__':
    if not __debug__:
        raise SystemExit('Assertions required')
    with scratch() as root:
        control = experiments(root)
        actual = real_merge(root)
        killed = interrupted(root)
        races = race_controls(root)
        if not (actual['symbolic']['competing_exit'] == actual['symbolic']['merge_exit'] == 0
                and actual['symbolic']['branch'] == 'other' and not actual['symbolic']['main_at_tip']
                and actual['write']['competing_exit'] == 0
                and actual['unchecked_branch'] == dict(update_exit=0, head_at_tip=True, clean=False)):
            raise RuntimeError('observed interleaving changed, reassess verdict')
        verdict('git_exclusion', 'no', dict(git=must(root/'seed', '--version'),
                real_merge=actual, private_index=control, interrupted=killed, races=races),
                ['One interleaving per command. Detection is weaker than exclusion.',
                 'The editor wrote during checkout. This says nothing about other timings.',
                 'Recovery commands apply only to disposable fixtures with no other writers.'])
        print(actual)
        print(killed)
        print(races)
