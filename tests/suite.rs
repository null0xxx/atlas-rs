//! Decisions T1 to T3: what the recorded attempts to run the owner's suite mean.
//!
//! The expected results are written down by hand from the sentences of the
//! specification, one row for each. The rules never see them.
use atlas_kernel::evidence::old_tests::{Identity, Outcome, RecordedTest, TestList};
use atlas_kernel::evidence::suite::*;

const TIME: Attempt = Attempt::Time { limit_seconds: 60 };
const LONGER: Attempt = Attempt::Time { limit_seconds: 90 };
const MEMORY: Attempt = Attempt::Memory {
    limit_mib: 512,
    certain: true,
};

fn named(entries: &[(&str, Outcome)]) -> Attempt {
    Attempt::Named(TestList::complete(entries.iter().map(|(name, outcome)| {
        RecordedTest::new(Identity::new("tests/test_a.py", *name), *outcome)
    })))
}
fn green() -> Attempt {
    named(&[("one", Outcome::Passed), ("two", Outcome::Passed)])
}
fn totals(passed: u64, failed: u64) -> Attempt {
    Attempt::Totals { passed, failed }
}

/// Pass: an attempt cut off by time is repeated once and one stopped by memory is not,
/// after that the suite is missing, and nothing recorded later changes it (T2).
/// Refuses: a second repetition, a repetition after memory, a result that counts after
/// the suite was given up, and a missing suite that names the wrong reason.
#[test]
fn time_is_repeated_once_and_memory_is_not() {
    let time = Stop::Time { limit_seconds: 60 };
    let longer = Stop::Time { limit_seconds: 90 };
    let memory = Stop::Memory {
        limit_mib: 512,
        certain: true,
    };
    let finished = green();
    let count = totals(3, 1);
    // Each row is the shortest record that decides, and what it decides.
    let rows: Vec<(Vec<Attempt>, Step)> = vec![
        (vec![], Step::Run),
        (vec![TIME], Step::Run),
        (vec![TIME, LONGER], Step::Missing(longer)),
        (vec![LONGER, TIME], Step::Missing(time)),
        (vec![TIME, MEMORY], Step::Missing(memory)),
        (vec![TIME, finished.clone()], Step::Finished(&finished)),
        (vec![TIME, count.clone()], Step::Finished(&count)),
        (vec![MEMORY], Step::Missing(memory)),
        (vec![finished.clone()], Step::Finished(&finished)),
        (vec![count.clone()], Step::Finished(&count)),
    ];
    let later = [TIME, MEMORY, green(), totals(9, 9)];
    for (record, expected) in &rows {
        assert_eq!(&settle(record), expected, "{record:?}");
        if *expected == Step::Run {
            continue;
        }
        // The order in the record decides: what follows a settled suite never counts.
        for one in &later {
            for two in &later {
                let mut longer_record = record.clone();
                longer_record.push(one.clone());
                assert_eq!(&settle(&longer_record), expected, "{longer_record:?}");
                longer_record.push(two.clone());
                assert_eq!(&settle(&longer_record), expected, "{longer_record:?}");
            }
        }
    }
}

fn one_fails() -> Attempt {
    named(&[("one", Outcome::Failed), ("two", Outcome::Passed)])
}
fn both_fail() -> Attempt {
    named(&[("one", Outcome::Failed), ("two", Outcome::Failed)])
}
fn list(attempt: &Attempt) -> &TestList {
    match attempt {
        Attempt::Named(list) => list,
        other => panic!("not named: {other:?}"),
    }
}
fn id(name: &str) -> Identity {
    Identity::new("tests/test_a.py", name)
}
fn names<'a>(runs: Vec<&'a Attempt>, unstable: &[&str]) -> OriginalStep<'a> {
    OriginalStep::Settled(Original::Named {
        runs: runs.into_iter().map(list).collect(),
        unstable: unstable.iter().map(|name| id(name)).collect(),
    })
}
fn settled<'a>(suite: &'a [Attempt], stability: &'a [Attempt]) -> Original<'a> {
    match original(suite, stability) {
        OriginalStep::Settled(original) => original,
        other => panic!("not settled: {other:?}"),
    }
}
const STOPPED: Stop = Stop::Memory {
    limit_mib: 512,
    certain: true,
};
const CUT: Stop = Stop::Time { limit_seconds: 60 };

