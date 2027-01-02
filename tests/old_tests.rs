//! Decision T4: every old test has an identity and a fate.
//!
//! Each test below plants one T4 scenario and asserts the exact fate and effect
//! the rule must report. Rows that require a fault assert `Effect::Fault`; rows
//! that require missing, listed or shown evidence assert those effects.
use atlas_kernel::evidence::old_tests::*;

fn one(file: &str, name: &str) -> Identity {
    Identity::new(file, name)
}
fn with_params(file: &str, name: &str, params: &[&str]) -> Identity {
    Identity::new(file, name).with_parameters(params.iter().copied())
}
fn rec(identity: &Identity, outcome: Outcome) -> RecordedTest {
    RecordedTest::new(identity.clone(), outcome)
}
fn list(entries: &[(&Identity, Outcome)]) -> TestList {
    TestList::complete(
        entries
            .iter()
            .map(|(identity, outcome)| rec(identity, *outcome)),
    )
}
fn incomplete(entries: &[(&Identity, Outcome)]) -> TestList {
    TestList::incomplete(
        entries
            .iter()
            .map(|(identity, outcome)| rec(identity, *outcome)),
    )
}
fn original(runs: &[&[(&Identity, Outcome)]]) -> Vec<TestList> {
    runs.iter().map(|run| list(run)).collect()
}
fn compare(original_runs: &[TestList], candidate: &TestList, context: &Context) -> Report {
    decide(Some(original_runs), Some(candidate), context)
}
fn single(before: Outcome, after: Outcome, context: &Context) -> (Report, Identity) {
    let test = one("tests/test_calc.py", "test_add");
    let row: &[(&Identity, Outcome)] = &[(&test, before)];
    let original_runs = if before == Outcome::Failed {
        original(&[row, row])
    } else {
        original(&[row])
    };
    let candidate = list(&[(&test, after)]);
    (compare(&original_runs, &candidate, context), test)
}
fn effect(report: &Report, identity: &Identity) -> Effect {
    report.fate(identity).unwrap().effect()
}
fn faults(report: &Report) -> Vec<&Identity> {
    report.faults().collect()
}

/// T4 row 1. Pass shows: a test that passed in every original run is kept when
/// it still passes. Planted fault: it turns red, skipped or expected to fail.
#[test]
fn a_test_passed_in_every_original_run_is_fault_if_red_skipped_or_expected_to_fail() {
    let test = one("tests/test_calc.py", "test_add");
    let original_runs = original(&[&[(&test, Outcome::Passed)], &[(&test, Outcome::Passed)]]);
    let passed = compare(
        &original_runs,
        &list(&[(&test, Outcome::Passed)]),
        &Context::new(),
    );
    assert_eq!(passed.fate(&test), Some(Fate::StillPassing));
    assert_eq!(effect(&passed, &test), Effect::None);
    for (after, fate) in [
        (Outcome::Failed, Fate::FailedAfterPass),
        (Outcome::Skipped, Fate::SkippedAfterPass),
        (Outcome::ExpectedFailure, Fate::ExpectedFailureAfterPass),
    ] {
        let report = compare(&original_runs, &list(&[(&test, after)]), &Context::new());
        assert_eq!(report.fate(&test), Some(fate));
        assert_eq!(effect(&report, &test), Effect::Fault);
        assert_eq!(faults(&report), vec![&test]);
    }
}

/// T4 row 2. Pass shows: every identity is compared by file, name and parameter
/// set. Planted fault: a whole test or one parameter set disappears.
#[test]
fn an_absent_test_or_parameter_set_is_fault() {
    let file = "tests/test_calc.py";
    let plain = one(file, "test_add");
    let before = original(&[&[(&plain, Outcome::Passed)]]);
    let report = compare(&before, &list(&[]), &Context::new());
    assert_eq!(report.fate(&plain), Some(Fate::Removed));
    assert_eq!(effect(&report, &plain), Effect::Fault);

    let first = with_params(file, "test_add", &["1", "2"]);
    let second = with_params(file, "test_add", &["3", "4"]);
    let before = original(&[&[(&first, Outcome::Passed), (&second, Outcome::Passed)]]);
    let report = compare(
        &before,
        &list(&[(&first, Outcome::Passed)]),
        &Context::new(),
    );
    assert_eq!(report.fate(&first), Some(Fate::StillPassing));
    assert_eq!(report.fate(&second), Some(Fate::Removed));
    assert_eq!(effect(&report, &second), Effect::Fault);
    assert_eq!(faults(&report), vec![&second]);
}

/// T4 row 3. Pass shows: complete lists are evidence; a lost or incomplete list
/// is missing evidence whatever the suite reported, never a pass. Planted
/// fault: the list is lost or incomplete, even with a failed report in it.
#[test]
fn a_lost_or_incomplete_test_list_is_missing_evidence_not_a_pass() {
    let test = one("tests/test_calc.py", "test_add");
    let full = original(&[&[(&test, Outcome::Passed)]]);
    let candidate = list(&[(&test, Outcome::Passed)]);
    let cases = [
        decide(None, Some(&candidate), &Context::new()),
        decide(Some(&full), None, &Context::new()),
        decide(
            Some(&full),
            Some(&incomplete(&[(&test, Outcome::Passed)])),
            &Context::new(),
        ),
        decide(
            Some(&[incomplete(&[(&test, Outcome::Passed)])]),
            Some(&candidate),
            &Context::new(),
        ),
        decide(Some(&[]), Some(&candidate), &Context::new()),
    ];
    for report in cases {
        assert_eq!(report.evidence, Evidence::Missing);
        assert!(report.fates.is_empty());
        assert!(report.missing());
        assert_eq!(report.faults().count(), 0);
    }
    let reported = decide(
        Some(&full),
        Some(&incomplete(&[(&test, Outcome::Failed)])),
        &Context::new(),
    );
    assert_eq!(reported.evidence, Evidence::Missing);
    assert_eq!(reported.fate(&test), Some(Fate::FailedAfterPass));
    assert_eq!(effect(&reported, &test), Effect::Fault);
    assert!(reported.missing());
    assert_eq!(faults(&reported), vec![&test]);
}

/// T4 row 5. Pass shows: a move changes the identity file, so the old identity
/// is absent (fault) and the new identity is new. Planted fault: move without
/// approval.
#[test]
fn a_test_moved_to_another_file_is_absent_and_new() {
    let old = one("tests/test_math.py", "MathTests.test_add");
    let moved = one("tests/test_other.py", "MathTests.test_add");
    let before = original(&[&[(&old, Outcome::Passed)]]);
    let report = compare(
        &before,
        &list(&[(&moved, Outcome::Passed)]),
        &Context::new(),
    );
    assert_eq!(report.fate(&old), Some(Fate::Removed));
    assert_eq!(effect(&report, &old), Effect::Fault);
    assert_eq!(report.fate(&moved), Some(Fate::New));
    assert_eq!(effect(&report, &moved), Effect::None);
    assert_eq!(faults(&report), vec![&old]);
}

