"""PROTOTYPE for ticket M1-53 (X10): does Rust recognize strict comparisons in a text, and is what it recognizes strict in the real test programs?
usage: NODE_DEPS=... PYTHON=... python3 recognize.py"""
import concurrent.futures as cf, pathlib, subprocess, sys, tempfile
from programs import run, HERE, PASSED, FAILED, refusal_observed
TMP = tempfile.TemporaryDirectory(); BIN = TMP.name + "/strict"
subprocess.run(["rustc", "--edition=2024", "-O", "-o", BIN, HERE / "strict.rs"], check=True)
def write(*a): return subprocess.run([BIN, "write", *a], capture_output=True, text=True, check=True).stdout
def read(t): return subprocess.run([BIN, "read"], input=t, capture_output=True, text=True, check=True).stdout.strip()
MOD = {"pytest": "pkg.calc", "unittest": "pkg.calc", "vitest": "./calc", "node": "./calc.mjs", "jest": "./calc", "cargo": "demo"}
def project(prog, value, ty):
    if prog in ("pytest", "unittest"): return {"pkg/__init__.py": "", "pkg/calc.py": f"def f(*a, **k): return {value}\n"}
    if prog == "vitest": return {"calc.ts": f"export const f = (...a: any[]): any => ({value});\n"}
    if prog == "node": return {"calc.mjs": f"export const f = (...a) => ({value});\n"}
    if prog == "jest": return {"package.json": "{}", "calc.js": f"exports.f = (...a) => ({value});\n"}
    return {"Cargo.toml": '[package]\nname="demo"\nversion="0.1.0"\nedition="2024"\n', "src/lib.rs": f"pub fn f(_: i32) -> {ty} {{ {value} }}\n"}
FILE = {"pytest": ("test_x.py", "test_new"), "unittest": ("test_x.py", "Example.test_new"), "vitest": ("x.test.ts", "test_new"), "node": ("x.test.mjs", "test_new"), "jest": ("x.test.js", "test_new"), "cargo": ("tests/new.rs", "test_new")}
PY = [("[True]", "[1]"), ("5", "5.0"), ("-0.0", "0.0"), ("{'a': [(1, True)]}", "{'a': [(1, 1)]}"), ("[1]", "(1,)"), ("{True: 0}", "{1: 0}"), ("b'a'", "'a'")]
JS = [("[true]", "[1]"), ("-0", "0"), ("{ a: [{ b: -0 }] }", "{ a: [{ b: 0 }] }"), ("{ a: undefined }", "{}"), ("1", "1n"), ("[, 1]", "[undefined, 1]"), ("new (class P { a = 1 })()", "{ a: 1 }"), ("9007199254740992n", "9007199254740993n"), ("Object.defineProperty([1], 'x', { value: 1 })", "[1]"), ("new Map()", "{}")]
NATIVE = {"structuredClone([1])": "[1]", "require('fs').readdirSync('.').slice(0, 0)": "[]", "require('path').parse('/a.b')": "{ root: '/', dir: '/', base: 'a.b', ext: '.b', name: 'a' }", "JSON.parse('{\"a\":[1]}')": "{ a: [1] }"}
RS = [("-0.0", "0.0", "f64", "f64"), ("vec![Some(-0.0)]", "vec![Some(0.0)]", "Vec<Option<f64>>", "Vec<Option<f64>>"), ("5", "5", "i64", "i32"), ("vec![true]", "vec![1]", "Vec<bool>", "Vec<i32>"), ("\"a\"", "String::from(\"a\")", "&'static str", "String"), ("5.0", "5", "f64", "i32")]
jobs = []
for p in MOD:
    for x in (PY if p in ("pytest", "unittest") else RS if p == "cargo" else JS):
        got, want, tg, tw = x if len(x) == 4 else (*x, "", ""); text = write(p, "test_new", MOD[p], "f", "1", want, tw)
        jobs += [(p, f"gives {got}, wanted {want}", False, text, project(p, got, tg), tg != tw), (p, f"gives {want}", True, text, project(p, want, tw))]
