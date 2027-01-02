//! Decision T6: only tests, fault placement and new tests catching a fault.
//!
//! This is pure code over a change description and recorded outcomes, not
//! connected to a runner and part of #35. Applying faults, T5 language and
//! import detection, path measurement and the E5 report mapping are outside it.
//! Each T4 identity keeps its ordered parameters apart, so each parameter set is
//! a test of its own here.
use std::collections::BTreeSet;

use crate::evidence::old_tests::{Identity, TestList};

/// Where the old text of the approved fault occurs in its original file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaultPlacement {
    /// How many times the old text occurs in the original file.
    pub occurrences: usize,
    /// Whether the occurrence lies inside what belongs to the tests (T5).
    pub inside_tests: bool,
}

/// T6 placement: the old text must occur exactly once and outside the tests.
pub fn placement_ok(placement: &FaultPlacement) -> bool {
    placement.occurrences == 1 && !placement.inside_tests
}

/// One changed path, classified against the approved scope and T5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PathChange {
    /// Whether the path lies inside the approved scope (C4).
    pub in_approved_scope: bool,
    /// Whether the path belongs to the tests under T5.
    pub belongs_to_tests: bool,
    /// Whether the change touches something existing tests share (T5), such as
    /// a new import in an existing test file.
    pub shared_change: bool,
}

/// What the changed paths permit under T6.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeEffect {
    /// Every change belongs only to the tests, or nothing changed.
    TestsOnly,
    /// A change outside the tests or a shared change; the criterion is
    /// unverified.
    Unverified,
    /// A change outside the approved scope (C4), which is a fault.
    Fault,
}

/// Classifies the changed paths under T6.
///
/// An empty change list is [`ScopeEffect::TestsOnly`]. A change outside the
/// approved scope is [`ScopeEffect::Fault`] (C4). Any other change outside the
/// tests or shared change is [`ScopeEffect::Unverified`]. `Fault` takes
/// priority over `Unverified`, whatever the order of the changes.
pub fn scope_effect(changes: &[PathChange]) -> ScopeEffect {
    if changes.iter().any(|change| !change.in_approved_scope) {
        return ScopeEffect::Fault;
    }
    if changes
        .iter()
        .any(|change| !change.belongs_to_tests || change.shared_change)
    {
        return ScopeEffect::Unverified;
    }
    ScopeEffect::TestsOnly
}

/// Returns the candidate identities absent from the original, excluding example
/// tests.
///
/// Returns `None` when either list is incomplete, because the comparison then
/// has missing evidence. Recorded outcomes and list order do not matter, and
/// repeats collapse in the returned set. Each T4 identity keeps its ordered
/// parameters apart. A complete empty candidate yields `Some` of an empty set.
pub fn new_test_identities(
    original: &TestList,
    candidate: &TestList,
    example_tests: &BTreeSet<Identity>,
) -> Option<BTreeSet<Identity>> {
    if !original.complete || !candidate.complete {
        return None;
    }
    let original: BTreeSet<Identity> = original
        .tests
        .iter()
        .map(|test| test.identity.clone())
        .collect();
    Some(
        candidate
            .tests
            .iter()
            .map(|test| test.identity.clone())
            .filter(|identity| !original.contains(identity) && !example_tests.contains(identity))
            .collect(),
    )
}

/// What one recorded run showed for a new test under E5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunOutcome {
    /// Strict active pass: the run ended by itself with exit status zero and
    /// reported exactly this test once as passed, with nothing else failing.
    Passed,
    /// The test program reported a failure or error on this test itself, not a
    /// skip or an expected failure.
    Failed,
    /// An ordinary pass beside a failure or error elsewhere in the run, or a
    /// nonzero exit status, as in E5 candidate row 2.
    PassAndError,
    /// The run ended by itself and reported no result for this test.
    NoResult,
    /// Any other outcome: skipped, expected failure, passed against
    /// expectation, repeated, cut off without failure, mixed, or unclear to the
    /// profile.
    Unclear,
}

/// Recorded outcomes of one new test run alone twice in each state (E5, T6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewTestEvidence {
    /// The T4 identity of the new test, including any parameter set.
    pub identity: Identity,
    /// The two runs without the approved fault.
    pub without_fault: [RunOutcome; 2],
    /// The two runs with the approved fault applied alone.
    pub with_fault: [RunOutcome; 2],
}

/// The result of T6 for the new tests, the faults or the whole criterion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestsVerdict {
    /// A change breaches C4, or a new test is refused without the fault.
    Fault,
    /// At least one new test catches every applied fault.
    Caught,
    /// The evidence does not show the fault caught and shows no fault.
    Unverified,
}

/// Evaluates the new tests for one fault.
///
/// A test that is [`RunOutcome::Failed`] or [`RunOutcome::PassAndError`] in
/// either run without the fault makes the result [`TestsVerdict::Fault`],
/// because the healthy candidate refuses it. Otherwise at least one test that
/// is [`RunOutcome::Passed`] in both runs without the fault and
/// [`RunOutcome::Failed`] in both runs with it catches the fault. Anything else
/// is [`TestsVerdict::Unverified`]: no tests, a test that passes with the
/// fault, only one healthy run passed, only one fault run failed, or a no-result
/// or unclear outcome in the fault runs. No result never counts as catching the
/// fault.
pub fn evaluate_new_tests(tests: &[NewTestEvidence]) -> TestsVerdict {
    let refused = tests.iter().any(|test| {
        test.without_fault
            .iter()
            .any(|outcome| matches!(outcome, RunOutcome::Failed | RunOutcome::PassAndError))
    });
    if refused {
        return TestsVerdict::Fault;
    }
    let caught = tests.iter().any(|test| {
        test.without_fault == [RunOutcome::Passed, RunOutcome::Passed]
            && test.with_fault == [RunOutcome::Failed, RunOutcome::Failed]
    });
    if caught {
        TestsVerdict::Caught
    } else {
        TestsVerdict::Unverified
    }
}

/// Evaluates the new tests for each named fault applied alone.
///
/// No named faults is [`TestsVerdict::Unverified`]. If any fault's tests yield
/// [`TestsVerdict::Fault`], the result is `Fault`. Otherwise the result is
/// [`TestsVerdict::Caught`] only when every fault is caught, and
/// `Unverified` otherwise.
pub fn evaluate_faults(faults: &[Vec<NewTestEvidence>]) -> TestsVerdict {
    if faults.is_empty() {
        return TestsVerdict::Unverified;
    }
    let mut all_caught = true;
    for tests in faults {
        match evaluate_new_tests(tests) {
            TestsVerdict::Fault => return TestsVerdict::Fault,
            TestsVerdict::Caught => {}
            TestsVerdict::Unverified => all_caught = false,
        }
    }
    if all_caught {
        TestsVerdict::Caught
    } else {
        TestsVerdict::Unverified
    }
}

/// Combines the scope, fault placement and per-fault evidence into the T6
/// criterion verdict.
///
/// A scope [`ScopeEffect::Fault`] is a [`TestsVerdict::Fault`]. Otherwise an
/// unverified scope, bad placement or no named faults leaves the criterion
/// [`TestsVerdict::Unverified`]. Otherwise [`evaluate_faults`] decides.
pub fn criterion_verdict(
    scope: ScopeEffect,
    placement_ok: bool,
    faults: &[Vec<NewTestEvidence>],
) -> TestsVerdict {
    if scope == ScopeEffect::Fault {
        return TestsVerdict::Fault;
    }
    if scope == ScopeEffect::Unverified || !placement_ok || faults.is_empty() {
        return TestsVerdict::Unverified;
    }
    evaluate_faults(faults)
}
