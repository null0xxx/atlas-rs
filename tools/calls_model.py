"""Run the TLA+ model of the account of calls (docs/models/Calls.tla) with TLC.

Usage: python3 -IB tools/calls_model.py TLA2TOOLS_JAR [--only TEXT]

The design must pass. Every planted fault, every dropped assumption and every
reachability probe is checked against the one property named here and must fail. TLC is a
separate tool: nothing in Atlas RS depends on it.
"""

import argparse
import hashlib
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

JAR = "936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88"
MODEL = Path(__file__).resolve().parent.parent / "docs" / "models" / "Calls.tla"

INVARIANTS = (
    "Remembered SentOnce CallsBounded OneAnswer OnlyCurrent CountsAreRight ActsOnDurable "
    "ReplyKept CanSettle ConflictCovers AccountCovers SettledExact MoneyBounded "
    "FirstCallsCovered NoneSpentOpen"
).split()
PROPERTIES = (
    "StartsCovered DecisionsStay NothingOverlooked SettleRecords GivesUpOnlyThat"
).split()
STEP_PROBES = "NeverReplacementCounts NeverLateSettled NeverDamagedThenSound NeverRevived".split()

# Two duties, two replacements, a limit that needs settled usage to reach them all.
BASE = dict(duties=2, Replacements=2, Reserve=2, Limit=6, Usages="{1, 2}",
            Refusals="FALSE", Conflicts="FALSE", MaxFaults=2,
            ClosesSpent="TRUE", Wrong="none")
# A host that enforces no ceiling: a call may use more than was reserved.
OPEN = dict(Usages="{1, 3}", drop=("AccountCovers", "MoneyBounded", "FirstCallsCovered"))
# A receipt that lies about the usage.
LIES = dict(Conflicts="TRUE", drop=("AccountCovers", "MoneyBounded", "FirstCallsCovered"))
ONE = dict(duties=1, Limit=4)
# Rule 20 and decision L5 before their correction (PR 74).
EARLIER = dict(ClosesSpent="FALSE")

PASS = {
    "design": dict(Replacements=1, Limit=5),
    "design, two replacements, one fault": dict(Usages="{1}", MaxFaults=1),
    "design, two replacements, two usages": dict(MaxFaults=0),
    "design, usage above the reservation": dict(OPEN, Replacements=1, Limit=5),
    "design, refused calls": dict(Refusals="TRUE", Replacements=1, Limit=5, MaxFaults=1),
    "design, three faults": dict(Usages="{1}", Replacements=1, Limit=5, MaxFaults=3),
    "design, three duties": dict(duties=3, Usages="{1}", Replacements=1, Limit=7, MaxFaults=0),
    "design, ample limit": dict(Usages="{1}", Replacements=1, Limit=7, MaxFaults=1),
    "design, no replacement": dict(Replacements=0, Limit=4, MaxFaults=1),
    "design, false second receipts": dict(LIES, Usages="{1}", Replacements=1, Limit=5, MaxFaults=0),
    "design, one duty, refusals and false receipts": {
        **ONE, **LIES, "Usages": "{1}", "Refusals": "TRUE", "Replacements": 1, "MaxFaults": 1},
    "design, one duty, false receipts, usage above the reservation": {
        **ONE, **LIES, "Usages": "{1, 3}", "Replacements": 1, "MaxFaults": 1},
    "design, earlier text": dict(EARLIER, Replacements=1, Limit=5),
}

FAIL = {
    # Planted faults: name of the fault -> (settings, property that must notice)
    "sent_before_flush": ({}, "Remembered"),
    "open_call_sent_again": ({}, "SentOnce"),
    "count_in_memory": (dict(ONE, Replacements=1, Limit=5), "CallsBounded"),
    "late_reply_counts": ({}, "OnlyCurrent"),
    "late_reply_returns": ({}, "DecisionsStay"),
    "second_answer_counts": (dict(ONE, Conflicts="TRUE"), "OneAnswer"),
    "answered_is_replaced": ({}, "OnlyCurrent"),
    "answered_is_given_up": ({}, "OnlyCurrent"),
    "given_up_is_replaced": ({}, "DecisionsStay"),
    "damaged_reply_counts": ({}, "CountsAreRight"),
    "answer_not_counted": ({}, "CountsAreRight"),
    "given_up_counts": ({}, "OnlyCurrent"),
    "open_without_flush": ({}, "ActsOnDurable"),
    "open_flushes_only": ({}, "ActsOnDurable"),
    "reply_not_flushed": ({}, "ReplyKept"),
    "reply_flushed_again": ({}, "ReplyKept"),
    "late_reply_refused": ({}, "CanSettle"),
    "conflict_takes_lower": (LIES, "ConflictCovers"),
    "replaced_is_free": ({}, "AccountCovers"),
    "rest_not_covered": ({}, "FirstCallsCovered"),
    "refusal_stays_charged": (dict(Refusals="TRUE"), "SettledExact"),
    "limit_not_checked_again": (OPEN, "StartsCovered"),
    "rest_not_checked_again": (OPEN, "StartsCovered"),
    "sent_for_closed_duty": ({}, "StartsCovered"),
    "counts_after_end": ({}, "DecisionsStay"),
    "end_is_forgotten": (dict(Replacements=1, Limit=7, Usages="{1}"), "DecisionsStay"),
    "failed_not_covered": (dict(Replacements=1, Limit=5), "StartsCovered"),
    "damaged_reply_waits": (dict(ONE, Conflicts="TRUE", Usages="{1}"), "CanSettle"),
    "last_stays_open": ({}, "NoneSpentOpen"),
    "lost_stays_open": ({}, "NoneSpentOpen"),
    "sibling_stays_open": (dict(Replacements=1, Limit=7), "NoneSpentOpen"),
    "sibling_overlooked": (dict(Replacements=1, Limit=7), "NothingOverlooked"),
    "late_reply_dropped": ({}, "SettleRecords"),
    "late_reply_gives_up": ({}, "GivesUpOnlyThat"),
    "given_up_too_early": ({}, "GivesUpOnlyThat"),
    "give_up_closes_all": ({}, "GivesUpOnlyThat"),
    "saved_reply_overlooked": ({}, "NothingOverlooked"),
}

