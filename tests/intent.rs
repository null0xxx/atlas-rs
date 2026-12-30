#![cfg(target_os = "linux")]
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};
fn workspace() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("project");
    fs::create_dir_all(root.join("scripts")).unwrap();
    fs::create_dir(root.join("tests")).unwrap();
    fs::write(
        root.join("scripts/fee.py"),
        "def amount(n):\n    return n\n\ndef second(x):\n    return 0\n",
    )
    .unwrap();
    fs::write(
        root.join("scripts/stock.py"),
        "def count(n):\n    return n\n",
    )
    .unwrap();
    d
}
fn kernel() -> Command {
    Command::new(env!("CARGO_BIN_EXE_atlas-kernel"))
}
fn ask(d: &Path, text: &str, host: &str, ok: bool) -> Value {
    let mut child = kernel()
        .args(["ask", host])
        .arg(d.join("project"))
        .arg(d.join("run"))
        .arg("/usr/bin/false")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(
        out.status.success(),
        ok,
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert_eq!(d.join("run").exists(), ok);
    serde_json::from_slice(&out.stdout).unwrap()
}
#[test]
fn bilingual_examples_preserve_full_request() {
    for h in ["claude", "codex", "agy", "opencode"] {
        let d = workspace();
        let text = "გაასწორე უარყოფითი თანხის და მარაგის დათვლა\nfee.amount(-1) -> 0\nstock.count(-2) -> 0\n";
        let v = ask(d.path(), text, h, true);
        assert_eq!(v["phase"], "AwaitingApproval");
        let p = &v["preview"];
        assert_eq!(p["task"]["job"]["goal"], text);
        assert_eq!(p["skills"]["workflow"], "atlas-weave");
        assert_eq!(p["policy"]["max_calls"], 8);
        assert!(
            p["route"]["tickets"]
                .as_array()
                .unwrap()
                .iter()
                .all(|t| t["host"] == h)
        );
        assert!(!d.path().join("run/state").exists());
    }
}
#[test]
fn unknown_compound_and_negation_never_dispatch() {
    let d = workspace();
    for text in [
        "Fix it",
        "Do not reject duplicate Jest summaries",
        "არ გაასწორო runcheck.green-ის ცრუ წარმატება",
        "Reject duplicate Jest summaries and deploy",
        "Fix the fee\nfee.amount(1) -> 0\nfee.amount(1) -> 2",
        "Fix it\nfee.amount(1) -> 0\nfee.second(2) -> 2",
        "Fix it\n../fee.amount(1) -> 1",
        "Fix it\nfee.amount(__import__('os')) -> 1",
        "Fix it\nfee.amount(1) -> 0\nplease deploy",
    ] {
        let v = ask(d.path(), text, "claude", false);
        assert_eq!(v["calls"], 0);
        assert_eq!(v["phase"], "NeedsReview");
    }
}
#[test]
fn examples_are_data_not_python_source() {
    let d = workspace();
    let v = ask(
        d.path(),
        r#"Fix the fee
fee.amount("'); dangerous('") -> "x""#,
        "claude",
        true,
    );
    let r = &v["preview"]["task"]["job"]["regions"][0];
    assert!(!r["regression"].as_str().unwrap().contains("dangerous"));
    assert!(!r["original"].as_str().unwrap().contains("second"));
}
#[test]
fn approval_binds_directory_request_and_snapshot() {
    let d = workspace();
    let root = d.path();
    let folder = root.join("run");
    let v = ask(root, "Fix fee\nfee.amount(-1) -> 0", "claude", true);
    let id = v["approval"].as_str().unwrap();
    let reject = |dir: &Path, token: &str| {
        let o = kernel()
            .arg("approve")
            .arg(dir)
            .args([token, "0"])
            .env("ATLAS_RECOVERY_OWNER", "test")
            .output()
            .unwrap();
        assert!(
            String::from_utf8_lossy(&o.stderr).contains("approval mismatch"),
            "{:?}",
            o
        );
        assert!(!dir.join("state").exists());
    };
    reject(&folder, "wrong");
    let copy = root.join("other");
    fs::rename(&folder, &copy).unwrap();
    reject(&copy, id);
    fs::rename(&copy, &folder).unwrap();
    let file = root.join("project/changed");
    fs::write(&file, "drift").unwrap();
    reject(&folder, id);
    fs::remove_file(file).unwrap();
    let file = folder.join("request.json");
    let data = fs::read_to_string(&file)
        .unwrap()
        .replace("Fix fee", "Fix amount");
    fs::write(file, data).unwrap();
    reject(&folder, id);
}
#[test]
fn host_examples_preserve_free_form_text_and_cannot_set_authority() {
    let d = workspace();
    let root = d.path();
    let examples = root.join("input.json");
    let text = "Negative stock should never be shown to customers.";
    for (data, ok) in [
        (r#"{"examples":[],"approved_paths":["/tmp"]}"#, false),
        (r#"["stock.count(-5) -> 0","../bad.x(0) -> 1"]"#, false),
        (r#"["stock.count(-5) -> 0","stock.count(4) -> 4"]"#, true),
    ] {
        fs::write(&examples, data).unwrap();
        let mut child = kernel()
            .args(["draft", "claude"])
            .arg(root.join("project"))
            .arg(root.join("run"))
            .arg("/usr/bin/false")
            .arg(&examples)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.success(), ok);
        assert_eq!(root.join("run").exists(), ok);
        if ok {
            let v: Value = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(v["preview"]["task"]["job"]["goal"], text);
            assert_eq!(
                v["preview"]["suggested_examples"].as_array().unwrap().len(),
                2
            );
            assert_eq!(
                v["preview"]["task"]["facts"]["approved_paths"],
                serde_json::json!(["scripts/stock.py"])
            );
        }
    }
}
/// Compile one approved example, replace the function with `body` and run the
/// generated check. Returns whether the check accepted the function.
fn generated_check_accepts(want: &str, body: &str) -> bool {
    let d = workspace();
    let v = ask(
        d.path(),
        &format!("Fix the fee\nfee.amount(1) -> {want}"),
        "claude",
        true,
    );
    let source = v["preview"]["task"]["job"]["regions"][0]["regression"]
        .as_str()
        .unwrap()
        .to_owned();
    let root = d.path().join("project");
    fs::write(
        root.join("scripts/fee.py"),
        format!("def amount(n):\n    return {body}\n"),
    )
    .unwrap();
    fs::write(root.join("approved_example.py"), source).unwrap();
    let out = Command::new("python3")
        .args(["-B", "-m", "unittest", "approved_example"])
        .current_dir(&root)
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&out.stderr);
    assert!(log.len() < 4096, "{want} against {body}: long report");
    // A pass shows that one test ran and held. Anything else must be a failed
    // assertion, so that a broken check cannot pass for a refusal.
    assert!(
        log.contains("Ran 1 test") && (out.status.success() || log.contains("AssertionError")),
        "{want} against {body}: {log}"
    );
    out.status.success()
}
#[test]
fn approved_value_is_compared_by_type_at_every_depth() {
    for (want, body) in [
        ("[true]", "[1]"),
        ("[1]", "[True]"),
        ("1", "1.0"),
        ("[1]", "[1.0]"),
        ("[1.0]", "[1]"),
        (r#"{"a": true}"#, r#"{"a": 1}"#),
        (r#"{"a": 1}"#, r#"{"a": 1.0}"#),
        (r#"{"a": [{"b": [1]}]}"#, r#"{"a": [{"b": [True]}]}"#),
        ("[[1]]", "[(1,)]"),
        (r#"{"1": 2}"#, "{1: 2}"),
        ("[1, 2]", "[1]"),
        (r#"{"a": 1}"#, r#"{"a": 1, "b": 2}"#),
        ("[1]", "[2]"),
        ("1", "2"),
        (r#"{"a": 1}"#, r#"{"a": 2}"#),
        (r#"{"a": 1}"#, "{}"),
        (r#"{"a": 1}"#, r#"{"b": 1}"#),
        ("[-0.0]", "[0.0]"),
        ("[18446744073709551616]", "[1.8446744073709552e+19]"),
        // Values whose text cannot be printed or is very long still fail by assertion.
        ("0", "10**5000"),
        ("0", "type('R', (), {'__repr__': lambda self: 1 / 0})()"),
        (r#""""#, "'x' * 70000"),
    ] {
        assert!(
            !generated_check_accepts(want, body),
            "{body} passed for {want}"
        );
    }
    for (want, body) in [
        ("[true]", "[True]"),
        ("1.0", "1.0"),
        ("[]", "[]"),
        ("[-0.0]", "[-0.0]"),
        ("[-0]", "[0]"),
        ("[18446744073709551616]", "[18446744073709551616]"),
        (
            r#"{"a": [1, {"b": null, "c": "x", "d": 1.5, "e": false}], "f": {}}"#,
            r#"{"f": {}, "a": [1, {"e": False, "d": 1.5, "c": "x", "b": None}]}"#,
        ),
    ] {
        assert!(
            generated_check_accepts(want, body),
            "{body} refused for {want}"
        );
    }
}