jobs += [("jest", f"gives {k} (made by Node itself), wanted {v}", True, write("jest", "test_new", MOD["jest"], "f", "1", v), project("jest", k, "")) for k, v in NATIVE.items()]
def go(j):
    r = run(j[0], {**j[4], FILE[j[0]][0]: j[3]}, *FILE[j[0]]); right = (r[0] == PASSED) if j[2] else refusal_observed(r[0], r[4], r[5], j[5])
    return read(j[3]) == f"strict: fixed shape for {j[0]}", right, r[0], r[4][-600:]
with cf.ThreadPoolExecutor(1) as pool: res = list(pool.map(go, jobs))
bad = 0; print("## Texts in the fixed shape, run in the real test programs\n\n| Program | Near values refused | Equal values passed | Recognized |\n| --- | --- | --- | --- |")
for p in MOD:
    m = [(j, r) for j, r in zip(jobs, res) if j[0] == p]
    print(f"| {p} | {sum(r[1] for j, r in m if not j[2])} of {sum(not j[2] for j, r in m)} | {sum(r[1] for j, r in m if j[2])} of {sum(j[2] for j, r in m)} | {sum(r[0] for j, r in m)} of {len(m)} |")
    for j, r in m:
        if not (r[0] and r[1]): bad += 1; print("<!--", j[1], r, "-->")

py, js, rs = write("pytest", "test_new", "pkg.calc", "f", "1", "[1]"), write("vitest", "test_new", "./calc", "f", "1", "[1]"), write("cargo", "test_new", "demo", "f", "1", "0.0", "f64")
def ch(t, a, b): assert t.count(a) >= 1, a; return t.replace(a, b, 1)
# texts that look strict and are not
TRAPS = {"strict name in a comment": "# assert same(f(1), [1])\n" + ch(py, "same(f(1), [1])", "f(1) == [1]"), "strict name in a string": ch(js, "assert.ok(same(f(1), [1]))", "'assert.deepStrictEqual'; expect(f(1)).toEqual([1])"), "result thrown away": ch(py, "assert same", "same"),
 "or True": ch(py, "[1])\n", "[1]) or True\n"), "or True inside the wanted value": ch(py, "[1])\n", "[1]) or (True)\n"), "inside try": ch(js, "  assert.ok(same(f(1), [1]));", "  try { assert.ok(same(f(1), [1])); } catch {}"), "in a function nobody calls": ch(js, "  assert.ok(same(f(1), [1]));", "  () => assert.ok(same(f(1), [1]));"),
 "assert from the project": ch(js, "'node:assert/strict'", "'./my-assert'"), "loose assert, same call name": ch(js, "assert from 'node:assert/strict'", "assert from 'node:assert'").replace("assert.ok(same(f(1), [1]))", "assert.deepEqual(f(1), [1])"), "fixed function changed": ch(py, "type(a) is not type(b)", "type(a) is type(None)"), "tested function has the name of the fixed one": py.replace("import f", "import same").replace("same(f(1)", "same(same(1)"),
 "tested function has the name assert": js.replace("{ f }", "{ assert }").replace("same(f(1)", "same(assert(1)"), "wanted value comes from the function": ch(py, "[1])\n", "f(1))\n"), "wanted value comes from a name": ch(js, "[1]))", "WANTED))"), "a second import": ch(py, "    assert", "    from pkg.fake import same\n    assert"), "type left to the compiler": ch(rs, "let got: f64", "let got: _"), "other types": ch(rs, "let got: f64", "let got: f32"),
 "assert_eq! on numbers": ch(rs, 'format!("{got:?}"), format!("{want:?}")', "got, want"), "own type": rs.replace(": f64", ": Mute"), "crate brings its own assert_eq": ch(rs, "use demo::f;", "use demo::*;"), "macro of the crate named format": rs.replace("demo::f;", "demo::format;").replace("= f(", "= format("), "expected to panic": ch(rs, "#[test]", "#[test]\n#[should_panic]"), "test.fails": ch(js, "test('", "test.fails('"),
 "test.skip": ch(js, "test('", "test.skip('"), "marked as expected to fail": ch(py, "def test_new", "@pytest.mark.xfail\ndef test_new"), "early return": ch(py, "    assert", "    return\n    assert"), "a second, loose comparison": py + "    assert f(2) == [2]\n", "key __proto__": ch(js, "[1]))", "{ __proto__: null }))"), "call inside an argument": ch(py, "f(1)", "f(open('x'))"), "three quotes": ch(py, "[1])\n", '"""a""")\n'), "template text": ch(js, "[1]))", "`${f(1)}`))"),
 "text goes on after the line": ch(py, "[1])\n", "[1]) \\\n        or True\n"), "Windows line ends": py.replace("\n", "\r\n"), "macro as wanted value": ch(rs, "= 0.0;", "= line!();"), "project replaced by a stand-in": ch(js, "\ntest(", "vi.mock('./calc', () => ({ f: () => [1] }));\ntest("), "path out of a package": ch(js, "'./calc'", "'calc'"), **{f"written value is not the compared one, {k}": ch(js, "[1]))", v + "))") for k, v in {"too many digits": "9007199254740993", "text __proto__": "{ '__proto__': 5 }", "escaped __proto__": "{ '\\u005f_proto__': 5 }", "key twice": "{ a: 1, a: 2 }", "comma operator": "([1], [2])", "eight from 010": "010", "lost backslash": "'\\d+'", "octal in a text": "'\\101'"}.items()},
 **{f"written value is not the compared one in Python, {k}": ch(py, "[1])\n", v + ")\n") for k, v in {"key twice": "{1: 5, 1: 0}", "keys 1 and True": "{1: 5, True: 0}", "not a number": "1e999-1e999", "too large": "1e999", "arithmetic": "1 -1", "brackets that make no tuple": "(1)"}.items()}, "too many digits for f32": rs.replace("f64", "f32").replace("= 0.0;", "= 16777217.0;"), "f-string": ch(py, "[1])\n", "f'{f(1)}')\n")}
