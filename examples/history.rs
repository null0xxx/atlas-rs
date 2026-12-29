//! Generate synthetic history to stdout and independent comparison head to stderr.
//! No agent is contacted and no real approval is issued.
use atlas_kernel::{Action::*, protection::Comparison, *};
fn id(n: u8) -> Id {
    Id::digest(&[n])
}
fn push(k: &mut Kernel, actor: Actor, action: Action) -> Id {
    let e = Event {
        previous: k.head(),
        actor,
        action,
    };
    let h = k.apply(e).unwrap();
    println!("{}", serde_json::to_string(&e).unwrap());
    h
}
fn main() {
    let snapshot = Snapshot {
        baseline: id(3),
        policy: id(4),
        environment: id(5),
    };
    let c = Contract {
        run: id(1),
        task: id(2),
        snapshot,
        combined: true,
        protected: true,
        total_tokens: 10000,
        verification_reserve: 2000,
        keep_free_mib: 1024,
    };
    println!("{}", serde_json::to_string(&c).unwrap());
    let mut k = Kernel::freeze(c).unwrap();
    let cost = Cost {
        tokens: 100,
        available_mib: Some(4096),
        peak_mib: 1024,
    };
    let draft = push(&mut k, Actor::Supervisor, StartDraft { cost });
    let ticket = push(&mut k, Actor::Supervisor, Submit { tree: id(6), draft });
    for check in c.required() {
        use Check::*;
        let lease = push(
            &mut k,
            Actor::Supervisor,
            StartCheck {
                ticket,
                check,
                cost,
            },
        );
        let finding = match check {
            Tests => Finding::TestRun {
                runner_ok: true,
                passed: 7,
                collected: true,
            },
            ProtectedTree => Finding::Protection(Comparison {
                law_unchanged: true,
                protected_paths_unchanged: true,
                previously_passing: 7,
                still_passing: 7,
                newly_passing: 1,
                total: 8,
            }),
            Correctness | Quality | Security | Integration => Finding::Review {
                critical: 0,
                high: 0,
                advisory: 1,
            },
            _ => Finding::Pass,
        };
        push(
            &mut k,
            check.authority(),
            Report {
                lease,
                check,
                finding,
                artifact: Id::digest(&lease.0),
            },
        );
    }
    let reviewed_head = k.head();
    let head = push(
        &mut k,
        Actor::Human,
        Approve {
            ticket,
            reviewed_head,
            observed: snapshot,
        },
    );
    for b in head.0 {
        eprint!("{b:02x}")
    }
    eprintln!();
}
