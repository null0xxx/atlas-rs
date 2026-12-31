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
    /// The run ended without a failure in its list, and the list is incomplete.
    IncompleteList,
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
            Stop::IncompleteList => write!(f, "ended with an incomplete list of its tests"),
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
    /// and none failed, unless its list is incomplete.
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
            Attempt::Named(list) => {
                let failed = list.tests.iter().any(|t| t.outcome == Outcome::Failed);
                if !list.complete && !failed {
                    return Some(Stop::IncompleteList);
                }
                (
                    list.tests.iter().any(|t| t.outcome == Outcome::Passed),
                    failed,
                )
            }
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

/// The tests that a named run lists.
fn listed(list: &TestList) -> BTreeSet<&Identity> {
    list.tests.iter().map(|test| &test.identity).collect()
}

/// Whether the failed tests of a named run can be counted: the list is
/// complete and names no test twice. Two tests can share one name, and an
/// incomplete list can lack any number of failures.
fn countable(list: &TestList) -> bool {
    list.complete && listed(list).len() == list.tests.len()
}

/// How many tests failed at least in a run that reached its end: the failed
/// names, or the number that the run printed.
fn at_least(attempt: &Attempt) -> u64 {
    match attempt {
        Attempt::Named(list) => failed(list).len() as u64,
        Attempt::Totals { failed, .. } => *failed,
        Attempt::Time { .. } | Attempt::Memory { .. } => 0,
    }
}

/// How many tests failed, if the run says so. None for a list that cannot be
/// counted and for an attempt that did not reach its end.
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
    /// was red. `unstable` lists the tests that failed in one of the two and
    /// are named without a failure in the other; they count as red.
    Named {
        runs: Vec<&'a TestList>,
        unstable: Vec<Identity>,
    },
    /// Every run reached its end, and one of them printed only totals, so the
    /// suite is compared by numbers (T3). `red` is how many tests count as
    /// red: the larger number of the runs, None if one of them is a list that
    /// is incomplete or names a test twice. `some` says that one run did name
    /// its tests.
    Totals { red: Option<u64>, some: bool },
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
    /// A list of the original is incomplete or names a test twice, or the two
    /// runs do not name the same tests. T4 calls such an original missing.
    Lists,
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
            OutOfReach::Lists => write!(
                f,
                "the lists of the tests of the original are incomplete, name a test twice or differ"
            ),
        }
    }
}

impl<'a> Original<'a> {
    /// Whether the approval must say that Ready is out of reach because of the
    /// runs of the suite on the original, and why. What an original without a
    /// passing test means is not decided here but by T9.
    pub fn out_of_reach(&self) -> Option<OutOfReach> {
        match self {
            Original::Named { runs, .. } => {
                let whole = runs
                    .iter()
                    .all(|run| countable(run) && listed(run) == listed(runs[0]));
                (!whole).then_some(OutOfReach::Lists)
            }
            Original::Totals { some, .. } => Some(OutOfReach::Totals { some: *some }),
            Original::Missing { check, stop, .. } => Some(OutOfReach::Stopped {
                check: *check,
                stop: *stop,
            }),
        }
    }

    /// The runs of the original that T4 gets together with the names of the
    /// candidate. For a missing original this is nothing or the red first run.
    /// For both T4 calls the evidence missing and still reports the faults
    /// that it can see. From a missing original a run without a failure is
    /// never handed over, because T4 would take it for a green original.
    pub fn runs(&self) -> Vec<&'a TestList> {
        match self {
            Original::Named { runs, .. } => runs.clone(),
            Original::Totals { .. } => Vec::new(),
            Original::Missing { first, .. } => first.iter().copied().collect(),
        }
    }

    /// How many tests count as red on the original, if that can be said.
    fn red(&self) -> Option<u64> {
        match self {
            Original::Named { runs, .. } => runs.iter().all(|run| countable(run)).then(|| {
                // Unstable tests count as red: every test that failed in a run.
                let names: BTreeSet<&Identity> = runs.iter().flat_map(|run| failed(run)).collect();
                names.len() as u64
            }),
            Original::Totals { red, .. } => *red,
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
    if at_least(first) == 0 {
        return OriginalStep::Settled(match first {
            Attempt::Named(list) => Original::Named {
                runs: vec![list],
                unstable: Vec::new(),
            },
            _ => Original::Totals {
                red: Some(0),
                some: false,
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
        (Attempt::Named(one), Attempt::Named(two)) => {
            let calm = |list: &'a TestList| -> BTreeSet<&'a Identity> {
                listed(list).difference(&failed(list)).copied().collect()
            };
            let mut unstable: Vec<Identity> = failed(one)
                .intersection(&calm(two))
                .chain(failed(two).intersection(&calm(one)))
                .map(|identity| (*identity).clone())
                .collect();
            unstable.sort();
            Original::Named {
                runs: vec![one, two],
                unstable,
            }
        }
        _ => Original::Totals {
            red: at_most(first)
                .zip(at_most(second))
                .map(|(one, two)| one.max(two)),
            some: named(first).or(named(second)).is_some(),
        },
    })
}

/// What a count of failures shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    /// More failures than on the original: a fault. `original` is how many
    /// tests count as red there, `candidate` how many failed at least.
    Fault { original: u64, candidate: u64 },
    /// The same number or fewer: nothing is shown, and it is never a pass.
    Unverified,
}

/// Why the failures of the original cannot be counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    Stopped {
        check: Check,
        stop: Stop,
    },
    /// A list of the original is incomplete or names a test twice.
    NotCountable,
}

/// What the suite on the candidate counts as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Candidate<'a> {
    /// The suite needs an attempt on the candidate.
    Run,
    /// No attempt reached its end and none is left.
    Missing(Stop),
    /// The suite ran to its end.
    Finished {
        /// The list of the candidate if T4 decides the fate of every test,
        /// from [`Original::runs`] and this list. None if either side printed
        /// only totals: then there is never a pass (T3).
        names: Option<&'a TestList>,
        /// What the numbers show (T3), or why the original has no number.
        /// A fault here is a fault whatever T4 says.
        count: Result<Count, Gap>,
    },
}

/// T2 and T3 for the candidate, against a settled original.
pub fn candidate<'a>(original: &Original<'_>, attempts: &'a [Attempt]) -> Candidate<'a> {
    let run = match settle(attempts) {
        Step::Run => return Candidate::Run,
        Step::Missing(stop) => return Candidate::Missing(stop),
        Step::Finished(run) => run,
    };
    let names = match (run, original) {
        (_, Original::Totals { .. }) | (Attempt::Totals { .. }, _) => None,
        (Attempt::Named(list), _) => Some(list),
        _ => None,
    };
    let count = match (original.red(), original) {
        (Some(before), _) => Ok(match at_least(run) {
            after if after > before => Count::Fault {
                original: before,
                candidate: after,
            },
            _ => Count::Unverified,
        }),
        (None, Original::Missing { check, stop, .. }) => Err(Gap::Stopped {
            check: *check,
            stop: *stop,
        }),
        (None, _) => Err(Gap::NotCountable),
    };
    Candidate::Finished { names, count }
}
