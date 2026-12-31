"""Finite M1-06 model of D4/D5. No real filesystem operations."""
from collections import deque
from dataclasses import dataclass, field, replace


@dataclass(frozen=True)
class State:
    phase: str = 'warn'
    branch: str = 'main'
    commit: str = 'base'
    files: str = 'oo'  # two paths, old, new or foreign (x)
    intent: str = ''
    warned: bool = False
    observed: str = ''
    caveat: bool = False
    crashed: bool = False
    external: bool = False
    # Observer facts below must never guide the protocol.
    checked: str = ''
    validated: bool = False
    lost: bool = False


@dataclass
class Result:
    violations: dict = field(default_factory=dict)
    late_loss: bool = False
    recovered_match: bool = False
    recovered_difference: bool = False
    refusal: bool = False
    states: int = 0


def put(files, index, value):
    return files[:index] + value + files[index + 1:]


def steps(s, fault):
    phase = s.phase
    if phase in ('done', 'refused'):
        return
    if not s.external:
        for i in (0, 1):
            yield f'edit {i}', replace(s, files=put(s.files, i, 'x'), external=True)
        for branch in ('main', 'other'):
            if branch != s.branch:
                yield 'switch', replace(s, branch=branch, external=True)
        yield 'move HEAD', replace(s, commit='elsewhere', external=True)
    if phase == 'warn':
        yield 'warn', replace(s, phase='record', warned=fault != 'silent')
        return
    if phase == 'record':
        yield 'record', replace(s, phase='check0', intent=s.branch)
        return
    if not s.crashed:
        yield 'crash', replace(s, phase='compare', crashed=True,
                               intent='' if fault == 'forget' else s.intent,
                               observed=s.observed if fault == 'reuse' else '')
    if phase.startswith('check'):
        i = int(phase[-1])
        ok = s.files[i] == 'o' or fault == 'skip path'
        successor = ('check1' if i == 0 else 'validate') if ok else 'refuse'
        if successor == 'validate' and fault == 'skip validation':
            successor = 'write0'
        yield phase, replace(s, phase=successor, checked=s.checked + s.files[i])
    elif phase == 'validate':
        ok = (s.branch == s.intent or fault == 'skip branch') and (s.commit == 'base' or fault == 'skip base')
        yield phase, replace(s, phase='write0' if ok else 'refuse', validated=ok)
    elif phase == 'refuse':
        yield 'save refusal', replace(s, phase='refused', intent=s.intent if fault == 'drop refusal' else '')
    elif phase.startswith('write'):
        i = int(phase[-1])
        yield phase, replace(s, files=put(s.files, i, 'n'), lost=s.lost or s.files[i] == 'x',
                             phase='write1' if i == 0 else 'commit')
    elif phase == 'commit':
        yield phase, replace(s, phase='compare', commit='candidate')
    elif phase == 'compare':
        match = ((s.files == 'nn' or fault == 'ignore files')
                 and (s.branch == s.intent or fault == 'ignore branch')
                 and (s.commit == 'candidate' or fault == 'ignore commit'))
        result = 'found' if match else 'inspect'
        if s.crashed and fault == 'attribute' and match:
            result = 'applied'
        yield phase, replace(s, phase='save', observed=s.observed or result)
    elif phase == 'save':
        yield 'save', replace(s, phase='done', intent='', caveat=fault != 'omit warning')


def explore(fault=None):
    result = Result()
    start = State()
    queue = deque([(start, ())])
    seen = {start}
    while queue:
        s, trace = queue.popleft()
        for action, t in steps(s, fault):
            path = trace + (action,)

            def require(condition, rule):
                if not condition:
                    result.violations.setdefault(rule, path)

            if action == 'record':
                require(s.warned, 'D4 warning')
            if action == 'crash':
                require(t.intent == s.intent != '', 'D5 durable intention')
            if action == 'validate' and t.phase == 'write0':
                require(s.intent == s.branch, 'D4 branch binding')
                require(s.commit == 'base', 'D4 original commit')
            if action.startswith('write'):
                require(s.validated, 'D4 validation before write')
                require(s.checked == 'oo', '5.4 checked files')
            if action == 'compare':
                expected = 'found' if (s.files, s.branch, s.commit) == ('nn', s.intent, 'candidate') else 'inspect'
                require(t.observed == expected, 'D5 fresh comparison')
            if t.phase == 'done':
                require(t.caveat, 'D5 warning')
                result.late_loss |= t.lost and t.checked == 'oo' and t.observed == 'found'
                result.recovered_match |= t.crashed and t.observed == 'found'
                result.recovered_difference |= t.crashed and t.observed == 'inspect'
                if fault == 'forbid late loss':
                    require(not (t.lost and t.observed == 'found'), 'old 5.4')
            if t.phase == 'refused':
                require(not t.intent, '5.4 durable refusal')
                result.refusal = True
            if t not in seen:
                seen.add(t)
                queue.append((t, path))
    result.states = len(seen)
    return result
