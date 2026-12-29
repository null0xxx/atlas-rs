//! In-memory integration check. No durable journal, approvals or target writes.
use atlas_kernel::{
    execution::{Plan, service},
    *,
};
fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|s| s == "__atlas_worker") {
        service(&args[2..]).expect("service");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let tests = d.path().join("tests");
    std::fs::create_dir(&tests).unwrap();
    let source = tests.join("test_example.py");
    std::fs::write(&source,"import unittest\nclass Probe(unittest.TestCase):\n def test_truth(self): self.assertEqual(1,2)\n").unwrap();
    let baseline = Plan::prepare(d.path(), "test*.py", 128, 5).unwrap().tree();
    std::fs::write(&source,"import unittest\nclass Probe(unittest.TestCase):\n def test_truth(self): self.assertEqual(2,2)\n").unwrap();
    let plan = Plan::prepare(d.path(), "test*.py", 128, 5).unwrap();
    let c = Contract {
        run: Id::digest(d.path().as_os_str().as_encoded_bytes()),
        task: Id::digest(b"example"),
        snapshot: Snapshot {
            baseline,
            policy: plan.policy(),
            environment: Id::digest(b"linux probe only"),
        },
        combined: false,
        protected: false,
        total_tokens: 500,
        verification_reserve: 200,
        keep_free_mib: 512,
    };
    let mut k = Kernel::freeze(c).unwrap();
    let cost = Cost {
        tokens: 1,
        peak_mib: 128,
        available_mib: Some(1024),
    };
    let draft = k
        .apply(Event {
            previous: k.head(),
            actor: Actor::Supervisor,
            action: Action::StartDraft { cost },
        })
        .unwrap();
    let tree = plan.tree();
    k.apply(Event {
        previous: draft,
        actor: Actor::Supervisor,
        action: Action::Submit { tree, draft },
    })
    .unwrap();
    let (pending, _intent) = plan.begin(&mut k, cost).unwrap();
    // The host changes after admission. The candidate must stay immutable.
    std::fs::write(source, "raise RuntimeError('unreviewed change')").unwrap();
    let (e, r) = pending.run(&mut k).unwrap();
    assert_eq!(r.tree, tree);
    assert_eq!(
        r.finding(),
        Finding::TestRun {
            runner_ok: true,
            passed: 1,
            collected: true
        }
    );
    assert_eq!(k.phase(), Phase::Checking);
    assert_eq!(k.apply(e), Err(Refusal::Stale));
    println!("Verified original snapshot only, duplicate receipt rejected. Other checks pending.");
}
