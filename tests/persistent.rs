#![cfg(target_os = "linux")]
use serde_json::Value;
use std::{fs, path::Path, process::Command};
fn cli(root: &Path, cache: &Path, kind: &str, extra: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_atlas-kernel"))
        .arg(kind)
        .arg(root)
        .arg(cache)
        .args(["a.py", "save", "3"])
        .args(extra)
        .output()
        .unwrap()
}
fn graph(root: &Path, cache: &Path) -> Value {
    let o = cli(root, cache, "graph", &[]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&o.stdout).unwrap()
}
#[test]
fn refresh_only_changed_facts_but_rebind_every_caller() {
    let dir = private_dir();
    let cache = private_dir();
    let r = dir.path();
    let c = cache.path();
    fs::write(r.join("a.py"), "def save(): pass").unwrap();
    fs::write(r.join("b.py"), "from a import save\ndef run(): save()").unwrap();
    let cold = graph(r, c);
    assert_eq!(cold["cache"]["parsed"], 2);
    let warm = graph(r, c);
    assert_eq!(warm["cache"]["reused"], 2);
    assert_eq!(cold["graph"], warm["graph"]);
    assert_eq!(warm["graph"]["edges"].as_array().unwrap().len(), 1);
    fs::rename(r.join("b.py"), r.join("c.py")).unwrap();
    let renamed = graph(r, c);
    assert_eq!(renamed["cache"]["reused"], 1);
    assert_eq!(renamed["graph"]["nodes"]["1"]["path"], "c.py");
    fs::write(r.join("c.py"), "def run(): pass").unwrap();
    let changed = graph(r, c);
    assert_eq!(changed["cache"]["parsed"], 1);
    assert_eq!(changed["graph"]["edges"], serde_json::json!([]));
    fs::remove_file(r.join("c.py")).unwrap();
    let deleted = graph(r, c);
    assert_eq!(deleted["cache"]["reused"], 1);
    assert_eq!(deleted["graph"], graph(r, private_dir().path())["graph"]);
}
fn private_dir() -> tempfile::TempDir {
    use std::os::unix::fs::PermissionsExt;
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}
#[test]
fn corruption_rebuilds_and_links_are_refused() {
    let root = private_dir();
    let cache = private_dir();
    let (r, c) = (root.path(), cache.path());
    fs::write(r.join("a.py"), "def save(): pass").unwrap();
    let cold = graph(r, c);
    let entry = c.join("atlas-facts-v1");
    fs::write(&entry, b"partial").unwrap();
    let repaired = graph(r, c);
    assert_eq!(repaired["cache"]["parsed"], 1);
    assert_eq!(cold["graph"], repaired["graph"]);
    fs::remove_file(&entry).unwrap();
    std::os::unix::fs::symlink(r.join("a.py"), entry).unwrap();
    assert!(!cli(r, c, "graph", &[]).status.success());
    assert!(!cli(r, r, "graph", &[]).status.success());
    assert_eq!(
        fs::read_to_string(r.join("a.py")).unwrap(),
        "def save(): pass"
    );
}
#[test]
fn focus_is_role_scoped_bounded_and_refuses_a_stale_snapshot() {
    use atlas_kernel::{
        agents::Role,
        context::{Memory, Policy},
    };
    let r = private_dir();
    let c = private_dir();
    fs::write(
        r.path().join("a.py"),
        "def save(): pass\ndef production(): save()",
    )
    .unwrap();
    fs::write(
        r.path().join("test_a.py"),
        "from a import save\ndef test_save(): save()",
    )
    .unwrap();
    assert!(!cli(r.path(), c.path(), "focus", &["30"]).status.success());
    let o = cli(r.path(), c.path(), "focus", &["750"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let result: Value = serde_json::from_slice(&o.stdout).unwrap();
    let policy: Policy = serde_json::from_value(result["policy"].clone()).unwrap();
    let mut memory = Memory::preview(r.path(), &policy).unwrap();
    let base = serde_json::json!({"goal":"keep me"});
    for (role, first) in [
        (Role::IntegrationCritic, "test_save"),
        (Role::EliteCoder, "production"),
    ] {
        let packet = memory.inspect(role, "", base.clone()).unwrap();
        assert!(packet.prompt.len() <= 750 + base.to_string().len());
        let data: Value = serde_json::from_str(&packet.prompt).unwrap();
        assert_eq!(data["goal"], "keep me");
        assert_eq!(data["semantic_context"]["target"]["name"], "save");
        assert_eq!(data["semantic_context"]["callers"][0]["name"], first);
    }
    assert!(memory.stats().extra_bytes > 0);
    fs::write(r.path().join("a.py"), "def save(): return 42").unwrap();
    assert!(Memory::preview(r.path(), &policy).is_err());
}
#[test]
fn concurrent_writers_and_rebinding_match_uncached_graph() {
    let r = private_dir();
    let c = private_dir();
    let (root, cache) = (r.path(), c.path());
    fs::write(root.join("a.py"), "def save(): pass").unwrap();
    fs::write(root.join("b.py"), "from a import save\ndef run(): save()").unwrap();
    fs::write(root.join("c.py"), "from b import run\ndef caller(): run()").unwrap();
    let first = graph(root, cache);
    assert_eq!(first["graph"]["edges"].as_array().unwrap().len(), 2);
    fs::create_dir(root.join("b")).unwrap();
    fs::write(root.join("b/__init__.py"), "def run(): pass").unwrap();
    let expected: Value =
        serde_json::from_str(&atlas_kernel::semantic::affected(root, "a.py", "save", 3).unwrap())
            .unwrap();
    assert_eq!(expected["edges"].as_array().unwrap().len(), 1);
    std::thread::scope(|s| {
        let x = s.spawn(|| graph(root, cache));
        let y = s.spawn(|| graph(root, cache));
        for g in [x.join().unwrap(), y.join().unwrap()] {
            assert_eq!(g["graph"], expected);
            assert!(g["cache"]["reused"].as_u64().unwrap() >= 3)
        }
    });
}

#[test]
fn failed_snapshot_leaves_no_temporary_generation() {
    let r = private_dir();
    let c = private_dir();
    fs::write(r.path().join(".env"), "").unwrap();
    assert!(!cli(r.path(), c.path(), "graph", &[]).status.success());
    assert_eq!(fs::read_dir(c.path()).unwrap().count(), 0);
}
#[test]
fn incomplete_policies_fail_and_optional_callers_yield_to_the_remaining_budget() {
    use atlas_kernel::{
        agents::Role,
        context::{Memory, Policy},
    };
    let r = private_dir();
    let c = private_dir();
    fs::write(
        r.path().join("a.py"),
        "def save(): pass\ndef production(): save()\ndef another(): save()",
    )
    .unwrap();
    let result: Value =
        serde_json::from_slice(&cli(r.path(), c.path(), "focus", &["1024"]).stdout).unwrap();
    let mut missing = result["policy"].clone();
    missing["semantic"]["packets"]
        .as_object_mut()
        .unwrap()
        .remove("planner");
    let mut altered = result["policy"].clone();
    altered["semantic"]["packets"]["planner"]["syntax_only"] = false.into();
    let mut wrong = result["policy"].clone();
    wrong["semantic"]["packets"]["planner"]["target"]["name"] = "other".into();
    for bad in [missing, altered, wrong] {
        let p: Policy = serde_json::from_value(bad).unwrap();
        assert!(Memory::preview(r.path(), &p).is_err());
    }
    let mut p: Policy = serde_json::from_value(result["policy"].clone()).unwrap();
    p.extra_total = 330;
    let mut m = Memory::preview(r.path(), &p).unwrap();
    let prompt = m
        .inspect(Role::Planner, "", serde_json::json!({"goal":"x"}))
        .unwrap()
        .prompt;
    let data: Value = serde_json::from_str(&prompt).unwrap();
    assert_eq!(data["semantic_context"]["omitted"], 2);
    assert_eq!(data["semantic_context"]["callers"], serde_json::json!([]));
    assert!(m.inspect(Role::Planner, "", serde_json::json!({})).is_err());
}
#[test]
fn interrupted_generation_is_not_reused_and_is_reclaimed() {
    let r = private_dir();
    let c = private_dir();
    fs::write(r.path().join("a.py"), "def save(): pass").unwrap();
    let old = graph(r.path(), c.path());
    let stage = c.path().join(".atlas-facts-v1.next");
    std::fs::copy(c.path().join("atlas-facts-v1"), &stage).unwrap();
    fs::write(&stage, b"torn").unwrap();
    let warm = graph(r.path(), c.path());
    assert_eq!(old["graph"], warm["graph"]);
    assert_eq!(warm["cache"]["reused"], 1);
    assert!(!stage.exists());
}
