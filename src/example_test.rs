//! Decision E5: two runs of an example test decide what each side shows.
//!
//! This is pure code over recorded reports of example-test runs, not connected
//! to a runner. It reads no files, starts no processes, calls no model, touches
//! no network or environment and has no side effects. How a test program
//! reports these facts belongs to its language profile; this module applies the
//! frozen rules to the facts the profile records.

/// How a run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The run ended by itself with this exit status.
    Exited(i32),
    /// The run was cut off by time or otherwise did not end by itself.
    CutOff,
    /// The profile cannot tell how the run ended.
    Unknown,
}

/// One kind of report for the test name without parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestReport {
    /// The test itself was reported as passed.
    Passed,
    /// The test was reported as failed, including a failure or error on its
    /// own setup, teardown or subtests.
    Failed,
    /// The test was reported as an expected failure.
    ExpectedFailure,
    /// The test was reported as passed against expectation.
    PassedAgainstExpectation,
    /// The test was reported as skipped.
    Skipped,
    /// The test was reported as repeated.
    Repeated,
    /// The profile cannot tell what the report means.
    Unclear,
}

/// A run report whose meaning the language profile knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownReport {
    /// How the run ended.
    pub ending: Ending,
    /// Whether the report can show results and errors outside this test too.
    /// When false no run may be `Passed`.
    pub shows_outside: bool,
    /// Failures or errors reported outside this test. Warnings do not count.
    pub outside_failure_or_error: bool,
    /// Whether the test's own file or group was reported as skipped. Other
    /// tests that were not selected do not count as skipped.
    pub group_skipped: bool,
    /// Whether the profile confirms that no other test or file took part.
    pub ran_alone: bool,
    /// One entry is one report of the test name without parameters after the
    /// language profile folds setup, teardown, subtests and repeats of one
    /// execution into one report (failure taking precedence). Separate
    /// parameter sets or other separate reports produce several entries.
    pub reports: Vec<TestReport>,
}

/// What one run reported for the example test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Report {
    /// A report whose meaning the profile knows.
    Known(KnownReport),
    /// A report the profile cannot tell.
    Unclear,
}

/// The strict outcome of one run of the example test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunOutcome {
    /// The run ended by itself with exit status zero, reported exactly this
    /// test once as passed, showed results outside this test, reported no
    /// failure or error anywhere, skipped no group and ran alone.
    Passed,
    /// The test itself was reported as failed or errored, including a run cut
    /// off afterwards or a failure followed by a repeated pass.
    Failed,
    /// The run ended by itself and reported no result for this test. Started
    /// or pending is not a result.
    NoResult,
    /// The test had an ordinary pass and the run reported a failure or error
    /// elsewhere, even if cut off, or ended by itself with a nonzero exit
    /// status.
    PassAndError,
    /// Anything else, including unknown reports, skips, expected failures,
    /// repeated reports, multiple ordinary passes without an error and mixes.
    Unclear,
}

/// The judged outcome of one run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunResult {
    /// The strict outcome this run shows.
    pub outcome: RunOutcome,
    /// Whether the test name was reported more than once. True when a known
    /// report has more than one report entry; false for an unclear report.
    pub name_reported_more_than_once: bool,
}

/// Judges one run report into a strict outcome.
///
/// `Failed` takes precedence wherever any report is `Failed`. An ordinary pass
/// with an outside failure or error (even when cut off or unknown) or with a
/// nonzero exit is `PassAndError`. `Passed` requires every strict condition.
/// `NoResult` requires an empty report list in a self-ended, solo run that did
/// not skip its group. Anything else is `Unclear`.
pub fn judge_run(report: &Report) -> RunResult {
    let Report::Known(known) = report else {
        return RunResult {
            outcome: RunOutcome::Unclear,
            name_reported_more_than_once: false,
        };
    };
    let name_reported_more_than_once = known.reports.len() > 1;
    let outcome = if known.reports.contains(&TestReport::Failed) {
        RunOutcome::Failed
    } else if known.reports.contains(&TestReport::Passed)
        && (known.outside_failure_or_error
            || matches!(known.ending, Ending::Exited(code) if code != 0))
    {
        RunOutcome::PassAndError
    } else if matches!(known.reports.as_slice(), [TestReport::Passed])
        && known.ending == Ending::Exited(0)
        && known.shows_outside
        && !known.outside_failure_or_error
        && !known.group_skipped
        && known.ran_alone
    {
        RunOutcome::Passed
    } else if known.reports.is_empty()
        && matches!(known.ending, Ending::Exited(_))
        && !known.group_skipped
        && known.ran_alone
    {
        RunOutcome::NoResult
    } else {
        RunOutcome::Unclear
    };
    RunResult {
        outcome,
        name_reported_more_than_once,
    }
}

/// What two candidate runs show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Candidate {
    /// At least one run failed, or reported an ordinary pass with an error.
    Refused,
    /// Both runs passed.
    Accepted,
    /// Anything else.
    Unverified,
}

/// Decides what two candidate runs show, in this order: either `Failed`
/// refuses; else either `PassAndError` refuses; else both `Passed` accept;
/// else unverified.
pub fn judge_candidate(candidate: [&RunResult; 2]) -> Candidate {
    let [first, second] = candidate;
    let failed = first.outcome == RunOutcome::Failed || second.outcome == RunOutcome::Failed;
    let pass_and_error =
        first.outcome == RunOutcome::PassAndError || second.outcome == RunOutcome::PassAndError;
    if failed || pass_and_error {
        Candidate::Refused
    } else if first.outcome == RunOutcome::Passed && second.outcome == RunOutcome::Passed {
        Candidate::Accepted
    } else {
        Candidate::Unverified
    }
}

/// What two runs on the original show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Original {
    /// Both runs failed, or both had no result while an existing test passed
    /// on the original (T1).
    Refused,
    /// Both runs passed.
    NotRefused,
    /// Anything else, including a repeated test name.
    Unverified,
}

/// Decides what two original runs show, in this order: either run reporting
/// the name more than once is unverified; else both `Failed` refuse; else both
/// `NoResult` with `existing_test_passed_on_original` (T1) refuse; else both
/// `Passed` mean not refused; else unverified.
pub fn judge_original(
    original: [&RunResult; 2],
    existing_test_passed_on_original: bool,
) -> Original {
    let [first, second] = original;
    let both_failed = first.outcome == RunOutcome::Failed && second.outcome == RunOutcome::Failed;
    let both_no_result = first.outcome == RunOutcome::NoResult
        && second.outcome == RunOutcome::NoResult
        && existing_test_passed_on_original;
    if first.name_reported_more_than_once || second.name_reported_more_than_once {
        Original::Unverified
    } else if both_failed || both_no_result {
        Original::Refused
    } else if first.outcome == RunOutcome::Passed && second.outcome == RunOutcome::Passed {
        Original::NotRefused
    } else {
        Original::Unverified
    }
}
