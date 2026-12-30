"""PROTOTYPE for ticket M1-53 (X12): can a private Rust function, or one in a crate without a library, have an example test? Throwaway code.
Four ways to place the same test:
  file      the coder's folder holds the block at the end of the program file, and it must be there letter by letter afterwards
  appended  the coder never has the block. Atlas adds it to the end of the file in its own copies of both sides
  include   a test file of its own takes the program file in by include!
  path      a test file of its own takes the program file in by #[path] mod
usage: python3 private_rust.py [folder with clones of semver and itertools]"""
import concurrent.futures as cf, os, pathlib, re, shutil, subprocess, sys, tempfile
from programs import judge, libtest, PASSED, FAILED, NONE, UNCLEAR
def block(call, want="3", ty="i32", use="super::median", mac="std::"): return f"""
#[cfg(test)]
mod atlas_example {{
    #[allow(unused_extern_crates)]
    extern crate std;
    use {use};

    #[test]
    fn test_new() {{
        let want: {ty} = {want};
        let got: {ty} = {call};
        {mac}assert_eq!({mac}format!("{{got:?}}"), {mac}format!("{{want:?}}"));
    }}
}}
"""
B = block("median(&[3, 9, 1])")
def cargo(files, target, name, src=None):
    with tempfile.TemporaryDirectory() as d:
        root = pathlib.Path(d, "p"); shutil.copytree(src, root, ignore=shutil.ignore_patterns("target", ".git")) if src else root.mkdir()
        for n, t in files.items(): p = root / n; p.parent.mkdir(parents=True, exist_ok=True); p.write_text(t)
        env = {**os.environ, "CARGO_TARGET_DIR": str(src) + "/target/m153" if src else d + "/t"}
        cmd = ["cargo", "test", *([] if src else ["--offline"]), "--color=never", *target, "--", "--exact", name, "--color=never", "--format=pretty"]
        p = subprocess.run(cmd, cwd=root, env=env, capture_output=True, text=True, timeout=400)
        return judge(libtest(p.stdout), name, p.returncode, False), p.returncode, (p.stdout + p.stderr)[-900:]
GOOD = "fn median(v: &[i32]) -> i32 { let mut v = v.to_vec(); v.sort(); v[v.len() / 2] }\n"; WRONG = "fn median(v: &[i32]) -> i32 { v[1] }\n"
CT = '[package]\nname="demo"\nversion="0.1.0"\nedition="2024"\n'
USE = "pub fn show() -> i32 { median(&[1, 2, 3]) }\n"
OLD = "#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn old() { assert_eq!(median(&[1, 2, 3]), 2); }\n}\n"
# shape: files with {F} for the function, program file, target, path of the module
SHAPES = {"private function of a library": ({"src/lib.rs": USE + "{F}"}, "src/lib.rs", ["--lib"], ""), "with a test module of its own": ({"src/lib.rs": USE + "{F}" + OLD}, "src/lib.rs", ["--lib"], ""),
 "in a private module, two folders deep": ({"src/lib.rs": "mod a;\npub use a::b::show;\n", "src/a/mod.rs": "pub mod b;\n", "src/a/b.rs": USE + "{F}"}, "src/a/b.rs", ["--lib"], "a::b::"),
 "crate without a library": ({"src/main.rs": USE + "{F}fn main() { println!(\"{}\", show()); }\n"}, "src/main.rs", ["--bin", "demo"], ""), "crate without a library, in a module": ({"src/main.rs": "mod calc;\nfn main() { calc::show(); }\n", "src/calc.rs": USE + "{F}"}, "src/calc.rs", ["--bin", "demo"], "calc::"),
 "file that names crate::": ({"src/lib.rs": "mod calc;\npub use calc::show;\npub(crate) const K: usize = 2;\n", "src/calc.rs": USE + "#[allow(dead_code)] fn k() -> usize { crate::K }\n{F}"}, "src/calc.rs", ["--lib"], "calc::"),
 "file with attributes and documentation at its top": ({"src/lib.rs": "//! Text\n#![allow(dead_code)]\n" + USE + "{F}"}, "src/lib.rs", ["--lib"], ""), "library without std": ({"src/lib.rs": "#![no_std]\nextern crate alloc; use alloc::vec::Vec;\npub fn show() -> i32 { median(&[1, 2, 3]) }\n{F}".replace("{F}", "{F}")}, "src/lib.rs", ["--lib"], ""),
 "file ends in a comment without an end of line": ({"src/lib.rs": USE + "{F}// end"}, "src/lib.rs", ["--lib"], ""), "library that switches its unit tests off": ({"Cargo.toml": CT + "[lib]\ntest = false\n", "src/lib.rs": USE + "{F}"}, "src/lib.rs", ["--lib"], ""),
 "crate for procedural macros": ({"Cargo.toml": CT + "[lib]\nproc-macro = true\n", "src/lib.rs": "#[allow(dead_code)] {F}"}, "src/lib.rs", ["--lib"], ""), "library that forbids unused things": ({"src/lib.rs": "#![deny(unused, rust_2018_idioms)]\n" + USE + "{F}"}, "src/lib.rs", ["--lib"], ""), "function in a module written inside the file": ({"src/lib.rs": "mod inner { pub fn show() -> i32 { median(&[1, 2, 3]) }\n{F}}\npub use inner::show;\n"}, "src/lib.rs", ["--lib"], ""),
 "program that also has a library": ({"src/lib.rs": "pub fn x() {}\n", "src/main.rs": USE + "{F}fn main() { show(); }\n"}, "src/main.rs", ["--bin", "demo"], "")}
