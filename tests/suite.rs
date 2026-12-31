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
fn count<'a>(at_most: Option<u64>, first: Option<&'a Attempt>) -> OriginalStep<'a> {
    OriginalStep::Settled(Original::Totals {
        at_most,
        first: first.map(list),
    })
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
/// tests that failed in only one of the two runs are listed as unstable, and the second
/// run removes no failure of the first (T1). A suite that is cut off twice or stopped by
/// memory is missing already on the original, and the record says which of the two
/// checks it was (T2).
/// Refuses: a stability run after a suite without a failure, none after a red one, an
/// unstable test that is not listed, a second run that replaces the first, a red first
/// run that is thrown away when the second is missing, and a count that is too small.
#[test]
fn a_red_original_runs_twice_and_unstable_tests_are_listed() {
    let (g, r1, r3) = (green(), one_fails(), both_fail());
    let skipped = named(&[("one", Outcome::Skipped), ("two", Outcome::Passed)]);
    let expected = named(&[("one", Outcome::ExpectedFailure), ("two", Outcome::Passed)]);
    let only_two = named(&[("two", Outcome::Passed)]);
    let empty = named(&[]);
    let (cut, dup) = (cut_list(), twice());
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
        // "If anything fails": a skipped or expected failure and an empty list are no
        // failure. What an original without a passing test means belongs to T9.
        (vec![skipped.clone()], vec![], names(vec![&skipped], &[])),
        (vec![expected.clone()], vec![], names(vec![&expected], &[])),
        (vec![empty.clone()], vec![], names(vec![&empty], &[])),
        // Red: the stability run is a check of its own, with its own attempts.
        (vec![r1.clone()], vec![], OriginalStep::RunStability),
        (vec![r1.clone()], vec![TIME], OriginalStep::RunStability),
        (vec![cut.clone()], vec![], OriginalStep::RunStability),
        // If it is missing, the red first run is kept, so that T4 still sees faults.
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
            vec![r1.clone()],
            vec![only_two.clone()],
            names(vec![&r1, &only_two], &["one"]),
        ),
        (
            vec![TIME, r1.clone()],
            vec![TIME, g.clone()],
            names(vec![&r1, &g], &["one"]),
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
        // Only totals. Two runs may have failed in different tests, so at most the sum
        // is red.
        (vec![totals(3, 0)], vec![], count(Some(0), None)),
        (vec![totals(3, 0)], vec![totals(0, 3)], count(Some(0), None)),
        (vec![totals(0, 0)], vec![], count(Some(0), None)),
        (vec![totals(3, 1)], vec![], OriginalStep::RunStability),
        (vec![totals(3, 1)], vec![totals(2, 2)], count(Some(3), None)),
        (vec![totals(2, 2)], vec![totals(3, 1)], count(Some(3), None)),
        (vec![totals(2, 2)], vec![totals(4, 0)], count(Some(2), None)),
        // Numbers too large to add stay a limit and do not start again at nothing.
        (
            vec![totals(0, u64::MAX)],
            vec![totals(0, 2)],
            count(Some(u64::MAX), None),
        ),
        // Names in one run only. A named first run is kept for T4.
        (
            vec![r1.clone()],
            vec![totals(0, 3)],
            count(Some(4), Some(&r1)),
        ),
        (
            vec![r3.clone()],
            vec![totals(4, 0)],
            count(Some(2), Some(&r3)),
        ),
        (vec![totals(3, 1)], vec![r3.clone()], count(Some(3), None)),
        (vec![totals(1, 3)], vec![r1.clone()], count(Some(4), None)),
        // A list that is incomplete or names a test twice cannot be counted.
        (
            vec![cut.clone()],
            vec![totals(3, 1)],
            count(None, Some(&cut)),
        ),
        (vec![totals(3, 1)], vec![dup.clone()], count(None, None)),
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

/// Pass: totals never pass, more failures than the original can have had are a fault,
/// not more for certain leaves the check unverified, and tests that fail only sometimes
/// count as red on the original (T1, T3). A named candidate goes on to T4, which
/// reports each fault it can see.
/// Refuses: a pass from totals, a fault that was not measured, no fault for one more
/// failure, an unstable test that is not counted, and a count compared with an original
/// that is missing or cannot be counted.
#[test]
fn totals_never_pass_and_more_failures_are_a_fault() {
    let (g, r1, r3) = (green(), one_fails(), both_fail());
    let three = named(&[
        ("one", Outcome::Failed),
        ("two", Outcome::Failed),
        ("new", Outcome::Failed),
    ]);
    let (cut, dup) = (cut_list(), twice());
    let fault = |original, candidate| {
        Candidate::Counted(Count::Fault {
            original,
            candidate,
        })
    };
    let unverified = Candidate::Counted(Count::Unverified);
    let lost = |gap| Candidate::Missing(Missing::Original(gap));
    let gone = |stop| Candidate::Missing(Missing::Candidate(stop));
    let v = |attempts: &[&Attempt]| attempts.iter().map(|a| (*a).clone()).collect::<Vec<_>>();
    let rows: Vec<CandidateRow> = vec![
        // Names on both sides: T4 decides.
        (v(&[&g]), v(&[]), v(&[]), Candidate::Run),
        (v(&[&g]), v(&[]), v(&[&TIME]), Candidate::Run),
        (v(&[&g]), v(&[]), v(&[&r1]), Candidate::Named(list(&r1))),
        (
            v(&[&g]),
            v(&[]),
            v(&[&TIME, &g]),
            Candidate::Named(list(&g)),
        ),
        (v(&[&r1]), v(&[&g]), v(&[&r3]), Candidate::Named(list(&r3))),
        // The candidate is missing, with its reason.
        (v(&[&g]), v(&[]), v(&[&MEMORY]), gone(STOPPED)),
        (v(&[&g]), v(&[]), v(&[&PROBABLE]), gone(MAYBE)),
        (v(&[&totals(3, 0)]), v(&[]), v(&[&LONGER, &TIME]), gone(CUT)),
        (v(&[&MEMORY]), v(&[]), v(&[&LONGER, &TIME]), gone(CUT)),
        // A named original without a failure, a candidate with totals.
        (v(&[&g]), v(&[]), v(&[&totals(2, 0)]), unverified.clone()),
        (v(&[&g]), v(&[]), v(&[&totals(1, 1)]), fault(0, 1)),
        // One test failed in one of two named runs: it counts as red.
        (v(&[&r1]), v(&[&g]), v(&[&totals(1, 1)]), unverified.clone()),
        (v(&[&r1]), v(&[&g]), v(&[&totals(2, 0)]), unverified.clone()),
        (v(&[&r1]), v(&[&g]), v(&[&totals(0, 2)]), fault(1, 2)),
        // Two tests failed in at least one of two named runs.
        (
            v(&[&r1]),
            v(&[&r3]),
            v(&[&totals(0, 2)]),
            unverified.clone(),
        ),
        (v(&[&r1]), v(&[&r3]), v(&[&totals(0, 3)]), fault(2, 3)),
        // Totals on the original, no failure: any failure is a fault.
        (
            v(&[&totals(3, 0)]),
            v(&[]),
            v(&[&totals(3, 0)]),
            unverified.clone(),
        ),
        (
            v(&[&totals(3, 0)]),
            v(&[]),
            v(&[&totals(2, 1)]),
            fault(0, 1),
        ),
        (v(&[&totals(3, 0)]), v(&[]), v(&[&g]), unverified.clone()),
        (v(&[&totals(3, 0)]), v(&[]), v(&[&r1]), fault(0, 1)),
        // The same from a list that is a lower limit: one failure is there for certain.
        (v(&[&totals(3, 0)]), v(&[]), v(&[&cut]), fault(0, 1)),
        (v(&[&totals(3, 0)]), v(&[]), v(&[&dup]), fault(0, 1)),
        // Totals in both runs of the original, 2 and 1: at most 3 are red.
        (
            v(&[&totals(1, 2)]),
            v(&[&totals(2, 1)]),
            v(&[&totals(1, 2)]),
            unverified.clone(),
        ),
        (
            v(&[&totals(1, 2)]),
            v(&[&totals(2, 1)]),
            v(&[&totals(0, 3)]),
            unverified.clone(),
        ),
        (
            v(&[&totals(1, 2)]),
            v(&[&totals(2, 1)]),
            v(&[&totals(0, 4)]),
            fault(3, 4),
        ),
        (
            v(&[&totals(1, 2)]),
            v(&[&totals(2, 1)]),
            v(&[&three]),
            unverified.clone(),
        ),
        (
            v(&[&totals(0, 1)]),
            v(&[&totals(0, 1)]),
            v(&[&three]),
            fault(2, 3),
        ),
        // A test that the candidate lists twice is one failure for certain, not two.
        (
            v(&[&totals(3, 1)]),
            v(&[&totals(4, 0)]),
            v(&[&dup]),
            unverified.clone(),
        ),
        // The first run named its tests, the second did not. A named candidate goes to
        // T4 with the first run. A count is compared with the sum.
        (
            v(&[&r1]),
            v(&[&totals(1, 1)]),
            v(&[&r3]),
            Candidate::Named(list(&r3)),
        ),
        (
            v(&[&r1]),
            v(&[&totals(1, 1)]),
            v(&[&totals(0, 2)]),
            unverified.clone(),
        ),
        (
            v(&[&r1]),
            v(&[&totals(1, 1)]),
            v(&[&totals(0, 3)]),
            fault(2, 3),
        ),
        // The second run named its tests, the first did not: only numbers.
        (
            v(&[&totals(1, 1)]),
            v(&[&r1]),
            v(&[&r3]),
            unverified.clone(),
        ),
        (v(&[&totals(1, 1)]), v(&[&r1]), v(&[&three]), fault(2, 3)),
        // An original that cannot be counted is never the measure of a fault.
        (
            v(&[&cut]),
            v(&[&cut]),
            v(&[&totals(0, 9)]),
            lost(Gap::NotCountable),
        ),
        (
            v(&[&dup]),
            v(&[&dup]),
            v(&[&totals(0, 9)]),
            lost(Gap::NotCountable),
        ),
        (
            v(&[&cut]),
            v(&[&totals(3, 1)]),
            v(&[&totals(0, 9)]),
            lost(Gap::NotCountable),
        ),
        (
            v(&[&totals(3, 1)]),
            v(&[&dup]),
            v(&[&totals(0, 9)]),
            lost(Gap::NotCountable),
        ),
        (
            v(&[&totals(3, 1)]),
            v(&[&dup]),
            v(&[&three]),
            lost(Gap::NotCountable),
        ),
        (
            v(&[&cut]),
            v(&[&cut]),
            v(&[&three]),
            Candidate::Named(list(&three)),
        ),
        // A missing original: a named candidate still goes to T4. A count has nothing
        // to be compared with, also if the first run of the original counted.
        (v(&[&MEMORY]), v(&[]), v(&[]), Candidate::Run),
        (
            v(&[&MEMORY]),
            v(&[]),
            v(&[&r1]),
            Candidate::Named(list(&r1)),
        ),
        (
            v(&[&r1]),
            v(&[&MEMORY]),
            v(&[&r3]),
            Candidate::Named(list(&r3)),
        ),
        (
            v(&[&MEMORY]),
            v(&[]),
            v(&[&totals(0, 9)]),
            lost(Gap::Stopped {
                check: Check::Suite,
                stop: STOPPED,
            }),
        ),
        (
            v(&[&r1]),
            v(&[&LONGER, &TIME]),
            v(&[&totals(3, 0)]),
            lost(Gap::Stopped {
                check: Check::Stability,
                stop: CUT,
            }),
        ),
        (
            v(&[&totals(3, 1)]),
            v(&[&PROBABLE]),
            v(&[&totals(0, 9)]),
            lost(Gap::Stopped {
                check: Check::Stability,
                stop: MAYBE,
            }),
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

/// Pass: with the runs that go on to T4, a fault that was measured stays a fault and an
/// original that is not whole stays missing evidence, never a pass.
/// Refuses: a red first run that is thrown away with its faults, and a lone run without
/// a failure handed to T4 as if it were the whole original.
#[test]
fn what_goes_on_to_t4_keeps_faults_and_never_passes() {
    use atlas_kernel::evidence::old_tests::{Context, Fate, decide};
    let (g, r1, r3) = (green(), one_fails(), both_fail());
    let gone = named(&[("one", Outcome::Failed)]);
    let (red, whole) = ([r1.clone()], [g.clone()]);
    let fates = |suite: &[Attempt], stability: &[Attempt], attempt: &Attempt| {
        let original = settled(suite, stability);
        let Candidate::Named(after) = candidate(&original, std::slice::from_ref(attempt)) else {
            panic!("not named");
        };
        let runs: Vec<TestList> = original.runs().into_iter().cloned().collect();
        let report = decide(Some(&runs), Some(after), &Context::new());
        (report.missing(), report.fate(&id("two")))
    };
    // Whole original, for comparison: no evidence is missing.
    assert_eq!(fates(&whole, &[], &g), (false, Some(Fate::StillPassing)));
    // The stability run is missing: the fault is still seen, and evidence is missing.
    assert_eq!(
        fates(&red, &[MEMORY], &r3),
        (true, Some(Fate::FailedAfterPass))
    );
    assert_eq!(fates(&red, &[MEMORY], &gone), (true, Some(Fate::Removed)));
    // The second run printed only totals: the same.
    assert_eq!(
        fates(&red, &[totals(1, 1)], &r3),
        (true, Some(Fate::FailedAfterPass))
    );
    // A candidate without a failure never passes against an original that is not whole.
    assert!(fates(&red, &[MEMORY], &g).0);
    assert!(fates(&red, &[totals(1, 1)], &g).0);
    assert!(fates(&[MEMORY], &[], &g).0);
    // A second run without a failure is never handed over alone.
    assert!(settled(&[totals(3, 1)], &whole).runs().is_empty());
    assert!(settled(&[totals(3, 1)], &[MEMORY]).runs().is_empty());
    assert!(settled(&[MEMORY], &[]).runs().is_empty());
}

/// Pass: the person reads why a run was stopped or is red, with the limit, and whether
/// memory was the cause for certain. The approval says when Ready is out of reach, and
/// which of the two checks on the original was stopped.
/// Refuses: a red run without a reason, a limit that is not named, a probable cause
/// reported as certain, and an original without names that promises Ready.
#[test]
fn the_person_reads_why_a_run_was_stopped() {
    let only_skipped = named(&[("one", Outcome::Skipped)]);
    let only_expected = named(&[("one", Outcome::ExpectedFailure)]);
    let no_pass = named(&[("one", Outcome::Failed)]);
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
    let rows: Vec<(Vec<Attempt>, Vec<Attempt>, Option<String>)> = vec![
        (vec![green()], vec![], None),
        (vec![one_fails()], vec![green()], None),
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
            Some(
                "the second run of the tests of the original was stopped at the memory limit of 512 MiB"
                    .into(),
            ),
        ),
        (
            vec![one_fails()],
            vec![PROBABLE],
            Some(format!("the second run of the tests of the original was {probable}")),
        ),
        (
            vec![totals(4, 0)],
            vec![],
            Some("the tests print only totals and name no test".into()),
        ),
        (
            vec![totals(3, 1)],
            vec![one_fails()],
            Some("the tests print only totals and name no test".into()),
        ),
        (
            vec![one_fails()],
            vec![totals(3, 1)],
            Some("not every run of the tests named its tests".into()),
        ),
    ];
    for (suite, stability, expected) in &rows {
        let expected = expected.as_ref().map(|rest| format!("{start}{rest}"));
        assert_eq!(reach(suite, stability), expected, "{suite:?} {stability:?}");
    }
}

/// Pass: in every record of up to two attempts for each of the three checks, a count
/// never becomes a pass, a fault is only what was counted as more for certain, a missing
/// original is never compared, and what goes on to T4 without a whole original is
/// nothing or one red run.
/// Refuses: any combination of these attempts, also one that no table row names, in
/// which totals reach T4 as if they were names or a fault is reported that was not
/// measured.
#[test]
fn no_record_turns_a_count_into_a_pass() {
    let alphabet = [
        TIME,
        MEMORY,
        green(),
        one_fails(),
        both_fail(),
        cut_list(),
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
    // The failed entries of a run, and whether that number is the number of red tests.
    let red = |step: &Step| match step {
        Step::Finished(Attempt::Named(list)) => {
            let failed = list
                .tests
                .iter()
                .filter(|test| test.outcome == Outcome::Failed);
            let twice = list.tests.len() == 2 && list.tests[0].identity == list.tests[1].identity;
            (failed.count() as u64, list.complete && !twice)
        }
        Step::Finished(Attempt::Totals { failed, .. }) => (*failed, true),
        _ => (0, false),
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
            let whole = matches!(original, Original::Named { .. });
            match &original {
                Original::Named { runs, unstable } => {
                    assert!(!counts(&first) && !(twice && counts(&second)));
                    assert_eq!(runs.len(), if twice { 2 } else { 1 });
                    assert!(twice || unstable.is_empty());
                }
                Original::Totals { at_most, .. } => {
                    assert!(counts(&first) || (twice && counts(&second)));
                    if let Some(at_most) = at_most {
                        assert!(red(&first).1 && (!twice || red(&second).1));
                        assert!(*at_most >= red(&first).0);
                        assert!(!twice || *at_most >= red(&second).0);
                    }
                }
                Original::Missing { .. } => assert!(
                    matches!(first, Step::Missing(_))
                        || (twice && matches!(second, Step::Missing(_)))
                ),
            }
            if !whole {
                assert!(original.out_of_reach().is_some());
                let runs = original.runs();
                assert!(runs.len() <= 1);
                assert!(
                    runs.iter().all(|run| {
                        run.tests.iter().any(|test| test.outcome == Outcome::Failed)
                    })
                );
            }
            for attempts in &records {
                seen += 1;
                let run = settle(attempts);
                match candidate(&original, attempts) {
                    Candidate::Run => assert_eq!(run, Step::Run),
                    Candidate::Named(_) => {
                        assert!(matches!(run, Step::Finished(Attempt::Named(_))));
                        assert!(
                            whole
                                || original.runs().len() == 1
                                || matches!(original, Original::Missing { .. })
                        );
                    }
                    Candidate::Counted(count) => {
                        assert!(!matches!(original, Original::Missing { .. }));
                        assert!(counts(&run) || !whole);
                        if let Count::Fault {
                            original: before,
                            candidate: after,
                        } = count
                        {
                            assert!(after > before);
                            assert!(after <= red(&run).0);
                            assert!(red(&first).1 && before >= red(&first).0);
                            assert!(!twice || (red(&second).1 && before >= red(&second).0));
                        }
                    }
                    Candidate::Missing(Missing::Candidate(_)) => {
                        assert!(matches!(run, Step::Missing(_)))
                    }
                    Candidate::Missing(Missing::Original(Gap::Stopped { .. })) => {
                        assert!(matches!(original, Original::Missing { .. }) && counts(&run))
                    }
                    Candidate::Missing(Missing::Original(Gap::NotCountable)) => {
                        assert!(!red(&first).1 || (twice && !red(&second).1))
                    }
                }
            }
        }
    }
    // 111 records for each check; the loop must really have visited the settled ones.
    assert_eq!(records.len(), 111);
    assert!(seen > 500_000, "{seen}");
}