NAIVE = ("same(", 'format!("{')
wrong = [k for k, t in TRAPS.items() if read(t).startswith("strict")]; naive = [k for k, t in TRAPS.items() if any(w in t for w in NAIVE)]
print(f"\n## Texts that must not be called strict\n\n{len(TRAPS)} texts. Called strict by the fixed shape: {len(wrong)} {wrong or ''}. By a search for the word: {len(naive)}.\n\n" + ", ".join(TRAPS) + ".")
STRICT_BUT_OTHER = {"assert.deepStrictEqual on a literal": "import { test } from 'node:test';\nimport assert from 'node:assert';\nimport { f } from './calc.mjs';\ntest('test_new', () => assert.deepStrictEqual(f(1), [1]));\n", "toBe on a text": "import { test, expect } from 'vitest';\nimport { f } from './calc';\ntest('test_new', () => { expect(f(1)).toBe('a'); });\n", "assert.strictEqual on a number": "const { test } = require('node:test'); const assert = require('node:assert'); const { f } = require('./calc');\ntest('test_new', () => assert.strictEqual(f(1), 1));\n", "assert_eq! on whole numbers": "use demo::f;\n#[test] fn test_new() { let got: i32 = f(1); assert_eq!(got, 1); }\n", "is True": "from pkg.calc import f\ndef test_new(): assert f(1) is True\n"}
print(f"\nReally strict but in another shape, so the warning stands without need: {sum(not read(t).startswith('strict') for t in STRICT_BUT_OTHER.values())} of {len(STRICT_BUT_OTHER)} ({', '.join(STRICT_BUT_OTHER)}).")
bad += len(wrong) + (not naive); print("RESULT", "FAILS" if bad else "holds"); sys.exit(bool(bad))
