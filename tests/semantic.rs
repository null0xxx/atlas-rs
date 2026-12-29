#![cfg(target_os = "linux")]
use atlas_kernel::semantic::{python_function, report};
use serde_json::Value;
use std::{fs, os::unix::fs::symlink};

#[test]
fn matrix() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let cases = [
        ("a.py", "def compute():\n    return 1\n"),
        ("a.rs", "pub fn compute() -> i32 { 1 }"),
        ("a.ts", "export const compute = (): number => 1;"),
        ("a.tsx", "function compute(){return <div/>}"),
        ("a.js", "const compute = () => 1;"),
        ("a.go", "package p\nfunc compute() int { return 1 }\n"),
        ("a.java", "class A { int compute() { return 1; } }"),
        ("a.php", "<?php function compute(){return 1;}"),
        ("a.cpp", "int compute(){return 1;}"),
    ];
    for (file, data) in cases {
        fs::write(root.join(file), data).unwrap()
    }
    let data = report(root, None).unwrap();
    assert_eq!(data, report(root, None).unwrap());
    let result: Value = serde_json::from_str(&data).unwrap();
    assert_eq!(
        result["units"].as_array().unwrap().len(),
        cases.len(),
        "{data}"
    );
    for (file, _) in cases {
        report(root, Some((file, "compute"))).unwrap_or_else(|e| panic!("{file}: {e}"));
    }
}
#[test]
fn anchor_respects_syntax_and_bytes() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("scripts")).unwrap();
    let extract = |s: &str| {
        fs::write(root.join("scripts/a.py"), s).unwrap();
        python_function(root, "a", "f")
    };
    let def = "def f(\n    x,\n):\n    return x";
    assert_eq!(
        extract(&format!(
            "# ქართული\n'''\ndef f():\n    pass\n'''\n{def}\n# end\n"
        ))
        .unwrap(),
        def
    );
    for s in [
        "def f():\n    pass\ndef f():\n    pass",
        "def g():\n    def f():\n        pass",
        "@wrap\ndef f():\n    pass",
        "async def f():\n    pass",
        "def f():\n    pass\nif (",
        "def f():\r\n    pass",
        "def f():\n    pass\nif flag:\n    def f():\n        pass",
        "def f():\n    pass\nf = other",
    ] {
        assert!(extract(s).is_err(), "{s}");
    }
}
#[test]
fn aliases_and_false_positives() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("m.py"), "def f():\n    return 1\nf()").unwrap();
    fs::write(
        root.join("test_m.py"),
        "from m import f as alias\nimport m as z\nalias()\nz.f()\nother.f()\n# f()\n'f()'",
    )
    .unwrap();
    let result: Value = serde_json::from_str(&report(root, Some(("m.py", "f"))).unwrap()).unwrap();
    let t = &result["units"][1];
    assert_eq!(t["test_candidate"], true);
    assert_eq!(t["calls"].as_array().unwrap().len(), 3);
    assert_eq!(t["calls"][0]["basis"], "import_spelling");
    assert_eq!(t["calls"][1]["basis"], "import_spelling");
    assert_eq!(t["calls"][2]["basis"], "name_only");
    fs::write(root.join("m.py"), "def f(): pass\ndef f(): pass").unwrap();
    assert!(report(root, Some(("m.py", "f"))).is_err());
}
#[test]
fn excluded_or_broken_input_never_runs() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("build.rs"), "fn main(){panic!()}").unwrap();
    fs::write(root.join("Cargo.toml"), "invalid TOML").unwrap();
    fs::write(root.join(".private.py"), "def secret(): pass").unwrap();
    fs::write(root.join("large.rs"), vec![b' '; 1048577]).unwrap();
    fs::write(root.join("bad.py"), "def f(:").unwrap();
    symlink(".private.py", root.join("link.py")).unwrap();
    let s = report(root, None).unwrap();
    assert!(!s.contains("secret"));
    let r: Value = serde_json::from_str(&s).unwrap();
    assert_eq!(r["partial"], true);
    assert_eq!(r["issues"].as_array().unwrap().len(), 3);
    assert_eq!(r["manifests"][0], "Cargo.toml");
    assert_eq!(r["languages"]["rust"], 1);
    assert!(report(root, Some(("bad.py", "f"))).is_err());
}

#[test]
fn graph_keeps_sites_stops_at_shadowing_and_bounds_cycles() {
    use atlas_kernel::semantic::affected;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("a.py"),"def save():\n    recur()\ndef recur():\n    save()\n    save()\ndef hidden(save):\n    save()\ndef replaced():\n    save=other\n    save()\n").unwrap();
    fs::write(
        root.join("b.py"),
        "from a import save as store\ndef run():\n    store()\n",
    )
    .unwrap();
    fs::write(
        root.join("test_c.py"),
        "from b import run\ndef test_run():\n    run()\n",
    )
    .unwrap();
    fs::write(
        root.join("other.py"),
        "def save():\n    pass\ndef noise():\n    save()\n",
    )
    .unwrap();
    let query = |depth| {
        serde_json::from_str::<Value>(&affected(root, "a.py", "save", depth).unwrap()).unwrap()
    };
    let short = query(1);
    assert_eq!(short["depth_limited"], true);
    assert_eq!(short["edges"].as_array().unwrap().len(), 3);
    let long = query(4);
    assert_eq!(long, query(4));
    assert_eq!(long["edges"].as_array().unwrap().len(), 5);
    let nodes = long["nodes"].as_object().unwrap();
    assert_eq!(nodes.len(), 4);
    assert!(
        nodes
            .values()
            .any(|s| s["distance"] == 2 && s["test_candidate"] == true)
    );
    assert_eq!(long["depth_limited"], false);
    assert!(affected(root, "a.py", "save", 5).is_err());
    fs::write(
        root.join("b.py"),
        "from a import save as store\nstore = other\ndef run():\n    store()\n",
    )
    .unwrap();
    let changed = query(4);
    assert_ne!(changed["tree"], long["tree"]);
    assert_eq!(changed["nodes"].as_object().unwrap().len(), 2);
}

#[test]
fn closure_uses_enclosing_binding_not_global_export() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("a.py");
    for (body, count) in [
        ("def outer(save):\n    def nested(): save()", 0),
        (
            "def outer():\n    def nested(): save()\n    save = other",
            0,
        ),
        ("def outer():\n    def nested(): save()", 1),
    ] {
        fs::write(&file, format!("def save(): pass\n{body}\n")).unwrap();
        let g: Value = serde_json::from_str(
            &atlas_kernel::semantic::affected(tmp.path(), "a.py", "save", 2).unwrap(),
        )
        .unwrap();
        assert_eq!(g["edges"].as_array().unwrap().len(), count);
    }
}
