"""PROTOTYPE for ticket M1-53 (X10): how one test is run alone and what the test program reports. Throwaway code, no part of Atlas.

Each planted case names by hand what decision E5 must see. Three readers look at every run:
  listener   our small listener inside the test program (for Rust: the text of libtest, whose counts must agree with its lines)
  own report the machine report that the program writes itself (JUnit or JSON)
  naive      the exit status alone. It is the planted fault: a program on which it is never wrong would prove nothing
usage: NODE_DEPS=<folder with node_modules> PYTHON=<python with the packages> python3 programs.py [program]"""
import concurrent.futures as cf, json, os, pathlib, re, signal, subprocess, sys, tempfile, xml.etree.ElementTree as ET
HERE = pathlib.Path(__file__).resolve().parent
DEPS = pathlib.Path(os.environ.get("NODE_DEPS", ".")).resolve(); PY = os.environ.get("PYTHON", sys.executable)
PASSED, FAILED, NONE, UNCLEAR, CRASH = "passed", "failed", "no result", "unclear", "pass and error"

def judge(events, name, code, cut, file=None):
    """E5 for one run. `name` is the name without parameters. Anything not known is unclear."""
    here = lambda e: not file or not e.get("file") or os.path.realpath(e["file"]) == os.path.realpath(file)
    mine = [e for e in events if e["kind"] == "test" and here(e) and e["part"] not in ("suite", "file") and e["name"] == name]
    tops = [e["id"] for e in mine]                # only node:test writes the parts of a test below its own path
    mine = [e for e in events if e in mine or e["kind"] == "test" and here(e) and e.get("tree") and any(e["id"].startswith(i + " > ") for i in tops)]
    if any(e["state"] in ("failed", "rerun") or e.get("repeats") and e["state"] == "passed" for e in mine): return FAILED
    outside = [e for e in events if e["kind"] == "outside" or e["kind"] == "test" and e not in mine and e["state"] == "failed"]
    if any(e["kind"] == "damaged" for e in events): return UNCLEAR
    if any(not here(e) and e["state"] not in ("skipped", "pending") for e in events if "state" in e): return UNCLEAR     # another file ran too, so the test did not run alone
    if any(e.get("again") for e in mine): return UNCLEAR
    whole = [e for e in mine if e["name"] == name and e["part"] not in ("setup", "teardown", "subtest")]
    if len({e["id"] for e in whole}) > 1 or len(whole) > 1: return UNCLEAR
    if not whole and any(e["part"] == "teardown" for e in mine): return UNCLEAR   # it ran to its end, and its result was lost
    # pytest reports phases only for selected tests, including a skip after side effects.
    if any(e.get("runner") == "pytest" and e not in mine for e in events): return UNCLEAR
    # A second executed call also defeats isolation when the target itself passed.
    if any(e["kind"] == "test" and e not in mine and e["part"] not in
           ("suite", "file", "setup", "teardown") and e["state"] not in ("skipped", "pending", "failed") for e in events):
        return UNCLEAR
    if not whole and all(e["state"] == "passed" for e in mine): return UNCLEAR if cut or any(e["state"] == "skipped" for e in outside) else NONE
    if len(whole) != 1 or any(e["state"] != "passed" for e in mine): return UNCLEAR
    if any(e["state"] == "failed" for e in outside) or (code != 0 and not cut): return CRASH
    return UNCLEAR if cut or outside or not any(e["kind"] == "end" for e in events) else PASSED

def libtest(text):
    """Text of `cargo test`. The counts of the summary must agree with the lines, because output of the test can tear a line apart."""
    word = {"ok": "passed", "FAILED": "failed", "ignored": "skipped"}; ev = []
    head = re.findall(r"^running (\d+) tests?$", text, re.M)
    lines = re.findall(r"^test (\S+)(?: - should panic)? \.\.\. (ok|FAILED|ignored)(?:, .*)?$", text, re.M)
    end = re.findall(r"^test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; \d+ measured; \d+ filtered out", text, re.M)
    for n, w in lines: ev.append(dict(kind="test", id=n, name=n, state=word[w], part="call"))
    count = [sum(w == k for _, w in lines) for k in ("ok", "FAILED", "ignored")]
    if end and (len(end) != 1 or len(head) != 1 or [int(x) for x in end[0]] != count or sum(count) != int(head[0])): ev.append(dict(kind="damaged"))
    if end: ev.append(dict(kind="end"))
    return ev

