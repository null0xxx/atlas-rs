"""PROTOTYPE for ticket M1-53 (X10): which comparisons of Node, Vitest and Jest keep nearly equal values apart. usage: NODE_DEPS=<folder with node_modules> python3 compare_js.py"""
import json, os, pathlib, subprocess, sys, tempfile
HERE = pathlib.Path(__file__).resolve().parent; DEPS = pathlib.Path(os.environ["NODE_DEPS"]).resolve()
SAVE = "require('node:fs').writeFileSync(process.env.OUT, JSON.stringify(R));"
LOOSE = "expect.addEqualityTesters([() => true]);\n"
def show(wrong):
    by = {}
    for p, d in wrong: by.setdefault(p, []).append(d)
    return ", ".join(p + (" (only " + ", ".join(d) + ")" if len(d) < 5 else "") for p, d in list(by.items())[:9]) + (" and more" if len(by) > 9 else "")
def go(kind, text, cmd):
    with tempfile.TemporaryDirectory(dir=DEPS) as d:
        d = pathlib.Path(d); f = d / kind; f.write_text(text); (d / "package.json").write_text("{}"); (d / "pairs.cjs").write_text((HERE / "pairs.cjs").read_text())
        p = subprocess.run([str(c) for c in cmd(d, f)], cwd=d, env={**os.environ, "OUT": str(d / "o.json"), "SAME_JS": str(HERE / "same.js.txt")}, capture_output=True, text=True)
        assert (d / "o.json").exists(), p.stdout + p.stderr
        return json.load(open(d / "o.json"))
def vitest(pre=""): return go("x.test.ts", "import { test, expect, assert } from 'vitest'; import { createRequire } from 'node:module'; const require = createRequire(import.meta.url); const p = require('./pairs.cjs');\n" + pre + "test('x', () => { const R = p.measure({ ...p.expect(expect, { 'assert.deepEqual (chai)': (a, b) => assert.deepEqual(a, b), 'assert.strictEqual (chai)': (a, b) => assert.strictEqual(a, b) }), ...p.same, 'assert.deepStrictEqual of node:assert': p.node['assert.deepStrictEqual'] }); " + SAVE + " });", lambda d, f: [DEPS / "node_modules/.bin/vitest", "run", "--root", d])
def jest(pre=""): return go("x.test.js", "const p = require('./pairs.cjs');\n" + pre + "test('x', () => { const R = p.measure({ ...p.expect(expect), ...p.same, 'assert.deepStrictEqual of node:assert': p.node['assert.deepStrictEqual'] }); " + SAVE + " });", lambda d, f: [DEPS / "node_modules/.bin/jest", "--rootDir", d])
runs = {"node": go("x.cjs", "const p = require('./pairs.cjs'); const R = p.measure(p.node); " + SAVE, lambda d, f: ["node", f]), "Vitest": vitest(), "Jest": jest(), "Vitest, the project adds its own rule of equality": vitest(LOOSE), "Jest, the project adds its own rule of equality": jest(LOOSE)}
strict = {}
for prog, r in runs.items():
    print(f"\n## {prog}\n\n{r['cases']} pairs with depth.\n\n| Way | Different values accepted | First ones | Equal values refused |\n| --- | --- | --- | --- |")
    for w, x in r["out"].items():
        names = list(dict.fromkeys(p for p, d in x["wrong"])); strict[prog, w] = names
        print(f"| `{w}` | {len(x['wrong'])} | {show(x['wrong'])} | {', '.join(x['lost'])} |")
fixed = [v for (p, w), v in strict.items() if "fixed function" in w]
lost = [x["lost"] for r in runs.values() for w, x in r["out"].items() if "fixed function" in w]
print("\nThe fixed function refuses of the equal values:", lost)
good = len(fixed) == 5 and not any(fixed) and all(set(l) <= {"bytes"} for l in lost) and strict["Vitest", "toEqual"] and strict["node", "assert.deepEqual"]
print("RESULT", "holds" if good else "FAILS", "(the fixed function accepts no wrong pair in all three programs, and refuses only bytes)"); sys.exit(not good)
