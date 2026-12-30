"""Check that every entry of Atlas v5 has a place. Prints the number without one.

V1, V2 and so on are the rows of the capability table in their order. The rows
from V43 and the details W were added below it by the census. This proves assignment, not that a row is enough.
"""
from collections import Counter
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
NOTES = 'docs/superpowers/specs/2026-12-30-atlas-rs-architecture-v2-notes.md'


def known(notes):
    """The ids that a place may name."""
    section = notes.split('## 1. ', 1)[1].split('\n## ', 1)[0]
    table, _, added = section.partition('\n### ')
    rows = [line for line in table.splitlines() if line.startswith('| ')][2:]
    return ({f'V{n}' for n in range(1, len(rows) + 1)}
            | set(re.findall(r'^\| ([VW]\d+) \|', added, re.M)))


def faults(inventory, places, ids):
    found = []
    counts = Counter(path for path, _, _ in places)
    named = {path for path, place, _ in places if place}
    found += [f'without a place: {p}' for p in inventory if p not in named]
    found += [f'named twice: {p}' for p, n in counts.items() if n > 1]
    found += [f'not in the inventory: {p}' for p in counts if p not in set(inventory)]
    for path, place, reason in places:
        if place and place not in ('internal', 'dropped'):
            found += [f'unknown place {i}: {path}' for i in place.split(',') if i not in ids]
        if not reason.strip():
            found.append(f'without a reason: {path}')
    return found


def read(root):
    def rows(name):
        return [tuple(line.split('\t')) for line in (root/name).read_text().splitlines()]
    return ([row[0] for row in rows('fixtures/atlas-v5.tsv')], rows('fixtures/atlas-v5-places.tsv'),
            known((root/NOTES).read_text()))


def main():
    inventory, places, ids = read(ROOT)
    found = faults(inventory, places, ids)
    kinds = Counter(p if p in ('internal', 'dropped') else 'rows' for _, p, _ in places)
    print(*found, sep='\n', end='\n' if found else '')
    print(f'{len(inventory)} entries: {kinds["rows"]} in rows, {kinds["internal"]} internal, '
          f'{kinds["dropped"]} dropped')
    print('without a place:', sum(f.startswith('without a place') for f in found))
    return bool(found)


if __name__ == '__main__':
    sys.exit(main())
