use Action::*;
use atlas_kernel::{protection::Comparison, *};
pub fn id(i: u8) -> Id {
    Id::digest(&[i])
}
pub fn contract() -> Contract {
    Contract {
        run: id(1),
        task: id(2),
        snapshot: Snapshot {
            baseline: id(3),
            policy: id(4),
            environment: id(5),
        },
        combined: true,
        protected: true,
        total_tokens: 10000,
        verification_reserve: 2000,
        keep_free_mib: 1024,
    }
}
pub fn cost() -> Cost {
    Cost {
        tokens: 100,
        available_mib: Some(2048),
        peak_mib: 1024,
    }
}
pub fn pass(c: Check) -> Finding {
    use Check::*;
    match c {
        Tests => Finding::TestRun {
            runner_ok: true,
            passed: 2,
            collected: true,
        },
        ProtectedTree => Finding::Protection(Comparison {
            law_unchanged: true,
            protected_paths_unchanged: true,
            previously_passing: 1,
            still_passing: 1,
            newly_passing: 1,
            total: 2,
        }),
        Correctness | Quality | Security | Integration => Finding::Review {
            critical: 0,
            high: 0,
            advisory: 1,
        },
        _ => Finding::Pass,
    }
}
pub fn event(k: &Kernel, action: Action) -> Event {
    let actor = match action {
        Report { check, .. } => check.authority(),
        Approve { .. } => Actor::Human,
        _ => Actor::Supervisor,
    };
    Event {
        previous: k.head(),
        actor,
        action,
    }
}
pub fn apply(k: &mut Kernel, action: Action) -> Id {
    k.apply(event(k, action)).unwrap()
}
pub fn propose(k: &mut Kernel, i: u8) -> Id {
    let draft = apply(k, StartDraft { cost: cost() });
    apply(k, Submit { draft, tree: id(i) })
}
pub fn start(k: &mut Kernel, check: Check) -> Id {
    apply(
        k,
        StartCheck {
            ticket: k.ticket().unwrap(),
            check,
            cost: cost(),
        },
    )
}
pub fn report(k: &mut Kernel, check: Check, finding: Finding) {
    let lease = k.lease(check).unwrap();
    apply(
        k,
        Report {
            lease,
            check,
            finding,
            artifact: Id::digest(&lease.0),
        },
    );
}
pub fn approve(k: &Kernel) -> Action {
    Approve {
        ticket: k.ticket().unwrap(),
        reviewed_head: k.head(),
        observed: contract().snapshot,
    }
}
pub fn checking() -> Kernel {
    let mut k = Kernel::freeze(contract()).unwrap();
    propose(&mut k, 6);
    k
}
pub fn ready() -> Kernel {
    let mut k = checking();
    for c in contract().required() {
        start(&mut k, c);
        report(&mut k, c, pass(c));
    }
    assert_eq!(k.phase(), Phase::Ready);
    k
}
