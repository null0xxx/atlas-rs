//! Integration probe for a TRUSTED clean checkout. Only fixed, local commands.
//! Synthetic ticket metadata, real Atlas stdout. No production authorizations.
use atlas_kernel::{evidence::TestRequest, *};
use std::{path::Path, process::Command};
fn main() {
    let root = std::env::args().nth(1).expect("path to clean Atlas");
    let root = Path::new(&root).canonicalize().unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap()
    };
    let revision = git(&["rev-parse", "HEAD"]);
    assert_eq!(revision.trim(), "d66321e6041818658060c9a20f03aeaf040b6032");
    assert!(git(&["status", "--porcelain"]).is_empty());
    let tree = Id::digest(git(&["rev-parse", "HEAD^{tree}"]).trim().as_bytes());
    let cases = [
        (
            "all_skipped",
            "python3 -m unittest discover -s . -p 'test_*.py'",
            false,
        ),
        (
            "context",
            "python3 -m unittest discover -s tests -p 'test_contextgraph*.py'",
            true,
        ),
        (
            "ledger",
            "python3 -m unittest discover -s tests -p 'test_run_ledger.py'",
            true,
        ),
        (
            "coverage",
            "python3 -m unittest discover -s tests -p 'test_predcov.py'",
            true,
        ),
        (
            "empty",
            "python3 -m unittest discover -s tests -p 'no_such_tests_*.py'",
            false,
        ),
        (
            "bad_target",
            "python3 -m unittest tests.does_not_exist_atlas_probe",
            false,
        ),
    ];
    for (label, cmd, expected) in cases {
        let c = Contract {
            run: Id::digest(format!("probe-{label}-{:?}", std::time::SystemTime::now()).as_bytes()),
            task: Id::digest(cmd.as_bytes()),
            snapshot: Snapshot {
                baseline: Id::digest(b"probe-only"),
                policy: Id::digest(b"test adapter"),
                environment: Id::digest(revision.as_bytes()),
            },
            combined: false,
            protected: false,
            total_tokens: 500,
            verification_reserve: 100,
            keep_free_mib: 512,
        };
        let cost = Cost {
            tokens: 10,
            available_mib: Some(4096),
            peak_mib: 512,
        };
        let mut k = Kernel::freeze(c).unwrap();
        let draft = k
            .apply(Event {
                previous: k.head(),
                actor: Actor::Supervisor,
                action: Action::StartDraft { cost },
            })
            .unwrap();
        k.apply(Event {
            previous: k.head(),
            actor: Actor::Supervisor,
            action: Action::Submit { tree, draft },
        })
        .unwrap();
        let (request, _) = TestRequest::start(&mut k, cmd, cost).unwrap();
        let skip_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/skip");
        let dir = if label == "all_skipped" {
            skip_dir.to_str().unwrap()
        } else {
            "."
        };
        let capture=request.collect(&k,|frozen|{
            let o=Command::new("python3").current_dir(&root).args(["-I","-c",
                "import sys,runpy;sys.path.insert(0,'.');runpy.run_module('scripts.runcheck',run_name='__main__')",
                "--cwd",dir,"--timeout-s","60","--mem-limit-mb","512","--cmd",frozen]).output().ok()?;
            if label=="all_skipped" {
                let raw:serde_json::Value=serde_json::from_slice(&o.stdout).unwrap();
                println!("Atlas all_skipped ok={} count={} collected={}",raw["ok"],raw["test_count"],raw["new_tests_collected"]);
            }
            Some((o.status.code()?,o.stdout))
        }).unwrap();
        let finding = capture.finding();
        capture.record(&mut k).unwrap();
        println!("{label} {finding:?} {:?}", k.phase());
        assert_eq!(
            k.phase(),
            if expected {
                Phase::Checking
            } else {
                Phase::Blocked
            }
        );
        assert!(k.lease(Check::Tests).is_none());
    }
}
