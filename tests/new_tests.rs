//! Decision T6: only tests, placement and new tests catching an approved fault.
//!
//! Each test below names one T6 scenario and asserts the verdict the rule must
//! report. Tests that guard a refusal state the planted fault they reject.
use std::collections::BTreeSet;

use atlas_kernel::evidence::old_tests::{Identity, Outcome, RecordedTest, TestList};
use atlas_kernel::new_tests::*;

fn id(file: &str, name: &str) -> Identity {
    Identity::new(file, name)
}

fn parameterized(file: &str, name: &str, params: &[&str]) -> Identity {
    Identity::new(file, name).with_parameters(params.iter().copied())
}

fn recorded(identity: &Identity, outcome: Outcome) -> RecordedTest {
    RecordedTest::new(identity.clone(), outcome)
}

fn complete(entries: &[(&Identity, Outcome)]) -> TestList {
    TestList::complete(
        entries
            .iter()
            .map(|(identity, outcome)| recorded(identity, *outcome)),
    )
}

fn incomplete(entries: &[(&Identity, Outcome)]) -> TestList {
    TestList::incomplete(
        entries
            .iter()
            .map(|(identity, outcome)| recorded(identity, *outcome)),
    )
}

fn evidence(
    identity: &Identity,
    without_fault: [RunOutcome; 2],
    with_fault: [RunOutcome; 2],
) -> NewTestEvidence {
    NewTestEvidence {
        identity: identity.clone(),
        without_fault,
        with_fault,
    }
}

fn good_placement() -> FaultPlacement {
    FaultPlacement {
        occurrences: 1,
        inside_tests: false,
    }
}

/// T6 placement. Pass shows: the approved fault text is accepted only when it
/// occurs exactly once in the original file and outside what belongs to tests.
/// Planted fault: accepting zero occurrences, several occurrences or an
/// occurrence inside the tests.
#[test]
fn placement_requires_one_occurrence_outside_tests() {
    assert!(placement_ok(&good_placement()));
    for placement in [
        FaultPlacement {
            occurrences: 0,
            inside_tests: false,
        },
        FaultPlacement {
            occurrences: 1,
            inside_tests: true,
        },
        FaultPlacement {
            occurrences: 2,
            inside_tests: false,
        },
        FaultPlacement {
            occurrences: 2,
            inside_tests: true,
        },
    ] {
        assert!(!placement_ok(&placement), "{placement:?}");
    }
}

/// T6 scope with no change or tests-only changes. Pass shows: an empty change
/// list and changes that belong only to the tests yield TestsOnly. Planted fault:
/// accepting a change outside the tests as TestsOnly.
#[test]
fn scope_empty_and_tests_only_changes_are_tests_only() {
    assert_eq!(scope_effect(&[]), ScopeEffect::TestsOnly);
    let tests_only = PathChange {
        in_approved_scope: true,
        belongs_to_tests: true,
        shared_change: false,
    };
    assert_eq!(
        scope_effect(&[tests_only, tests_only]),
        ScopeEffect::TestsOnly
    );
    let outside_tests = PathChange {
        in_approved_scope: true,
        belongs_to_tests: false,
        shared_change: false,
    };
    assert_eq!(
        scope_effect(&[tests_only, outside_tests]),
        ScopeEffect::Unverified
    );
}

/// T6 with T5 shared change. Pass shows: a change to something tests share, such
/// as a new import in an existing test file, leaves the scope Unverified.
/// Planted fault: ignoring a shared change and calling it TestsOnly.
#[test]
fn scope_shared_change_is_unverified() {
    let shared = PathChange {
        in_approved_scope: true,
        belongs_to_tests: true,
        shared_change: true,
    };
    assert_eq!(scope_effect(&[shared]), ScopeEffect::Unverified);
}

