use atlas_kernel::{evidence::*, *};
use serde_json::json;
const CMD: &str = "python3 -m unittest discover";
fn cost() -> Cost {
    Cost {
        tokens: 10,
        peak_mib: 512,
        available_mib: Some(2048),
    }
}
fn state() -> Kernel {
    let c = Contract {
        run: Id([1; 32]),
        task: Id([2; 32]),
        snapshot: Snapshot {
            baseline: Id([3; 32]),
            policy: Id([4; 32]),
            environment: Id([5; 32]),
        },
        combined: false,
        protected: false,
        total_tokens: 500,
        verification_reserve: 250,
        keep_free_mib: 1024,
    };
    let mut k = Kernel::freeze(c).unwrap();
    let draft = k
        .apply(Event {
            previous: k.head(),
            actor: Actor::Supervisor,
            action: Action::StartDraft { cost: cost() },
        })
        .unwrap();
    k.apply(Event {
        previous: draft,
        actor: Actor::Supervisor,
        action: Action::Submit {
            draft,
            tree: Id([6; 32]),
        },
    })
    .unwrap();
    k
}
fn result() -> serde_json::Value {
    json!({"ok":true,"returncode":0,"test_count":3,"new_tests_collected":true,"stderr_tail":"...\nRan 3 tests in 0.001s\n\nOK","timed_out":false,"timeout_s":60,"mem_limit_mb":512,"mem_backend":"cgroup","cap_exceeded":null,"revert_red":false})
}
fn run(raw: Option<(i32, Vec<u8>)>) -> (Phase, Finding) {
    let mut k = state();
    let (r, start) = TestRequest::start(&mut k, CMD, cost()).unwrap();
    let response = r
        .collect(&k, |cmd| {
            assert_eq!(cmd, CMD);
            raw
        })
        .unwrap();
    let finding = response.finding();
    let event = response.record(&mut k).unwrap();
    let mut other = state();
    other.apply(start).unwrap();
    other.apply(event).unwrap();
    assert_eq!(k, other);
    assert_eq!(k.apply(event), Err(Refusal::Stale));
    (k.phase(), finding)
}
fn ok(value: serde_json::Value) -> (Phase, Finding) {
    run(Some((0, value.to_string().into_bytes())))
}
#[test]
fn summary_must_account_for_skips() {
    for (text, n) in [
        ("OK", 3),
        ("OK (skipped=1)", 2),
        ("OK (skipped=1, expected failures=2)", 0),
        ("OK (skipped=3)", 0),
    ] {
        let mut v = result();
        v["stderr_tail"] = json!(format!("Ran 3 tests in 0.001s\n\n{text}"));
        let (phase, f) = ok(v);
        assert_eq!(
            phase,
            if n == 0 {
                Phase::Blocked
            } else {
                Phase::Checking
            }
        );
        assert_eq!(
            f,
            Finding::TestRun {
                runner_ok: true,
                passed: n,
                collected: n > 0
            }
        );
    }
}
#[test]
fn suspicious_or_missing_results_suspend() {
    for (key, value) in [
        ("timed_out", json!(true)),
        ("returncode", json!(2)),
        ("mem_backend", json!("none")),
        ("test_count", json!(4)),
        ("cap_exceeded", json!("memory")),
        ("stderr_tail", json!("Ran 3 tests in 0s\nOK (skipped=4)")),
        ("stderr_tail", json!("OK")),
        ("revert_red", json!(true)),
    ] {
        let mut v = result();
        v[key] = value;
        assert_eq!(ok(v), (Phase::Suspended, Finding::Unknown));
    }
    for field in result().as_object().unwrap().keys() {
        let mut v = result();
        v.as_object_mut().unwrap().remove(field);
        assert_eq!(ok(v).0, Phase::Suspended, "{field}");
    }
    let duplicate = result().to_string().replacen('{', "{\"ok\":true,", 1);
    for response in [
        None,
        Some((0, vec![b' '; 65537])),
        Some((0, duplicate.into_bytes())),
        Some((1, result().to_string().into_bytes())),
    ] {
        assert_eq!(run(response).0, Phase::Suspended);
    }
}
#[test]
fn different_command_changes_lease() {
    let mut a = state();
    let mut b = state();
    let (r, _) = TestRequest::start(&mut a, CMD, cost()).unwrap();
    let _held = TestRequest::start(&mut b, "python3 -m unittest other", cost()).unwrap();
    assert_ne!(a.head(), b.head());
    let capture = r
        .collect(&a, |_| Some((0, result().to_string().into_bytes())))
        .unwrap();
    let h = b.head();
    assert_eq!(capture.record(&mut b), Err(CaptureError::Stale));
    assert_eq!(b.head(), h)
}
#[test]
fn invalidated_requests_do_not_launch() {
    let mut k = state();
    assert_eq!(
        TestRequest::start(&mut k, "cargo test", cost())
            .err()
            .unwrap(),
        CaptureError::InvalidCommand
    );
    let (r, _) = TestRequest::start(&mut k, CMD, cost()).unwrap();
    k.apply(Event {
        previous: k.head(),
        actor: Actor::Supervisor,
        action: Action::Invalidate {
            reason: Id([7; 32]),
        },
    })
    .unwrap();
    assert_eq!(
        r.collect(&k, |_| panic!("stale dispatch")).unwrap_err(),
        CaptureError::Stale
    );
}
#[test]
fn fixed_file_boundary() {
    use std::{fs, os::unix::fs::symlink};
    let p = std::env::temp_dir().join(format!(
        "atlas-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&p).unwrap();
    let f = p.join(FILES[0]);
    symlink("/dev/null", &f).unwrap();
    assert!(audit(&p, None).unwrap_err().contains("state.json"));
    fs::remove_file(&f).unwrap();
    fs::File::create(&f).unwrap().set_len(1048577).unwrap();
    assert!(audit(&p, None).unwrap_err().contains("state.json"));
    fs::remove_file(f).unwrap();
    fs::remove_dir(p).unwrap();
}