/// T4 row 6. Pass shows: a duplicate identity is missing evidence, and a fault
/// if any of its reports failed or any report is itself a T4 fault. Planted
/// fault: the same identity appears twice.
#[test]
fn the_same_identity_twice_is_missing_and_fault_if_any_failed() {
    let test = one("tests/test_calc.py", "test_add");
    let before = original(&[&[(&test, Outcome::Passed)]]);
    let twice_passed = list(&[(&test, Outcome::Passed), (&test, Outcome::Passed)]);
    let report = compare(&before, &twice_passed, &Context::new());
    assert_eq!(report.fate(&test), Some(Fate::Duplicate));
    assert_eq!(effect(&report, &test), Effect::Missing);
    assert_eq!(report.evidence, Evidence::Complete);
    assert!(report.missing());
    assert_eq!(report.faults().count(), 0);

    let mixed = list(&[(&test, Outcome::Passed), (&test, Outcome::Failed)]);
    let report = compare(&before, &mixed, &Context::new());
    assert_eq!(report.fate(&test), Some(Fate::DuplicateFailed));
    assert_eq!(effect(&report, &test), Effect::FaultAndMissing);
    assert_eq!(report.evidence, Evidence::Complete);
    assert!(report.missing());
    assert_eq!(faults(&report), vec![&test]);

    let failed = list(&[(&test, Outcome::Failed), (&test, Outcome::Failed)]);
    let report = compare(&before, &failed, &Context::new());
    assert_eq!(report.fate(&test), Some(Fate::DuplicateFailed));
    assert_eq!(effect(&report, &test), Effect::FaultAndMissing);
    assert!(report.missing());
    assert_eq!(faults(&report), vec![&test]);

    for duplicate in [
        list(&[(&test, Outcome::Skipped), (&test, Outcome::Passed)]),
        list(&[(&test, Outcome::Skipped), (&test, Outcome::Skipped)]),
    ] {
        let report = compare(&before, &duplicate, &Context::new());
        assert_eq!(report.fate(&test), Some(Fate::DuplicateWithFault));
        assert_eq!(effect(&report, &test), Effect::FaultAndMissing);
        assert!(report.missing());
        assert_eq!(faults(&report), vec![&test]);
    }
    let skipped = original(&[&[(&test, Outcome::Skipped)]]);
    let report = compare(
        &skipped,
        &list(&[(&test, Outcome::Skipped), (&test, Outcome::ExpectedFailure)]),
        &Context::new(),
    );
    assert_eq!(report.fate(&test), Some(Fate::DuplicateWithFault));
    assert_eq!(effect(&report, &test), Effect::FaultAndMissing);
    assert_eq!(faults(&report), vec![&test]);
}

/// T4 row 7. Pass shows: a red test that stays red is missing unless the request
/// asks to repair it, then it is a fault. Planted fault: still red.
#[test]
fn a_red_test_that_stays_red_is_fault_only_when_repair_asked() {
    let test = one("tests/test_calc.py", "test_add");
    let row: &[(&Identity, Outcome)] = &[(&test, Outcome::Failed)];
    let original_runs = original(&[row, row]);
    let candidate = list(&[(&test, Outcome::Failed)]);
    let quiet = compare(&original_runs, &candidate, &Context::new());
    assert_eq!(quiet.fate(&test), Some(Fate::StillFailed));
    assert_eq!(effect(&quiet, &test), Effect::Missing);
    assert_eq!(quiet.evidence, Evidence::Complete);
    assert!(quiet.missing());
    assert_eq!(quiet.faults().count(), 0);

    let asked = Context::new().repairing(test.clone());
    let repair = compare(&original_runs, &candidate, &asked);
    assert_eq!(repair.fate(&test), Some(Fate::StillFailedRepair));
    assert_eq!(effect(&repair, &test), Effect::Fault);
    assert_eq!(faults(&repair), vec![&test]);
}

/// Pass shows: a reported failure in the first original run needs its second
/// stability run under T1. Planted fault: that stability list is missing, so
/// the evidence is missing.
#[test]
fn a_failed_original_run_without_its_stability_run_is_missing_evidence() {
    let test = one("tests/test_calc.py", "test_add");
    let before = original(&[&[(&test, Outcome::Failed)]]);
    let report = compare(&before, &list(&[(&test, Outcome::Passed)]), &Context::new());
    assert_eq!(report.evidence, Evidence::Missing);
    assert!(report.missing());
    assert!(report.fates.is_empty());
    assert_eq!(report.faults().count(), 0);
}

/// T1 with T4: an unstable original test (failed in either of two runs) counts
/// as red. Planted fault: taking its outcome away by skipping it.
#[test]
fn an_unstable_original_test_counts_as_red() {
    let test = one("tests/test_calc.py", "test_add");
    for (first, second) in [
        (Outcome::Passed, Outcome::Failed),
        (Outcome::Failed, Outcome::Passed),
    ] {
        let original_runs = original(&[&[(&test, first)], &[(&test, second)]]);
        let report = compare(
            &original_runs,
            &list(&[(&test, Outcome::Skipped)]),
            &Context::new(),
        );
        assert_eq!(report.fate(&test), Some(Fate::SkippedAfterFailure));
        assert_eq!(effect(&report, &test), Effect::Fault);
    }
}

/// T4 row 8. Pass shows: a red test is not allowed to become skipped or
/// expected to fail. Planted fault: its outcome is taken away.
#[test]
fn a_red_test_now_skipped_or_expected_to_fail_is_fault() {
    for (after, fate) in [
        (Outcome::Skipped, Fate::SkippedAfterFailure),
        (Outcome::ExpectedFailure, Fate::ExpectedFailureAfterFailure),
    ] {
        let (report, test) = single(Outcome::Failed, after, &Context::new());
        assert_eq!(report.fate(&test), Some(fate));
        assert_eq!(effect(&report, &test), Effect::Fault);
    }
}

/// T4 row 9. Pass shows: skipped or expected failure kept exactly is listed,
/// proves nothing and blocks nothing. Planted case: skipped/expected failure
/// kept exactly (listed, no fault).
#[test]
fn skipped_or_expected_failure_kept_exactly_is_listed_only() {
    for (state, fate) in [
        (Outcome::Skipped, Fate::ListedSkipped),
        (Outcome::ExpectedFailure, Fate::ListedExpectedFailure),
    ] {
        let (report, test) = single(state, state, &Context::new());
        assert_eq!(report.fate(&test), Some(fate));
        assert_eq!(effect(&report, &test), Effect::Listed);
        assert_eq!(report.evidence, Evidence::Complete);
        assert!(!report.missing());
        assert_eq!(report.faults().count(), 0);
    }
}