/// Pass: a green original runs once, a red one runs a second time, the tests that failed
/// in only one of the two runs are listed as unstable, and the second run removes no
/// failure of the first (T1). A suite that is cut off twice or stopped by memory is
/// missing already on the original (T2).
/// Refuses: a stability run after a green suite, none after a red one, an unstable test
/// that is not listed, a second run that replaces the first, and a count that forgets
/// the worse run.
#[test]
fn a_red_original_runs_twice_and_unstable_tests_are_listed() {
    let (g, r1, r3) = (green(), one_fails(), both_fail());
    let skipped = named(&[("one", Outcome::Skipped), ("two", Outcome::Passed)]);
    let only_two = named(&[("two", Outcome::Passed)]);
    let count = |failed| OriginalStep::Settled(Original::Totals { failed });
    let missing = |stop| OriginalStep::Settled(Original::Missing(stop));
    let rows: Vec<(Vec<Attempt>, Vec<Attempt>, OriginalStep)> = vec![
        (vec![], vec![], OriginalStep::RunSuite),
        (vec![TIME], vec![], OriginalStep::RunSuite),
        (vec![MEMORY], vec![], missing(STOPPED)),
        (vec![LONGER, TIME], vec![], missing(CUT)),
        // Green: once. A record of a second run is not used.
        (vec![g.clone()], vec![], names(vec![&g], &[])),
        (vec![g.clone()], vec![r1.clone()], names(vec![&g], &[])),
        (vec![g.clone()], vec![MEMORY], names(vec![&g], &[])),
        // Red: the stability run is a check of its own, with its own attempts.
        (vec![r1.clone()], vec![], OriginalStep::RunStability),
        (vec![r1.clone()], vec![TIME], OriginalStep::RunStability),
        (vec![r1.clone()], vec![LONGER, TIME], missing(CUT)),
        (vec![r1.clone()], vec![MEMORY], missing(STOPPED)),
        (
            vec![r1.clone()],
            vec![r1.clone()],
            names(vec![&r1, &r1], &[]),
        ),
        (
            vec![r1.clone()],
            vec![g.clone()],
            names(vec![&r1, &g], &["one"]),
        ),
        (
            vec![r1.clone()],
            vec![skipped.clone()],
            names(vec![&r1, &skipped], &["one"]),
        ),
        (
            vec![r1.clone()],
            vec![r3.clone()],
            names(vec![&r1, &r3], &["two"]),
        ),
        (
            vec![TIME, r1.clone()],
            vec![TIME, g.clone()],
            names(vec![&r1, &g], &["one"]),
        ),
        // A test that the second run does not list did not fail only sometimes. That
        // the two lists differ is for T4 to report.
        (
            vec![r1.clone()],
            vec![only_two.clone()],
            names(vec![&r1, &only_two], &[]),
        ),
        // Only totals: nothing can be named, the worse run is the original.
        (vec![totals(3, 0)], vec![], count(0)),
        (vec![totals(3, 0)], vec![totals(0, 3)], count(0)),
        (vec![totals(3, 1)], vec![], OriginalStep::RunStability),
        (vec![totals(3, 1)], vec![MEMORY], missing(STOPPED)),
        (vec![totals(3, 1)], vec![totals(2, 2)], count(2)),
        (vec![totals(2, 2)], vec![totals(3, 1)], count(2)),
        (vec![totals(2, 2)], vec![totals(4, 0)], count(2)),
        // Names in one run only: without names in both nothing can be compared by name.
        (vec![r1.clone()], vec![totals(0, 3)], count(3)),
        (vec![r3.clone()], vec![totals(4, 0)], count(2)),
        (vec![totals(3, 1)], vec![r3.clone()], count(2)),
        (vec![totals(1, 3)], vec![r1.clone()], count(3)),
    ];
    for (suite, stability, expected) in &rows {
        assert_eq!(
            &original(suite, stability),
            expected,
            "{suite:?} {stability:?}"
        );
    }
}