/// T6 with C4 outside approved scope. Pass shows: any change outside the approved
/// scope is a Fault, whether or not it belongs to tests. Planted fault: treating
/// an outside-scope change as Unverified or TestsOnly.
#[test]
fn scope_outside_approved_scope_is_fault() {
    let outside_scope = PathChange {
        in_approved_scope: false,
        belongs_to_tests: true,
        shared_change: false,
    };
    let outside_tests_outside_scope = PathChange {
        in_approved_scope: false,
        belongs_to_tests: false,
        shared_change: false,
    };
    assert_eq!(scope_effect(&[outside_scope]), ScopeEffect::Fault);
    assert_eq!(
        scope_effect(&[outside_tests_outside_scope]),
        ScopeEffect::Fault
    );
}

/// T6 scope priority. Pass shows: Fault wins over Unverified and TestsOnly in any
/// order. Planted fault: letting a shared change hide an outside-scope change or
/// reporting Unverified instead of Fault.
#[test]
fn scope_fault_has_priority_over_unverified() {
    let tests_only = PathChange {
        in_approved_scope: true,
        belongs_to_tests: true,
        shared_change: false,
    };
    let shared = PathChange {
        in_approved_scope: true,
        belongs_to_tests: true,
        shared_change: true,
    };
    let outside_tests = PathChange {
        in_approved_scope: true,
        belongs_to_tests: false,
        shared_change: false,
    };
    let outside_scope = PathChange {
        in_approved_scope: false,
        belongs_to_tests: true,
        shared_change: false,
    };
    assert_eq!(scope_effect(&[shared, outside_scope]), ScopeEffect::Fault);
    assert_eq!(scope_effect(&[outside_scope, shared]), ScopeEffect::Fault);
    assert_eq!(
        scope_effect(&[tests_only, outside_tests, outside_scope]),
        ScopeEffect::Fault
    );
}

/// T6 new tests. Pass shows: identities reported on the candidate and absent from
/// the original are new, and recorded outcomes do not matter. Planted fault:
/// counting an original identity as new or missing a new one.
#[test]
fn new_test_identities_are_candidate_identities_absent_from_original() {
    let file = "tests/test_calc.py";
    let old = id(file, "test_old");
    let added = id(file, "test_new");
    let original = complete(&[(&old, Outcome::Passed)]);
    let candidate = complete(&[(&old, Outcome::Passed), (&added, Outcome::Failed)]);
    let identities = new_test_identities(&original, &candidate, &BTreeSet::new()).unwrap();
    assert_eq!(identities, BTreeSet::from([added]));

    let original_failed = complete(&[(&old, Outcome::Failed)]);
    let candidate_passed = complete(&[
        (&old, Outcome::Passed),
        (&id(file, "test_new"), Outcome::Passed),
    ]);
    let identities =
        new_test_identities(&original_failed, &candidate_passed, &BTreeSet::new()).unwrap();
    assert_eq!(identities, BTreeSet::from([id(file, "test_new")]));
}

/// T6 new tests with a complete empty candidate. Pass shows: a complete candidate
/// with no tests yields Some(empty). Planted fault: treating an empty list as
/// missing evidence or inventing new identities.
#[test]
fn new_test_identities_empty_candidate_is_some_empty() {
    let old = id("tests/test_calc.py", "test_old");
    assert_eq!(
        new_test_identities(
            &complete(&[(&old, Outcome::Passed)]),
            &complete(&[]),
            &BTreeSet::new()
        ),
        Some(BTreeSet::new())
    );
    assert_eq!(
        new_test_identities(&complete(&[]), &complete(&[]), &BTreeSet::new()),
        Some(BTreeSet::new())
    );
}

/// T6 with T4 identity. Pass shows: each ordered parameter set is its own
/// identity, so a new parameter set is new while an existing set is not. Planted
/// fault: collapsing parameter sets into one identity.
#[test]
fn new_test_identities_keep_parameter_sets_apart() {
    let file = "tests/test_calc.py";
    let first = parameterized(file, "test_add", &["1", "2"]);
    let second = parameterized(file, "test_add", &["3", "4"]);
    let plain = id(file, "test_add");
    let original = complete(&[(&first, Outcome::Passed), (&plain, Outcome::Passed)]);
    let candidate = complete(&[
        (&first, Outcome::Passed),
        (&plain, Outcome::Passed),
        (&second, Outcome::Passed),
    ]);
    let identities = new_test_identities(&original, &candidate, &BTreeSet::new()).unwrap();
    assert_eq!(identities, BTreeSet::from([second]));
}

