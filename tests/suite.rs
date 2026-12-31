//! Decisions T1 to T3: what the recorded attempts to run the owner's suite mean.
//!
//! The expected results are written down by hand and the rules never see them.
//! Most rows follow from a sentence of T1 to T3. Where the text leaves a case
//! open, the comment above the row says what was chosen.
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
fn two_fails() -> Attempt {
    named(&[("one", Outcome::Passed), ("two", Outcome::Failed)])
}
fn both_fail() -> Attempt {
    named(&[("one", Outcome::Failed), ("two", Outcome::Failed)])
}
/// The same list as `one_fails`, recorded as incomplete.
fn cut_list() -> Attempt {
    Attempt::Named(TestList::incomplete([
        RecordedTest::new(id("one"), Outcome::Failed),
        RecordedTest::new(id("two"), Outcome::Passed),
    ]))
}
/// An incomplete list without a failure.
fn cut_green() -> Attempt {
    Attempt::Named(TestList::incomplete([RecordedTest::new(
        id("two"),
        Outcome::Passed,
    )]))
}
/// A list that names the failed test twice.
fn twice() -> Attempt {
    named(&[("one", Outcome::Failed), ("one", Outcome::Failed)])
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
fn count<'a>(red: Option<u64>, some: bool) -> OriginalStep<'a> {
    OriginalStep::Settled(Original::Totals { red, some })
}
fn missing<'a>(check: Check, stop: Stop, first: Option<&'a Attempt>) -> OriginalStep<'a> {
    OriginalStep::Settled(Original::Missing {
        check,
        stop,
        first: first.map(list),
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
const MAYBE: Stop = Stop::Memory {
    limit_mib: 8192,
    certain: false,
};
const PROBABLE: Attempt = Attempt::Memory {
    limit_mib: 8192,
    certain: false,
};
const CUT: Stop = Stop::Time { limit_seconds: 60 };

/// Pass: an original without a failure runs once, a red one runs a second time, the
/// tests that failed in one run and are named without a failure in the other are listed
/// as unstable, and the second run removes no failure of the first (T1). A suite that
/// is cut off twice or stopped by memory is missing already on the original, and the
/// record says which of the two checks it was (T2).
/// Refuses: a stability run after a suite without a failure, none after a red one, an
/// unstable test that is not listed, a test listed as unstable that the other run does
/// not name, a second run that replaces the first, and a number that is too small.
#[test]
fn a_red_original_runs_twice_and_unstable_tests_are_listed() {
    let (g, r1, r2, r3) = (green(), one_fails(), two_fails(), both_fail());
    let skipped = named(&[("one", Outcome::Skipped), ("two", Outcome::Passed)]);
    let expected = named(&[("one", Outcome::ExpectedFailure), ("two", Outcome::Passed)]);
    let only_two = named(&[("two", Outcome::Passed)]);
    let empty = named(&[]);
    let (cut, calm, dup) = (cut_list(), cut_green(), twice());
    let rows: Vec<(Vec<Attempt>, Vec<Attempt>, OriginalStep)> = vec![
        (vec![], vec![], OriginalStep::RunSuite),
        (vec![TIME], vec![], OriginalStep::RunSuite),
        (vec![MEMORY], vec![], missing(Check::Suite, STOPPED, None)),
        (vec![PROBABLE], vec![], missing(Check::Suite, MAYBE, None)),
        (vec![LONGER, TIME], vec![], missing(Check::Suite, CUT, None)),
        // No failure: once. A record of a second run is not used.
        (vec![g.clone()], vec![], names(vec![&g], &[])),
        (vec![g.clone()], vec![r1.clone()], names(vec![&g], &[])),
        (vec![g.clone()], vec![MEMORY], names(vec![&g], &[])),
        (vec![calm.clone()], vec![], names(vec![&calm], &[])),
        // "If anything fails": a skipped or expected failure and an empty list are no
        // failure. What an original without a passing test means belongs to T9.
        (vec![skipped.clone()], vec![], names(vec![&skipped], &[])),
        (vec![expected.clone()], vec![], names(vec![&expected], &[])),
        (vec![empty.clone()], vec![], names(vec![&empty], &[])),
        // Red: the stability run is a check of its own, with its own attempts.
        (vec![r1.clone()], vec![], OriginalStep::RunStability),
        (vec![r1.clone()], vec![TIME], OriginalStep::RunStability),
        (vec![cut.clone()], vec![], OriginalStep::RunStability),
        // If it is missing, the red first run is kept for T4.
        (
            vec![r1.clone()],
            vec![LONGER, TIME],
            missing(Check::Stability, CUT, Some(&r1)),
        ),
        (
            vec![r1.clone()],
            vec![MEMORY],
            missing(Check::Stability, STOPPED, Some(&r1)),
        ),
        (
            vec![r1.clone()],
            vec![PROBABLE],
            missing(Check::Stability, MAYBE, Some(&r1)),
        ),
        (
            vec![totals(3, 1)],
            vec![MEMORY],
            missing(Check::Stability, STOPPED, None),
        ),
        // Both runs named their tests.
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
            vec![expected.clone()],
            names(vec![&r1, &expected], &["one"]),
        ),
        (
            vec![r1.clone()],
            vec![r3.clone()],
            names(vec![&r1, &r3], &["two"]),
        ),
        (
            vec![r3.clone()],
            vec![r1.clone()],
            names(vec![&r3, &r1], &["two"]),
        ),
        // Each run failed in another test: both fail only sometimes.
        (
            vec![r1.clone()],
            vec![r2.clone()],
            names(vec![&r1, &r2], &["one", "two"]),
        ),
        (
            vec![r2.clone()],
            vec![r1.clone()],
            names(vec![&r2, &r1], &["one", "two"]),
        ),
        (
            vec![TIME, r1.clone()],
            vec![TIME, g.clone()],
            names(vec![&r1, &g], &["one"]),
        ),
        // A test that the other run does not name was not seen without a failure.
        (
            vec![r1.clone()],
            vec![only_two.clone()],
            names(vec![&r1, &only_two], &[]),
        ),
        (
            vec![r1.clone()],
            vec![calm.clone()],
            names(vec![&r1, &calm], &[]),
        ),
        // An incomplete list that names the test without a failure is enough.
        (
            vec![r2.clone()],
            vec![calm.clone()],
            names(vec![&r2, &calm], &["two"]),
        ),
        (
            vec![cut.clone()],
            vec![cut.clone()],
            names(vec![&cut, &cut], &[]),
        ),
        (
            vec![dup.clone()],
            vec![dup.clone()],
            names(vec![&dup, &dup], &[]),
        ),
        // Only totals: the larger number of the two runs counts as red.
        (vec![totals(3, 0)], vec![], count(Some(0), false)),
        (
            vec![totals(3, 0)],
            vec![totals(0, 3)],
            count(Some(0), false),
        ),
        (vec![totals(0, 0)], vec![], count(Some(0), false)),
        (vec![totals(3, 1)], vec![], OriginalStep::RunStability),
        (
            vec![totals(3, 1)],
            vec![totals(3, 1)],
            count(Some(1), false),
        ),
        (
            vec![totals(3, 1)],
            vec![totals(2, 2)],
            count(Some(2), false),
        ),
        (
            vec![totals(2, 2)],
            vec![totals(3, 1)],
            count(Some(2), false),
        ),
        (
            vec![totals(2, 2)],
            vec![totals(4, 0)],
            count(Some(2), false),
        ),
        // Names in one run only: compared by numbers.
        (vec![r1.clone()], vec![totals(0, 3)], count(Some(3), true)),
        (vec![r3.clone()], vec![totals(4, 0)], count(Some(2), true)),
        (vec![totals(3, 1)], vec![r3.clone()], count(Some(2), true)),
        (vec![totals(1, 3)], vec![r1.clone()], count(Some(3), true)),
        // A list that is incomplete or names a test twice has no number.
        (vec![totals(3, 1)], vec![dup.clone()], count(None, true)),
        (vec![cut.clone()], vec![totals(3, 1)], count(None, true)),
        (vec![totals(3, 1)], vec![calm.clone()], count(None, true)),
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
/// number or fewer leaves the check unverified, and tests that fail only sometimes
/// count as red on the original (T1, T3). Names on both sides go on to T4, and the
/// numbers are compared as well.
/// Refuses: names handed to T4 where one side printed totals, a fault for the same
/// number, no fault for one more failure, an unstable test that is not counted, and a
/// number compared with an original that is missing or incomplete.
#[test]
fn totals_never_pass_and_more_failures_are_a_fault() {
    let (g, r1, r2, r3) = (green(), one_fails(), two_fails(), both_fail());
    let three = named(&[
        ("one", Outcome::Failed),
        ("two", Outcome::Failed),
        ("new", Outcome::Failed),
    ]);
    let grown = named(&[
        ("one", Outcome::Failed),
        ("two", Outcome::Passed),
        ("new", Outcome::Failed),
    ]);
    let only_two = named(&[("two", Outcome::Passed)]);
    let (cut, calm, dup) = (cut_list(), cut_green(), twice());
    let mixed = named(&[("one", Outcome::Failed), ("one", Outcome::Passed)]);
    let files = Attempt::Named(TestList::complete([
        RecordedTest::new(Identity::new("a.py", "one"), Outcome::Failed),
        RecordedTest::new(Identity::new("b.py", "one"), Outcome::Failed),
    ]));
    let params = Attempt::Named(TestList::complete([
        RecordedTest::new(id("one").with_parameters(["1"]), Outcome::Failed),
        RecordedTest::new(id("one").with_parameters(["2"]), Outcome::Failed),
    ]));
    let fault = |original, candidate| {
        Ok(Count::Fault {
            original,
            candidate,
        })
    };
    let same = Ok(Count::Unverified);
    let t4 = |attempt, count| Candidate::Finished {
        names: Some(list(attempt)),
        count,
    };
    let number = |count| Candidate::Finished { names: None, count };
    let stopped = |check, stop| Err(Gap::Stopped { check, stop });
    let v = |attempts: &[&Attempt]| attempts.iter().map(|a| (*a).clone()).collect::<Vec<_>>();
    let rows: Vec<CandidateRow> = vec![
        // Names on both sides: T4 decides, and the numbers are compared too.
        (v(&[&g]), v(&[]), v(&[]), Candidate::Run),
        (v(&[&g]), v(&[]), v(&[&TIME]), Candidate::Run),
        (v(&[&g]), v(&[]), v(&[&TIME, &g]), t4(&g, same)),
        (v(&[&g]), v(&[]), v(&[&r1]), t4(&r1, fault(0, 1))),
        (v(&[&r1]), v(&[&g]), v(&[&r1]), t4(&r1, same)),
        (v(&[&r1]), v(&[&g]), v(&[&r3]), t4(&r3, fault(1, 2))),
        // The candidate is missing, with its reason.
        (v(&[&g]), v(&[]), v(&[&MEMORY]), Candidate::Missing(STOPPED)),
        (v(&[&g]), v(&[]), v(&[&PROBABLE]), Candidate::Missing(MAYBE)),
        (
            v(&[&totals(3, 0)]),
            v(&[]),
            v(&[&LONGER, &TIME]),
            Candidate::Missing(CUT),
        ),
        (
            v(&[&MEMORY]),
            v(&[]),
            v(&[&LONGER, &TIME]),
            Candidate::Missing(CUT),
        ),
        // A named original without a failure, a candidate with totals.
        (v(&[&g]), v(&[]), v(&[&totals(2, 0)]), number(same)),
        (v(&[&g]), v(&[]), v(&[&totals(1, 1)]), number(fault(0, 1))),
        // One test failed in one of two named runs: it counts as red.
        (v(&[&r1]), v(&[&g]), v(&[&totals(1, 1)]), number(same)),
        (v(&[&r1]), v(&[&g]), v(&[&totals(2, 0)]), number(same)),
        (
            v(&[&r1]),
            v(&[&g]),
            v(&[&totals(0, 2)]),
            number(fault(1, 2)),
        ),
        // Two tests failed in at least one of two named runs, also in different runs.
        (v(&[&r1]), v(&[&r3]), v(&[&totals(0, 2)]), number(same)),
        (
            v(&[&r1]),
            v(&[&r3]),
            v(&[&totals(0, 3)]),
            number(fault(2, 3)),
        ),
        (v(&[&r1]), v(&[&r2]), v(&[&totals(0, 2)]), number(same)),
        (
            v(&[&r1]),
            v(&[&r2]),
            v(&[&totals(0, 3)]),
            number(fault(2, 3)),
        ),
        // Totals on the original, no failure: any failure is a fault. Names of the
        // candidate alone never go to T4.
        (
            v(&[&totals(3, 0)]),
            v(&[]),
            v(&[&totals(3, 0)]),
            number(same),
        ),
        (
            v(&[&totals(3, 0)]),
            v(&[]),
            v(&[&totals(2, 1)]),
            number(fault(0, 1)),
        ),
        (v(&[&totals(3, 0)]), v(&[]), v(&[&g]), number(same)),
        (v(&[&totals(3, 0)]), v(&[]), v(&[&r1]), number(fault(0, 1))),
        // An incomplete list, or one that names a test twice, shows at least one
        // failure.
        (v(&[&totals(3, 0)]), v(&[]), v(&[&cut]), number(fault(0, 1))),
        (v(&[&totals(3, 0)]), v(&[]), v(&[&dup]), number(fault(0, 1))),
        (
            v(&[&totals(3, 1)]),
            v(&[&totals(4, 0)]),
            v(&[&dup]),
            number(same),
        ),
        // Totals in both runs: the same number of failures, one more failure.
        (
            v(&[&totals(3, 1)]),
            v(&[&totals(3, 1)]),
            v(&[&totals(3, 1)]),
            number(same),
        ),
        (
            v(&[&totals(3, 1)]),
            v(&[&totals(3, 1)]),
            v(&[&totals(4, 0)]),
            number(same),
        ),
        (
            v(&[&totals(3, 1)]),
            v(&[&totals(3, 1)]),
            v(&[&totals(2, 2)]),
            number(fault(1, 2)),
        ),
        // Two runs with different numbers: the larger counts.
        (
            v(&[&totals(1, 2)]),
            v(&[&totals(2, 1)]),
            v(&[&totals(1, 2)]),
            number(same),
        ),
        (
            v(&[&totals(2, 1)]),
            v(&[&totals(1, 2)]),
            v(&[&totals(0, 3)]),
            number(fault(2, 3)),
        ),
        (
            v(&[&totals(1, 2)]),
            v(&[&totals(2, 1)]),
            v(&[&r3]),
            number(same),
        ),
        (
            v(&[&totals(1, 2)]),
            v(&[&totals(2, 1)]),
            v(&[&three]),
            number(fault(2, 3)),
        ),
        // One run of the original named its tests, the other did not: only numbers.
        (v(&[&r1]), v(&[&totals(1, 1)]), v(&[&r1]), number(same)),
        (
            v(&[&r1]),
            v(&[&totals(1, 1)]),
            v(&[&r3]),
            number(fault(1, 2)),
        ),
        (
            v(&[&totals(1, 1)]),
            v(&[&r1]),
            v(&[&totals(0, 2)]),
            number(fault(1, 2)),
        ),
        (
            v(&[&totals(1, 1)]),
            v(&[&r3]),
            v(&[&totals(0, 2)]),
            number(same),
        ),
        // A test that the original names twice may be two tests: no number.
        (
            v(&[&dup]),
            v(&[&dup]),
            v(&[&totals(0, 9)]),
            number(Err(Gap::NotCountable)),
        ),
        (
            v(&[&mixed]),
            v(&[&mixed]),
            v(&[&totals(0, 2)]),
            number(Err(Gap::NotCountable)),
        ),
        (
            v(&[&totals(3, 1)]),
            v(&[&dup]),
            v(&[&totals(0, 9)]),
            number(Err(Gap::NotCountable)),
        ),
        // The whole identity counts: the same name in two files, or with two
        // parameters, is two tests.
        (
            v(&[&totals(3, 0)]),
            v(&[]),
            v(&[&files]),
            number(fault(0, 2)),
        ),
        (
            v(&[&totals(3, 0)]),
            v(&[]),
            v(&[&params]),
            number(fault(0, 2)),
        ),
        // The two runs do not name the same tests. T4 calls that missing, and the
        // numbers still show one more failure.
        (
            v(&[&r1]),
            v(&[&only_two]),
            v(&[&grown]),
            t4(&grown, fault(1, 2)),
        ),
        // An incomplete original is never the measure of a fault.
        (
            v(&[&cut]),
            v(&[&cut]),
            v(&[&totals(0, 9)]),
            number(Err(Gap::NotCountable)),
        ),
        (
            v(&[&calm]),
            v(&[]),
            v(&[&totals(1, 1)]),
            number(Err(Gap::NotCountable)),
        ),
        (
            v(&[&cut]),
            v(&[&totals(3, 1)]),
            v(&[&totals(0, 9)]),
            number(Err(Gap::NotCountable)),
        ),
        (
            v(&[&totals(3, 1)]),
            v(&[&calm]),
            v(&[&three]),
            number(Err(Gap::NotCountable)),
        ),
        (
            v(&[&cut]),
            v(&[&cut]),
            v(&[&three]),
            t4(&three, Err(Gap::NotCountable)),
        ),
        // A missing original: names still go to T4, and no number can be compared.
        (v(&[&MEMORY]), v(&[]), v(&[]), Candidate::Run),
        (
            v(&[&MEMORY]),
            v(&[]),
            v(&[&r1]),
            t4(&r1, stopped(Check::Suite, STOPPED)),
        ),
        (
            v(&[&r1]),
            v(&[&MEMORY]),
            v(&[&r3]),
            t4(&r3, stopped(Check::Stability, STOPPED)),
        ),
        (
            v(&[&MEMORY]),
            v(&[]),
            v(&[&totals(0, 9)]),
            number(stopped(Check::Suite, STOPPED)),
        ),
        (
            v(&[&r1]),
            v(&[&LONGER, &TIME]),
            v(&[&totals(3, 0)]),
            number(stopped(Check::Stability, CUT)),
        ),
        (
            v(&[&totals(3, 1)]),
            v(&[&PROBABLE]),
            v(&[&totals(0, 9)]),
            number(stopped(Check::Stability, MAYBE)),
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

/// Pass: with the runs that go on to T4, an original whose stability run is missing
/// stays missing evidence and never a pass, and T4 still reports what it can see.
/// Refuses: a red first run that is thrown away with what it shows, and a run without
/// a failure handed to T4 alone as if it were the whole original.
#[test]
fn what_goes_on_to_t4_never_passes() {
    use atlas_kernel::evidence::old_tests::{Context, Fate, decide};
    let (g, r1, r3) = (green(), one_fails(), both_fail());
    let gone = named(&[("one", Outcome::Failed)]);
    let (red, whole) = ([r1.clone()], [g.clone()]);
    let fates = |suite: &[Attempt], stability: &[Attempt], attempt: &Attempt| {
        let original = settled(suite, stability);
        let Candidate::Finished {
            names: Some(after), ..
        } = candidate(&original, std::slice::from_ref(attempt))
        else {
            panic!("no names");
        };
        let runs: Vec<TestList> = original.runs().into_iter().cloned().collect();
        let report = decide(Some(&runs), Some(after), &Context::new());
        (report.missing(), report.fate(&id("two")))
    };
    // Whole original, for comparison: no evidence is missing.
    assert_eq!(fates(&whole, &[], &g), (false, Some(Fate::StillPassing)));
    // The stability run is missing: evidence is missing, and T4 reports what it sees.
    assert_eq!(
        fates(&red, &[MEMORY], &r3),
        (true, Some(Fate::FailedAfterPass))
    );
    assert_eq!(fates(&red, &[MEMORY], &gone), (true, Some(Fate::Removed)));
    // A candidate without a failure never passes against a missing original.
    assert!(fates(&red, &[MEMORY], &g).0);
    assert!(fates(&[MEMORY], &[], &g).0);
    // Nothing goes to T4 from an original that is compared by numbers, and a second
    // run is never handed over alone.
    assert!(settled(&red, &[totals(1, 1)]).runs().is_empty());
    assert!(settled(&[totals(3, 1)], &whole).runs().is_empty());
    assert!(settled(&[totals(3, 1)], &[MEMORY]).runs().is_empty());
    assert!(settled(&[MEMORY], &[]).runs().is_empty());
}

/// Pass: the person reads why a run was stopped or is red, with the limit, and whether
/// memory was the cause for certain. The approval says when Ready is out of reach, and
/// which of the two checks on the original was stopped.
/// Refuses: a red run without a reason, a limit that is not named, a probable cause
/// reported as certain, and an original without whole lists of names that promises
/// Ready.
#[test]
fn the_person_reads_why_a_run_was_stopped() {
    let only_skipped = named(&[("one", Outcome::Skipped)]);
    let only_expected = named(&[("one", Outcome::ExpectedFailure)]);
    let no_pass = named(&[("one", Outcome::Failed)]);
    let only_two = named(&[("two", Outcome::Passed)]);
    let other = named(&[("one", Outcome::Failed), ("three", Outcome::Passed)]);
    let same_twice = named(&[("one", Outcome::Passed), ("one", Outcome::Passed)]);
    let probable = "probably stopped at the memory limit of 8192 MiB, which could not be confirmed";
    let rows: Vec<(Attempt, Option<&str>)> = vec![
        (MEMORY, Some("stopped at the memory limit of 512 MiB")),
        (PROBABLE, Some(probable)),
        (TIME, Some("cut off at the time limit of 60 seconds")),
        (named(&[]), Some("ended without a test that passed")),
        (only_skipped, Some("ended without a test that passed")),
        (only_expected, Some("ended without a test that passed")),
        (totals(0, 0), Some("ended without a test that passed")),
        (one_fails(), Some("ended with failed tests")),
        (no_pass, Some("ended with failed tests")),
        (cut_list(), Some("ended with failed tests")),
        (totals(0, 2), Some("ended with failed tests")),
        (totals(5, 1), Some("ended with failed tests")),
        (green(), None),
        (totals(5, 0), None),
        // An incomplete list without a failure does not show that no test passed, nor
        // that all did.
        (
            cut_green(),
            Some("ended with an incomplete list of its tests"),
        ),
        (
            Attempt::Named(TestList::incomplete([])),
            Some("ended with an incomplete list of its tests"),
        ),
    ];
    for (attempt, expected) in &rows {
        let sentence = attempt.stop().map(|stop| stop.to_string());
        assert_eq!(sentence.as_deref(), *expected, "{attempt:?}");
    }
    // The reason of a missing suite is the one of the attempt that settled it.
    assert_eq!(settle(&[PROBABLE]), Step::Missing(MAYBE));
    assert_eq!(settle(&[TIME, PROBABLE]), Step::Missing(MAYBE));

    let reach = |suite: &[Attempt], stability: &[Attempt]| {
        settled(suite, stability)
            .out_of_reach()
            .map(|why| why.to_string())
    };
    let start = "Ready is out of reach: ";
    let totals_only = "the tests print only totals and name no test";
    let not_every = "not every run of the tests named its tests";
    let lists =
        "the lists of the tests of the original are incomplete, name a test twice or differ";
    let second = "the second run of the tests of the original was";
    let rows: Vec<(Vec<Attempt>, Vec<Attempt>, Option<String>)> = vec![
        (vec![green()], vec![], None),
        (vec![one_fails()], vec![green()], None),
        (vec![one_fails()], vec![two_fails()], None),
        (
            vec![TIME, LONGER],
            vec![],
            Some("the tests of the original were cut off at the time limit of 90 seconds".into()),
        ),
        (
            vec![PROBABLE],
            vec![],
            Some(format!("the tests of the original were {probable}")),
        ),
        (
            vec![one_fails()],
            vec![MEMORY],
            Some(format!("{second} stopped at the memory limit of 512 MiB")),
        ),
        (
            vec![one_fails()],
            vec![PROBABLE],
            Some(format!("{second} {probable}")),
        ),
        (vec![totals(4, 0)], vec![], Some(totals_only.into())),
        (
            vec![totals(3, 1)],
            vec![totals(3, 1)],
            Some(totals_only.into()),
        ),
        (
            vec![totals(3, 1)],
            vec![one_fails()],
            Some(not_every.into()),
        ),
        (
            vec![one_fails()],
            vec![totals(3, 1)],
            Some(not_every.into()),
        ),
        // Lists that T4 does not take for a whole original.
        (vec![cut_green()], vec![], Some(lists.into())),
        (vec![cut_list()], vec![cut_list()], Some(lists.into())),
        (vec![one_fails()], vec![cut_list()], Some(lists.into())),
        (vec![twice()], vec![twice()], Some(lists.into())),
        (vec![one_fails()], vec![only_two], Some(lists.into())),
        // The same number of tests under other names, and a test named twice without
        // a failure.
        (vec![one_fails()], vec![other], Some(lists.into())),
        (vec![same_twice], vec![], Some(lists.into())),
    ];
    for (suite, stability, expected) in &rows {
        let expected = expected.as_ref().map(|rest| format!("{start}{rest}"));
        assert_eq!(reach(suite, stability), expected, "{suite:?} {stability:?}");
    }
}

/// Pass: in every record of up to two attempts for each of the three checks, a count
/// never becomes a pass, a fault is only what the numbers of the records show, a missing
/// or incomplete original is never compared, and what goes on to T4 without a whole
/// original is nothing or one red run.
/// Refuses: any combination of these attempts, also one that no table row names, in
/// which totals reach T4 as if they were names or a fault is reported that the numbers
/// do not show.
#[test]
fn no_record_turns_a_count_into_a_pass() {
    let alphabet = [
        TIME,
        MEMORY,
        green(),
        one_fails(),
        two_fails(),
        both_fail(),
        cut_list(),
        cut_green(),
        twice(),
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
    let cut = |step: &Step| match step {
        Step::Finished(Attempt::Named(list)) => {
            let twice = list.tests.len() == 2 && list.tests[0].identity == list.tests[1].identity;
            !list.complete || twice
        }
        _ => false,
    };
    // The failed entries of a run, and the names of its failed tests.
    let red = |step: &Step| match step {
        Step::Finished(Attempt::Named(list)) => {
            let failed = list
                .tests
                .iter()
                .filter(|test| test.outcome == Outcome::Failed);
            let names: std::collections::BTreeSet<String> = failed
                .clone()
                .map(|test| test.identity.name.clone())
                .collect();
            (failed.count() as u64, names)
        }
        Step::Finished(Attempt::Totals { failed, .. }) => (*failed, Default::default()),
        _ => (0, Default::default()),
    };
    let mut seen = 0;
    for suite in &records {
        for stability in &records {
            let first = settle(suite);
            let second = settle(stability);
            let twice = red(&first).0 > 0;
            let original = match original(suite, stability) {
                OriginalStep::Settled(original) => original,
                OriginalStep::RunSuite => {
                    assert_eq!(first, Step::Run);
                    continue;
                }
                OriginalStep::RunStability => {
                    assert!(twice);
                    assert_eq!(second, Step::Run);
                    continue;
                }
            };
            // The smallest number that the original can count as red.
            let union: std::collections::BTreeSet<String> = if twice {
                red(&first).1.union(&red(&second).1).cloned().collect()
            } else {
                red(&first).1
            };
            let least = (union.len() as u64)
                .max(if counts(&first) { red(&first).0 } else { 0 })
                .max(if twice && counts(&second) {
                    red(&second).0
                } else {
                    0
                });
            let incomplete = cut(&first) || (twice && cut(&second));
            let by_names = matches!(original, Original::Named { .. });
            match &original {
                Original::Named { runs, unstable } => {
                    assert!(!counts(&first) && !(twice && counts(&second)));
                    assert_eq!(runs.len(), if twice { 2 } else { 1 });
                    assert!(twice || unstable.is_empty());
                    assert!(unstable.iter().all(|test| union.contains(&test.name)));
                }
                Original::Totals { red, .. } => {
                    assert!(counts(&first) || (twice && counts(&second)));
                    assert_eq!(red.is_none(), incomplete);
                    assert!(original.runs().is_empty());
                }
                Original::Missing { .. } => {
                    assert!(
                        matches!(first, Step::Missing(_))
                            || (twice && matches!(second, Step::Missing(_)))
                    );
                    let runs = original.runs();
                    assert!(runs.len() <= 1);
                    assert!(runs.iter().all(|run| {
                        run.tests.iter().any(|test| test.outcome == Outcome::Failed)
                    }));
                }
            }
            assert!(by_names || original.out_of_reach().is_some());
            assert!(!incomplete || original.out_of_reach().is_some());
            for attempts in &records {
                seen += 1;
                let run = settle(attempts);
                let (names, count) = match candidate(&original, attempts) {
                    Candidate::Run => {
                        assert_eq!(run, Step::Run);
                        continue;
                    }
                    Candidate::Missing(stop) => {
                        assert_eq!(run, Step::Missing(stop));
                        continue;
                    }
                    Candidate::Finished { names, count } => (names, count),
                };
                assert!(matches!(run, Step::Finished(_)));
                // Names go to T4 only if no finished run on either side printed totals.
                let totals_somewhere = counts(&run) || matches!(original, Original::Totals { .. });
                assert_eq!(names.is_some(), !totals_somewhere);
                match count {
                    Ok(Count::Fault {
                        original: before,
                        candidate: after,
                    }) => {
                        assert!(after > before);
                        assert!(after <= red(&run).0);
                        assert!(before >= least && !incomplete);
                    }
                    Ok(Count::Unverified) => {
                        assert!(!incomplete);
                        // Fewer than the least red number is never more.
                        let certain = if counts(&run) {
                            red(&run).0
                        } else {
                            red(&run).1.len() as u64
                        };
                        assert!(certain <= least || !counts(&first) || (twice && !counts(&second)));
                    }
                    Err(Gap::Stopped { .. }) => {
                        assert!(matches!(original, Original::Missing { .. }))
                    }
                    Err(Gap::NotCountable) => {
                        assert!(incomplete && !matches!(original, Original::Missing { .. }))
                    }
                }
            }
        }
    }
    // 157 records for each check; the loop must really have visited the settled ones.
    assert_eq!(records.len(), 157);
    assert!(seen > 1_000_000, "{seen}");
}
