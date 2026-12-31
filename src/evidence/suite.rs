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
}

/// The tests that failed in a named run.
fn failed(list: &TestList) -> BTreeSet<&Identity> {
    list.tests
        .iter()
        .filter(|test| test.outcome == Outcome::Failed)
        .map(|test| &test.identity)
        .collect()
}

/// Whether the failures of a named run can be counted: the list is complete and
/// names no test twice. Otherwise the number of failed entries is neither the
/// number of failed tests nor a limit for it.
fn countable(list: &TestList) -> bool {
    let names: BTreeSet<&Identity> = list.tests.iter().map(|test| &test.identity).collect();
    list.complete && names.len() == list.tests.len()
}

/// How many tests failed at least in a run that reached its end. For a list
/// that is incomplete or names a test twice this is a lower limit.
fn failures(attempt: &Attempt) -> u64 {
    match attempt {
        Attempt::Named(list) => failed(list).len() as u64,
        Attempt::Totals { failed, .. } => *failed,
        Attempt::Time { .. } | Attempt::Memory { .. } => 0,
    }
}

/// How many tests failed at most, if that is known.
fn at_most(attempt: &Attempt) -> Option<u64> {
    match attempt {
        Attempt::Named(list) => countable(list).then(|| failed(list).len() as u64),
        Attempt::Totals { failed, .. } => Some(*failed),
        Attempt::Time { .. } | Attempt::Memory { .. } => None,
    }
}

/// One of the two checks that run the suite on the original (T1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    Suite,
    /// The second and separate check "stability of the original".
    Stability,
}

/// What the suite on the original counts as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Original<'a> {
    /// Every run named its tests. `runs` holds one run, or two if the first
    /// was red. `unstable` lists the tests that failed in only one of the two;
    /// they count as red.
    Named {
        runs: Vec<&'a TestList>,
        unstable: Vec<Identity>,
    },
    /// Every run reached its end, and one of them printed only totals.
    /// `at_most` is the largest number of tests that can be red on the
    /// original, None if a named run cannot be counted. `first` is the first
    /// run if it named its tests.
    Totals {
        at_most: Option<u64>,
        first: Option<&'a TestList>,
    },
    /// The suite, or its stability run, is missing. `first` is the red first
    /// run if only the stability run is missing and the first named its tests.
    Missing {
        check: Check,
        stop: Stop,
        first: Option<&'a TestList>,
    },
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
    Stopped { check: Check, stop: Stop },
    /// Without names there is never a pass (T3). `some` says that one run did
    /// name its tests.
    Totals { some: bool },
}

impl fmt::Display for OutOfReach {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Ready is out of reach: ")?;
        match self {
            OutOfReach::Stopped {
                check: Check::Suite,
                stop,
            } => write!(f, "the tests of the original were {stop}"),
            OutOfReach::Stopped {
                check: Check::Stability,
                stop,
            } => write!(f, "the second run of the tests of the original was {stop}"),
            OutOfReach::Totals { some: false } => {
                write!(f, "the tests print only totals and name no test")
            }
            OutOfReach::Totals { some: true } => {
                write!(f, "not every run of the tests named its tests")
            }
        }
    }
}

impl<'a> Original<'a> {
    /// Whether the approval must say that Ready is out of reach, and why.
    pub fn out_of_reach(&self) -> Option<OutOfReach> {
        match *self {
            Original::Named { .. } => None,
            Original::Totals { first, .. } => Some(OutOfReach::Totals {
                some: first.is_some(),
            }),
            Original::Missing { check, stop, .. } => Some(OutOfReach::Stopped { check, stop }),
        }
    }