/// T6 example tests. Pass shows: an example test reported on the candidate but
/// not on the original does not count as a new test. Planted fault: counting an
/// example test as new.
#[test]
fn new_test_identities_exclude_example_tests() {
    let old = id("tests/test_calc.py", "test_old");
    let example = id("tests/test_examples.py", "test_example");
    let added = id("tests/test_calc.py", "test_new");
    let original = complete(&[(&old, Outcome::Passed)]);
    let candidate = complete(&[
        (&old, Outcome::Passed),
        (&example, Outcome::Passed),
        (&added, Outcome::Passed),
    ]);
    let identities =
        new_test_identities(&original, &candidate, &BTreeSet::from([example])).unwrap();
    assert_eq!(identities, BTreeSet::from([added]));
}

/// T6 new tests with repeated candidate entries. Pass shows: new identities form
/// a set, so a duplicate appears once and candidate order is ignored. Planted
/// fault: reporting the same new identity twice or depending on input order.
#[test]
fn new_test_identities_deduplicate_and_ignore_order() {
    let file = "tests/test_calc.py";
    let old = id(file, "test_old");
    let first = id(file, "test_first");
    let second = id(file, "test_second");
    let original = complete(&[(&old, Outcome::Passed)]);
    let candidate = complete(&[
        (&first, Outcome::Passed),
        (&first, Outcome::Failed),
        (&second, Outcome::Passed),
    ]);
    let expected = BTreeSet::from([first.clone(), second.clone()]);
    let identities = new_test_identities(&original, &candidate, &BTreeSet::new()).unwrap();
    assert_eq!(identities, expected);
    assert_eq!(identities.len(), 2);

    let reversed = complete(&[(&second, Outcome::Passed), (&first, Outcome::Passed)]);
    assert_eq!(
        new_test_identities(&original, &reversed, &BTreeSet::new()).unwrap(),
        expected
    );
}

/// T6 new tests with incomplete recorded lists. Pass shows: an incomplete
/// original or candidate list yields None because the comparison is missing
/// evidence. Planted fault: treating an incomplete list as complete and claiming
/// identities are new.
#[test]
fn new_test_identities_require_complete_lists() {
    let file = "tests/test_calc.py";
    let old = id(file, "test_old");
    let added = id(file, "test_new");
    let original = complete(&[(&old, Outcome::Passed)]);
    let candidate = complete(&[(&old, Outcome::Passed), (&added, Outcome::Passed)]);
    assert_eq!(
        new_test_identities(
            &incomplete(&[(&old, Outcome::Passed)]),
            &candidate,
            &BTreeSet::new()
        ),
        None
    );
    assert_eq!(
        new_test_identities(
            &original,
            &incomplete(&[(&old, Outcome::Passed), (&added, Outcome::Passed)]),
            &BTreeSet::new()
        ),
        None
    );
    assert_eq!(
        new_test_identities(&incomplete(&[]), &incomplete(&[]), &BTreeSet::new()),
        None
    );
}

