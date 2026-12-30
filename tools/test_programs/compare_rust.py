"""PROTOTYPE for ticket M1-53 (X10): which comparisons of Rust keep nearly equal values apart. A pair that does not compile is kept apart by the compiler. usage: python3 compare_rust.py"""
import json
import concurrent.futures as cf, pathlib, subprocess, sys, tempfile
HEAD = """#![allow(unused, invalid_nan_comparisons)] use std::collections::*; use std::borrow::Cow; use std::rc::Rc;
#[derive(Debug, Clone)] struct Loose(i32); impl PartialEq for Loose { fn eq(&self, _: &Self) -> bool { true } }
#[derive(Clone, PartialEq)] struct Mute(i32); impl std::fmt::Debug for Mute { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("Mute") } }
"""
# pair: value that the function gives, wanted value, type written in the strict form (that of the wanted value)
PAIRS = {"0.0 and -0.0": ("-0.0f64", "0.0f64", "f64"), "0.3 and 0.1 + 0.2": ("0.1f64 + 0.2", "0.3f64", "f64"), "true and 1": ("true", "1i32", "i32"), "5.0 and 5": ("5.0f64", "5i32", "i32"), "i64 and i32": ("5i64", "5i32", "i32"),
 "i64 and a number without type": ("5i64", "5", "i32"), "String and &str": ("String::from(\"a\")", "\"a\"", "&'static str"), "borrowed and owned text (Cow)": ("Cow::Borrowed(\"a\")", "String::from(\"a\")", "String"), "None and Some(())": ("None", "Some(())", "Option<()>"),
 "own equality that is always true": ("Loose(1)", "Loose(2)", "Loose"), "own Debug that hides the value": ("Mute(1)", "Mute(2)", "Mute"), "[1, 2] and [2, 1]": ("vec![1, 2]", "vec![2, 1]", "Vec<i32>"), "'a' and \"a\"": ("'a'", "\"a\"", "&'static str")}
OUTER = {"itself": ("{}", "{}"), "in a Vec": ("vec![{}]", "Vec<{}>"), "deep": ("Some((0u8, vec![Ok::<_, u8>({})]))", "Option<(u8, Vec<Result<{}, u8>>)>")}
SHAPE = {"Vec and array": ("vec![1i32]", "[1i32]", "[i32; 1]"), "Vec and slice": ("vec![1i32]", "&[1i32][..]", "&'static [i32]"), "Rc and Rc": ("Rc::new(-0.0f64)", "Rc::new(0.0f64)", "Rc<f64>"), "HashMap with -0.0": ("HashMap::from([(1, -0.0f64)])", "HashMap::from([(1, 0.0f64)])", "HashMap<i32, f64>")}
EQUAL = {"not a number": ("f64::NAN", "f64"), "text": ("String::from(\"é\\n\\\"\")", "String"), "floats": ("vec![0.1f64, -0.0, 1e300]", "Vec<f64>"), "map of 9": ("(0..9).map(|x| (x, x)).collect()", "HashMap<i32, i32>"), "sorted map": ("BTreeMap::from([(1, 2)])", "BTreeMap<i32, i32>")}
WAYS = {"assert_eq!(a, b)": "assert_eq!({a}, {b});", "assert!(a == b)": "assert!({a} == {b});", 'assert_eq! of both format!("{:?}")': 'assert_eq!(format!("{{:?}}", {a}), format!("{{:?}}", {b}));',
 'both bound to a written type, then assert_eq!': "let want: {t} = {b}; let got: {t} = {a}; assert_eq!(got, want);", 'both bound to a written type, then Debug compared (fixed shape)': 'let want: {t} = {b}; let got: {t} = {a}; assert_eq!(format!("{{got:?}}"), format!("{{want:?}}"));'}
def go(d, i, way, a, b, t):
    f = pathlib.Path(d, f"c{i}.rs"); body = WAYS[way].format(a=a, b=b, t=t)
    f.write_text(HEAD + "fn main() { " + body + " }\n")
    p = subprocess.run(["rustc", "--error-format=json", "--edition=2024", "-Cdebuginfo=0", "-o", f.with_suffix(""), f], capture_output=True, text=True)
    if p.returncode:
        try:
            reports = [json.loads(line) for line in p.stderr.splitlines()]
        except ValueError:
            raise RuntimeError(p.stderr)
        errors = [r for r in reports if r["level"] == "error"
                  and not r["message"].startswith("aborting due to")]
        def generated(span):
            while span.get("expansion"):
                span = span["expansion"]["span"]
            return span["file_name"] == str(f) and any(body in t["text"] for t in span["text"])
        def type_error(r):
            return ((r.get("code") or {}).get("code") in {"E0308", "E0277", "E0282"}
                    and any(span["is_primary"] and generated(span)
                            for span in r["spans"]))
        if p.returncode != 1 or not errors or not all(map(type_error, errors)):
            raise RuntimeError(p.stderr)
        return "refused by the compiler"
    run = subprocess.run([f.with_suffix("")], capture_output=True, text=True)
    if run.returncode == 0: return "accepted"
    if run.returncode == 101 and "panicked at" in run.stderr and "assertion" in run.stderr:
        return "refused"
    raise RuntimeError(f"unexpected exit {run.returncode}: {run.stderr}")
jobs = []
for w in WAYS:
    for p, (a, b, t) in PAIRS.items():
        for o, (v, ty) in OUTER.items(): jobs.append((w, p, o, v.replace("{}", a), v.replace("{}", b), ty.replace("{}", t)))
    for p, (a, b, t) in SHAPE.items(): jobs.append((w, p, "itself", a, b, t))
    for k, (a, t) in EQUAL.items(): jobs.append((w, k, "EQUAL", a if k != "map of 9" else "(0..9).map(|x| (x, x)).collect::<HashMap<i32, i32>>()", a if k != "map of 9" else "(0..9).map(|x| (x, x)).collect::<HashMap<i32, i32>>()", t))
with tempfile.TemporaryDirectory() as d, cf.ThreadPoolExecutor(1) as pool: got = list(pool.map(lambda x: go(d, x[0], *(x[1][0], *x[1][3:])), enumerate(jobs)))
print(f"## {subprocess.run(['rustc', '-V'], capture_output=True, text=True).stdout.strip()}\n\n{len(PAIRS) * 3 + len(SHAPE)} pairs with depth, {len(EQUAL)} equal values.\n\n| Way | Different values accepted | Which | Kept apart by the compiler | Equal values refused |\n| --- | --- | --- | --- | --- |")
res = {}
for w in WAYS:
    mine = [(j, g) for j, g in zip(jobs, got) if j[0] == w]; wrong = [j for j, g in mine if j[2] != "EQUAL" and g == "accepted"]; res[w] = {j[1] for j in wrong}
    print(f"| `{w}` | {len(wrong)} | {', '.join(dict.fromkeys(j[1] for j in wrong))} | {sum(g.endswith('compiler') and j[2] != 'EQUAL' for j, g in mine)} | {', '.join(j[1] + (' (does not compile)' if g.endswith('compiler') else '') for j, g in mine if j[2] == 'EQUAL' and g != 'accepted')} |")
fixed = list(WAYS)[-1]; good = res[fixed] == {"own Debug that hides the value"} and "0.0 and -0.0" in res["assert_eq!(a, b)"]
good = good and all(g == "accepted" for j, g in zip(jobs, got)
                    if j[0] == fixed and j[2] == "EQUAL" and j[1] != "map of 9")
print("\nRESULT", "holds" if good else "FAILS", "(the fixed shape accepts nothing but a type with its own Debug, which the shape does not allow)"); sys.exit(not good)