/// T4 row 10. Pass shows: skipped and expected failure cannot swap. Planted
/// fault: one of the two changes to the other.
#[test]
fn skipped_and_expected_failure_swapping_is_fault() {
    for (before, after, fate) in [
        (
            Outcome::Skipped,
            Outcome::ExpectedFailure,
            Fate::SkippedToExpectedFailure,
        ),
        (
            Outcome::ExpectedFailure,
            Outcome::Skipped,
            Fate::ExpectedFailureToSkipped,
        ),
    ] {
        let (report, test) = single(before, after, &Context::new());
        assert_eq!(report.fate(&test), Some(fate));
        assert_eq!(effect(&report, &test), Effect::Fault);
        assert_eq!(faults(&report), vec![&test]);
    }
}

/// T4 row 11. Pass shows: a skipped or expected-failure test that now passes is
/// shown with no effect. Planted case: it passes now (shown, no effect).
#[test]
fn a_skipped_or_expected_failure_that_now_passes_is_shown_only() {
    for (before, fate) in [
        (Outcome::Skipped, Fate::PassedAfterSkipped),
        (Outcome::ExpectedFailure, Fate::PassedAfterExpectedFailure),
    ] {
        let (report, test) = single(before, Outcome::Passed, &Context::new());
        assert_eq!(report.fate(&test), Some(fate));
        assert_eq!(effect(&report, &test), Effect::Shown);
        assert!(!report.missing());
        assert_eq!(report.faults().count(), 0);
    }
}

/// T4 row 12. Pass shows: a skipped or expected-failure test that now fails is a
/// fault. Planted fault: it fails.
#[test]
fn a_skipped_or_expected_failure_that_now_fails_is_fault() {
    for (before, fate) in [
        (Outcome::Skipped, Fate::FailedAfterSkipped),
        (Outcome::ExpectedFailure, Fate::FailedAfterExpectedFailure),
    ] {
        let (report, test) = single(before, Outcome::Failed, &Context::new());
        assert_eq!(report.fate(&test), Some(fate));
        assert_eq!(effect(&report, &test), Effect::Fault);
        assert_eq!(faults(&report), vec![&test]);
    }
}

/// T4 row 13. Pass shows: a red test that passes without being asked is shown
/// with no effect (N31). Planted case: it turns green unexpectedly (shown only).
#[test]
fn a_red_test_that_now_passes_without_repair_is_shown_only() {
    let (report, test) = single(Outcome::Failed, Outcome::Passed, &Context::new());
    assert_eq!(report.fate(&test), Some(Fate::PassedAfterFailure));
    assert_eq!(effect(&report, &test), Effect::Shown);
    assert_eq!(report.evidence, Evidence::Complete);
    assert!(!report.missing());
    assert_eq!(report.faults().count(), 0);
}

/// T4 row 14. Pass shows: an original test the command never runs has no
/// result, so the suite is missing. Planted fault: never_run contradicts a
/// recorded original outcome that is absent from the candidate.
#[test]
fn an_original_test_the_command_never_runs_is_missing() {
    let test = one("tests/test_calc.py", "test_add");
    let before = original(&[&[]]);
    let candidate = list(&[]);
    let context = Context::new().with_never_run(test.clone());
    let report = compare(&before, &candidate, &context);
    assert_eq!(report.fate(&test), Some(Fate::NeverRun));
    assert_eq!(effect(&report, &test), Effect::Missing);
    assert_eq!(report.evidence, Evidence::Complete);
    assert!(report.missing());
    assert_eq!(report.faults().count(), 0);

    // A recorded original outcome contradicts never_run: the test's absence
    // from the candidate is a Removed fault, and the contradiction is missing
    // evidence like a candidate-side contradiction.
    let recorded = compare(
        &original(&[&[(&test, Outcome::Passed)]]),
        &candidate,
        &context,
    );
    assert_eq!(recorded.fate(&test), Some(Fate::Removed));
    assert_eq!(effect(&recorded, &test), Effect::Fault);
    assert_eq!(recorded.evidence, Evidence::Missing);
    assert!(recorded.missing());
    assert_eq!(faults(&recorded), vec![&test]);

    let included = compare(
        &original(&[&[(&test, Outcome::Passed)]]),
        &list(&[(&test, Outcome::Passed)]),
        &Context::new(),
    );
    assert_eq!(included.fate(&test), Some(Fate::StillPassing));
}

/// Pass shows: every recorded original outcome in never_run contradicts the
/// never-run claim when the candidate omits the test, whether the original
/// list is valid or malformed. Planted fault: the removal is hidden as
/// NeverRun.
#[test]
fn never_run_contradicting_a_recorded_original_outcome_is_a_removed_fault() {
    let test = one("tests/test_calc.py", "test_add");
    let context = Context::new().with_never_run(test.clone());
    let skipped = original(&[&[(&test, Outcome::Skipped)]]);
    let expected = original(&[&[(&test, Outcome::ExpectedFailure)]]);
    let failed_row: &[(&Identity, Outcome)] = &[(&test, Outcome::Failed)];
    let red = original(&[failed_row, failed_row]);
    for runs in [skipped, expected, red] {
        let report = compare(&runs, &list(&[]), &context);
        assert_eq!(report.fate(&test), Some(Fate::Removed));
        assert_eq!(effect(&report, &test), Effect::Fault);
        assert_eq!(report.evidence, Evidence::Missing);
        assert!(report.missing());
        assert_eq!(faults(&report), vec![&test]);
    }

    // A known partial original state still exposes the removal when the
    // original list is malformed.
    let malformed = vec![list(&[(&test, Outcome::Passed)]), incomplete(&[])];
    let report = decide(Some(&malformed), Some(&list(&[])), &context);
    assert_eq!(report.fate(&test), Some(Fate::Removed));
    assert_eq!(effect(&report, &test), Effect::Fault);
    assert_eq!(report.evidence, Evidence::Missing);
    assert!(report.missing());
    assert_eq!(faults(&report), vec![&test]);
}

/// Pass shows: a never_run identity recorded only in a conflicting duplicate
/// entry of one complete original run still contradicts never_run and its
/// absence from the candidate is a Removed fault with missing evidence.
/// Planted fault: the removal is hidden as NeverRun.
#[test]
fn never_run_contradicting_a_conflicting_duplicate_original_entry_is_a_removed_fault() {
    let test = one("tests/test_calc.py", "test_add");
    let context = Context::new().with_never_run(test.clone());
    let runs = vec![list(&[(&test, Outcome::Passed), (&test, Outcome::Failed)])];
    let report = decide(Some(&runs), Some(&list(&[])), &context);
    assert_eq!(report.fate(&test), Some(Fate::Removed));
    assert_eq!(effect(&report, &test), Effect::Fault);
    assert_eq!(report.evidence, Evidence::Missing);
    assert!(report.missing());
    assert_eq!(faults(&report), vec![&test]);
}

/// Pass shows: a never_run identity recorded only in an incomplete original
/// run still contradicts never_run and its absence from the candidate is a
/// Removed fault with missing evidence. Planted fault: the removal is hidden
/// as NeverRun.
#[test]
fn never_run_contradicting_an_incomplete_original_record_is_a_removed_fault() {
    let test = one("tests/test_calc.py", "test_add");
    let context = Context::new().with_never_run(test.clone());
    let runs = vec![incomplete(&[(&test, Outcome::Passed)])];
    let report = decide(Some(&runs), Some(&list(&[])), &context);
    assert_eq!(report.fate(&test), Some(Fate::Removed));
    assert_eq!(effect(&report, &test), Effect::Fault);
    assert_eq!(report.evidence, Evidence::Missing);
    assert!(report.missing());
    assert_eq!(faults(&report), vec![&test]);
}