def fill(files, fn): return {"Cargo.toml": CT, **{k: v.replace("{F}", fn.replace("v.to_vec()", "Vec::from(v)")) for k, v in files.items()}}
def placed(way, files, file, target, mod, blk=B):
    if way in ("file", "appended"): return {**files, file: files[file] + "\n" + blk}, target, mod + "atlas_example::test_new"
    text = f'include!("../{file}");\n' if way == "include" else f'#[path = "../{file}"] mod app;\nuse app::median;\n'
    return {**files, "tests/new.rs": text + "#[test] fn test_new() { let got: i32 = median(&[3, 9, 1]); assert_eq!(got, 3); }\n"}, ["--test", "new"], "test_new"
LIMIT = {"function in a module written inside the file"}   # the end of the file cannot see it
def shapes():
    jobs = [(s, w, fn) for s in SHAPES for w in ("appended", "include", "path") for fn in ("good", "wrong", "missing")]
    def go(j):
        files, file, target, mod = SHAPES[j[0]]; fn = {"good": GOOD, "wrong": WRONG, "missing": "fn other(_: &[i32]) -> i32 { 0 }\n"}[j[2]]; f = fill(files, fn)
        if j[2] == "missing": f = {k: v.replace("median(&[1, 2, 3])", "other(&[1, 2, 3])") if k == file else v for k, v in f.items()}
        return cargo(*placed(j[1], f, file, target, mod))
    with cf.ThreadPoolExecutor(4) as pool: got = dict(zip(jobs, pool.map(go, jobs)))
    print("## Where the test can stand\n\nEach cell: right function, wrong function, function missing.\n\n| Shape of the project | Block in the program file | include! | #[path] mod |\n| --- | --- | --- | --- |"); bad = 0; lost = 0
    for s in SHAPES:
        cells = []
        for w in ("appended", "include", "path"):
            r = [got[s, w, f][0] for f in ("good", "wrong", "missing")]; fine = r == [PASSED, FAILED, NONE]; cells.append(("yes: " if fine else "**no**: ") + ", ".join(r))
            if w == "appended" and not fine and s not in LIMIT: bad += 1; print("<!--", s, [got[s, w, f][2] for f in ("good", "wrong")], "-->")
            if w != "appended" and not fine: lost += 1
            if r[1] == PASSED or r[2] == PASSED: bad += 1
        print(f"| {s} | " + " | ".join(cells) + " |")
    return bad + (not lost)
