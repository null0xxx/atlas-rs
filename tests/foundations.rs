//! M0 K. LAW I–VI on a bounded, unprotected contract. Five fixed checks
//! always pass on submission. The other three range over every outcome.
//! Identifiers in this alphabet are symbolic: current, previously issued,
//! or never issued. No action inspects their bits. Candidate trees have a
//! fixed order, and every prior tree is offered again at each submission.
#[allow(dead_code)]
mod support;
use atlas_kernel::{Action::*, Check::*, Phase::*, *};
use std::collections::{HashSet, VecDeque};

use support::*;

const VARIABLE: [Check; 3] = [Tests, Correctness, Security];
const FIXED: [Check; 5] = [Adequacy, Coverage, Scope, Schema, Quality];

#[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
enum Cell {
    Open,
    Running,
    Retry,
    Passed,
    Failed,
}
use Cell::*;

#[derive(Debug, Clone, Hash, PartialEq, Eq)]
struct Model {
    cells: [Cell; 3],
    trees: Vec<u8>,
    // Distinguish first starts from starts with a real retired lease.
    retired: [bool; 3],
    retries: u8,
    tokens: u64,
    drafting: bool,
    suspended: bool,
    approved: bool,
}
#[derive(Copy, Clone, Debug)]
enum Step {
    Draft,
    SubmitTree(u8),
    Begin(usize, bool),
    Finish(usize, Finding),
    BadLease(usize),
    OldHead,
    OldTicket(Id),
    Accept,
}

impl Model {
    fn phase(&self) -> Phase {
        if self.suspended {
            Suspended
        } else if self.drafting {
            Drafting
        } else if self.trees.is_empty() {
            Frozen
        } else if self.approved {
            Approved
        } else if self.cells.contains(&Failed) {
            Blocked
        } else if self.cells == [Passed; 3] {
            Ready
        } else {
            Checking
        }
    }
    fn after(&self, step: Step) -> Option<Self> {
        let mut next = self.clone();
        let phase = self.phase();
        let live = matches!(phase, Checking | Blocked);
        match step {
            Step::Draft
                if matches!(phase, Frozen | Blocked)
                    && !self.cells.contains(&Running)
                    && self.trees.len() < 3
                    && self.tokens >= 2100 =>
            {
                next.drafting = true;
                next.cells = [Open; 3];
                next.tokens -= 100;
            }
            Step::SubmitTree(tree) if phase == Drafting && !self.trees.contains(&tree) => {
                next.drafting = false;
                next.trees.push(tree);
                next.tokens -= 500;
            }
            Step::Begin(i, true) if live && self.tokens >= 100 => {
                match self.cells[i] {
                    Open => (),
                    Retry if self.retries < 2 => next.retries += 1,
                    _ => return None,
                }
                next.tokens -= 100;
                next.cells[i] = Running;
            }
            Step::Finish(i, finding) if live && self.cells[i] == Running => {
                next.retired[i] = true;
                match finding {
                    Finding::Unknown => next.suspended = true,
                    Finding::Infrastructure => next.cells[i] = Retry,
                    Finding::Fail => next.cells[i] = Failed,
                    _ => next.cells[i] = Passed,
                }
            }
            Step::Accept if phase == Ready => next.approved = true,
            _ => return None,
        }
        Some(next)
    }
}

fn contract_k() -> Contract {
    Contract {
        combined: false,
        protected: false,
        ..contract()
    }
}
fn replay(history: &[Event]) -> Kernel {
    let mut k = Kernel::freeze(contract_k()).unwrap();
    for &e in history {
        k.apply(e).unwrap();
    }
    k
}
fn make(k: &Kernel, history: &[Event], step: Step) -> Event {
    let ticket = k.ticket().unwrap_or(id(97));
    let action = match step {
        Step::Draft | Step::OldHead => StartDraft { cost: cost() },
        Step::SubmitTree(tree) => Submit {
            draft: k.head(),
            tree: id(tree),
        },
        Step::OldTicket(stale) => StartCheck {
            ticket: stale,
            check: Tests,
            cost: cost(),
        },
        Step::Begin(i, enough) => StartCheck {
            ticket,
            check: VARIABLE[i],
            cost: Cost {
                available_mib: Some(if enough { 2048 } else { 2047 }),
                ..cost()
            },
        },
        Step::Finish(i, _) | Step::BadLease(i) => {
            let check = VARIABLE[i];
            let (finding, lease) = if let Step::Finish(_, f) = step {
                (f, k.lease(check).unwrap_or(id(98)))
            } else {
                let old = history.iter().rev().find_map(|e| match e.action {
                    Report {
                        lease, check: c, ..
                    } if c == check => Some(lease),
                    _ => None,
                });
                (pass(check), old.unwrap_or(id(99)))
            };
            Report {
                check,
                lease,
                finding,
                artifact: id(100),
            }
        }
        Step::Accept => Approve {
            ticket,
            reviewed_head: k.head(),
            observed: contract_k().snapshot,
        },
    };
    let mut e = event(k, action);
    if matches!(step, Step::OldHead) {
        e.previous = history.last().map_or(id(101), |last| last.previous);
    }
    e
}

