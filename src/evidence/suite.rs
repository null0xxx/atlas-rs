//! Decisions T1 to T3: what the recorded attempts to run the owner's suite mean.
//!
//! This is pure code over recorded attempts, not connected to a runner. It says
//! whether another attempt runs, whether the stability run of the original is
//! due, what the suite counts as, and why a run of the tests was stopped. The
//! fate of each named test is decided by [`super::old_tests`] (T4).
//!
//! One principle holds throughout: what was measured as broken is a fault, and
//! what could not be measured is missing. Nothing here turns either into a pass.
use super::old_tests::{Identity, Outcome, TestList};
use std::collections::BTreeSet;
use std::fmt;

/// How one attempt to run the suite ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Attempt {
    /// The suite ran to its end and named its tests.
    Named(TestList),
    /// The suite ran to its end and printed only how many tests passed and failed.
    Totals { passed: u64, failed: u64 },
    /// The attempt was cut off at its time limit.
    Time { limit_seconds: u64 },
    /// The attempt was stopped at its memory limit. `certain` is false when the
    /// computer could not confirm that the limit was the cause.
    Memory { limit_mib: u64, certain: bool },
}

/// Why a run of the tests was stopped or is red, as the person reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Memory {
        limit_mib: u64,
        certain: bool,
    },
    Time {
        limit_seconds: u64,
    },
    /// The run ended, and no test passed or failed.
    NoTestPassed,
    /// The run ended with failed tests.
    Failure,
}

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Stop::Memory {
                limit_mib,
                certain: true,
            } => write!(f, "stopped at the memory limit of {limit_mib} MiB"),
            Stop::Memory {
                limit_mib,
                certain: false,
            } => write!(
                f,
                "probably stopped at the memory limit of {limit_mib} MiB, which could not be confirmed"
            ),
            Stop::Time { limit_seconds } => {
                write!(f, "cut off at the time limit of {limit_seconds} seconds")
            }
            Stop::NoTestPassed => write!(f, "ended without a test that passed"),
            Stop::Failure => write!(f, "ended with failed tests"),
        }
    }
}

/// What the record of one check's attempts decides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step<'a> {
    /// Another attempt runs.
    Run,
    /// This attempt ran to its end and counts.
    Finished(&'a Attempt),
    /// No attempt ran to its end and none is left: the suite is missing.
    Missing(Stop),
}

/// T2: an attempt cut off by time is repeated once, one stopped by memory is
/// not, and after that the suite is missing. The order in the record decides,
/// so nothing that follows a settled suite counts.
pub fn settle(attempts: &[Attempt]) -> Step<'_> {
    let mut repeated = false;
    for attempt in attempts {
        match *attempt {
            Attempt::Time { .. } if !repeated => repeated = true,
            Attempt::Time { limit_seconds } => return Step::Missing(Stop::Time { limit_seconds }),
            Attempt::Memory { limit_mib, certain } => {
                return Step::Missing(Stop::Memory { limit_mib, certain });
            }
            Attempt::Named(_) | Attempt::Totals { .. } => return Step::Finished(attempt),
        }
    }
    Step::Run
}

impl Attempt {
    /// Why this run was stopped or is red. None for a run in which a test passed
    /// and none failed.
    pub fn stop(&self) -> Option<Stop> {
        let (passed, failed) = match self {
            Attempt::Time { limit_seconds } => {
                return Some(Stop::Time {
                    limit_seconds: *limit_seconds,
                });
            }
            Attempt::Memory { limit_mib, certain } => {
                return Some(Stop::Memory {
                    limit_mib: *limit_mib,
                    certain: *certain,
                });
            }
            Attempt::Totals { passed, failed } => (*passed > 0, *failed > 0),
            Attempt::Named(list) => (
                list.tests.iter().any(|t| t.outcome == Outcome::Passed),
                list.tests.iter().any(|t| t.outcome == Outcome::Failed),
            ),
        };
        match (passed, failed) {
            (_, true) => Some(Stop::Failure),
            (false, false) => Some(Stop::NoTestPassed),
            (true, false) => None,
        }
    }

    /// The tests that failed in a named run.
    fn failed(list: &TestList) -> BTreeSet<&Identity> {
        list.tests
            .iter()
            .filter(|test| test.outcome == Outcome::Failed)
            .map(|test| &test.identity)
            .collect()
    }
}

/// What the suite on the original counts as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Original<'a> {
    /// Every run named its tests. `runs` holds one run, or two if the first was
    /// red, and goes on to T4. `unstable` lists the tests that failed in only
    /// one of the two; they count as red.
    Named {
        runs: Vec<&'a TestList>,
        unstable: Vec<Identity>,
    },
    /// A run printed only totals. `failed` is the larger number of the runs.
    Totals { failed: u64 },
    /// The suite, or its stability run, is missing.
    Missing(Stop),
}

/// What the records of the original decide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OriginalStep<'a> {
    /// The suite needs an attempt.
    RunSuite,
    /// The check "stability of the original" needs an attempt.
    RunStability,
    Settled(Original<'a>),
}

