//! Decision E5: two runs of an example test on each side decide the side.
//!
//! Each test plants one E5 scenario and asserts the exact outcome or side
//! decision the rule must report. Expected values come from the E5 table and
//! the strict definitions, not from the implementation.
use atlas_kernel::example_test::*;

const OUTCOMES: [RunOutcome; 5] = [
    RunOutcome::Passed,
    RunOutcome::Failed,
    RunOutcome::NoResult,
    RunOutcome::PassAndError,
    RunOutcome::Unclear,
];

fn base(reports: &[TestReport]) -> KnownReport {
    KnownReport {
        ending: Ending::Exited(0),
        shows_outside: true,
        outside_failure_or_error: false,
        group_skipped: false,
        ran_alone: true,
        reports: reports.to_vec(),
    }
}

fn judge(report: KnownReport) -> RunResult {
    judge_run(&Report::Known(report))
}

fn run(outcome: RunOutcome, name_reported_more_than_once: bool) -> RunResult {
    RunResult {
        outcome,
        name_reported_more_than_once,
    }
}

/// Pass shows: an ordinary pass needs exit zero, visible outside results,
/// exactly one ordinary pass, no group skip and no other test in the run.
/// Planted fault: relaxing any single condition accepts a run that must not be
/// passed.
#[test]
fn an_ordinary_pass_requires_every_strict_condition() {
    assert_eq!(
        judge(base(&[TestReport::Passed])),
        run(RunOutcome::Passed, false)
    );
    for report in [
        KnownReport {
            ending: Ending::CutOff,
            ..base(&[TestReport::Passed])
        },
        KnownReport {
            ending: Ending::Unknown,
            ..base(&[TestReport::Passed])
        },
        KnownReport {
            shows_outside: false,
            ..base(&[TestReport::Passed])
        },
        KnownReport {
            group_skipped: true,
            ..base(&[TestReport::Passed])
        },
        KnownReport {
            ran_alone: false,
            ..base(&[TestReport::Passed])
        },
        KnownReport {
            reports: vec![TestReport::Passed, TestReport::Passed],
            ..base(&[])
        },
    ] {
        assert_eq!(
            judge(report.clone()).outcome,
            RunOutcome::Unclear,
            "{report:?}"
        );
    }
}

/// Pass shows: an ordinary pass with an outside failure or error is
/// pass-and-error even when cut off or unknown, and a nonzero exit with an
/// ordinary pass is pass-and-error even when outside results are not shown.
/// Planted fault: returning Passed or Unclear instead of PassAndError.
#[test]
fn an_ordinary_pass_with_outside_error_or_nonzero_exit_is_pass_and_error() {
    for report in [
        KnownReport {
            outside_failure_or_error: true,
            ..base(&[TestReport::Passed])
        },
        KnownReport {
            ending: Ending::CutOff,
            outside_failure_or_error: true,
            ..base(&[TestReport::Passed])
        },
        KnownReport {
            ending: Ending::Unknown,
            outside_failure_or_error: true,
            ..base(&[TestReport::Passed])
        },
        KnownReport {
            ending: Ending::Exited(1),
            ..base(&[TestReport::Passed])
        },
        KnownReport {
            ending: Ending::Exited(1),
            shows_outside: false,
            ..base(&[TestReport::Passed])
        },
    ] {
        assert_eq!(
            judge(report.clone()),
            run(RunOutcome::PassAndError, false),
            "{report:?}"
        );
    }
    assert_eq!(
        judge(KnownReport {
            outside_failure_or_error: true,
            ..base(&[TestReport::Passed, TestReport::Passed])
        }),
        run(RunOutcome::PassAndError, true)
    );
}

