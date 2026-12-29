#![cfg(target_os = "linux")]
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    os::unix::fs::symlink,
    path::Path,
    process::{Command, Stdio},
};
fn cmd(root: &Path, host: &str, verb: &str) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_atlas-kernel"));
    c.args(["native", verb, host]).arg(root);
    c
}
fn invoke(root: &Path, h: &str, verb: &str, args: &[&str]) -> Value {
    let o = cmd(root, h, verb).args(args).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&o.stdout).unwrap()
}
fn refused(c: &mut Command) {
    let o = c.output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(o.stdout.is_empty());
}
#[test]
fn independent_install_and_route() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("project's files");
    fs::create_dir(&root).unwrap();
    let hosts = ["agy", "codex", "opencode", "claude"];
    for h in hosts {
        let a = invoke(&root, h, "install", &[]);
        assert_eq!(a, invoke(&root, h, "install", &[]));
        for n in [1, 2, 6] {
            let route = invoke(&root, h, "route", &[&n.to_string()]);
            let tickets = route["plan"]["tickets"].as_array().unwrap();
            assert_eq!(tickets.len(), if n == 1 { 6 } else { n + 6 });
            assert!(tickets.iter().all(|t| t["host"] == h));
        }
        refused(cmd(&root, h, "route").arg("7"));
    }
    for h in hosts {
        invoke(&root, h, "doctor", &[]);
        invoke(&root, h, "remove", &[]);
        refused(&mut cmd(&root, h, "doctor"));
    }
}
#[test]
fn refusal_preserves_user_files() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let info = invoke(root, "codex", "install", &[]);
    let path = Path::new(info["skill"].as_str().unwrap());
    fs::write(path, "user data").unwrap();
    for op in ["install", "doctor", "remove", "package"] {
        refused(&mut cmd(root, "codex", op))
    }
    assert_eq!(fs::read_to_string(path).unwrap(), "user data");
    symlink(root, root.join(".claude")).unwrap();
    refused(&mut cmd(root, "claude", "install"));
    assert!(!root.join("skills").exists());
}
#[test]
fn moved_project_and_invalid_session_are_rejected() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("before");
    fs::create_dir(&root).unwrap();
    invoke(&root, "agy", "install", &[]);
    refused(cmd(&root, "agy", "session").args(["test;other.py", "/usr/bin/true"]));
    let after = tmp.path().join("after");
    fs::rename(root, &after).unwrap();
    refused(&mut cmd(&after, "agy", "doctor"));
}
#[test]
fn local_packages_and_manifests() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    for h in ["claude", "codex", "agy"] {
        let a = invoke(root, h, "package", &[]);
        let dir = Path::new(a["plugin"].as_str().unwrap());
        assert!(dir.is_dir());
        refused(&mut cmd(root, h, "install"));
        invoke(root, h, "remove", &[]);
        assert!(!dir.exists());
    }
    refused(&mut cmd(root, "opencode", "package"));
}
#[test]
fn mcp_cannot_change_scope() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    invoke(root, "claude", "install", &[]);
    let mut c = cmd(root, "claude", "serve")
        .arg("test_one.py")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = c.stdin.take().unwrap();
    for (id, (method, params)) in [
        ("tools/list", json!({})),
        ("initialize", json!({"protocolVersion":"unsupported"})),
        ("tools/list", json!({})),
        (
            "tools/call",
            json!({"name":"atlas_verify","arguments":{"pattern":"test_other.py"}}),
        ),
        (
            "tools/call",
            json!({"name":"atlas_verify","arguments":{"pattern":"test_one.py","project":"/"}}),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        writeln!(
            input,
            "{}",
            json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
        )
        .unwrap()
    }
    drop(input);
    let out = c.wait_with_output().unwrap();
    assert!(out.status.success());
    let rows: Vec<Value> = serde_json::Deserializer::from_slice(&out.stdout)
        .into_iter()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0]["error"]["code"], -32601);
    assert_eq!(rows[1]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(rows[2]["result"]["tools"][0]["name"], "atlas_verify");
    for v in &rows[3..] {
        assert_eq!(v["error"]["code"], -32602)
    }
}