/// Why the approval says that Ready is out of reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutOfReach {
    /// The suite is missing already on the original (T2).
    Stopped(Stop),
    /// Without names there is never a pass (T3).
    OnlyTotals,
}

impl fmt::Display for OutOfReach {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OutOfReach::Stopped(stop) => write!(
                f,
                "Ready is out of reach: the tests of the original were {stop}"
            ),
            OutOfReach::OnlyTotals => write!(
                f,
                "Ready is out of reach: the tests print only totals and name no test"
            ),
        }
    }
}

impl Original<'_> {
    /// Whether the approval must say that Ready is out of reach, and why.
    pub fn out_of_reach(&self) -> Option<OutOfReach> {
        match self {
            Original::Named { .. } => None,
            Original::Totals { .. } => Some(OutOfReach::OnlyTotals),
            Original::Missing(stop) => Some(OutOfReach::Stopped(*stop)),
        }
    }

    /// How many tests count as red on the original. None if it is missing.
    fn failures(&self) -> Option<u64> {
        match self {
            Original::Named { runs, .. } => {
                let red: BTreeSet<&Identity> =
                    runs.iter().flat_map(|run| Attempt::failed(run)).collect();
                Some(red.len() as u64)
            }
            Original::Totals { failed } => Some(*failed),
            Original::Missing(_) => None,
        }
    }
}

/// How many tests failed in a run that reached its end.
fn failures(attempt: &Attempt) -> u64 {
    match attempt {
        Attempt::Named(list) => Attempt::failed(list).len() as u64,
        Attempt::Totals { failed, .. } => *failed,
        Attempt::Time { .. } | Attempt::Memory { .. } => 0,
    }
}

/// T1: a green suite runs once on the original. If anything fails, the separate
/// check "stability of the original" runs it once more. It removes no failure
/// of the first run. Each of the two checks has its own attempts under T2.
pub fn original<'a>(suite: &'a [Attempt], stability: &'a [Attempt]) -> OriginalStep<'a> {
    let first = match settle(suite) {
        Step::Run => return OriginalStep::RunSuite,
        Step::Missing(stop) => return OriginalStep::Settled(Original::Missing(stop)),
        Step::Finished(first) => first,
    };
    if failures(first) == 0 {
        return OriginalStep::Settled(match first {
            Attempt::Named(list) => Original::Named {
                runs: vec![list],
                unstable: Vec::new(),
            },
            _ => Original::Totals { failed: 0 },
        });
    }
    let second = match settle(stability) {
        Step::Run => return OriginalStep::RunStability,
        Step::Missing(stop) => return OriginalStep::Settled(Original::Missing(stop)),
        Step::Finished(second) => second,
    };
    OriginalStep::Settled(match (first, second) {
        (Attempt::Named(one), Attempt::Named(two)) => {
            let (red_one, red_two) = (Attempt::failed(one), Attempt::failed(two));
            let listed = |list: &'a TestList| -> BTreeSet<&'a Identity> {
                list.tests.iter().map(|test| &test.identity).collect()
            };
            let (in_one, in_two) = (listed(one), listed(two));
            let unstable = red_one
                .symmetric_difference(&red_two)
                .filter(|identity| in_one.contains(*identity) && in_two.contains(*identity))
                .map(|identity| (*identity).clone())
                .collect();
            Original::Named {
                runs: vec![one, two],
                unstable,
            }
        }
        // Without names in both runs nothing can be compared by name.
        _ => Original::Totals {
            failed: failures(first).max(failures(second)),
        },
    })
}

/// What a count of failures shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    /// More failures than on the original: measured, therefore a fault.
    Fault { original: u64, candidate: u64 },
    /// The same number or fewer: nothing is shown, and it is never a pass.
    Unverified,
}

/// Which side made the suite missing, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    Candidate(Stop),
    Original(Stop),
}

/// What the suite on the candidate counts as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Candidate<'a> {
    /// The suite needs an attempt on the candidate.
    Run,
    /// The candidate named its tests and the original did, or the original is
    /// missing. T4 decides the fate of every test and reports a lost original.
    Named(&'a TestList),
    /// One side printed only totals (T3).
    Counted(Count),
    Missing(Missing),
}

/// T2 and T3 for the candidate, against a settled original.
pub fn candidate<'a>(original: &Original<'_>, attempts: &'a [Attempt]) -> Candidate<'a> {
    let run = match settle(attempts) {
        Step::Run => return Candidate::Run,
        Step::Missing(stop) => return Candidate::Missing(Missing::Candidate(stop)),
        Step::Finished(run) => run,
    };
    match (original, run) {
        (Original::Named { .. } | Original::Missing(_), Attempt::Named(list)) => {
            Candidate::Named(list)
        }
        (Original::Missing(stop), _) => Candidate::Missing(Missing::Original(*stop)),
        _ => {
            let before = original.failures().unwrap_or(0);
            let after = failures(run);
            Candidate::Counted(if after > before {
                Count::Fault {
                    original: before,
                    candidate: after,
                }
            } else {
                Count::Unverified
            })
        }
    }
}