def junit(path):
    ev = []
    try: root = ET.parse(path).getroot()
    except (OSError, ET.ParseError): return ev     # the program ended before it had written its report
    for c in root.iter("testcase"):
        kids = {k.tag for k in c}; s = "failed" if kids & {"failure", "error"} else "skipped" if "skipped" in kids else "passed"
        ev.append(dict(kind="test", id=c.get("name"), name=(c.get("name") or "").split("[")[0], state=s, part="call"))
    return ev + [dict(kind="end")]
def jsonr(path):
    try: r = json.load(open(path))
    except (OSError, ValueError): return []
    ev = [dict(kind="end")]
    for f in r["testResults"]:
        if f["status"] == "failed" and not f["assertionResults"]: ev.append(dict(kind="outside", state="failed"))
        for a in f["assertionResults"]: ev.append(dict(kind="test", id=a["fullName"], name=a["fullName"], state=a["status"], part="call", repeats=(a.get("invocations") or 1) - 1))
    return ev
def verbose(text):
    ev = [dict(kind="end")]
    for n, i, s in re.findall(r"^(\w+) \(([\w.]+)\)(?:\n.*)? \.\.\. (.*)$", text, re.M):
        ev.append(dict(kind="test", id=i, name=i, part="call", state={"ok": "passed", "FAIL": "failed", "ERROR": "failed", "expected failure": "xfail", "unexpected success": "xpass"}.get(s, "skipped")))
    return ev

def js_pattern(name): return "^" + re.sub(r"([\\^$.*+?()[\]{}|/])", r"\\\1", name) + "$"
def node_isolation(root, env):
    # Probe the installed version directly. Never retry a failed test with another flag.
    for flag in ('--test-isolation=none', '--experimental-test-isolation=none'):
        probe = subprocess.run(['node', flag, '--version'], capture_output=True, timeout=10,
                               cwd=root, env=env)
        if probe.returncode == 0:
            return flag
    raise RuntimeError('Node supports neither test isolation option')


def command(prog, d, file, name, env=None):
    """How one test is run by file and name, with repeating switched off."""
    if prog == "pytest": return [PY, "-B", "-m", "pytest", "-p", "listen_pytest", f"--junitxml={d}/own", f"{file}::{name}"]
    if prog == "unittest": return [PY, "-B", HERE / "listen_unittest.py", file[:-3].replace("/", ".") + "." + name]
    if prog == "vitest": return [DEPS / "node_modules/.bin/vitest", "run", "--root", d, "--retry=0", f"--reporter={HERE}/listen_vitest.mjs", "--reporter=json", f"--outputFile={d}/own", "-t", js_pattern(name.replace(" >> ", " > ")), file]     # Vitest searches for this text inside every path, so the file needs a name that no other path contains
    if prog == "jest": return [DEPS / "node_modules/.bin/jest", "--ci", "--rootDir", d, f"--reporters={HERE}/listen_jest.cjs", "--json", f"--outputFile={d}/own", "--testNamePattern", js_pattern(name.replace(" >> ", " ")), "--runTestsByPath", file]
    # One fresh process per generated file. Node 24 on the measured host
    # otherwise reported only a file wrapper, even for a named passing test.
    if prog == "node": return ["node", "--test", node_isolation(d, env), f"--test-name-pattern={js_pattern(name.replace(" >> ", " "))}", f"--test-reporter={HERE}/listen_node.mjs", "--test-reporter-destination=stdout", "--test-reporter=junit", f"--test-reporter-destination={d}/own", file]
    return ["cargo", "test", "--offline", "--color=never", "--test", pathlib.Path(file).stem, "--", "--exact", name, "--color=never", "--format=pretty"]