#[derive(Default)]
struct Evidence {
    states: usize,
    edges: usize,
    failures: usize,
    ready: usize,
    suspended: usize,
    stale: usize,
    refused: usize,
}
fn explore() -> Evidence {
    let mut counts = Evidence::default();
    let initial = Model {
        cells: [Open; 3],
        trees: vec![],
        retired: [false; 3],
        retries: 0,
        tokens: 10000,
        drafting: false,
        suspended: false,
        approved: false,
    };
    let mut seen = HashSet::from([initial.clone()]);
    let mut queue = VecDeque::from([(initial, Vec::new())]);
    while let Some((m, history)) = queue.pop_front() {
        let before = replay(&history);
        assert_eq!(before.phase(), m.phase(), "F3 phase {m:?}");
        assert_eq!(before.remaining_tokens(), m.tokens, "LAW IV");
        counts.states += 1;
        for (i, check) in VARIABLE.iter().enumerate() {
            assert_eq!(
                m.retired[i],
                history
                    .iter()
                    .any(|e| matches!(e.action, Report {check:c,..} if c == *check))
            );
            if let Some(lease) = before.lease(*check) {
                let first = history
                    .iter()
                    .rposition(|e| matches!(e.action, StartCheck{check:c,..} if c == *check))
                    .unwrap();
                assert_eq!(
                    lease,
                    history.get(first + 1).map_or(before.head(), |e| e.previous),
                    "F9 lease identifies its own start"
                );
            }
        }
        let mut steps = vec![Step::Draft, Step::Accept, Step::OldHead];
        let mut submitted = history
            .windows(2)
            .filter_map(|w| matches!(w[0].action, Submit { .. }).then_some(w[1].previous))
            .collect::<Vec<_>>();
        let current = if matches!(m.phase(), Checking | Blocked | Ready | Approved) {
            submitted.pop()
        } else {
            None
        };
        assert_eq!(before.ticket(), current, "LAW I candidate identity");
        steps.extend(submitted.into_iter().map(Step::OldTicket));
        for tree in 6..=6 + m.trees.len() as u8 {
            steps.push(Step::SubmitTree(tree));
        }
        for (i, c) in VARIABLE.into_iter().enumerate() {
            let live = matches!(m.phase(), Checking | Blocked);
            assert_eq!(before.lease(c).is_some(), live && m.cells[i] == Running);
            assert_eq!(
                before.pending().any(|x| x == c),
                live && matches!(m.cells[i], Open | Retry)
            );
            steps.extend([
                Step::Begin(i, true),
                Step::Begin(i, false),
                Step::BadLease(i),
            ]);
            for f in [
                pass(c),
                Finding::Fail,
                Finding::Infrastructure,
                Finding::Unknown,
            ] {
                steps.push(Step::Finish(i, f));
            }
        }
        let mut k = replay(&history);
        for step in steps {
            counts.edges += 1;
            let e = make(&before, &history, step);
            let outcome = k.apply(e);
            let expected = m.after(step);
            if m.phase() == Suspended {
                counts.suspended += 1;
                assert!(outcome.is_err(), "F6");
            }
            if matches!(step, Step::BadLease(_) | Step::OldHead | Step::OldTicket(_)) {
                counts.stale += 1;
                assert!(outcome.is_err(), "F9 stale event");
            }
            if outcome.is_err() {
                counts.refused += 1;
                assert_eq!(k, before, "F3 full state after refusal: {step:?}");
            }
            assert_eq!(outcome.is_ok(), expected.is_some(), "F3 {step:?} at {m:?}");
            let Some(next) = expected else { continue };
            let mut path = history.clone();
            path.push(e);
            if matches!(step, Step::SubmitTree(_)) {
                let submission = outcome.unwrap();
                assert_eq!(
                    k.ticket(),
                    Some(submission),
                    "LAW I submission establishes ticket"
                );
                for check in FIXED {
                    let start = event(
                        &k,
                        StartCheck {
                            ticket: submission,
                            check,
                            cost: cost(),
                        },
                    );
                    let lease = k.apply(start).unwrap();
                    let report = event(
                        &k,
                        Report {
                            lease,
                            check,
                            finding: pass(check),
                            artifact: id(100),
                        },
                    );
                    k.apply(report).unwrap();
                    path.extend([start, report]);
                }
            }
            if next.cells.contains(&Failed) && !next.suspended {
                counts.failures += 1;
                assert_eq!(k.phase(), Blocked, "F2 failure outvoted: {step:?}");
            }
            if k.phase() == Ready {
                counts.ready += 1;
                assert_eq!(next.cells, [Passed; 3], "F2 incomplete evidence");
            }
            assert_eq!(k.phase(), next.phase(), "F3 {m:?} {step:?}");
            assert_eq!(k.remaining_tokens(), next.tokens, "LAW IV");
            if seen.insert(next.clone()) {
                queue.push_back((next, path));
            }
            k = replay(&history);
        }
    }
    counts
}
#[test]
fn kernel_refines_the_model() {
    let e = explore();
    println!("{} states, {} edges", e.states, e.edges);
    assert!(
        [
            e.states,
            e.failures,
            e.ready,
            e.suspended,
            e.stale,
            e.refused
        ]
        .iter()
        .all(|n| *n > 0)
    );
}