/// Pass shows: any Failed report decides Failed before endings, exit status,
/// outside results, group skip, solo status or ordinary passes, including a
/// failure followed by a repeated pass. Planted fault: checking PassAndError,
/// Passed or Unclear before Failed.
#[test]
fn a_failed_report_wins_over_every_other_condition() {
    let failed = base(&[TestReport::Failed]);
    assert_eq!(judge(failed.clone()), run(RunOutcome::Failed, false));
    for report in [
        KnownReport {
            ending: Ending::CutOff,
            ..failed.clone()
        },
        KnownReport {
            ending: Ending::Unknown,
            ..failed.clone()
        },
        KnownReport {
            ending: Ending::Exited(1),
            ..failed.clone()
        },
        KnownReport {
            outside_failure_or_error: true,
            ..failed.clone()
        },
        KnownReport {
            shows_outside: false,
            ..failed.clone()
        },
        KnownReport {
            group_skipped: true,
            ..failed.clone()
        },
        KnownReport {
            ran_alone: false,
            ..failed.clone()
        },
    ] {
        assert_eq!(
            judge(report.clone()),
            run(RunOutcome::Failed, false),
            "{report:?}"
        );
    }
    for reports in [
        vec![TestReport::Passed, TestReport::Failed],
        vec![TestReport::Failed, TestReport::Passed],
        vec![TestReport::Failed, TestReport::Passed, TestReport::Passed],
        vec![TestReport::Failed, TestReport::Failed],
    ] {
        let report = KnownReport {
            ending: Ending::Exited(1),
            outside_failure_or_error: true,
            ..base(&reports)
        };
        assert_eq!(
            judge(report.clone()),
            run(RunOutcome::Failed, true),
            "{report:?}"
        );
    }
}

/// Pass shows: ExpectedFailure is never Failed and never NoResult; it is
/// Unclear alone or beside an ordinary pass. Planted fault: counting an
/// expected failure as Failed or as no result.
#[test]
fn expected_failure_is_unclear_not_failed_or_no_result() {
    assert_eq!(
        judge(base(&[TestReport::ExpectedFailure])),
        run(RunOutcome::Unclear, false)
    );
    assert_eq!(
        judge(KnownReport {
            ending: Ending::Exited(1),
            ..base(&[TestReport::ExpectedFailure])
        }),
        run(RunOutcome::Unclear, false)
    );
    assert_eq!(
        judge(base(&[TestReport::Passed, TestReport::ExpectedFailure])),
        run(RunOutcome::Unclear, true)
    );
}

/// Pass shows: Skipped, Repeated, PassedAgainstExpectation and Unclear report
/// entries are Unclear, never Failed, Passed or NoResult, and Report::Unclear
/// is Unclear with the name not reported more than once. Planted fault:
/// treating any non-passing entry as Failed or folding an unknown report into a
/// result.
#[test]
fn non_passing_report_entries_and_unknown_reports_are_unclear() {
    for entry in [
        TestReport::Skipped,
        TestReport::Repeated,
        TestReport::PassedAgainstExpectation,
        TestReport::Unclear,
    ] {
        assert_eq!(
            judge(base(&[entry])),
            run(RunOutcome::Unclear, false),
            "{entry:?}"
        );
        assert_eq!(
            judge(base(&[TestReport::Passed, entry])),
            run(RunOutcome::Unclear, true),
            "passed plus {entry:?}"
        );
    }
    assert_eq!(judge_run(&Report::Unclear), run(RunOutcome::Unclear, false));
}

/// Pass shows: NoResult needs a self-ended run with an empty report list, solo
/// and without a skipped group, and accepts any exit status. Planted fault:
/// requiring exit zero, or allowing no result when cut off, unknown, skipped
/// by group or not alone.
#[test]
fn no_result_needs_a_self_ended_empty_solo_run_without_group_skip() {
    for code in [0, 1, 2, -1] {
        assert_eq!(
            judge(KnownReport {
                ending: Ending::Exited(code),
                ..base(&[])
            }),
            run(RunOutcome::NoResult, false),
            "exit {code}"
        );
    }
    for report in [
        KnownReport {
            ending: Ending::CutOff,
            ..base(&[])
        },
        KnownReport {
            ending: Ending::Unknown,
            ..base(&[])
        },
        KnownReport {
            group_skipped: true,
            ..base(&[])
        },
        KnownReport {
            ran_alone: false,
            ..base(&[])
        },
        KnownReport {
            ending: Ending::CutOff,
            group_skipped: true,
            ..base(&[])
        },
    ] {
        assert_eq!(
            judge(report.clone()),
            run(RunOutcome::Unclear, false),
            "{report:?}"
        );
    }
}

/// Pass shows: multiple ordinary passes without an outside error or nonzero
/// exit are Unclear, and the name is reported more than once. Planted fault:
/// accepting the run as Passed or clearing the repeated-name flag.
#[test]
fn multiple_ordinary_passes_are_unclear_and_flag_the_repeated_name() {
    assert_eq!(
        judge(base(&[TestReport::Passed, TestReport::Passed])),
        run(RunOutcome::Unclear, true)
    );
    assert_eq!(
        judge(base(&[
            TestReport::Passed,
            TestReport::Passed,
            TestReport::Passed
        ])),
        run(RunOutcome::Unclear, true)
    );
    assert_eq!(
        judge(KnownReport {
            ending: Ending::CutOff,
            ..base(&[TestReport::Passed, TestReport::Passed])
        }),
        run(RunOutcome::Unclear, true)
    );
}