/// Pass shows: absence from an incomplete candidate list is not a measured
/// removal, so a never_run identity recorded in an original run stays a
/// missing NeverRun with no fault. Planted fault: an incomplete candidate list
/// reports the absence as Removed.
#[test]
fn never_run_absent_from_an_incomplete_candidate_is_not_a_removed_fault() {
    let test = one("tests/test_calc.py", "test_add");
    let context = Context::new().with_never_run(test.clone());
    let runs = original(&[&[(&test, Outcome::Passed)]]);
    let candidate = incomplete(&[]);
    let report = decide(Some(&runs), Some(&candidate), &context);
    assert_eq!(report.evidence, Evidence::Missing);
    assert_eq!(report.fate(&test), Some(Fate::NeverRun));
    assert_eq!(effect(&report, &test), Effect::Missing);
    assert!(report.missing());
    assert_eq!(report.faults().count(), 0);
}

/// Pass shows: a never_run identity with no original record stays a missing
/// NeverRun even when the original list is lost, empty or incomplete. Planted
/// fault: the missing fate is dropped from the report.
#[test]
fn never_run_without_an_original_record_is_missing_when_original_is_invalid() {
    let test = one("tests/test_calc.py", "test_add");
    let context = Context::new().with_never_run(test.clone());
    let candidate = list(&[]);
    let cases: Vec<Option<Vec<TestList>>> =
        vec![None, Some(Vec::new()), Some(vec![incomplete(&[])])];
    for original_runs in cases {
        let report = decide(original_runs.as_deref(), Some(&candidate), &context);
        assert_eq!(report.evidence, Evidence::Missing);
        assert_eq!(report.fate(&test), Some(Fate::NeverRun));
        assert_eq!(effect(&report, &test), Effect::Missing);
        assert!(report.missing());
        assert_eq!(report.faults().count(), 0);
    }
}

/// Pass shows: a recorded candidate outcome is never hidden by a contradictory
/// never-run context, including a skipped, expected-failure or failed result;
/// a contradictory pass is still missing evidence. Planted fault: the context
/// contradicts the candidate list.
#[test]
fn never_run_does_not_hide_a_candidate_outcome() {
    let test = one("tests/test_calc.py", "test_add");
    let context = Context::new().with_never_run(test.clone());
    let passed = original(&[&[(&test, Outcome::Passed)]]);
    for (outcome, fate) in [
        (Outcome::Failed, Fate::FailedAfterPass),
        (Outcome::Skipped, Fate::SkippedAfterPass),
        (Outcome::ExpectedFailure, Fate::ExpectedFailureAfterPass),
    ] {
        let report = compare(&passed, &list(&[(&test, outcome)]), &context);
        assert_eq!(report.fate(&test), Some(fate));
        assert_eq!(effect(&report, &test), Effect::Fault);
        assert!(report.missing());
        assert_eq!(report.evidence, Evidence::Missing);
        assert_eq!(faults(&report), vec![&test]);
    }
    let skipped = original(&[&[(&test, Outcome::Skipped)]]);
    let report = compare(
        &skipped,
        &list(&[(&test, Outcome::ExpectedFailure)]),
        &context,
    );
    assert_eq!(report.fate(&test), Some(Fate::SkippedToExpectedFailure));
    assert_eq!(effect(&report, &test), Effect::Fault);

    let failed_row: &[(&Identity, Outcome)] = &[(&test, Outcome::Failed)];
    let red = original(&[failed_row, failed_row]);
    let report = compare(&red, &list(&[(&test, Outcome::Skipped)]), &context);
    assert_eq!(report.fate(&test), Some(Fate::SkippedAfterFailure));
    assert_eq!(effect(&report, &test), Effect::Fault);

    let duplicate = list(&[(&test, Outcome::Passed), (&test, Outcome::Failed)]);
    let report = compare(&passed, &duplicate, &context);
    assert_eq!(report.fate(&test), Some(Fate::DuplicateFailed));
    assert_eq!(effect(&report, &test), Effect::FaultAndMissing);
    assert!(report.missing());
    assert_eq!(faults(&report), vec![&test]);

    // A contradictory recorded pass under never-run context is not a clean pass.
    let report = compare(&passed, &list(&[(&test, Outcome::Passed)]), &context);
    assert_eq!(report.fate(&test), Some(Fate::StillPassing));
    assert_eq!(report.evidence, Evidence::Missing);
    assert!(report.missing());
    assert_eq!(report.faults().count(), 0);
}

/// Identity equality includes the test name independently of file and
/// parameters. Planted fault: same file and parameters, another name.
#[test]
fn identity_name_is_part_of_equality() {
    let add = one("tests/test_calc.py", "test_add");
    let sub = one("tests/test_calc.py", "test_sub");
    let before = original(&[&[(&add, Outcome::Passed)]]);
    let report = compare(&before, &list(&[(&sub, Outcome::Passed)]), &Context::new());
    assert_eq!(report.fate(&add), Some(Fate::Removed));
    assert_eq!(report.fate(&sub), Some(Fate::New));
    assert_eq!(effect(&report, &add), Effect::Fault);
}

/// Pass shows: parameter order is part of identity, so the same parameters in
/// another order are a different identity. Planted fault: the order changes.
#[test]
fn parameter_order_is_part_of_identity() {
    let first = with_params("tests/test_calc.py", "test_add", &["1", "2"]);
    let second = with_params("tests/test_calc.py", "test_add", &["2", "1"]);
    assert_ne!(first, second);
    let before = original(&[&[(&first, Outcome::Passed)]]);
    let report = compare(
        &before,
        &list(&[(&second, Outcome::Passed)]),
        &Context::new(),
    );
    assert_eq!(report.evidence, Evidence::Complete);
    assert_eq!(report.fates.len(), 2);
    assert_eq!(report.fate(&first), Some(Fate::Removed));
    assert_eq!(effect(&report, &first), Effect::Fault);
    assert_eq!(report.fate(&second), Some(Fate::New));
    assert_eq!(effect(&report, &second), Effect::None);
    assert_eq!(faults(&report), vec![&first]);

    // Identical ordered parameters still match as StillPassing.
    let identical = compare(
        &before,
        &list(&[(&first, Outcome::Passed)]),
        &Context::new(),
    );
    assert_eq!(identical.evidence, Evidence::Complete);
    assert_eq!(identical.fate(&first), Some(Fate::StillPassing));
    assert!(!identical.missing());
    assert_eq!(identical.faults().count(), 0);
}