fn candidate() -> Kernel {
    let mut k = Kernel::freeze(contract_k()).unwrap();
    propose(&mut k, 6);
    for c in FIXED {
        start(&mut k, c);
        report(&mut k, c, pass(c));
    }
    k
}

#[test]
fn a_failure_is_never_outvoted() {
    for failed in VARIABLE {
        let mut k = candidate();
        start(&mut k, failed);
        report(&mut k, failed, Finding::Fail);
        for c in VARIABLE.into_iter().filter(|c| *c != failed) {
            start(&mut k, c);
            report(&mut k, c, pass(c));
            assert_eq!(k.phase(), Blocked, "F2");
        }
    }
}
#[test]
fn ready_needs_every_required_check() {
    for last in VARIABLE {
        let mut k = candidate();
        for c in VARIABLE.into_iter().filter(|c| *c != last) {
            start(&mut k, c);
            report(&mut k, c, pass(c));
        }
        assert_eq!(k.phase(), Checking);
        start(&mut k, last);
        assert_eq!(k.phase(), Checking);
        report(&mut k, last, pass(last));
        assert_eq!(k.phase(), Ready);
    }
}
#[test]
fn unknown_ends_the_run() {
    let mut k = candidate();
    start(&mut k, Tests);
    let lease = start(&mut k, Security);
    report(&mut k, Tests, Finding::Unknown);
    let late = Report {
        lease,
        check: Security,
        finding: pass(Security),
        artifact: id(100),
    };
    assert!(k.apply(event(&k, late)).is_err());
    assert_eq!(k.phase(), Suspended);
}
#[test]
fn effects_follow_causes() {
    let mut k = candidate();
    let lease = start(&mut k, Tests);
    let stale = event(
        &k,
        Report {
            lease,
            check: Tests,
            finding: pass(Tests),
            artifact: id(100),
        },
    );
    report(&mut k, Tests, Finding::Infrastructure);
    start(&mut k, Tests);
    assert_eq!(k.apply(stale), Err(Refusal::Stale));
    assert_eq!(k.apply(event(&k, stale.action)), Err(Refusal::Stale));
}
#[test]
fn refusals_change_nothing() {
    let before = candidate();
    let mut k = candidate();
    let denied = make(&k, &[], Step::Begin(0, false));
    assert_eq!(k.apply(denied), Err(Refusal::WaitMemory));
    assert_eq!(k, before);
}