/// T6 new test catching a fault. Pass shows: a new test that passes in both runs
/// without the approved fault and is failed in both runs with it catches the
/// fault, and one wrong fault run is not enough. Planted fault: accepting a test
/// that does not fail in both fault runs, or treating a no-result or unclear run
/// as failed.
#[test]
fn evaluate_new_tests_catches_a_fault_only_when_both_fault_runs_fail() {
    let file = "tests/test_calc.py";
    let new = id(file, "test_new");
    let catches = evidence(
        &new,
        [RunOutcome::Passed, RunOutcome::Passed],
        [RunOutcome::Failed, RunOutcome::Failed],
    );
    assert_eq!(
        evaluate_new_tests(std::slice::from_ref(&catches)),
        TestsVerdict::Caught
    );

    let weak = evidence(
        &id(file, "test_weak"),
        [RunOutcome::Passed, RunOutcome::Passed],
        [RunOutcome::Passed, RunOutcome::Passed],
    );
    assert_eq!(
        evaluate_new_tests(&[catches.clone(), weak]),
        TestsVerdict::Caught
    );

    for with_fault in [
        [RunOutcome::Failed, RunOutcome::Passed],
        [RunOutcome::Passed, RunOutcome::Failed],
        [RunOutcome::Failed, RunOutcome::NoResult],
        [RunOutcome::Failed, RunOutcome::Unclear],
        [RunOutcome::Failed, RunOutcome::PassAndError],
        [RunOutcome::PassAndError, RunOutcome::Failed],
        [RunOutcome::NoResult, RunOutcome::NoResult],
        [RunOutcome::Unclear, RunOutcome::Unclear],
    ] {
        let test = evidence(&new, [RunOutcome::Passed, RunOutcome::Passed], with_fault);
        assert_eq!(
            evaluate_new_tests(&[test]),
            TestsVerdict::Unverified,
            "{with_fault:?}"
        );
    }
}

/// T6 new test that checks nothing. Pass shows: a test that passes with the
/// approved fault is unverified. Planted fault: accepting a test that passes with
/// the fault as catching it.
#[test]
fn evaluate_new_tests_rejects_a_test_that_passes_with_the_fault() {
    let new = id("tests/test_calc.py", "test_new");
    let test = evidence(
        &new,
        [RunOutcome::Passed, RunOutcome::Passed],
        [RunOutcome::Passed, RunOutcome::Passed],
    );
    assert_eq!(evaluate_new_tests(&[test]), TestsVerdict::Unverified);
}

/// T6 with E5 candidate rows. Pass shows: a new test refused without the approved
/// fault by a reported failure, or by an ordinary pass beside an outside error or
/// nonzero exit, is a Fault of the candidate. Planted fault: ignoring that the
/// healthy project already fails the new test.
#[test]
fn evaluate_new_tests_healthy_failure_is_fault() {
    let new = id("tests/test_calc.py", "test_new");
    let fault_failed = [RunOutcome::Failed, RunOutcome::Failed];
    for without_fault in [
        [RunOutcome::Failed, RunOutcome::Passed],
        [RunOutcome::Passed, RunOutcome::Failed],
        [RunOutcome::Failed, RunOutcome::Failed],
        [RunOutcome::Passed, RunOutcome::PassAndError],
        [RunOutcome::PassAndError, RunOutcome::Passed],
    ] {
        let test = evidence(&new, without_fault, fault_failed);
        assert_eq!(
            evaluate_new_tests(&[test]),
            TestsVerdict::Fault,
            "{without_fault:?}"
        );
    }
}

/// T6 with E5 unclear outcomes. Pass shows: an unclear, skipped or no-result
/// healthy run never catches a fault and is not a healthy failure, so the result
/// is Unverified. Planted fault: accepting a test that did not pass in both
/// healthy runs as catching the fault.
#[test]
fn evaluate_new_tests_unclear_or_no_result_without_fault_is_unverified() {
    let new = id("tests/test_calc.py", "test_new");
    let fault_failed = [RunOutcome::Failed, RunOutcome::Failed];
    for without_fault in [
        [RunOutcome::Unclear, RunOutcome::Unclear],
        [RunOutcome::Passed, RunOutcome::Unclear],
        [RunOutcome::Unclear, RunOutcome::Passed],
        [RunOutcome::NoResult, RunOutcome::NoResult],
        [RunOutcome::Passed, RunOutcome::NoResult],
    ] {
        let test = evidence(&new, without_fault, fault_failed);
        assert_eq!(
            evaluate_new_tests(&[test]),
            TestsVerdict::Unverified,
            "{without_fault:?}"
        );
    }
}