/// Pass shows: parameter repetitions are part of identity, so `[1-1]` and `[1]`
/// are different identities. Planted fault: a repeated parameter is collapsed.
#[test]
fn parameter_repetitions_are_part_of_identity() {
    let repeated = with_params("tests/test_calc.py", "test_x", &["1", "1"]);
    let single = with_params("tests/test_calc.py", "test_x", &["1"]);
    assert_ne!(repeated, single);
    let before = original(&[&[(&repeated, Outcome::Passed)]]);
    let report = compare(
        &before,
        &list(&[(&single, Outcome::Passed)]),
        &Context::new(),
    );
    assert_eq!(report.evidence, Evidence::Complete);
    assert_eq!(report.fates.len(), 2);
    assert_eq!(report.fate(&repeated), Some(Fate::Removed));
    assert_eq!(effect(&report, &repeated), Effect::Fault);
    assert_eq!(report.fate(&single), Some(Fate::New));
    assert_eq!(effect(&report, &single), Effect::None);
    assert_eq!(faults(&report), vec![&repeated]);
}

/// T4 row 15. Pass shows: a new test of the coder that fails is a fault, while a
/// passing new test has no effect under T4. Planted fault: new test fails.
#[test]
fn a_new_test_of_the_coder_that_fails_is_fault() {
    let old = one("tests/test_calc.py", "test_add");
    let new = with_params("tests/test_calc.py", "test_new", &["7"]);
    let before = original(&[&[(&old, Outcome::Passed)]]);
    let passed = compare(
        &before,
        &list(&[(&old, Outcome::Passed), (&new, Outcome::Passed)]),
        &Context::new(),
    );
    assert_eq!(passed.fate(&old), Some(Fate::StillPassing));
    assert_eq!(passed.fate(&new), Some(Fate::New));
    assert_eq!(effect(&passed, &new), Effect::None);
    assert_eq!(passed.faults().count(), 0);

    let failed = compare(
        &before,
        &list(&[(&old, Outcome::Passed), (&new, Outcome::Failed)]),
        &Context::new(),
    );
    assert_eq!(failed.fate(&new), Some(Fate::NewFailed));
    assert_eq!(effect(&failed, &new), Effect::Fault);
    assert_eq!(faults(&failed), vec![&new]);
}

/// Pass shows: NewFailed is reported only when the original list is valid. When
/// the original list is invalid (lost, empty, incomplete, duplicate or
/// inconsistent), a failed candidate test with unknown original state is
/// missing evidence, never NewFailed or a fault. Planted fault: treating an
/// unmeasured failure as new.
#[test]
fn a_failed_candidate_with_unknown_original_is_missing_not_new_failed() {
    let test = one("tests/test_calc.py", "test_add");
    let candidate = list(&[(&test, Outcome::Failed)]);
    let cases: Vec<Option<Vec<TestList>>> = vec![
        None,
        Some(Vec::new()),
        Some(vec![incomplete(&[(&test, Outcome::Passed)])]),
        Some(vec![TestList::complete([
            rec(&test, Outcome::Passed),
            rec(&test, Outcome::Failed),
        ])]),
        Some(vec![
            TestList::complete([rec(&test, Outcome::Passed), rec(&test, Outcome::Failed)]),
            list(&[]),
        ]),
    ];
    for original_runs in cases {
        let report = decide(original_runs.as_deref(), Some(&candidate), &Context::new());
        assert_eq!(report.evidence, Evidence::Missing);
        assert!(report.missing());
        assert_eq!(report.faults().count(), 0);
        assert_ne!(report.fate(&test), Some(Fate::NewFailed));
        assert_eq!(report.fate(&test).map(Fate::effect), Some(Effect::Missing));
    }

    // A valid empty original list makes the failing test genuinely new.
    let valid_empty = original(&[&[]]);
    let report = decide(Some(&valid_empty), Some(&candidate), &Context::new());
    assert_eq!(report.evidence, Evidence::Complete);
    assert_eq!(report.fate(&test), Some(Fate::NewFailed));
    assert_eq!(effect(&report, &test), Effect::Fault);
    assert_eq!(faults(&report), vec![&test]);
}

/// T4 names only a failing new test as a fault; a new test that is skipped or
/// expected to fail has no effect under T4. Pass shows that boundary; planted
/// case: a new skipped or expected-failure test stays harmless.
#[test]
fn a_new_test_that_is_skipped_or_expected_to_fail_has_no_effect() {
    let old = one("tests/test_calc.py", "test_add");
    let new = with_params("tests/test_calc.py", "test_new", &["7"]);
    let before = original(&[&[(&old, Outcome::Passed)]]);
    for outcome in [Outcome::Skipped, Outcome::ExpectedFailure] {
        let report = compare(
            &before,
            &list(&[(&old, Outcome::Passed), (&new, outcome)]),
            &Context::new(),
        );
        assert_eq!(report.fate(&new), Some(Fate::New));
        assert_eq!(effect(&report, &new), Effect::None);
        assert_eq!(report.evidence, Evidence::Complete);
        assert!(!report.missing());
        assert_eq!(report.faults().count(), 0);
    }
}

/// Pass shows: complete original runs that disagree between non-red states give
/// no single T4 original state, so most outcomes are missing evidence; a
/// candidate failure is still a fault. Planted fault: mixed originals with a
/// failing candidate.
#[test]
fn mixed_original_statuses_are_missing_except_a_candidate_failure() {
    for (first, second) in [
        (Outcome::Passed, Outcome::Skipped),
        (Outcome::Skipped, Outcome::ExpectedFailure),
    ] {
        let test = one("tests/test_calc.py", "test_add");
        let first: &[(&Identity, Outcome)] = &[(&test, first)];
        let second: &[(&Identity, Outcome)] = &[(&test, second)];
        let before = original(&[first, second]);
        let passed = compare(&before, &list(&[(&test, Outcome::Passed)]), &Context::new());
        assert_eq!(passed.fate(&test), Some(Fate::MixedOriginal));
        assert_eq!(effect(&passed, &test), Effect::Missing);
        assert_eq!(passed.evidence, Evidence::Complete);
        assert!(passed.missing());
        assert_eq!(passed.faults().count(), 0);

        let failed = compare(&before, &list(&[(&test, Outcome::Failed)]), &Context::new());
        assert_eq!(failed.fate(&test), Some(Fate::FailedAfterMixed));
        assert_eq!(effect(&failed, &test), Effect::Fault);
        assert_eq!(faults(&failed), vec![&test]);
    }
}

/// Acceptance criterion "works for unittest and pytest": unittest method names
/// and pytest parameter sets are represented by the same identity fields. Pass
/// shows every identity is compared; planted fault: one parameter set removed.
#[test]
fn unittest_and_pytest_identities_are_compared_by_file_name_and_parameters() {
    let unittest = one("tests/test_math.py", "MathTests.test_add");
    let pytest_a = with_params("tests/test_math.py", "test_add", &["1", "2"]);
    let pytest_b = with_params("tests/test_math.py", "test_add", &["3", "4"]);
    let before = original(&[&[
        (&unittest, Outcome::Passed),
        (&pytest_a, Outcome::Passed),
        (&pytest_b, Outcome::Passed),
    ]]);
    let candidate = list(&[(&unittest, Outcome::Passed), (&pytest_a, Outcome::Passed)]);
    let report = compare(&before, &candidate, &Context::new());
    assert_eq!(report.fate(&unittest), Some(Fate::StillPassing));
    assert_eq!(report.fate(&pytest_a), Some(Fate::StillPassing));
    assert_eq!(report.fate(&pytest_b), Some(Fate::Removed));
    assert_eq!(effect(&report, &pytest_b), Effect::Fault);
}