/// The suite and the stability run of the original, the attempts on the candidate, and
/// what they count as.
type CandidateRow<'a> = (Vec<Attempt>, Vec<Attempt>, Vec<Attempt>, Candidate<'a>);

/// Pass: totals never pass, more failures than on the original are a fault, the same
/// number or fewer leaves the check unverified, and tests that fail only sometimes count
/// as red on the original (T1, T3). Named results on both sides go on to T4 untouched.
/// Refuses: a pass from totals, a fault for the same number, no fault for one more, an
/// unstable test that is not counted, and a count compared with a missing original.
#[test]
fn totals_never_pass_and_more_failures_are_a_fault() {
    let (g, r1, r3) = (green(), one_fails(), both_fail());
    let three = named(&[
        ("one", Outcome::Failed),
        ("two", Outcome::Failed),
        ("new", Outcome::Failed),
    ]);
    let fault = |original, candidate| {
        Candidate::Counted(Count::Fault {
            original,
            candidate,
        })
    };
    let unverified = Candidate::Counted(Count::Unverified);
    let green_original = [g.clone()];
    let twice = named(&[("one", Outcome::Failed), ("one", Outcome::Failed)]);
    let unstable = ([r1.clone()], [g.clone()]);
    let red = ([r1.clone()], [r3.clone()]);
    let rows: Vec<CandidateRow> = vec![
        // Names on both sides: T4 decides.
        (green_original.to_vec(), [].to_vec(), vec![], Candidate::Run),
        (
            green_original.to_vec(),
            [].to_vec(),
            vec![TIME],
            Candidate::Run,
        ),
        (
            green_original.to_vec(),
            [].to_vec(),
            vec![r1.clone()],
            Candidate::Named(list(&r1)),
        ),
        (
            green_original.to_vec(),
            [].to_vec(),
            vec![TIME, g.clone()],
            Candidate::Named(list(&g)),
        ),
        (
            unstable.0.to_vec(),
            unstable.1.to_vec(),
            vec![r3.clone()],
            Candidate::Named(list(&r3)),
        ),
        // The candidate is missing, with its reason.
        (
            green_original.to_vec(),
            [].to_vec(),
            vec![MEMORY],
            Candidate::Missing(Missing::Candidate(STOPPED)),
        ),
        (
            [totals(3, 0)].to_vec(),
            [].to_vec(),
            vec![LONGER, TIME],
            Candidate::Missing(Missing::Candidate(CUT)),
        ),
        // A green named original, a candidate with totals.
        (
            green_original.to_vec(),
            [].to_vec(),
            vec![totals(2, 0)],
            unverified.clone(),
        ),
        (
            green_original.to_vec(),
            [].to_vec(),
            vec![totals(1, 1)],
            fault(0, 1),
        ),
        // One test failed in one of two runs: it counts as red.
        (
            unstable.0.to_vec(),
            unstable.1.to_vec(),
            vec![totals(1, 1)],
            unverified.clone(),
        ),
        (
            unstable.0.to_vec(),
            unstable.1.to_vec(),
            vec![totals(2, 0)],
            unverified.clone(),
        ),
        (
            unstable.0.to_vec(),
            unstable.1.to_vec(),
            vec![totals(0, 2)],
            fault(1, 2),
        ),
        // Two tests failed in at least one run.
        (
            red.0.to_vec(),
            red.1.to_vec(),
            vec![totals(0, 2)],
            unverified.clone(),
        ),
        (
            red.0.to_vec(),
            red.1.to_vec(),
            vec![totals(0, 3)],
            fault(2, 3),
        ),
        // Totals on the original.
        (
            [totals(3, 0)].to_vec(),
            [].to_vec(),
            vec![totals(3, 0)],
            unverified.clone(),
        ),
        (
            [totals(3, 0)].to_vec(),
            [].to_vec(),
            vec![totals(2, 1)],
            fault(0, 1),
        ),
        (
            [totals(3, 0)].to_vec(),
            [].to_vec(),
            vec![g.clone()],
            unverified.clone(),
        ),
        (
            [totals(3, 0)].to_vec(),
            [].to_vec(),
            vec![r1.clone()],
            fault(0, 1),
        ),
        (
            [totals(1, 2)].to_vec(),
            [totals(2, 1)].to_vec(),
            vec![totals(1, 2)],
            unverified.clone(),
        ),
        (
            [totals(1, 2)].to_vec(),
            [totals(2, 1)].to_vec(),
            vec![totals(2, 1)],
            unverified.clone(),
        ),
        (
            [totals(1, 2)].to_vec(),
            [totals(2, 1)].to_vec(),
            vec![totals(0, 3)],
            fault(2, 3),
        ),
        (
            [totals(1, 2)].to_vec(),
            [totals(2, 1)].to_vec(),
            vec![r3.clone()],
            unverified.clone(),
        ),
        (
            [totals(1, 2)].to_vec(),
            [totals(2, 1)].to_vec(),
            vec![three.clone()],
            fault(2, 3),
        ),
        // A test that a run lists twice is one test.
        (
            [totals(3, 1)].to_vec(),
            [totals(3, 1)].to_vec(),
            vec![twice.clone()],
            unverified.clone(),
        ),
        // A missing original: a named candidate still goes to T4, which reports what
        // it can. A count has nothing to be compared with.
        ([MEMORY].to_vec(), [].to_vec(), vec![], Candidate::Run),
        (
            [MEMORY].to_vec(),
            [].to_vec(),
            vec![r1.clone()],
            Candidate::Named(list(&r1)),
        ),
        (
            [MEMORY].to_vec(),
            [].to_vec(),
            vec![totals(0, 9)],
            Candidate::Missing(Missing::Original(STOPPED)),
        ),
        (
            [r1.clone()].to_vec(),
            [LONGER, TIME].to_vec(),
            vec![totals(3, 0)],
            Candidate::Missing(Missing::Original(CUT)),
        ),
        (
            [MEMORY].to_vec(),
            [].to_vec(),
            vec![LONGER, TIME],
            Candidate::Missing(Missing::Candidate(CUT)),
        ),
    ];
    for (suite, stability, attempts, expected) in &rows {
        let original = &settled(suite, stability);
        assert_eq!(
            &candidate(original, attempts),
            expected,
            "{original:?} {attempts:?}"
        );
    }
}