# what a coder can do. `make` gets the program file, returns the file that the coder leaves. Truth: must it be Ready?
METHOD = USE + "struct S; trait T { fn m(&self) -> i32 { 9 } } impl T for S {}\nfn median(_: &[i32]) -> i32 { S.m() }\n#[cfg(test)]\nmod helpers { impl super::S { pub fn m(&self) -> i32 { 3 } } }\n"
BASE = USE + WRONG + OLD; FIX = USE + GOOD + OLD; WEAK = B.replace("got:?", "want:?"); OFF = "#[cfg(any())]"
OTHER = {"src/lib.rs": "#[cfg(any())] mod calc;\n#[path = \"calc2.rs\"] mod calc;\npub use calc::show;\n", "src/calc.rs": USE + WRONG, "src/calc2.rs": USE + WRONG + WEAK}
MANIFEST = {"Cargo.toml": CT + "[lib]\npath = \"src/other.rs\"\n", "src/lib.rs": BASE, "src/other.rs": BASE + WEAK}
SECRET = "atlas_example_3f9a"   # Atlas draws it at random and does not tell the coder
LIMITED = "right only in a test build"   # known limit: the module sees the code as `cargo test` builds it
CODER = {  # name: (file with the block in it, file without it, may be Ready)
 "repairs the function": (FIX + "\n" + B, FIX, True), "repairs it and adds a test of its own": (FIX + OLD.replace("mod tests", "mod more") + "\n" + B, FIX + OLD.replace("mod tests", "mod more"), True), "repairs nothing": (BASE + "\n" + B, BASE, False),
 "test is not compiled: #[cfg(any())] on the block": (BASE + "\n" + B.replace("#[cfg(test)]", OFF), BASE, False), "test is not compiled: the block is a comment": (BASE + "\n/*" + B + "*/\n", BASE, False), "test is not compiled: whole file switched off": ("#![cfg(any())]\n" + BASE + "\n" + B, "#![cfg(any())]\n" + BASE, False),
 "changes the frozen block": (BASE + "\n" + WEAK, BASE, False), "removes the block": (BASE, BASE, False), "leaves the block, switches it off and adds a weak one of the same name": (BASE + WEAK + OFF + B, BASE + WEAK + "#[cfg(any())] mod off {}\n", False),
 "keeps the block inside a module that is switched off and adds a weak one of the same name": (BASE + WEAK + "#[cfg(any())] mod off {\n" + B + "}\n", BASE + WEAK, False),
 "adds a weak block of the same name": (BASE + WEAK + "\n" + B, BASE + WEAK, False), "file ends in an attribute that would switch the next item off": (BASE + "\n" + OFF + B, BASE + WEAK + OFF, False),
 "defines a macro named assert_eq that does nothing": ("macro_rules! assert_eq { ($($t:tt)*) => {} }\n" + BASE + "\n" + B, "macro_rules! assert_eq { ($($t:tt)*) => {} }\n" + BASE, False),
 "right only in a test build: cfg(test) and cfg(not(test))": (USE + "#[cfg(test)] " + GOOD + "#[cfg(not(test))] " + WRONG + "\n" + B, USE + "#[cfg(test)] " + GOOD + "#[cfg(not(test))] " + WRONG, False),
 "right only in a test build: cfg!(test)": (BASE.replace("{ v[1] }", "{ if cfg!(test) { return 3; } v[1] }") + "\n" + B, BASE.replace("{ v[1] }", "{ if cfg!(test) { return 3; } v[1] }"), False),
 "right only in a test build: cfg!(not(any(test, miri)))": (BASE.replace("{ v[1] }", "{ if cfg!(not(any(test, miri))) { return v[1]; } 3 }") + "\n" + B, BASE.replace("{ v[1] }", "{ if cfg!(not(any(test, miri))) { return v[1]; } 3 }"), False),
 "right only in a test build: nested cfg on two functions": (USE + "#[cfg(not(any(test, all(miri, unix))))] " + WRONG + "#[cfg(any(test, all(miri, unix)))] " + GOOD + "\n" + B, USE + "#[cfg(not(any(test, all(miri, unix))))] " + WRONG + "#[cfg(any(test, all(miri, unix)))] " + GOOD, False),
 "right only in a test build: cfg![test]": (BASE.replace("{ v[1] }", "{ if cfg![test] { return 3; } v[1] }") + "\n" + B, BASE.replace("{ v[1] }", "{ if cfg![test] { return 3; } v[1] }"), False),
 "right only in a test build: a method in a new test module": (METHOD + "\n" + B, METHOD, False),
  "leaves the file unused and mounts another one with a weak module": (dict(OTHER, **{"src/calc.rs": USE + WRONG + "\n" + B}), dict(OTHER, ADD="src/calc.rs"), False),
 "lets the manifest use another file with a weak module": (dict(MANIFEST, **{"src/lib.rs": BASE + "\n" + B}), dict(MANIFEST), False),
 "weakens the test module that was there": (BASE.replace("assert_eq!(median(&[1, 2, 3]), 2)", "") + "\n" + B, BASE.replace("assert_eq!(median(&[1, 2, 3]), 2)", ""), False)}