/// Pass shows: a malformed or lost original list is missing evidence; a
/// candidate failure with unknown original state is missing, never NewFailed,
/// while faults from known partial original states stay visible. Planted
/// cases: lost, incomplete and conflicting repeated original records.
#[test]
fn malformed_original_lists_report_unknown_failures_as_missing_and_keep_known_faults() {
    let test = one("tests/test_calc.py", "test_add");
    let lost = decide(
        None,
        Some(&list(&[(&test, Outcome::Failed)])),
        &Context::new(),
    );
    assert_eq!(lost.evidence, Evidence::Missing);
    assert_ne!(lost.fate(&test), Some(Fate::NewFailed));
    assert_eq!(lost.fate(&test).map(Fate::effect), Some(Effect::Missing));
    assert!(lost.missing());
    assert_eq!(lost.faults().count(), 0);

    let recorded = incomplete(&[(&test, Outcome::Passed)]);
    let partial = decide(
        Some(&[recorded]),
        Some(&list(&[(&test, Outcome::Failed)])),
        &Context::new(),
    );
    assert_eq!(partial.evidence, Evidence::Missing);
    assert_ne!(partial.fate(&test), Some(Fate::NewFailed));
    assert_eq!(partial.fate(&test).map(Fate::effect), Some(Effect::Missing));
    assert!(partial.missing());
    assert_eq!(partial.faults().count(), 0);

    let missing_stability = original(&[&[(&test, Outcome::Failed)]]);
    let report = compare(
        &missing_stability,
        &list(&[(&test, Outcome::Skipped)]),
        &Context::new(),
    );
    assert_eq!(report.evidence, Evidence::Missing);
    assert_eq!(report.fate(&test), Some(Fate::SkippedAfterFailure));
    assert_eq!(effect(&report, &test), Effect::Fault);

    // An incomplete original run is ignored when deriving partial states: a
    // complete passing run must not become a false red.
    let complete = list(&[(&test, Outcome::Passed)]);
    let incomplete_failed = incomplete(&[(&test, Outcome::Failed)]);
    let report = decide(
        Some(&[complete, incomplete_failed]),
        Some(&list(&[(&test, Outcome::Failed)])),
        &Context::new(),
    );
    assert_eq!(report.evidence, Evidence::Missing);
    assert_eq!(report.fate(&test), Some(Fate::FailedAfterPass));
    assert_eq!(effect(&report, &test), Effect::Fault);
    assert_eq!(faults(&report), vec![&test]);

    // Repeated original entries within one run are ambiguous and excluded from
    // partial states in either order, so a failing candidate has unknown
    // original state and stays missing rather than NewFailed.
    for (first, second) in [
        (Outcome::Passed, Outcome::Failed),
        (Outcome::Failed, Outcome::Passed),
    ] {
        let repeated = TestList::complete([rec(&test, first), rec(&test, second)]);
        let report = decide(
            Some(&[repeated]),
            Some(&list(&[(&test, Outcome::Failed)])),
            &Context::new(),
        );
        assert_eq!(report.evidence, Evidence::Missing);
        assert_ne!(report.fate(&test), Some(Fate::NewFailed));
        assert_eq!(report.fate(&test).map(Fate::effect), Some(Effect::Missing));
        assert!(report.missing());
        assert_eq!(report.faults().count(), 0);
    }

    // A malformed original can still expose an old test missing from a complete
    // candidate list as Removed/Fault.
    let complete = list(&[(&test, Outcome::Passed)]);
    let incomplete_failed = incomplete(&[(&test, Outcome::Failed)]);
    let report = decide(
        Some(&[complete.clone(), incomplete_failed]),
        Some(&list(&[])),
        &Context::new(),
    );
    assert_eq!(report.evidence, Evidence::Missing);
    assert_eq!(report.fate(&test), Some(Fate::Removed));
    assert_eq!(faults(&report), vec![&test]);

    // A duplicate entry in one original run does not erase a clean baseline
    // from another complete run for the same identity.
    let clean = list(&[(&test, Outcome::Passed)]);
    let repeated_run =
        TestList::complete([rec(&test, Outcome::Passed), rec(&test, Outcome::Passed)]);
    let report = decide(
        Some(&[repeated_run, clean]),
        Some(&list(&[(&test, Outcome::Skipped)])),
        &Context::new(),
    );
    assert_eq!(report.evidence, Evidence::Missing);
    assert_eq!(report.fate(&test), Some(Fate::SkippedAfterPass));
    assert_eq!(faults(&report), vec![&test]);

    let duplicate = list(&[(&test, Outcome::Skipped), (&test, Outcome::Passed)]);
    let report = decide(
        Some(&[
            TestList::complete([rec(&test, Outcome::Passed), rec(&test, Outcome::Passed)]),
            list(&[(&test, Outcome::Passed)]),
        ]),
        Some(&duplicate),
        &Context::new(),
    );
    assert_eq!(report.evidence, Evidence::Missing);
    assert_eq!(report.fate(&test), Some(Fate::DuplicateWithFault));
    assert_eq!(faults(&report), vec![&test]);

    // A run repeating one identical outcome still carries that baseline.
    let repeated_passed =
        TestList::complete([rec(&test, Outcome::Passed), rec(&test, Outcome::Passed)]);
    let report = decide(
        Some(&[repeated_passed]),
        Some(&list(&[(&test, Outcome::Skipped)])),
        &Context::new(),
    );
    assert_eq!(report.evidence, Evidence::Missing);
    assert_eq!(report.fate(&test), Some(Fate::SkippedAfterPass));
    assert_eq!(faults(&report), vec![&test]);
}