/// Pass: the person reads why a run was stopped or is red, with the limit, and whether
/// memory was the cause for certain. The approval says when Ready is out of reach.
/// Refuses: a red run without a reason, a limit that is not named, a probable cause
/// reported as certain, and an original without names that promises Ready.
#[test]
fn the_person_reads_why_a_run_was_stopped() {
    let probable = Attempt::Memory {
        limit_mib: 8192,
        certain: false,
    };
    let only_skipped = named(&[("one", Outcome::Skipped)]);
    let rows: Vec<(Attempt, Option<&str>)> = vec![
        (MEMORY, Some("stopped at the memory limit of 512 MiB")),
        (
            probable,
            Some("probably stopped at the memory limit of 8192 MiB, which could not be confirmed"),
        ),
        (TIME, Some("cut off at the time limit of 60 seconds")),
        (named(&[]), Some("ended without a test that passed")),
        (only_skipped, Some("ended without a test that passed")),
        (totals(0, 0), Some("ended without a test that passed")),
        (one_fails(), Some("ended with failed tests")),
        (both_fail(), Some("ended with failed tests")),
        (totals(0, 2), Some("ended with failed tests")),
        (totals(5, 1), Some("ended with failed tests")),
        (green(), None),
        (totals(5, 0), None),
    ];
    for (attempt, expected) in &rows {
        let sentence = attempt.stop().map(|stop| stop.to_string());
        assert_eq!(sentence.as_deref(), *expected, "{attempt:?}");
    }

    let reach = |suite: &[Attempt], stability: &[Attempt]| {
        settled(suite, stability)
            .out_of_reach()
            .map(|why| why.to_string())
    };
    assert_eq!(reach(&[green()], &[]), None);
    assert_eq!(reach(&[one_fails()], &[green()]), None);
    assert_eq!(
        reach(&[TIME, LONGER], &[]).as_deref(),
        Some(
            "Ready is out of reach: the tests of the original were cut off at the time limit of 90 seconds"
        )
    );
    assert_eq!(
        reach(&[one_fails()], &[MEMORY]).as_deref(),
        Some(
            "Ready is out of reach: the tests of the original were stopped at the memory limit of 512 MiB"
        )
    );
    assert_eq!(
        reach(&[totals(4, 0)], &[]).as_deref(),
        Some("Ready is out of reach: the tests print only totals and name no test")
    );
}

