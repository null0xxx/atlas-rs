"""M1-06. Try to refute unseen-loss prevention on a real disposable fast forward."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from git_merge import GIT_ENV, fixture, must, scratch


def observe(repo, base, tip, edit):
    # Delay the first checkout only. The filter does not touch the edited path.
    (repo / '.git/info/attributes').write_text('added filter=hold\n')
    must(repo, 'config', 'filter.hold.smudge',
         'touch .git/entered; while ! test -f .git/go; do sleep 0.02; done; cat')
    must(repo, 'config', 'filter.hold.clean', 'cat')
    must(repo, 'config', 'filter.hold.required', 'true')
    must(repo, 'update-index', '--refresh')
    if (must(repo, 'status', '--porcelain') or must(repo, 'rev-parse', 'main') != base
            or (repo / 'data').read_bytes() != b'base\n'):
        raise RuntimeError('inconsistent starting state')
    command = ['git', '-c', 'core.hooksPath=/dev/null', 'merge',
               '--ff-only', '--no-overwrite-ignore', tip]
    with subprocess.Popen(command, cwd=repo, env=GIT_ENV, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE) as merge:
        try:
            for _ in range(500):
                if (repo / '.git/entered').exists():
                    break
                if merge.poll() is not None:
                    raise RuntimeError('missing checkout pause')
                time.sleep(.01)
            else:
                raise TimeoutError('checkout pause')
            path = repo / 'data'
            if path.read_bytes() != b'base\n':
                raise RuntimeError('pause was too late')
            if edit:
                with path.open('wb') as f:
                    f.write(b'editor\n')
                    f.flush()
                    os.fsync(f.fileno())
                if path.read_bytes() != b'editor\n':
                    raise RuntimeError('edit not observed')
        finally:
            (repo / '.git/go').touch()
            stdout, stderr = merge.communicate(timeout=10)
    tree = must(repo, 'rev-parse', tip + '^{tree}')
    files = {p.name: (p.read_bytes(), p.stat().st_mode)
             for p in repo.iterdir() if p.is_file()}
    if (merge.returncode or stderr or must(repo, 'branch', '--show-current') != 'main'
            or must(repo, 'rev-parse', 'HEAD') != tip or must(repo, 'write-tree') != tree
            or must(repo, 'status', '--porcelain') or files['data'][0] != b'candidate\n'):
        raise RuntimeError('unseen-loss witness did not reproduce')
    return files, stdout, stderr


def compare(root):
    seed = root / 'seed'
    base, tip = fixture(seed)
    def trial(label, edit):
        return observe(shutil.copytree(seed, root / label), base, tip, edit)
    baseline = trial('baseline', False)
    changed = trial('edit', True)
    if changed != baseline:
        raise RuntimeError('there was an observable difference')
    print(must(seed, '--version'), 'counterexample: editor write lost, final observations identical')


if __name__ == '__main__':
    with scratch() as root:
        compare(root)