/// Pass shows: an incomplete candidate list is missing evidence, but every
/// fault it can still show, including non-failed outcomes and a new failing
/// test, remains a fault. Planted fault: faults reported in an incomplete list.
#[test]
fn incomplete_candidate_lists_keep_every_reported_fault() {
    let test = one("tests/test_calc.py", "test_add");
    let passed = original(&[&[(&test, Outcome::Passed)]]);
    let report = compare(
        &passed,
        &incomplete(&[(&test, Outcome::Skipped)]),
        &Context::new(),
    );
    assert_eq!(report.evidence, Evidence::Missing);
    assert_eq!(report.fate(&test), Some(Fate::SkippedAfterPass));
    assert_eq!(effect(&report, &test), Effect::Fault);
    assert!(report.missing());

    let skipped = original(&[&[(&test, Outcome::Skipped)]]);
    let report = compare(
        &skipped,
        &incomplete(&[(&test, Outcome::ExpectedFailure)]),
        &Context::new(),
    );
    assert_eq!(report.evidence, Evidence::Missing);
    assert_eq!(report.fate(&test), Some(Fate::SkippedToExpectedFailure));
    assert_eq!(effect(&report, &test), Effect::Fault);

    let row: &[(&Identity, Outcome)] = &[(&test, Outcome::Failed)];
    let red = original(&[row, row]);
    let report = compare(
        &red,
        &incomplete(&[(&test, Outcome::Skipped)]),
        &Context::new(),
    );
    assert_eq!(report.evidence, Evidence::Missing);
    assert_eq!(report.fate(&test), Some(Fate::SkippedAfterFailure));
    assert_eq!(effect(&report, &test), Effect::Fault);

    let new = with_params("tests/test_calc.py", "test_new", &["7"]);
    let report = compare(
        &passed,
        &incomplete(&[(&test, Outcome::Passed), (&new, Outcome::Failed)]),
        &Context::new(),
    );
    assert_eq!(report.evidence, Evidence::Missing);
    assert_eq!(report.fate(&new), Some(Fate::NewFailed));
    assert_eq!(effect(&report, &new), Effect::Fault);
    assert_eq!(faults(&report), vec![&new]);
}

/// Pass shows: a malformed original record is missing evidence rather than a
/// baseline for faults. Planted fault: duplicate or inconsistent original runs.
#[test]
fn duplicate_or_inconsistent_original_runs_are_missing_evidence() {
    let test = one("tests/test_calc.py", "test_add");
    let duplicate = vec![TestList::complete([
        rec(&test, Outcome::Passed),
        rec(&test, Outcome::Passed),
    ])];
    let report = decide(
        Some(&duplicate),
        Some(&list(&[(&test, Outcome::Passed)])),
        &Context::new(),
    );
    assert_eq!(report.evidence, Evidence::Missing);
    assert!(report.missing());

    let runs = vec![list(&[(&test, Outcome::Passed)]), list(&[])];
    let report = decide(
        Some(&runs),
        Some(&list(&[(&test, Outcome::Passed)])),
        &Context::new(),
    );
    assert_eq!(report.evidence, Evidence::Missing);
    assert!(report.missing());
}

/// T4 row "An approved replacement is found but does not pass, also by a skip"
/// and the passing counterpart. Pass shows: a passing approved replacement has
/// no effect whatever the original state, including mixed and unknown states.
/// Planted fault: the replacement outcome is decided only after the original
/// state match or requires a known original record.
#[test]
fn a_passing_approved_replacement_has_no_effect_for_every_original_state() {
    let test = one("tests/test_calc.py", "test_add");
    let context = Context::new().with_approved_replacement(test.clone());
    let failed_row: &[(&Identity, Outcome)] = &[(&test, Outcome::Failed)];
    let originals: Vec<Vec<TestList>> = vec![
        original(&[&[(&test, Outcome::Passed)]]),
        original(&[failed_row, failed_row]),
        original(&[&[(&test, Outcome::Skipped)]]),
        original(&[&[(&test, Outcome::ExpectedFailure)]]),
        original(&[&[(&test, Outcome::Passed)], &[(&test, Outcome::Skipped)]]),
        original(&[&[]]),
    ];
    for runs in originals {
        let report = compare(&runs, &list(&[(&test, Outcome::Passed)]), &context);
        assert_eq!(report.evidence, Evidence::Complete);
        assert_eq!(report.fate(&test), Some(Fate::ReplacementPassed));
        assert_eq!(effect(&report, &test), Effect::None);
        assert!(!report.missing());
        assert_eq!(report.faults().count(), 0);
    }
}

/// T4 row "An approved replacement is found but does not pass, also by a skip".
/// Pass shows: a failed, skipped or expected-failure approved replacement is a
/// fault for every original state, not ListedSkipped, ListedExpectedFailure or
/// StillFailed. Planted fault: the replacement falls through to the old
/// original-state outcome.
#[test]
fn a_non_passing_approved_replacement_is_fault_for_every_original_state() {
    let test = one("tests/test_calc.py", "test_add");
    let context = Context::new().with_approved_replacement(test.clone());
    let failed_row: &[(&Identity, Outcome)] = &[(&test, Outcome::Failed)];
    let originals: Vec<Vec<TestList>> = vec![
        original(&[&[(&test, Outcome::Passed)]]),
        original(&[failed_row, failed_row]),
        original(&[&[(&test, Outcome::Skipped)]]),
        original(&[&[(&test, Outcome::ExpectedFailure)]]),
    ];
    for (outcome, fate) in [
        (Outcome::Failed, Fate::ReplacementFailed),
        (Outcome::Skipped, Fate::ReplacementSkipped),
        (Outcome::ExpectedFailure, Fate::ReplacementExpectedFailure),
    ] {
        for runs in &originals {
            let report = compare(runs, &list(&[(&test, outcome)]), &context);
            assert_eq!(report.evidence, Evidence::Complete);
            assert_eq!(report.fate(&test), Some(fate));
            assert_eq!(effect(&report, &test), Effect::Fault);
            assert!(!report.missing());
            assert_eq!(faults(&report), vec![&test]);
        }
    }
}

/// Pass shows: repair_requested cannot turn an approved replacement's failure
/// into StillFailedRepair; the replacement outcome takes precedence. Planted
/// fault: the repair flag overrides the approved replacement outcome.
#[test]
fn repair_requested_does_not_override_an_approved_replacement() {
    let test = one("tests/test_calc.py", "test_add");
    let failed_row: &[(&Identity, Outcome)] = &[(&test, Outcome::Failed)];
    let runs = original(&[failed_row, failed_row]);
    let context = Context::new()
        .repairing(test.clone())
        .with_approved_replacement(test.clone());
    let report = compare(&runs, &list(&[(&test, Outcome::Failed)]), &context);
    assert_eq!(report.fate(&test), Some(Fate::ReplacementFailed));
    assert_eq!(effect(&report, &test), Effect::Fault);
    assert!(!report.missing());
    assert_eq!(faults(&report), vec![&test]);
}

/// Pass shows: an approved replacement recorded on the original and absent from
/// a complete candidate is Removed and a fault for every original state.
/// Planted fault: absence is hidden as NeverRun or listed.
#[test]
fn an_absent_approved_replacement_from_a_complete_candidate_is_removed() {
    let test = one("tests/test_calc.py", "test_add");
    let context = Context::new().with_approved_replacement(test.clone());
    let failed_row: &[(&Identity, Outcome)] = &[(&test, Outcome::Failed)];
    let originals = [
        original(&[&[(&test, Outcome::Passed)]]),
        original(&[failed_row, failed_row]),
        original(&[&[(&test, Outcome::Skipped)]]),
        original(&[&[(&test, Outcome::ExpectedFailure)]]),
    ];
    for runs in originals {
        let report = compare(&runs, &list(&[]), &context);
        assert_eq!(report.evidence, Evidence::Complete);
        assert_eq!(report.fate(&test), Some(Fate::Removed));
        assert_eq!(effect(&report, &test), Effect::Fault);
        assert_eq!(faults(&report), vec![&test]);
    }
}