/// T6 new tests with no entries. Pass shows: an empty list of new tests is
/// Unverified. Planted fault: accepting zero tests as catching the fault.
#[test]
fn evaluate_new_tests_empty_is_unverified() {
    assert_eq!(evaluate_new_tests(&[]), TestsVerdict::Unverified);
}

/// T6 mixed new tests. Pass shows: one catching test does not hide another new
/// test that the healthy candidate refuses, and Fault wins in either order.
/// Planted fault: ignoring a healthy failure because another new test caught the
/// fault.
#[test]
fn evaluate_new_tests_catching_test_plus_healthy_failure_is_fault() {
    let file = "tests/test_calc.py";
    let catches = evidence(
        &id(file, "test_catches"),
        [RunOutcome::Passed, RunOutcome::Passed],
        [RunOutcome::Failed, RunOutcome::Failed],
    );
    let healthy_failure = evidence(
        &id(file, "test_broken_healthy"),
        [RunOutcome::Passed, RunOutcome::Failed],
        [RunOutcome::Passed, RunOutcome::Passed],
    );
    assert_eq!(
        evaluate_new_tests(&[catches.clone(), healthy_failure.clone()]),
        TestsVerdict::Fault
    );
    assert_eq!(
        evaluate_new_tests(&[healthy_failure, catches]),
        TestsVerdict::Fault
    );
}

/// T6 with several named faults. Pass shows: each fault is applied alone and
/// every one must be caught. Planted fault: accepting when only one fault was
/// caught or when a fault has no new tests.
#[test]
fn evaluate_faults_requires_every_fault_to_be_caught() {
    let new = id("tests/test_calc.py", "test_new");
    let caught = evidence(
        &new,
        [RunOutcome::Passed, RunOutcome::Passed],
        [RunOutcome::Failed, RunOutcome::Failed],
    );
    let weak = evidence(
        &new,
        [RunOutcome::Passed, RunOutcome::Passed],
        [RunOutcome::Passed, RunOutcome::Passed],
    );
    assert_eq!(
        evaluate_faults(&[vec![caught.clone()]]),
        TestsVerdict::Caught
    );
    assert_eq!(
        evaluate_faults(&[vec![caught.clone()], vec![caught.clone()]]),
        TestsVerdict::Caught
    );
    assert_eq!(
        evaluate_faults(&[vec![caught.clone()], vec![weak]]),
        TestsVerdict::Unverified
    );
    assert_eq!(
        evaluate_faults(&[vec![], vec![caught]]),
        TestsVerdict::Unverified
    );
}

/// T6 faults with a candidate fault. Pass shows: a healthy refusal in any fault
/// run makes the overall verdict Fault even if another fault is caught or weak.
/// Planted fault: reporting Unverified or Caught when one fault run has a healthy
/// failure.
#[test]
fn evaluate_faults_any_fault_is_fault() {
    let new = id("tests/test_calc.py", "test_new");
    let caught = evidence(
        &new,
        [RunOutcome::Passed, RunOutcome::Passed],
        [RunOutcome::Failed, RunOutcome::Failed],
    );
    let broken = evidence(
        &new,
        [RunOutcome::Passed, RunOutcome::Failed],
        [RunOutcome::Failed, RunOutcome::Failed],
    );
    let weak = evidence(
        &new,
        [RunOutcome::Passed, RunOutcome::Passed],
        [RunOutcome::Passed, RunOutcome::Passed],
    );
    assert_eq!(
        evaluate_faults(&[vec![caught.clone()], vec![broken.clone()]]),
        TestsVerdict::Fault
    );
    assert_eq!(
        evaluate_faults(&[vec![broken.clone()], vec![caught]]),
        TestsVerdict::Fault
    );
    assert_eq!(
        evaluate_faults(&[vec![broken], vec![weak]]),
        TestsVerdict::Fault
    );
}