def run(prog, files, file, name, limit=90, env={}, more=()):
    with tempfile.TemporaryDirectory(dir=DEPS if prog in ("vitest", "jest") else None) as d:
        root = pathlib.Path(d, "p"); root.mkdir(); out = pathlib.Path(d, "events")
        for n, t in files.items(): p = root / n; p.parent.mkdir(parents=True, exist_ok=True); p.write_text(t)
        e = {k: v for k, v in os.environ.items() if not k.startswith(("PYTHON", "PYTEST", "NODE_OPTIONS", "RUST_TEST", "VITEST"))}
        e |= dict(LISTEN_OUT=str(out), PYTHONPATH=str(HERE), CARGO_TARGET_DIR=d + "/target", CI="1") | env
        cmd = [str(c) for c in command(prog, root, file, name, e)] + list(more)
        with open(d + "/log", "w") as log:
            p = subprocess.Popen(cmd, cwd=root, env=e, stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, start_new_session=True); cut = False
        try: p.wait(limit)
        except subprocess.TimeoutExpired: cut = True
        try: os.killpg(p.pid, signal.SIGKILL)
        except ProcessLookupError: pass
        code = p.wait(); text = pathlib.Path(d, "log").read_text(); own = root / "own"
        if prog == "cargo": ev = libtest(text); second = ev
        else:
            ev = []
            if out.exists():
                with out.open(encoding='utf-8') as events:
                    ev = [json.loads(line) for line in events]
            for e in ev:
                if e.get("file"): e["file"] = str(root / e["file"])
            second = verbose(text) if prog == "unittest" else jsonr(own) if prog in ("vitest", "jest") else junit(own)
        full = file[:-3].replace("/", ".") + "." + name if prog == "unittest" else name.replace(" >> ", " > " if prog == "vitest" else " ")
        got = judge(ev, full, code, cut, root / file if prog != "cargo" else None)
        short = name.split("::")[-1] if prog == "pytest" else full.split(" ")[-1] if prog == "node" else full.replace(" > ", " ")
        return got, judge(second, short, code, cut), "failed" if code or cut else "passed", ev, text, code

from cases import CASES
if __name__ == "__main__":
    want = sys.argv[1:]; cases = [c for c in CASES if not want or c[0] in want]; bad = 0
    with cf.ThreadPoolExecutor(1) as pool: rows = list(pool.map(lambda c: run(c[0], *c[3:4], *c[4], **c[5]), cases))
    for prog in dict.fromkeys(c[0] for c in cases):
        print(f"\n## {prog}\n\n| Case | E5 must see | Listener | Own report | Exit status alone |\n| --- | --- | --- | --- | --- |"); naive = own = n = 0
        for c, r in zip(cases, rows):
            if c[0] != prog: continue
            n += 1; must = c[2]; miss = r[0] != must; bad += miss; own += r[1] != must; naive += r[2] != must
            print(f"| {c[1]} | {must} | {r[0]}{' **WRONG**' if miss else ''} | {r[1]}{' (other)' if r[1] != must else ''} | {r[2]}{' (other)' if r[2] != must else ''} |")
            if miss: print("<!--", r[3], r[5], r[4][-1500:], "-->")
        danger = sum(r[2] == "passed" and c[2] != PASSED for c, r in zip(cases, rows) if c[0] == prog)
        od = sum(r[1] == PASSED and c[2] != PASSED for c, r in zip(cases, rows) if c[0] == prog)
        print(f"\nCases: {n}. Own report differs: {own}, of these wrongly passed: {od}. Exit status wrongly passed: {danger}."); bad += not danger
    print("RESULT", "FAILS" if bad else "holds"); sys.exit(bool(bad))


def refusal_observed(state, log, code, type_mismatch):
    """Missing results do not demonstrate rejection of a nearby value."""
    if type_mismatch:
        return state == NONE and code == 101 and bool(re.search(
            r'error\[E0308\]: mismatched types\s+--> tests/new\.rs:\d+:\d+\s+(?:\|\s+)?\d+ \|\s+let got:', log))
    return state == FAILED and code > 0