# Without these assumptions the money bound is not true, for the correct design.
ASSUMED = {
    "no ceiling enforced by the host": (dict(Usages="{1, 3}"), "MoneyBounded"),
    "a receipt lies about the usage": (
        dict(duties=1, Replacements=1, Limit=3, Conflicts="TRUE", MaxFaults=0), "MoneyBounded"),
}

# Interesting histories exist, so the passes above are not empty.
REACHED = {
    "NeverReplacementCounts": {},
    "NeverLateSettled": {},
    "NeverAllCalls": dict(Replacements=1, Limit=5),
    "NeverComplete": dict(Replacements=1, Limit=5),
    "NeverDamagedThenSound": dict(ONE, Conflicts="TRUE"),
    "NeverRevived": dict(
        EARLIER, Replacements=1, Usages="{1}", Conflicts="TRUE", Limit=7, MaxFaults=0),
    "NeverRefusedReplaced": dict(ONE, Refusals="TRUE"),
}


def config(settings, only):
    s = {**BASE, **settings}
    duties = ", ".join(f"d{i + 1}" for i in range(s["duties"]))
    drop = s.get("drop", ())
    lines = ["SPECIFICATION Spec", "SYMMETRY Perms", "CHECK_DEADLOCK FALSE", "CONSTANTS"]
    lines += [f" d{i + 1} = d{i + 1}" for i in range(s["duties"])]
    lines.append(f" Duties = {{{duties}}}")
    for key in "Replacements Reserve Limit Usages Refusals Conflicts MaxFaults ClosesSpent".split():
        lines.append(f" {key} = {s[key]}")
    lines.append(f' Wrong = "{s["Wrong"]}"')
    invariants = [n for n in INVARIANTS if n not in drop]
    properties = PROPERTIES
    if only:
        step = only in PROPERTIES + STEP_PROBES
        invariants, properties = ([], [only]) if step else ([only], [])
    lines += [f"INVARIANT {n}" for n in invariants]
    lines += [f"PROPERTY {n}" for n in properties]
    return "\n".join(lines) + "\n"


def tlc(jar, settings, only=None):
    with tempfile.TemporaryDirectory() as tmp:
        cfg = Path(tmp) / "Calls.cfg"
        cfg.write_text(config(settings, only))
        shutil.copy(MODEL, tmp)
        run = subprocess.run(
            ["java", "-XX:+UseParallelGC", "-Xmx8g", "-jar", str(jar), "-workers", "auto",
             "-metadir", tmp, "-config", cfg.name, "Calls.tla"],
            capture_output=True, text=True, cwd=tmp)
    out = run.stdout
    states = re.findall(r"([\d,]+) distinct states found", out)
    depth = re.search(r"depth of the complete state graph search is (\d+)", out)
    hit = re.search(r"(?:Invariant|Action property) (\w+) is violated", out)
    if hit:
        found = hit[1]
    elif run.returncode == 0 and "No error has been found" in out:
        found = None
    else:
        sys.exit(f"TLC did not finish:\n{out[-3000:]}{run.stderr[-2000:]}")
    steps = len(re.findall(r"^State \d+:", out, re.M))
    return found, (states or ["?"])[-1], depth[1] if depth else None, steps


def main():
    args = argparse.ArgumentParser()
    args.add_argument("jar", type=Path)
    args.add_argument("--only", default="", help="part of a name, such as design or _")
    args = args.parse_args()
    if hashlib.sha256(args.jar.read_bytes()).hexdigest() != JAR:
        sys.exit("not the pinned tla2tools.jar v1.7.4")
    jobs = [(n, s, None, None) for n, s in PASS.items()]
    # A planted fault is checked only against the property that must notice it.
    jobs += [(n, dict(s, Wrong=n), p, p) for n, (s, p) in FAIL.items()]
    jobs += [(n, s, p, p) for n, (s, p) in ASSUMED.items()]
    jobs += [(n, s, n, n) for n, s in REACHED.items()]
    noticed = {p for _, p in FAIL.values()} | {p for _, p in ASSUMED.values()}
    missing = set(INVARIANTS + PROPERTIES) - noticed
    if missing:
        sys.exit(f"no planted fault for {sorted(missing)}")
    bad = ran = 0
    for name, settings, want, only in jobs:
        if args.only not in name:
            continue
        ran += 1
        found, states, depth, steps = tlc(args.jar, settings, only)
        good = found == want
        bad += not good
        what = f"{found} violated in {steps} states" if found else f"holds, depth {depth}"
        if settings.get("drop") and not only:
            what += f", without {' '.join(settings['drop'])}"
        print(f"{'ok ' if good else 'BAD'} {name}: {what}, {states} distinct states", flush=True)
    if not ran:
        sys.exit("nothing matched --only")
    print(f"{ran - bad} of {ran} as expected")
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