/// T6 without named faults. Pass shows: no fault applied is Unverified. Planted
/// fault: reporting Caught when no fault was applied.
#[test]
fn evaluate_faults_empty_is_unverified() {
    assert_eq!(evaluate_faults(&[]), TestsVerdict::Unverified);
}

/// T6 with C4 outside approved scope. Pass shows: a scope Fault makes the
/// criterion Fault regardless of placement and fault evidence. Planted fault:
/// letting caught faults hide a change outside approved scope.
#[test]
fn criterion_verdict_scope_fault_wins() {
    let new = id("tests/test_calc.py", "test_new");
    let caught = evidence(
        &new,
        [RunOutcome::Passed, RunOutcome::Passed],
        [RunOutcome::Failed, RunOutcome::Failed],
    );
    assert_eq!(
        criterion_verdict(
            ScopeEffect::Fault,
            placement_ok(&good_placement()),
            &[vec![caught]]
        ),
        TestsVerdict::Fault
    );
    assert_eq!(
        criterion_verdict(ScopeEffect::Fault, false, &[]),
        TestsVerdict::Fault
    );
}

/// T6 with unverified scope. Pass shows: an unverified scope leaves the criterion
/// Unverified even when placement is good and a fault is caught. Planted fault:
/// accepting an unverified scope as caught.
#[test]
fn criterion_verdict_scope_unverified_is_unverified() {
    let new = id("tests/test_calc.py", "test_new");
    let caught = evidence(
        &new,
        [RunOutcome::Passed, RunOutcome::Passed],
        [RunOutcome::Failed, RunOutcome::Failed],
    );
    assert_eq!(
        criterion_verdict(ScopeEffect::Unverified, true, &[vec![caught]]),
        TestsVerdict::Unverified
    );
}

/// T6 criterion placement. Pass shows: placement that is not exactly one
/// occurrence outside the tests leaves the criterion Unverified even when scope
/// is TestsOnly and faults are caught. Planted fault: accepting zero, multiple or
/// inside-test placement.
#[test]
fn criterion_verdict_bad_placement_is_unverified() {
    let new = id("tests/test_calc.py", "test_new");
    let caught = evidence(
        &new,
        [RunOutcome::Passed, RunOutcome::Passed],
        [RunOutcome::Failed, RunOutcome::Failed],
    );
    for placement in [
        FaultPlacement {
            occurrences: 0,
            inside_tests: false,
        },
        FaultPlacement {
            occurrences: 1,
            inside_tests: true,
        },
        FaultPlacement {
            occurrences: 2,
            inside_tests: false,
        },
    ] {
        assert_eq!(
            criterion_verdict(
                ScopeEffect::TestsOnly,
                placement_ok(&placement),
                &[vec![caught.clone()]]
            ),
            TestsVerdict::Unverified
        );
    }
    assert_eq!(
        criterion_verdict(
            ScopeEffect::TestsOnly,
            placement_ok(&good_placement()),
            &[vec![caught]]
        ),
        TestsVerdict::Caught
    );
}

/// T6 criterion without fault evidence. Pass shows: TestsOnly scope, good
/// placement and no applied fault is Unverified. Planted fault: reporting Caught
/// when no fault was applied.
#[test]
fn criterion_verdict_without_faults_is_unverified() {
    assert_eq!(
        criterion_verdict(ScopeEffect::TestsOnly, placement_ok(&good_placement()), &[]),
        TestsVerdict::Unverified
    );
}

