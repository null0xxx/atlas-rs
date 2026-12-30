//! The conductor's rules for one sealed candidate: which required checks have
//! ended, and the verdict of rule 12. They stand beside the reducer of the old
//! driver and share nothing with it but [`Id`].
//!
//! The caller is trusted, as LAW.md says of the old reducer. It names the
//! checks, keeps one [`Judgement`] for each sealed candidate, records every
//! event before it acts on it, and reports what changes no verdict, such as
//! smaller findings and damaged replies. A High or Critical finding in a
//! complete reply is [`Outcome::Failed`]. One that can still be read in a
//! damaged reply is [`Event::Fault`] and then [`Outcome::Inconclusive`], because
//! the check itself is not complete.
//!
//! Architecture, version 2: rules 10, 12, 19 and 20. Milestone 1: V1, V4, L5.
use crate::Id;
use std::collections::{BTreeMap, btree_map::Entry};

/// The name of one piece of evidence, as the person reads it in the report.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Check(pub String);

/// A later verdict is a worse one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Ready,
    Unverified,
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Outcome {
    Passed,
    Failed,
    /// No conclusive result: cut off, damaged or unusable. If no attempt is
    /// left, this gives the check up. While the contract still allows another
    /// attempt, a reply that is only late is not reported yet, because it still
    /// counts when it arrives. The end of the last one is reported.
    ///
    /// Only the attempts of each check are counted here. If a number shared by
    /// several checks is used up, the caller gives up every open check without a
    /// running attempt in the same record, decision L5, with [`Event::Unproved`].
    ///
    /// After a pass of the same attempt it changes nothing, because a check
    /// ends once, rule 20. The caller still reports that a damaged reply exists,
    /// decision V5. To withdraw a pass, use [`Event::Unproved`].
    Inconclusive,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// An attempt is about to start. While another one still runs, this one
    /// replaces it: from now on only the new attempt can fulfil the check.
    Begin { check: Check, attempt: Id },
    /// The result of an attempt, in time or late.
    Report { attempt: Id, outcome: Outcome },
    /// A fault known without an attempt of this judgement, for example from a
    /// damaged reply or from another run on the same project state.
    Fault { check: Check },
    /// An open check is given up, or new information shows that the pass of an
    /// ended one proves nothing.
    Unproved { check: Check },
    /// The work ends here. Every open check is given up.
    End,
}

/// A refused event changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NothingRequired,
    RequiredTwice,
    NoIdentity,
    KnownAttempt,
    UnknownAttempt,
    NotRequired,
    Ended,
    NoAttemptLeft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Progress {
    Open,
    Done,
    Missing,
}

/// A fault is kept apart from the progress, so that neither can hide the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Duty {
    progress: Progress,
    fault: bool,
    attempts_left: u8,
    /// The only attempt that can still fulfil an open check.
    latest: Option<Id>,
}
impl Duty {
    fn is_open(&self) -> bool {
        self.progress == Progress::Open
    }
}

/// Everything known about the required checks of one sealed candidate.
///
/// A verdict never improves, because no transition undoes its causes: a fault
/// is never cleared, a missing check stays missing, and an ended check never
/// opens again.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Judgement {
    duties: BTreeMap<Check, Duty>,
    attempts: BTreeMap<Id, Check>,
}
impl Judgement {
    /// Takes every required check with its largest number of attempts. Zero
    /// means that no attempt is allowed, so the check is missing from the start.
    pub fn new(required: impl IntoIterator<Item = (Check, u8)>) -> Result<Self, Refusal> {
        let mut duties = BTreeMap::new();
        for (check, attempts_left) in required {
            let Entry::Vacant(place) = duties.entry(check) else {
                return Err(Refusal::RequiredTwice);
            };
            place.insert(Duty {
                progress: if attempts_left == 0 {
                    Progress::Missing
                } else {
                    Progress::Open
                },
                fault: false,
                attempts_left,
                latest: None,
            });
        }
        if duties.is_empty() {
            return Err(Refusal::NothingRequired);
        }
        Ok(Self {
            duties,
            attempts: BTreeMap::new(),
        })
    }

    pub fn apply(&mut self, event: &Event) -> Result<(), Refusal> {
        match event {
            Event::Begin { check, attempt } => self.begin(check, *attempt)?,
            Event::Report { attempt, outcome } => self.report(*attempt, *outcome)?,
            Event::Fault { check } => self.duty_or_new(check).fault = true,
            Event::Unproved { check } => self.duty_or_new(check).progress = Progress::Missing,
            Event::End => {
                for duty in self.duties.values_mut().filter(|d| d.is_open()) {
                    duty.progress = Progress::Missing
                }
            }
        }
        Ok(())
    }

    fn begin(&mut self, check: &Check, attempt: Id) -> Result<(), Refusal> {
        if !attempt.valid() {
            return Err(Refusal::NoIdentity);
        }
        if self.attempts.contains_key(&attempt) {
            return Err(Refusal::KnownAttempt);
        }
        let duty = self.duties.get_mut(check).ok_or(Refusal::NotRequired)?;
        if !duty.is_open() {
            return Err(Refusal::Ended);
        }
        duty.attempts_left = duty
            .attempts_left
            .checked_sub(1)
            .ok_or(Refusal::NoAttemptLeft)?;
        duty.latest = Some(attempt);
        self.attempts.insert(attempt, check.clone());
        Ok(())
    }

    /// A failure counts from every attempt, whenever it arrives. Anything else
    /// counts only from the latest attempt of a check that is still open.
    fn report(&mut self, attempt: Id, outcome: Outcome) -> Result<(), Refusal> {
        let duty = self
            .attempts
            .get(&attempt)
            .and_then(|check| self.duties.get_mut(check))
            .ok_or(Refusal::UnknownAttempt)?;
        duty.fault |= outcome == Outcome::Failed;
        if duty.is_open() && duty.latest == Some(attempt) {
            duty.progress = match outcome {
                Outcome::Passed | Outcome::Failed => Progress::Done,
                Outcome::Inconclusive if duty.attempts_left > 0 => Progress::Open,
                Outcome::Inconclusive => Progress::Missing,
            }
        }
        Ok(())
    }

    /// Adverse information may concern something that nobody required before,
    /// such as a new command that no criterion covers. It is never refused.
    fn duty_or_new(&mut self, check: &Check) -> &mut Duty {
        self.duties.entry(check.clone()).or_insert(Duty {
            progress: Progress::Done,
            fault: false,
            attempts_left: 0,
            latest: None,
        })
    }

    /// Checks that have not ended. A verdict waits for all of them.
    pub fn open(&self) -> impl Iterator<Item = &Check> {
        self.named(Duty::is_open)
    }
    pub fn faults(&self) -> impl Iterator<Item = &Check> {
        self.named(|d| d.fault)
    }
    /// Checks that ended without the evidence they owe. One of them can also
    /// have a fault, for example a given-up review with a late finding.
    pub fn missing(&self) -> impl Iterator<Item = &Check> {
        self.named(|d| d.progress == Progress::Missing)
    }
    fn named(&self, which: impl Fn(&Duty) -> bool) -> impl Iterator<Item = &Check> {
        self.duties
            .iter()
            .filter_map(move |(check, duty)| which(duty).then_some(check))
    }

    /// Rule 12. `None` as long as a required check is open, rule 20.
    pub fn verdict(&self) -> Option<Verdict> {
        if self.open().next().is_some() {
            None
        } else if self.faults().next().is_some() {
            Some(Verdict::Blocked)
        } else if self.missing().next().is_some() {
            Some(Verdict::Unverified)
        } else {
            Some(Verdict::Ready)
        }
    }
}
