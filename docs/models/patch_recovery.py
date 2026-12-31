"""Bounded D4–D6 experiment. Two named positions, o=original, n=candidate, x=neither."""
from dataclasses import dataclass, field


@dataclass
class Run:
    files: str
    saved: str
    intent: str = ''
    outcome: str = ''
    report: str = ''
    checked: str = ''
    caveat: bool = False
    comparison: str = ''
    offers: tuple = ()
    skipped: dict = field(default_factory=dict)
    writes: list = field(default_factory=list)
    trace: list = field(default_factory=list)


def put(files, i, value):
    return files[:i] + value + files[i + 1:]


def protocol(r, action, gate, fault):
    initial = r.files
    if fault != 'silent':
        yield 'warn'
    if action == 'apply':
        r.saved = '' if fault == 'no backup' else 'oo'
    elif fault == 'replace backup':
        r.saved = initial
    r.intent = action
    yield 'record'
    for i in range(2):
        r.checked += initial[i] if fault == 'stale path' else r.files[i]
        yield f'check{i}'
    refused = gate in ('protected', 'ignored protection') or r.saved != 'oo'
    if action != 'undo':
        refused |= gate not in ('clear', 'ignored unrelated')
        refused |= any(v not in ('o' if action == 'apply' else 'on') for v in r.checked)
    if fault == 'ignore protection' and gate in ('protected', 'ignored protection'):
        refused = False
    if fault == 'skip finish gates' and action == 'finish':
        refused = 'x' in r.checked
    if fault != 'skip validation':
        yield 'validate'
    if refused:
        r.intent = ''
        r.outcome = 'refused'
        yield 'refuse'
        return
    for i, value in enumerate(r.checked):
        required = 'n' if action == 'undo' else 'o'
        if value == required or (action == 'undo' and value == 'x' and fault == 'undo foreign'):
            r.writes.append(i)
            r.files = put(r.files, i, r.saved[i] if action == 'undo' else 'n')
            yield f'write{i}'
        elif action == 'undo' and fault != 'omit skipped':
            r.skipped[i] = value
    compare(r, action)
    yield 'compare'
    r.intent = ''
    r.outcome = r.comparison
    yield 'save'


def compare(r, action):
    r.report = r.files
    target = 'oo' if action == 'undo' else 'nn'
    r.comparison = 'found' if r.report == target else 'inspect'
    r.caveat = True


def attempt(action, files, *, saved='oo', gate='clear', crash=None, edit=None, fault=None):
    """Inject at most one foreign save and one crash just after named steps."""
    r = Run(files, '' if action == 'apply' else saved)
    for event in protocol(r, action, gate, fault):
        r.trace.append(event)
        if edit and event == edit[0]:
            r.files = put(r.files, edit[1], 'x')
        if crash == event:
            if r.intent:
                if fault == 'no intent':
                    r.intent = ''
                if not (fault == 'stale report' and r.report):
                    compare(r, action)
                if fault == 'no caveat':
                    r.caveat = False
                if fault == 'claim authorship' and r.comparison == 'found':
                    r.comparison = 'applied'
                r.outcome = 'interrupted'
                if fault != 'omit offer':
                    r.offers = ('finish', 'undo')
            break
    return r


GATES = ('clear', 'ignored unrelated', 'blocked', 'unnamed unverified', 'worse verdict',
         'changed patch', 'other open work', 'ignored collision', 'protected', 'ignored protection')


def examine(fault=None):
    """Return the first witness to each violation and independent coverage counts."""
    from collections import Counter
    from itertools import product

    counts = Counter()
    violations = {}
    for action, first, second, gate in product(('apply', 'finish', 'undo'), 'onx', 'onx', GATES):
        files = first + second
        for edit in (None, ('record', 0), ('check0', 0), ('check0', 1), ('check1', 1),
                     ('compare', 0)):
            args = dict(gate=gate, edit=edit, fault=fault)
            normal = attempt(action, files, **args)
            # Reconstruct the per-path observations independently of the protocol.
            seen = files
            if edit == ('record', 0):
                seen = 'x' + files[1]
            if edit == ('check0', 1):
                seen = files[0] + 'x'
            if action == 'undo':
                authorized = gate not in ('protected', 'ignored protection')
                writable = 'n'
            else:
                authorized = gate in ('clear', 'ignored unrelated') and (
                    seen == 'oo' if action == 'apply' else 'x' not in seen)
                writable = 'o'
            expected = [i for i in range(2) if authorized and seen[i] == writable]
            for crash in [None, *normal.trace]:
                r = normal if crash is None else attempt(action, files, crash=crash, **args)
                counts['runs'] += 1

                def require(ok, label):
                    if not ok:
                        violations.setdefault(label, (action, files, gate, edit, crash, tuple(r.trace)))

                require(r.trace[0] == 'warn', 'warning first')
                require(r.writes == expected[:len(r.writes)], 'allowed writes')
                if r.writes:
                    require('validate' in r.trace and 'record' in r.trace, 'checks before write')
                    require(r.saved == 'oo', 'saved originals')
                if crash is None:
                    require(r.writes == expected, 'complete writes')
                    require((r.outcome != 'refused') == authorized, 'fresh gates')
                    require(not r.intent, 'closed intention')
                    if authorized:
                        if action == 'undo':
                            require(r.skipped == {i: v for i, v in enumerate(seen) if v != 'n'},
                                    'named skipped paths')
                        require(r.checked == seen, 'fresh classification')
                        expected_files = files
                        if edit is not None and edit[0] != 'compare':
                            expected_files = put(files, edit[1], 'x')
                        for i in expected:
                            expected_files = put(expected_files, i, 'o' if action == 'undo' else 'n')
                        require(r.report == expected_files, 'named result')
                        if edit and edit[0].startswith('check') and edit[1] in r.writes:
                            if r.comparison == 'found':
                                counts['late loss ' + action] += 1
                                require(fault != 'forbid late loss', 'late loss reachable')
                elif crash not in ('warn', 'refuse', 'save'):
                    counts['interruptions'] += 1
                    require(r.intent == action and r.outcome == 'interrupted', 'recognizable')
                    require(r.saved == 'oo', 'saved originals')
                    require(r.report == r.files, 'fresh recovery')
                    require(r.offers == ('finish', 'undo'), 'repair offered')
                if r.report:
                    require(r.caveat, 'report warning')
                    equal = r.report == ('oo' if action == 'undo' else 'nn')
                    require(r.comparison == ('found' if equal else 'inspect'), 'no attribution')
    return dict(counts), violations