    /// The runs of the original that T4 gets together with a named run of the
    /// candidate. If the original is not `Named`, this is nothing or one red
    /// run, and for both T4 reports the faults it can see and calls the
    /// evidence missing. A lone run without a failure is never among them,
    /// because T4 would take it for a green original.
    pub fn runs(&self) -> Vec<&'a TestList> {
        match self {
            Original::Named { runs, .. } => runs.clone(),
            Original::Totals { first, .. } | Original::Missing { first, .. } => {
                first.iter().copied().collect()
            }
        }
    }

    /// The largest number of tests that can be red on the original, if known.
    fn at_most(&self) -> Option<u64> {
        match self {
            Original::Named { runs, .. } => runs.iter().all(|run| countable(run)).then(|| {
                let red: BTreeSet<&Identity> = runs.iter().flat_map(|run| failed(run)).collect();
                red.len() as u64
            }),
            Original::Totals { at_most, .. } => *at_most,
            Original::Missing { .. } => None,
        }
    }
}

/// T1: a suite without a failure runs once on the original. If anything fails,
/// the separate check "stability of the original" runs it once more. It removes
/// no failure of the first run. Each of the two checks has its own attempts
/// under T2.
pub fn original<'a>(suite: &'a [Attempt], stability: &'a [Attempt]) -> OriginalStep<'a> {
    let named = |attempt: &'a Attempt| match attempt {
        Attempt::Named(list) => Some(list),
        _ => None,
    };
    let first = match settle(suite) {
        Step::Run => return OriginalStep::RunSuite,
        Step::Missing(stop) => {
            return OriginalStep::Settled(Original::Missing {
                check: Check::Suite,
                stop,
                first: None,
            });
        }
        Step::Finished(first) => first,
    };
    if failures(first) == 0 {
        return OriginalStep::Settled(match first {
            Attempt::Named(list) => Original::Named {
                runs: vec![list],
                unstable: Vec::new(),
            },
            _ => Original::Totals {
                at_most: Some(0),
                first: None,
            },
        });
    }
    let second = match settle(stability) {
        Step::Run => return OriginalStep::RunStability,
        Step::Missing(stop) => {
            return OriginalStep::Settled(Original::Missing {
                check: Check::Stability,
                stop,
                first: named(first),
            });
        }
        Step::Finished(second) => second,
    };
    OriginalStep::Settled(match (first, second) {
        (Attempt::Named(one), Attempt::Named(two)) => Original::Named {
            runs: vec![one, two],
            unstable: failed(one)
                .symmetric_difference(&failed(two))
                .map(|identity| (*identity).clone())
                .collect(),
        },
        // Which tests failed is not known for both runs, so the two runs may
        // have failed in different tests: at most the sum is red.
        _ => Original::Totals {
            at_most: at_most(first)
                .zip(at_most(second))
                .map(|(one, two)| one.saturating_add(two)),
            first: named(first),
        },
    })
}

/// What a count of failures shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    /// More failures than the original can have had: measured, therefore a
    /// fault. `original` is the most the original can have had, `candidate`
    /// the least the candidate has.
    Fault { original: u64, candidate: u64 },
    /// Not more for certain: nothing is shown, and it is never a pass.
    Unverified,
}

/// Why nothing of the original can be compared with a count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    Stopped {
        check: Check,
        stop: Stop,
    },
    /// A list of the original is incomplete or names a test twice.
    NotCountable,
}

/// Which side made the suite missing, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    Candidate(Stop),
    Original(Gap),
}

/// What the suite on the candidate counts as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Candidate<'a> {
    /// The suite needs an attempt on the candidate.
    Run,
    /// The candidate named its tests. T4 decides the fate of every test from
    /// [`Original::runs`] and this list.
    Named(&'a TestList),
    /// Only numbers can be compared (T3).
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
    // Names of the candidate are compared by T4 unless the original began with
    // totals. T4 itself calls the evidence missing where the original is not
    // whole, and still reports each fault that it can see.
    let totals_first = matches!(original, Original::Totals { first: None, .. });
    if let (Attempt::Named(list), false) = (run, totals_first) {
        return Candidate::Named(list);
    }
    let Some(before) = original.at_most() else {
        return Candidate::Missing(Missing::Original(match *original {
            Original::Missing { check, stop, .. } => Gap::Stopped { check, stop },
            _ => Gap::NotCountable,
        }));
    };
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