/// E5 candidate rows 1-3. Pass shows: at least one Failed refuses, else at
/// least one PassAndError refuses, else two Passed accept. Planted fault:
/// dropping a refusal row or accepting only one pass.
#[test]
fn candidate_rows_refuse_failed_or_pass_and_error_and_accept_two_passes() {
    let passed = run(RunOutcome::Passed, false);
    let failed = run(RunOutcome::Failed, false);
    let pass_and_error = run(RunOutcome::PassAndError, false);
    let no_result = run(RunOutcome::NoResult, false);
    let unclear = run(RunOutcome::Unclear, false);

    for pair in [
        [&failed, &passed],
        [&passed, &failed],
        [&failed, &failed],
        [&failed, &no_result],
    ] {
        assert_eq!(judge_candidate(pair), Candidate::Refused, "{pair:?}");
    }
    for pair in [
        [&pass_and_error, &passed],
        [&passed, &pass_and_error],
        [&pass_and_error, &pass_and_error],
        [&pass_and_error, &unclear],
    ] {
        assert_eq!(judge_candidate(pair), Candidate::Refused, "{pair:?}");
    }
    assert_eq!(judge_candidate([&passed, &passed]), Candidate::Accepted);
    assert_eq!(
        judge_candidate([&passed, &no_result]),
        Candidate::Unverified
    );
    assert_eq!(judge_candidate([&unclear, &unclear]), Candidate::Unverified);
}

/// E5 candidate rows in order. Pass shows: Failed and PassAndError prevent
/// acceptance against a Passed run. Planted fault: checking acceptance before
/// refusal.
#[test]
fn candidate_row_order_refuses_before_accepting() {
    let passed = run(RunOutcome::Passed, false);
    for refusing in [
        run(RunOutcome::Failed, false),
        run(RunOutcome::PassAndError, false),
    ] {
        for pair in [[&refusing, &passed], [&passed, &refusing]] {
            assert_eq!(judge_candidate(pair), Candidate::Refused, "{pair:?}");
        }
    }
}

/// E5 original rows 4-8. Pass shows: repeated name is unverified, both Failed
/// refuses, both NoResult with T1 refuses, both Passed is not refused, and
/// anything else is unverified. Planted fault: any of those rows changes.
#[test]
fn original_rows_cover_flags_failed_no_result_and_passed() {
    let passed = run(RunOutcome::Passed, false);
    let failed = run(RunOutcome::Failed, false);
    let no_result = run(RunOutcome::NoResult, false);
    let pass_and_error = run(RunOutcome::PassAndError, false);
    let unclear = run(RunOutcome::Unclear, false);
    let repeated = run(RunOutcome::Failed, true);

    assert_eq!(
        judge_original([&repeated, &failed], false),
        Original::Unverified
    );
    assert_eq!(
        judge_original([&failed, &repeated], false),
        Original::Unverified
    );

    assert_eq!(judge_original([&failed, &failed], false), Original::Refused);
    assert_eq!(judge_original([&failed, &failed], true), Original::Refused);

    assert_eq!(
        judge_original([&no_result, &no_result], true),
        Original::Refused
    );
    assert_eq!(
        judge_original([&no_result, &no_result], false),
        Original::Unverified
    );

    assert_eq!(
        judge_original([&passed, &passed], false),
        Original::NotRefused
    );
    assert_eq!(
        judge_original([&passed, &passed], true),
        Original::NotRefused
    );

    for (pair, t1) in [
        ([&failed, &passed], false),
        ([&passed, &failed], true),
        ([&failed, &no_result], true),
        ([&no_result, &passed], true),
        ([&passed, &no_result], true),
        ([&pass_and_error, &passed], false),
        ([&passed, &pass_and_error], false),
        ([&pass_and_error, &pass_and_error], true),
        ([&unclear, &unclear], false),
        ([&unclear, &passed], true),
    ] {
        assert_eq!(
            judge_original(pair, t1),
            Original::Unverified,
            "{pair:?} t1={t1}"
        );
    }
}