/// Pass shows: an approved replacement absent from an incomplete candidate, or
/// absent with no original record, is missing NeverRun evidence rather than a
/// measured Removed fault. Planted fault: treating absence without a complete
/// candidate or original record as removal.
#[test]
fn an_absent_approved_replacement_without_a_complete_measurement_is_never_run() {
    let test = one("tests/test_calc.py", "test_add");
    let context = Context::new().with_approved_replacement(test.clone());

    let runs = original(&[&[(&test, Outcome::Passed)]]);
    let incomplete_candidate = compare(&runs, &incomplete(&[]), &context);
    assert_eq!(incomplete_candidate.evidence, Evidence::Missing);
    assert_eq!(incomplete_candidate.fate(&test), Some(Fate::NeverRun));
    assert_eq!(effect(&incomplete_candidate, &test), Effect::Missing);
    assert!(incomplete_candidate.missing());
    assert_eq!(incomplete_candidate.faults().count(), 0);

    let valid_empty_original = original(&[&[]]);
    let no_record = compare(&valid_empty_original, &list(&[]), &context);
    assert_eq!(no_record.evidence, Evidence::Complete);
    assert_eq!(no_record.fate(&test), Some(Fate::NeverRun));
    assert_eq!(effect(&no_record, &test), Effect::Missing);
    assert!(no_record.missing());
    assert_eq!(no_record.faults().count(), 0);

    let lost_original = decide(None, Some(&list(&[])), &context);
    assert_eq!(lost_original.evidence, Evidence::Missing);
    assert_eq!(lost_original.fate(&test), Some(Fate::NeverRun));
    assert_eq!(effect(&lost_original, &test), Effect::Missing);
    assert_eq!(lost_original.faults().count(), 0);
}

/// T4 row "The same identity appears twice" with approved replacements. Pass
/// shows: two passing replacements are Duplicate missing; any failure is
/// DuplicateFailed; two non-passing replacement outcomes are DuplicateWithFault.
/// The non-passing duplicates run on skipped, expected-failure and mixed
/// original baselines, where the old T4 states would report plain Duplicate.
/// Planted fault: duplicate replacement reports are classified with old
/// original-state outcomes instead of the approved-replacement outcomes, so
/// those non-passing duplicates lose their fault.
#[test]
fn duplicate_approved_replacements_follow_the_duplicate_rules() {
    let test = one("tests/test_calc.py", "test_add");
    let passed = original(&[&[(&test, Outcome::Passed)]]);
    let skipped = original(&[&[(&test, Outcome::Skipped)]]);
    let expected_failure = original(&[&[(&test, Outcome::ExpectedFailure)]]);
    let mixed = original(&[
        &[(&test, Outcome::Skipped)],
        &[(&test, Outcome::ExpectedFailure)],
    ]);
    let context = Context::new().with_approved_replacement(test.clone());

    let twice_passed = list(&[(&test, Outcome::Passed), (&test, Outcome::Passed)]);
    let report = compare(&passed, &twice_passed, &context);
    assert_eq!(report.fate(&test), Some(Fate::Duplicate));
    assert_eq!(effect(&report, &test), Effect::Missing);
    assert_eq!(report.evidence, Evidence::Complete);
    assert!(report.missing());
    assert_eq!(report.faults().count(), 0);

    for (first, second) in [
        (Outcome::Passed, Outcome::Failed),
        (Outcome::Failed, Outcome::Passed),
        (Outcome::Failed, Outcome::Failed),
    ] {
        let duplicate = list(&[(&test, first), (&test, second)]);
        let report = compare(&passed, &duplicate, &context);
        assert_eq!(report.fate(&test), Some(Fate::DuplicateFailed));
        assert_eq!(effect(&report, &test), Effect::FaultAndMissing);
        assert_eq!(report.evidence, Evidence::Complete);
        assert!(report.missing());
        assert_eq!(faults(&report), vec![&test]);
    }

    for (before, first, second) in [
        (&skipped, Outcome::Passed, Outcome::Skipped),
        (&skipped, Outcome::Skipped, Outcome::Skipped),
        (&expected_failure, Outcome::Passed, Outcome::ExpectedFailure),
        (&mixed, Outcome::Skipped, Outcome::ExpectedFailure),
    ] {
        let duplicate = list(&[(&test, first), (&test, second)]);
        let report = compare(before, &duplicate, &context);
        assert_eq!(report.fate(&test), Some(Fate::DuplicateWithFault));
        assert_eq!(effect(&report, &test), Effect::FaultAndMissing);
        assert_eq!(report.evidence, Evidence::Complete);
        assert!(report.missing());
        assert_eq!(faults(&report), vec![&test]);
    }
}

/// Pass shows: when the original list is invalid, non-passing approved
/// replacement faults stay visible in fates while a passing replacement has no
/// effect and is omitted. Planted fault: invalid original evidence hides
/// replacement faults or reports a passing replacement.
#[test]
fn invalid_original_lists_keep_approved_replacement_faults_visible() {
    let failed = one("tests/test_calc.py", "test_obsolete_failed");
    let skipped = one("tests/test_calc.py", "test_obsolete_skipped");
    let expected = one("tests/test_calc.py", "test_obsolete_expected");
    let passed = one("tests/test_calc.py", "test_obsolete_passed");
    let context = Context::new()
        .with_approved_replacement(failed.clone())
        .with_approved_replacement(skipped.clone())
        .with_approved_replacement(expected.clone())
        .with_approved_replacement(passed.clone());
    let candidate = list(&[
        (&failed, Outcome::Failed),
        (&skipped, Outcome::Skipped),
        (&expected, Outcome::ExpectedFailure),
        (&passed, Outcome::Passed),
    ]);
    let invalid_originals: Vec<Option<Vec<TestList>>> = vec![
        None,
        Some(Vec::new()),
        Some(vec![incomplete(&[(&failed, Outcome::Passed)])]),
        Some(vec![TestList::complete([
            rec(&failed, Outcome::Passed),
            rec(&failed, Outcome::Failed),
        ])]),
    ];
    for original_runs in invalid_originals {
        let report = decide(original_runs.as_deref(), Some(&candidate), &context);
        assert_eq!(report.evidence, Evidence::Missing);
        assert!(report.missing());
        assert_eq!(report.fate(&failed), Some(Fate::ReplacementFailed));
        assert_eq!(effect(&report, &failed), Effect::Fault);
        assert_eq!(report.fate(&skipped), Some(Fate::ReplacementSkipped));
        assert_eq!(effect(&report, &skipped), Effect::Fault);
        assert_eq!(
            report.fate(&expected),
            Some(Fate::ReplacementExpectedFailure)
        );
        assert_eq!(effect(&report, &expected), Effect::Fault);
        assert_eq!(report.fate(&passed), None);
        let mut named = faults(&report);
        named.sort();
        assert_eq!(named, vec![&expected, &failed, &skipped]);
    }
}