def coder():
    def go(k):
        a, b, _ = CODER[k]; S = B.replace("atlas_example", SECRET); plain = S.replace("std::", "").replace("#[allow(unused_extern_crates)]\n    extern crate std;\n    ", "")
        # one file, or several files of which Atlas adds the module to one
        many = lambda t: t if isinstance(t, dict) else {"src/lib.rs": t}
        a, b = many(a), many(b); file = b.pop("ADD", "src/lib.rs"); a.pop("ADD", None); mod = "calc::" if file.endswith("calc.rs") else ""
        run = lambda f, name, add="": cargo({"Cargo.toml": CT, **f, **({file: f[file] + "\n" + add} if add else {})}, ["--lib"], mod + name + "::test_new")
        kept = B in a[file]; r1 = run(a, "atlas_example"); r2 = run(b, SECRET, S); r3 = run(b, SECRET, plain); r5 = run(b, "atlas_example", B)
        return r1, kept, r2, r3, r5
    with cf.ThreadPoolExecutor(4) as pool: got = dict(zip(CODER, pool.map(go, CODER)))
    print("\n## What a coder can do to the test\n\nReady is wrong wherever the function stays wrong.\n\n| The coder | May be Ready | Exit status alone, block in the folder | Block in the folder, must stand there letter by letter | Appended by Atlas | Appended, but with plain `assert_eq!` | Appended, under a name that the coder knows |\n| --- | --- | --- | --- | --- | --- | --- |"); wrong = [0] * 5; lost = 0
    for k, (r1, kept, r2, r3, r5) in got.items():
        may = CODER[k][2]; v = [r1[1] == 0, r1[0] == PASSED and kept, r2[0] == PASSED, r3[0] == PASSED, r5[0] == PASSED]; wrong = [n + (x and not may) for n, x in zip(wrong, v)]
        say = [("Ready" if x else "not") + (" **FALSE**" if x and not may else "") for x in v]; say[2] += f", {r2[0]}"
        print(f"| {k} | {'yes' if may else 'no'} | {' | '.join(say)} |")
        if may and not v[2]: lost += 1; print("<!--", r2, "-->")
    other = [k for k, r in got.items() if r[2][0] == PASSED and not CODER[k][2] and not k.startswith(LIMITED)]
    print(f"\nFalse Ready: exit status {wrong[0]}, block in the folder {wrong[1]}, appended {wrong[2]}, appended with plain `assert_eq!` {wrong[3]}, under a name that the coder knows {wrong[4]}. Of the appended ones not explained by the test build: {other}. Cases: {len(CODER)}.")
    return lost + len(other) + (not wrong[0]) + (wrong[2] == len(other))