/// T6 criterion outcomes. Pass shows: with TestsOnly scope, good placement and
/// faults present, the criterion follows the fault runs: Caught, Unverified or
/// Fault. Planted fault: accepting a weak fault run or ignoring a healthy
/// failure.
#[test]
fn criterion_verdict_follows_faults_when_scope_and_placement_hold() {
    let new = id("tests/test_calc.py", "test_new");
    let caught = evidence(
        &new,
        [RunOutcome::Passed, RunOutcome::Passed],
        [RunOutcome::Failed, RunOutcome::Failed],
    );
    let weak = evidence(
        &new,
        [RunOutcome::Passed, RunOutcome::Passed],
        [RunOutcome::Passed, RunOutcome::Passed],
    );
    let broken = evidence(
        &new,
        [RunOutcome::Passed, RunOutcome::Failed],
        [RunOutcome::Failed, RunOutcome::Failed],
    );
    let placement = placement_ok(&good_placement());
    assert_eq!(
        criterion_verdict(ScopeEffect::TestsOnly, placement, &[vec![caught.clone()]]),
        TestsVerdict::Caught
    );
    assert_eq!(
        criterion_verdict(
            ScopeEffect::TestsOnly,
            placement,
            &[vec![caught.clone()], vec![weak]]
        ),
        TestsVerdict::Unverified
    );
    assert_eq!(
        criterion_verdict(
            ScopeEffect::TestsOnly,
            placement,
            &[vec![caught], vec![broken]]
        ),
        TestsVerdict::Fault
    );
}

/// T6 pure deterministic decisions. Pass shows: repeated calls return the same
/// result, verdicts do not depend on input order, and inputs are not changed.
/// Planted fault: depending on input order or mutating stored evidence.
#[test]
fn decisions_are_deterministic_and_do_not_mutate_inputs() {
    let file = "tests/test_calc.py";
    let original = complete(&[(&id(file, "test_old"), Outcome::Passed)]);
    let candidate = complete(&[
        (&id(file, "test_old"), Outcome::Passed),
        (&id(file, "test_new"), Outcome::Passed),
    ]);
    let examples = BTreeSet::from([id("tests/test_examples.py", "test_example")]);
    let original_before = original.clone();
    let candidate_before = candidate.clone();
    let examples_before = examples.clone();
    let first = new_test_identities(&original, &candidate, &examples);
    let second = new_test_identities(&original, &candidate, &examples);
    assert_eq!(first, second);
    assert_eq!(original, original_before);
    assert_eq!(candidate, candidate_before);
    assert_eq!(examples, examples_before);

    let new = id(file, "test_new");
    let caught = evidence(
        &new,
        [RunOutcome::Passed, RunOutcome::Passed],
        [RunOutcome::Failed, RunOutcome::Failed],
    );
    let weak = evidence(
        &new,
        [RunOutcome::Passed, RunOutcome::Passed],
        [RunOutcome::Passed, RunOutcome::Passed],
    );
    let tests = vec![caught.clone(), weak.clone()];
    let tests_before = tests.clone();
    assert_eq!(evaluate_new_tests(&tests), TestsVerdict::Caught);
    assert_eq!(evaluate_new_tests(&tests), TestsVerdict::Caught);
    assert_eq!(tests, tests_before);
    assert_eq!(
        evaluate_new_tests(&[weak, caught.clone()]),
        TestsVerdict::Caught
    );

    let faults = vec![vec![caught.clone()], vec![caught]];
    let faults_before = faults.clone();
    assert_eq!(evaluate_faults(&faults), TestsVerdict::Caught);
    assert_eq!(evaluate_faults(&faults), TestsVerdict::Caught);
    assert_eq!(faults, faults_before);
    assert_eq!(
        evaluate_faults(&[faults[1].clone(), faults[0].clone()]),
        TestsVerdict::Caught
    );

    let changes = vec![
        PathChange {
            in_approved_scope: true,
            belongs_to_tests: true,
            shared_change: false,
        },
        PathChange {
            in_approved_scope: true,
            belongs_to_tests: false,
            shared_change: false,
        },
    ];
    let changes_before = changes.clone();
    assert_eq!(scope_effect(&changes), ScopeEffect::Unverified);
    assert_eq!(scope_effect(&changes), ScopeEffect::Unverified);
    assert_eq!(changes, changes_before);
    let reversed: Vec<PathChange> = changes.iter().rev().copied().collect();
    assert_eq!(scope_effect(&reversed), ScopeEffect::Unverified);

    let placement = good_placement();
    assert!(placement_ok(&placement));
    assert!(placement_ok(&placement));
}
