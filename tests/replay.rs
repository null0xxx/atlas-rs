use std::io::Write;
use std::process::{Command, Output, Stdio};
const SAMPLE: &str = include_str!("../fixtures/history.jsonl");
const HEAD: &str = include_str!("../fixtures/head.txt");
fn replay(data: &str, anchor: &str) -> Output {
    let mut app = Command::new(env!("CARGO_BIN_EXE_atlas-kernel"))
        .args(["replay", anchor.trim()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = app.stdin.take().unwrap().write_all(data.as_bytes());
    app.wait_with_output().unwrap()
}
fn refuse(data: &str, anchor: &str) {
    let out = replay(data, anchor);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
}
#[test]
fn replay_never_writes() {
    let o = replay(SAMPLE, HEAD);
    assert!(o.status.success());
    let result: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(
        result,
        serde_json::json!({"events":25,"phase":"Approved","applied":false,"tokens_left":8800})
    );
}
#[test]
fn invalid_records() {
    refuse("", HEAD);
    refuse(&"x".repeat(8193), HEAD);
    refuse(SAMPLE.trim_end(), HEAD);
    refuse(&SAMPLE.replacen("{", "{\"extra\":0,", 1), HEAD);
    refuse(&SAMPLE.replacen("\"tokens\":100", "\"tokens\":99", 1), HEAD);
    refuse(SAMPLE, &"0".repeat(64));
    refuse(SAMPLE, "not-an-anchor");
    refuse(
        &format!("{SAMPLE}{}\n", SAMPLE.lines().last().unwrap()),
        HEAD,
    );
}
#[test]
fn no_prefix_claims_completion() {
    for (i, _) in SAMPLE.match_indices('\n').take(25) {
        refuse(&SAMPLE[..=i], HEAD)
    }
}
