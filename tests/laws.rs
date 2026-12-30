mod support;
use atlas_kernel::{Action::*, Check::*, Refusal::*, *};
use support::*;
fn reject(k: &mut Kernel, e: Event, why: Refusal) {
    let before = format!("{k:?}");
    assert_eq!(k.apply(e), Err(why));
    assert_eq!(before, format!("{k:?}"));
}
fn denied(k: &mut Kernel, a: Action, r: Refusal) {
    let e = event(k, a);
    reject(k, e, r)
}
#[test]
fn invalid_contract() {
    let c = contract();
    for bad in [
        Contract {
            task: Id([0; 32]),
            ..c
        },
        Contract {
            verification_reserve: 0,
            ..c
        },
        Contract {
            total_tokens: 1,
            ..c
        },
        Contract {
            keep_free_mib: 0,
            ..c
        },
    ] {
        assert_eq!(Kernel::freeze(bad), Err(Invalid))
    }
}
#[test]
fn missing_any_observation_blocks_human() {
    for missing in contract().required() {
        let mut k = checking();
        for c in contract().required().filter(|c| *c != missing) {
            start(&mut k, c);
            report(&mut k, c, pass(c));
        }
        assert_eq!(k.pending().collect::<Vec<_>>(), [missing]);
        let a = approve(&k);
        denied(&mut k, a, WrongPhase);
    }
}
#[test]
fn optional_obligations_follow_frozen_mode() {
    for combined in [true, false] {
        for protected in [true, false] {
            let c = Contract {
                combined,
                protected,
                ..contract()
            };
            let mut k = Kernel::freeze(c).unwrap();
            let ticket = propose(&mut k, 6);
            for chk in [Integration, Differential, ProtectedTree] {
                if !(if chk == ProtectedTree {
                    protected
                } else {
                    combined
                }) {
                    denied(
                        &mut k,
                        StartCheck {
                            ticket,
                            check: chk,
                            cost: cost(),
                        },
                        NotRequired,
                    )
                }
            }
            for chk in c.required() {
                start(&mut k, chk);
                report(&mut k, chk, pass(chk));
            }
            assert_eq!(k.phase(), Phase::Ready);
        }
    }
}
#[test]
fn concurrent_failure_is_sticky() {
    for first in [Tests, Security] {
        let mut k = checking();
        let a = start(&mut k, Tests);
        let b = start(&mut k, Security);
        let good = Report {
            lease: a,
            check: Tests,
            finding: pass(Tests),
            artifact: id(80),
        };
        let bad = Report {
            lease: b,
            check: Security,
            finding: Finding::Fail,
            artifact: id(81),
        };
        let (first, second) = if first == Tests {
            (good, bad)
        } else {
            (bad, good)
        };
        let pending = event(&k, second);
        apply(&mut k, first);
        reject(&mut k, pending, Stale);
        assert_eq!(
            k.lease(if second == bad { Security } else { Tests }),
            Some(if second == bad { b } else { a })
        );
        if first == bad {
            denied(&mut k, StartDraft { cost: cost() }, Outstanding)
        }
        apply(&mut k, second);
        assert_eq!(k.phase(), Phase::Blocked);
        denied(&mut k, good, Stale);
        denied(&mut k, bad, Stale);
    }
}
#[test]
fn wrong_source_shape_or_ticket() {
    let mut k = checking();
    let lease = start(&mut k, Correctness);
    let a = Report {
        lease,
        check: Correctness,
        finding: Finding::Pass,
        artifact: id(8),
    };
    let mut e = event(&k, a);
    e.actor = Actor::QualityReviewer;
    reject(&mut k, e, Forbidden);
    denied(&mut k, a, Invalid);
    denied(
        &mut k,
        StartCheck {
            ticket: id(91),
            check: Tests,
            cost: cost(),
        },
        Stale,
    );
    denied(
        &mut k,
        Report {
            lease,
            check: Correctness,
            finding: pass(Correctness),
            artifact: Id([0; 32]),
        },
        Invalid,
    );
    report(
        &mut k,
        Correctness,
        Finding::Review {
            critical: 0,
            high: 1,
            advisory: 0,
        },
    );
    assert_eq!(k.phase(), Phase::Blocked);
    let old = k.ticket().unwrap();
    propose(&mut k, 7);
    denied(
        &mut k,
        StartCheck {
            ticket: old,
            check: Tests,
            cost: cost(),
        },
        Stale,
    );
    start(&mut k, Correctness);
    denied(&mut k, a, Stale);
}
#[test]
fn cannot_launder_failures() {
    let mut k = checking();
    for i in 6..=8 {
        start(&mut k, Tests);
        report(
            &mut k,
            Tests,
            Finding::TestRun {
                runner_ok: true,
                passed: 0,
                collected: true,
            },
        );
        let ticket = k.ticket().unwrap();
        denied(
            &mut k,
            StartCheck {
                ticket,
                check: Tests,
                cost: cost(),
            },
            Duplicate,
        );
        if i < 8 {
            let draft = apply(&mut k, StartDraft { cost: cost() });
            denied(&mut k, Submit { draft, tree: id(6) }, Duplicate);
            denied(&mut k, Submit { draft, tree: id(3) }, Invalid);
            apply(
                &mut k,
                Submit {
                    draft,
                    tree: id(i + 1),
                },
            );
        }
    }
    denied(&mut k, StartDraft { cost: cost() }, RetryLimit);
}
#[test]
fn retry_budget_is_global() {
    let mut k = checking();
    for i in 0..2 {
        start(&mut k, Tests);
        report(&mut k, Tests, Finding::Infrastructure);
        start(&mut k, Tests);
        report(&mut k, Tests, Finding::Fail);
        propose(&mut k, 7 + i);
    }
    start(&mut k, Quality);
    report(&mut k, Quality, Finding::Infrastructure);
    let ticket = k.ticket().unwrap();
    denied(
        &mut k,
        StartCheck {
            ticket,
            check: Quality,
            cost: cost(),
        },
        RetryLimit,
    );
}
#[test]
fn no_idle_override_or_overflow() {
    let mut k = Kernel::freeze(contract()).unwrap();
    for available_mib in [None, Some(0), Some(2047)] {
        denied(
            &mut k,
            StartDraft {
                cost: Cost {
                    available_mib,
                    ..cost()
                },
            },
            WaitMemory,
        );
    }
    for tokens in [8001, u64::MAX] {
        denied(
            &mut k,
            StartDraft {
                cost: Cost { tokens, ..cost() },
            },
            Budget,
        )
    }
    let draft = apply(
        &mut k,
        StartDraft {
            cost: Cost {
                tokens: 8000,
                ..cost()
            },
        },
    );
    let ticket = apply(&mut k, Submit { draft, tree: id(8) });
    denied(
        &mut k,
        StartCheck {
            ticket,
            check: Tests,
            cost: Cost {
                tokens: 2001,
                ..cost()
            },
        },
        Budget,
    );
    assert_eq!(k.remaining_tokens(), 2000)
}
#[test]
fn invalidation_and_unknown_absorb() {
    for a in [Uncertain { reason: id(9) }, Invalidate { reason: id(9) }] {
        let mut k = ready();
        let yes = approve(&k);
        apply(&mut k, yes);
        assert_eq!(k.phase(), Phase::Approved);
        denied(&mut k, yes, WrongPhase);
        apply(&mut k, a);
        denied(&mut k, yes, WrongPhase);
        assert!(k.ticket().is_none());
    }
    let mut k = checking();
    start(&mut k, Security);
    start(&mut k, Quality);
    report(&mut k, Security, Finding::Unknown);
    assert_eq!(k.phase(), Phase::Suspended);
    assert_eq!(k.lease(Quality), None)
}
#[test]
fn approval_binds_observations() {
    let mut k = ready();
    let ticket = k.ticket().unwrap();
    let reviewed_head = k.head();
    let s = contract().snapshot;
    for observed in [
        Snapshot {
            environment: id(99),
            ..s
        },
        Snapshot {
            policy: id(99),
            ..s
        },
        Snapshot {
            baseline: id(99),
            ..s
        },
    ] {
        denied(
            &mut k,
            Approve {
                ticket,
                reviewed_head,
                observed,
            },
            Stale,
        );
    }
    denied(
        &mut k,
        Approve {
            ticket,
            reviewed_head: id(55),
            observed: s,
        },
        Stale,
    );
    let mut e = event(&k, approve(&k));
    e.actor = Actor::Supervisor;
    reject(&mut k, e, Forbidden);
    assert_eq!(k, ready());
}
#[test]
fn protection_truth_table() {
    use atlas_kernel::protection::Comparison;
    for base in 0u8..16 {
        for after in 0u8..16 {
            let c = Comparison {
                law_unchanged: true,
                protected_paths_unchanged: true,
                total: 4,
                previously_passing: base.count_ones() as u64,
                still_passing: (base & after).count_ones() as u64,
                newly_passing: (after & !base).count_ones() as u64,
            };
            assert_eq!(
                c.admissible(),
                (base & !after) == 0 && (after != base || after == 15)
            );
            assert!(
                !Comparison {
                    protected_paths_unchanged: false,
                    ..c
                }
                .admissible()
            );
            assert!(
                !Comparison {
                    law_unchanged: false,
                    ..c
                }
                .admissible()
            );
        }
    }
}
#[test]
fn no_phantom_jobs_outside_review() {
    let mut k = Kernel::freeze(contract()).unwrap();
    assert_eq!(k.pending().count(), 0);
    propose(&mut k, 6);
    assert_eq!(k.pending().count(), 11);
    apply(&mut k, Invalidate { reason: id(98) });
    assert_eq!(k.pending().count(), 0);
}
#[test]
fn no_reuse_of_draft_or_cross_run_lease() {
    let mut a = checking();
    let mut b = Kernel::freeze(Contract {
        run: id(87),
        ..contract()
    })
    .unwrap();
    let draft = apply(&mut b, StartDraft { cost: cost() });
    denied(
        &mut b,
        Submit {
            draft: id(32),
            tree: id(6),
        },
        Stale,
    );
    apply(&mut b, Submit { draft, tree: id(6) });
    let lease = start(&mut a, Tests);
    start(&mut b, Tests);
    denied(
        &mut b,
        Report {
            lease,
            check: Tests,
            finding: pass(Tests),
            artifact: id(90),
        },
        Stale,
    );
}
#[test]
fn protected_regression_overrides_successes() {
    let mut k = checking();
    for c in contract().required() {
        start(&mut k, c);
        let mut finding = pass(c);
        if let Finding::Protection(ref mut p) = finding {
            p.still_passing = 0;
        }
        report(&mut k, c, finding);
    }
    assert_eq!(k.phase(), Phase::Blocked)
}
#[test]
fn v5_gate_matches_actual_reducer_on_normalized_observations() {
    let mut green = 0;
    let rows = include_str!("../fixtures/legacy.txt");
    assert_eq!(rows.lines().count(), 2048);
    let c = Contract {
        combined: false,
        protected: false,
        ..contract()
    };
    for (i, row) in rows.lines().enumerate() {
        let severity = ["CRITICAL", "HIGH", "MEDIUM", "LOW"][i / 512];
        let blocking = matches!(severity, "CRITICAL" | "HIGH");
        let mask = i % 512;
        let bit = |b: u32| mask & (1usize << b) != 0;
        let mut k = Kernel::freeze(c).unwrap();
        propose(&mut k, 6);
        for check in c.required() {
            start(&mut k, check);
            let finding = match check {
                Correctness => Finding::Review {
                    critical: u32::from(bit(0) && severity == "CRITICAL"),
                    high: u32::from(bit(0) && severity == "HIGH"),
                    advisory: u32::from(bit(0) && !blocking),
                },
                Tests => Finding::TestRun {
                    runner_ok: bit(1),
                    passed: u64::from(bit(2)),
                    collected: bit(3),
                },
                Adequacy if bit(4) && blocking => Finding::Fail,
                Coverage if bit(5) && blocking => Finding::Fail,
                Scope if bit(6) || !bit(7) => Finding::Fail,
                Schema if bit(8) => Finding::Fail,
                _ => pass(check),
            };
            report(&mut k, check, finding);
        }
        let outcome = match k.phase() {
            Phase::Ready => {
                green += 1;
                "OK"
            }
            Phase::Blocked => "UNVERIFIED",
            other => panic!("unexpected phase {other:?}"),
        };
        assert_eq!(row, format!("{severity} {mask} {outcome}"));
    }
    assert_eq!(green, 18);
}

#[test]
fn planted_format_fault() {
  assert_eq!("atlas".len(), 5);
}
