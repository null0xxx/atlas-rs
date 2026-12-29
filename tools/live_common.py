"""Checks shared by the private live driver and offline evaluator."""
import hashlib
import subprocess

PIN = 'd66321e6041818658060c9a20f03aeaf040b6032'
MODEL = 'claude-sonnet-5-6'
ROLES = ('context-scout', 'planner', 'elite-coder', 'correctness-critic',
         'code-quality-critic', 'security-critic', 'integration-critic')
CRITICS = ROLES[3:]


def rust_roles(regions):
    """Mandatory dispatch order. Several regions add the integration critic."""
    return (*ROLES[:2], *[ROLES[2]]*regions, *(CRITICS if regions > 1 else CRITICS[:-1]))


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def identity(atlas, task, kernel):
    def git(*args):
        return subprocess.check_output(['git', '-C', atlas, *args], text=True).strip()
    if git('rev-parse', 'HEAD') != PIN or git('status', '--porcelain', '--ignored'):
        raise ValueError('expected clean pinned source, including ignored files')
    return dict(source=PIN, task=digest(task), kernel=digest(kernel))


def validate(answer):
    if (answer['is_error'] is not False or answer['subtype'] != 'success'
            or answer['num_turns'] != 1 or answer.get('stop_reason') != 'end_turn'
            or list(answer['modelUsage']) != [MODEL] or not answer['result'].strip()):
        raise ValueError('invalid legacy role response')
    u = answer['usage']
    counts = dict(input=u['input_tokens'], output=u['output_tokens'],
                  cache_write=u['cache_creation_input_tokens'],
                  cache_read=u['cache_read_input_tokens'])
    if any(type(v) is not int or v < 0 for v in counts.values()):
        raise ValueError('invalid token counter')
    return counts