/// E5 original row 4 is checked before rows 5-7. Pass shows: a repeated name
/// is unverified even when both runs would otherwise be Failed, NoResult with
/// T1, or Passed. Planted fault: checking both Failed, T1 or both Passed before
/// the repeated-name row.
#[test]
fn original_row_order_checks_repeated_name_before_failed_no_result_and_passed() {
    let failed = run(RunOutcome::Failed, true);
    let passed = run(RunOutcome::Passed, true);
    let no_result = run(RunOutcome::NoResult, true);
    assert_eq!(
        judge_original([&failed, &failed], true),
        Original::Unverified
    );
    assert_eq!(
        judge_original([&passed, &passed], false),
        Original::Unverified
    );
    assert_eq!(
        judge_original([&no_result, &no_result], true),
        Original::Unverified
    );
    let plain = run(RunOutcome::Passed, false);
    assert_eq!(
        judge_original([&plain, &passed], false),
        Original::Unverified
    );
    assert_eq!(
        judge_original([&passed, &plain], false),
        Original::Unverified
    );
}

/// E5 original row 6. Pass shows: the T1 existing-test flag changes only the
/// both-NoResult row. Planted fault: applying T1 to mixed runs, Failed, Passed
/// or NoResult without the flag.
#[test]
fn original_t1_flag_applies_only_to_two_no_results() {
    let passed = run(RunOutcome::Passed, false);
    let failed = run(RunOutcome::Failed, false);
    let no_result = run(RunOutcome::NoResult, false);
    let unclear = run(RunOutcome::Unclear, false);
    assert_eq!(
        judge_original([&no_result, &no_result], true),
        Original::Refused
    );
    assert_eq!(
        judge_original([&no_result, &no_result], false),
        Original::Unverified
    );
    for pair in [
        [&no_result, &passed],
        [&passed, &no_result],
        [&no_result, &failed],
        [&failed, &no_result],
        [&no_result, &unclear],
        [&unclear, &no_result],
    ] {
        assert_eq!(judge_original(pair, true), Original::Unverified, "{pair:?}");
    }
    assert_eq!(judge_original([&failed, &failed], true), Original::Refused);
    assert_eq!(
        judge_original([&passed, &passed], true),
        Original::NotRefused
    );
}

/// Pass shows: every one of the 25 ordered outcome pairs matches candidate
/// rows 1-3 in the order Failed, PassAndError, both Passed, else Unverified.
/// Planted fault: any outcome pair map change or wrong row precedence.
#[test]
fn candidate_exhaustive_outcome_pairs_follow_rows_in_order() {
    for first in OUTCOMES {
        for second in OUTCOMES {
            let expected = match (first, second) {
                (RunOutcome::Failed, _) | (_, RunOutcome::Failed) => Candidate::Refused,
                (RunOutcome::PassAndError, _) | (_, RunOutcome::PassAndError) => Candidate::Refused,
                (RunOutcome::Passed, RunOutcome::Passed) => Candidate::Accepted,
                _ => Candidate::Unverified,
            };
            let pair = [run(first, false), run(second, false)];
            assert_eq!(
                judge_candidate([&pair[0], &pair[1]]),
                expected,
                "({first:?}, {second:?})"
            );
        }
    }
}

/// Pass shows: every one of the 25 outcome pairs, both T1 values and the
/// repeated-name flag on either run matches original rows 4-8 in order.
/// Planted fault: any original row change, missing T1 row, or flag not taking
/// precedence.
#[test]
fn original_exhaustive_outcome_pairs_t1_and_repeat_flags_follow_rows_in_order() {
    for first in OUTCOMES {
        for second in OUTCOMES {
            for t1 in [false, true] {
                for first_flag in [false, true] {
                    for second_flag in [false, true] {
                        let expected = if first_flag || second_flag {
                            Original::Unverified
                        } else {
                            match (first, second) {
                                (RunOutcome::Failed, RunOutcome::Failed) => Original::Refused,
                                (RunOutcome::NoResult, RunOutcome::NoResult) if t1 => {
                                    Original::Refused
                                }
                                (RunOutcome::Passed, RunOutcome::Passed) => Original::NotRefused,
                                _ => Original::Unverified,
                            }
                        };
                        let pair = [run(first, first_flag), run(second, second_flag)];
                        assert_eq!(
                            judge_original([&pair[0], &pair[1]], t1),
                            expected,
                            "({first:?}, {second:?}) t1={t1} flags=({first_flag}, {second_flag})"
                        );
                    }
                }
            }
        }
    }
}