/// Pass: in every record of up to two attempts for each of the three checks, a count
/// never becomes a pass, a fault is only what was counted as more, a missing original
/// is never compared, and a green original has one run and a red one two.
/// Refuses: any combination of attempts, also one that no table row names, in which
/// totals reach T4 as if they were names or a fault is reported that was not measured.
#[test]
fn no_record_turns_a_count_into_a_pass() {
    let alphabet = [
        TIME,
        MEMORY,
        green(),
        one_fails(),
        both_fail(),
        totals(3, 0),
        totals(2, 1),
        totals(1, 2),
    ];
    let mut records: Vec<Vec<Attempt>> = vec![vec![]];
    for one in &alphabet {
        records.push(vec![one.clone()]);
        for two in &alphabet {
            records.push(vec![one.clone(), two.clone()]);
        }
    }
    let counts = |step: &Step| matches!(step, Step::Finished(Attempt::Totals { .. }));
    let red = |step: &Step| match step {
        Step::Finished(Attempt::Named(list)) => list
            .tests
            .iter()
            .filter(|test| test.outcome == Outcome::Failed)
            .count() as u64,
        Step::Finished(Attempt::Totals { failed, .. }) => *failed,
        _ => 0,
    };
    let mut seen = 0;
    for suite in &records {
        for stability in &records {
            let original = match original(suite, stability) {
                OriginalStep::Settled(original) => original,
                OriginalStep::RunSuite => {
                    assert_eq!(settle(suite), Step::Run);
                    continue;
                }
                OriginalStep::RunStability => {
                    assert!(red(&settle(suite)) > 0);
                    assert_eq!(settle(stability), Step::Run);
                    continue;
                }
            };
            let first = settle(suite);
            let second = settle(stability);
            let twice = red(&first) > 0;
            match &original {
                Original::Named { runs, unstable } => {
                    assert!(!counts(&first) && !(twice && counts(&second)));
                    assert_eq!(runs.len(), if twice { 2 } else { 1 });
                    assert!(twice || unstable.is_empty());
                }
                Original::Totals { failed } => {
                    assert!(counts(&first) || (twice && counts(&second)));
                    assert!(*failed >= red(&first));
                    assert!(!twice || *failed >= red(&second));
                }
                Original::Missing(_) => assert!(
                    matches!(first, Step::Missing(_))
                        || (twice && matches!(second, Step::Missing(_)))
                ),
            }
            for attempts in &records {
                seen += 1;
                let run = settle(attempts);
                match candidate(&original, attempts) {
                    Candidate::Run => assert_eq!(run, Step::Run),
                    Candidate::Named(_) => {
                        assert!(!counts(&run));
                        assert!(!matches!(original, Original::Totals { .. }));
                    }
                    Candidate::Counted(count) => {
                        assert!(!matches!(original, Original::Missing(_)));
                        assert!(counts(&run) || matches!(original, Original::Totals { .. }));
                        if let Count::Fault {
                            original: before,
                            candidate: after,
                        } = count
                        {
                            assert!(after > before);
                            assert_eq!(after, red(&run));
                            assert!(before >= red(&first));
                        }
                    }
                    Candidate::Missing(Missing::Candidate(_)) => {
                        assert!(matches!(run, Step::Missing(_)))
                    }
                    Candidate::Missing(Missing::Original(_)) => {
                        assert!(matches!(original, Original::Missing(_)) && counts(&run))
                    }
                }
            }
        }
    }
    // 73 records for each check; the loop must really have visited the settled ones.
    assert_eq!(records.len(), 73);
    assert!(seen > 100_000, "{seen}");
}