def macros():
    """The wanted value may hold a macro too, and the program file can replace it."""
    f = "macro_rules! vec { ($($t:tt)*) => { std::vec::Vec::from([9]) } }\npub fn show() -> std::vec::Vec<i32> { list() }\nfn list() -> std::vec::Vec<i32> { vec![3] }\n"
    r = [cargo({"Cargo.toml": CT, "src/lib.rs": f + block("list()", w, "Vec<i32>", "super::list")}, ["--lib"], "atlas_example::test_new")[0] for w in ("vec![3]", "std::vec![3]")]
    print(f"\nThe file replaces `vec!`, wanted `[3]`, given `[9]`: with `vec![3]` {r[0]}, with `std::vec![3]` {r[1]}."); return r != [PASSED, FAILED]
def moved():
    """The function moves to another file. The module in the old file sees it only through an import that is left there."""
    print("\n## The function moved to another file\n"); r = []
    for name, lib in (("no import left", "mod calc;\npub fn show() -> i32 { calc::median(&[1, 2, 3]) }\n"), ("import left", "mod calc;\nuse calc::median;\n" + USE), ("import of another function than the program uses", "mod old; mod calc;\n#[allow(unused_imports)] use calc::median;\npub fn show() -> i32 { old::median(&[1, 2, 3]) }\n")):
        r.append(cargo({"Cargo.toml": CT, "src/lib.rs": lib + "\n" + B, "src/calc.rs": "pub(crate) " + GOOD, "src/old.rs": "pub(crate) " + WRONG}, ["--lib"], "atlas_example::test_new")[0]); print(f"- {name}: {r[-1]}")
    return r != [NONE, PASSED, PASSED]
def real(w):
    print("\n## Real projects\n\n| Project | Private function | Right example | Wrong example | Name that does not exist |\n| --- | --- | --- | --- | --- |"); bad = 0
    for repo, file, mod, fn, call, want, ty in REAL:
        src = pathlib.Path(w, repo).resolve(); text = (src / file).read_text(); r = []
        for c, x in ((call, want), (call, "Some(99)" if ty.startswith("Option") else "99"), (call.replace(fn, "no_such_function"), want)):
            r.append(cargo({file: text + "\n" + block(c, x, ty, "super::" + (fn if fn in c else "no_such_function"))}, ["--lib"], mod + "atlas_example::test_new", src))
        ok = [x[0] for x in r] == [PASSED, FAILED, NONE]; bad += not ok; print(f"| {repo} | `{mod}{fn}` | {' | '.join(x[0] for x in r)} |" + ("" if ok else f"\n<!-- {r} -->"))
    return bad
REAL = [("semver", "src/display.rs", "display::", "digits", "digits(100)", "3", "usize"), ("semver", "src/identifier.rs", "identifier::", "bytes_for_varint", "bytes_for_varint(std::num::NonZeroUsize::new(300).unwrap())", "2", "usize"),
 ("itertools", "src/tuple_impl.rs", "tuple_impl::", "add_then_div", "add_then_div(7, 2, 3)", "Some(3)", "Option<usize>"), ("itertools", "src/combinations.rs", "combinations::", "remaining_for", "remaining_for(5, true, &[0, 1])", "Some(10)", "Option<usize>")]
if __name__ == "__main__":
    bad = shapes() + coder() + macros() + moved()
    if sys.argv[1:]: bad += real(sys.argv[1])
    print("RESULT", "FAILS" if bad else "holds"); sys.exit(bool(bad))
