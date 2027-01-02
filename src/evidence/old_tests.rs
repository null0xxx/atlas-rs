//! Decision T4: identity and fate of every old test.
//!
//! This is pure code over recorded lists of test results, not connected to a
//! runner. A test identity is its file, its name and its ordered parameter
//! list, so both unittest names (`module.Class.method`) and pytest parameter
//! sets are represented without parsing a framework's output. Parameter order
//! and repetitions are preserved.
//!
//! Only recorded outcomes are compared. Approved-replacement outcomes are
//! decided here through [`Context::approved_replacements`]; whether a test's
//! text or a shared fixture changed belongs to T5 and T6 and stays outside.
use std::collections::{BTreeMap, BTreeSet};

/// The identity of a test: its file, its name and its ordered parameters.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Identity {
    pub file: String,
    pub name: String,
    pub parameters: Vec<String>,
}

impl Identity {
    pub fn new(file: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            name: name.into(),
            parameters: Vec::new(),
        }
    }

    pub fn with_parameters<I, S>(mut self, parameters: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.parameters = parameters.into_iter().map(Into::into).collect();
        self
    }
}

/// What one recorded suite run reported for a test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    Failed,
    Skipped,
    ExpectedFailure,
}

/// One test identity and the outcome reported in one suite run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedTest {
    pub identity: Identity,
    pub outcome: Outcome,
}

impl RecordedTest {
    pub fn new(identity: Identity, outcome: Outcome) -> Self {
        Self { identity, outcome }
    }
}

/// A recorded suite run. `complete` is false when the list was incomplete.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestList {
    pub complete: bool,
    pub tests: Vec<RecordedTest>,
}

impl TestList {
    pub fn complete(tests: impl IntoIterator<Item = RecordedTest>) -> Self {
        Self {
            complete: true,
            tests: tests.into_iter().collect(),
        }
    }

    pub fn incomplete(tests: impl IntoIterator<Item = RecordedTest>) -> Self {
        Self {
            complete: false,
            tests: tests.into_iter().collect(),
        }
    }
}

/// Facts outside the recorded lists that T4 needs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Context {
    /// Tests the request asks to repair; a red test that stays red is a fault
    /// for these identities and missing otherwise.
    pub repair_requested: BTreeSet<Identity>,
    /// Original tests known to exist that the command never runs. They have no
    /// result, so the suite is missing. A never_run identity recorded in any
    /// original run contradicts this claim: its absence from a complete
    /// candidate is a Removed fault with missing evidence, not NeverRun, even
    /// when the record is only in a conflicting duplicate entry or an
    /// incomplete original run.
    pub never_run: BTreeSet<Identity>,
    /// Existing test identities whose new text the person approved as a
    /// replacement. Only the replacement outcome is decided here; approved
    /// text, detecting any other change to the test, and later-need reporting
    /// belong to E11/T5/#32.
    pub approved_replacements: BTreeSet<Identity>,
}

impl Context {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn repairing(mut self, identity: Identity) -> Self {
        self.repair_requested.insert(identity);
        self
    }

    pub fn with_never_run(mut self, identity: Identity) -> Self {
        self.never_run.insert(identity);
        self
    }

    pub fn with_approved_replacement(mut self, identity: Identity) -> Self {
        self.approved_replacements.insert(identity);
        self
    }
}

/// What happened to one test under T4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    StillPassing,
    FailedAfterPass,
    SkippedAfterPass,
    ExpectedFailureAfterPass,
    Removed,
    StillFailedRepair,
    StillFailed,
    SkippedAfterFailure,
    ExpectedFailureAfterFailure,
    PassedAfterFailure,
    ListedSkipped,
    ListedExpectedFailure,
    SkippedToExpectedFailure,
    ExpectedFailureToSkipped,
    PassedAfterSkipped,
    PassedAfterExpectedFailure,
    FailedAfterSkipped,
    FailedAfterExpectedFailure,
    FailedAfterMixed,
    /// A new test that did not fail. T4 makes only a failing new test a fault.
    New,
    NewFailed,
    /// A candidate failure whose original state is unknown because the
    /// original list is invalid. T1 requires missing evidence, not a new fault.
    FailedWithoutOriginal,
    Duplicate,
    DuplicateFailed,
    DuplicateWithFault,
    NeverRun,
    MixedOriginal,
    /// An approved replacement that passes; it has no effect under T4.
    ReplacementPassed,
    /// An approved replacement that fails.
    ReplacementFailed,
    /// An approved replacement that is skipped.
    ReplacementSkipped,
    /// An approved replacement marked as an expected failure.
    ReplacementExpectedFailure,
}

/// The consequence T4 attaches to a fate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Fault,
    Missing,
    /// The same identity appeared twice and one of its reports failed: T4
    /// requires both missing evidence and a fault.
    FaultAndMissing,
    Listed,
    Shown,
    None,
}

impl Effect {
    pub fn is_fault(self) -> bool {
        matches!(self, Self::Fault | Self::FaultAndMissing)
    }

    pub fn is_missing(self) -> bool {
        matches!(self, Self::Missing | Self::FaultAndMissing)
    }
}

impl Fate {
    pub fn effect(self) -> Effect {
        use Fate::*;
        match self {
            StillPassing | New | ReplacementPassed => Effect::None,
            Removed
            | FailedAfterPass
            | SkippedAfterPass
            | ExpectedFailureAfterPass
            | StillFailedRepair
            | SkippedAfterFailure
            | ExpectedFailureAfterFailure
            | SkippedToExpectedFailure
            | ExpectedFailureToSkipped
            | FailedAfterSkipped
            | FailedAfterExpectedFailure
            | FailedAfterMixed
            | NewFailed
            | ReplacementFailed
            | ReplacementSkipped
            | ReplacementExpectedFailure => Effect::Fault,
            StillFailed | FailedWithoutOriginal | Duplicate | NeverRun | MixedOriginal => {
                Effect::Missing
            }
            DuplicateFailed | DuplicateWithFault => Effect::FaultAndMissing,
            ListedSkipped | ListedExpectedFailure => Effect::Listed,
            PassedAfterFailure | PassedAfterSkipped | PassedAfterExpectedFailure => Effect::Shown,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evidence {
    Complete,
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestFate {
    pub identity: Identity,
    pub fate: Fate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// Whether the recorded lists were complete enough to compare. Per-test
    /// missing results are reported in `fates`; use [`Report::missing`] for both.
    pub evidence: Evidence,
    pub fates: Vec<TestFate>,
}

impl Report {
    fn lost() -> Self {
        Self {
            evidence: Evidence::Missing,
            fates: Vec::new(),
        }
    }

    pub fn missing(&self) -> bool {
        self.evidence == Evidence::Missing
            || self
                .fates
                .iter()
                .any(|test| test.fate.effect().is_missing())
    }

    pub fn faults(&self) -> impl Iterator<Item = &Identity> {
        self.fates
            .iter()
            .filter(|test| test.fate.effect().is_fault())
            .map(|test| &test.identity)
    }

    pub fn fate(&self, identity: &Identity) -> Option<Fate> {
        self.fates
            .iter()
            .find(|test| &test.identity == identity)
            .map(|test| test.fate)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Original {
    Passed,
    Red,
    Skipped,
    ExpectedFailure,
    Mixed,
}

fn original_state(outcomes: &[Outcome]) -> Original {
    if outcomes.contains(&Outcome::Failed) {
        return Original::Red;
    }
    let first = outcomes[0];
    if outcomes.iter().all(|outcome| *outcome == first) {
        match first {
            Outcome::Passed => Original::Passed,
            Outcome::Skipped => Original::Skipped,
            Outcome::ExpectedFailure => Original::ExpectedFailure,
            Outcome::Failed => unreachable!("failed outcome returned above"),
        }
    } else {
        Original::Mixed
    }
}

/// Returns the original state for every identity, or None when a run is
/// incomplete, repeats an identity, the runs do not list the same tests, or a
/// failed first run has no second stability run (T1).
fn original_states(runs: &[TestList]) -> Option<BTreeMap<Identity, Original>> {
    let failed = runs
        .iter()
        .any(|run| run.tests.iter().any(|test| test.outcome == Outcome::Failed));
    if failed && runs.len() < 2 {
        return None;
    }
    let mut all: Option<BTreeMap<Identity, Vec<Outcome>>> = None;
    for run in runs {
        if !run.complete {
            return None;
        }
        let mut seen = BTreeMap::new();
        for test in &run.tests {
            if seen.insert(test.identity.clone(), test.outcome).is_some() {
                return None;
            }
        }
        match &mut all {
            None => {
                all = Some(
                    seen.into_iter()
                        .map(|(identity, outcome)| (identity, vec![outcome]))
                        .collect(),
                );
            }
            Some(states) => {
                if states.len() != seen.len() || seen.keys().any(|key| !states.contains_key(key)) {
                    return None;
                }
                for (identity, outcome) in seen {
                    states.get_mut(&identity)?.push(outcome);
                }
            }
        }
    }
    let all = all?;
    Some(
        all.into_iter()
            .map(|(identity, outcomes)| (identity, original_state(&outcomes)))
            .collect(),
    )
}

/// Best-effort original states from malformed or incomplete runs, used only to
/// keep reported candidate faults visible while the overall evidence is
/// missing. Incomplete runs are ignored, and a run that repeats an identity is
/// ignored for that identity only, so clean complete runs stay usable and
/// partial states are order-independent.
fn partial_states(runs: &[TestList]) -> BTreeMap<Identity, Original> {
    let mut all: BTreeMap<Identity, Vec<Outcome>> = BTreeMap::new();
    for run in runs {
        if !run.complete {
            continue;
        }
        let mut per_run: BTreeMap<Identity, Vec<Outcome>> = BTreeMap::new();
        for test in &run.tests {
            per_run
                .entry(test.identity.clone())
                .or_default()
                .push(test.outcome);
        }
        for (identity, outcomes) in per_run {
            if outcomes.windows(2).all(|pair| pair[0] == pair[1]) {
                all.entry(identity).or_default().push(outcomes[0]);
            }
        }
    }
    all.into_iter()
        .map(|(identity, outcomes)| (identity, original_state(&outcomes)))
        .collect()
}

/// Every identity recorded in any original run, including incomplete runs and
/// conflicting duplicate entries. A never_run identity in this set contradicts
/// the claim that the command never runs it.
fn recorded_identities(runs: &[TestList]) -> BTreeSet<Identity> {
    runs.iter()
        .flat_map(|run| run.tests.iter().map(|test| test.identity.clone()))
        .collect()
}

fn candidate_outcomes(candidate: &TestList) -> BTreeMap<Identity, Vec<Outcome>> {
    let mut outcomes: BTreeMap<Identity, Vec<Outcome>> = BTreeMap::new();
    for test in &candidate.tests {
        outcomes
            .entry(test.identity.clone())
            .or_default()
            .push(test.outcome);
    }
    outcomes
}

fn classify_one(
    identity: &Identity,
    before: Option<Original>,
    outcome: Outcome,
    context: &Context,
    original_valid: bool,
) -> Fate {
    if context.approved_replacements.contains(identity) {
        return match outcome {
            Outcome::Passed => Fate::ReplacementPassed,
            Outcome::Failed => Fate::ReplacementFailed,
            Outcome::Skipped => Fate::ReplacementSkipped,
            Outcome::ExpectedFailure => Fate::ReplacementExpectedFailure,
        };
    }
    match before {
        Some(Original::Passed) => match outcome {
            Outcome::Passed => Fate::StillPassing,
            Outcome::Failed => Fate::FailedAfterPass,
            Outcome::Skipped => Fate::SkippedAfterPass,
            Outcome::ExpectedFailure => Fate::ExpectedFailureAfterPass,
        },
        Some(Original::Red) => match outcome {
            Outcome::Passed => Fate::PassedAfterFailure,
            Outcome::Failed => {
                if context.repair_requested.contains(identity) {
                    Fate::StillFailedRepair
                } else {
                    Fate::StillFailed
                }
            }
            Outcome::Skipped => Fate::SkippedAfterFailure,
            Outcome::ExpectedFailure => Fate::ExpectedFailureAfterFailure,
        },
        Some(Original::Skipped) => match outcome {
            Outcome::Passed => Fate::PassedAfterSkipped,
            Outcome::Failed => Fate::FailedAfterSkipped,
            Outcome::Skipped => Fate::ListedSkipped,
            Outcome::ExpectedFailure => Fate::SkippedToExpectedFailure,
        },
        Some(Original::ExpectedFailure) => match outcome {
            Outcome::Passed => Fate::PassedAfterExpectedFailure,
            Outcome::Failed => Fate::FailedAfterExpectedFailure,
            Outcome::Skipped => Fate::ExpectedFailureToSkipped,
            Outcome::ExpectedFailure => Fate::ListedExpectedFailure,
        },
        Some(Original::Mixed) => {
            if outcome == Outcome::Failed {
                Fate::FailedAfterMixed
            } else {
                Fate::MixedOriginal
            }
        }
        None => match outcome {
            Outcome::Failed if original_valid => Fate::NewFailed,
            Outcome::Failed => Fate::FailedWithoutOriginal,
            _ => Fate::New,
        },
    }
}

fn classify(
    identity: &Identity,
    before: Option<Original>,
    recorded_original: bool,
    after: Option<&[Outcome]>,
    context: &Context,
    original_valid: bool,
    candidate_complete: bool,
) -> Fate {
    let Some(values) = after else {
        // An identity recorded in any original run that is absent from a
        // complete candidate is Removed, even when never_run claims the
        // command never runs it: that contradiction is a fault, not a silent
        // NeverRun. Absence from an incomplete candidate is not a measured
        // removal, so it stays missing NeverRun evidence.
        return if candidate_complete && recorded_original {
            Fate::Removed
        } else {
            Fate::NeverRun
        };
    };
    if values.len() > 1 {
        // Row 6 always makes a repeated identity missing, and a fault if one
        // failure was reported or any reported outcome is itself a T4 fault.
        if values.contains(&Outcome::Failed) {
            return Fate::DuplicateFailed;
        }
        if values.iter().any(|outcome| {
            classify_one(identity, before, *outcome, context, original_valid)
                .effect()
                .is_fault()
        }) {
            return Fate::DuplicateWithFault;
        }
        return Fate::Duplicate;
    }
    classify_one(identity, before, values[0], context, original_valid)
}

/// Decides the fate of every old test from the recorded original runs and the
/// recorded candidate run. A lost, empty (`original` has no runs), incomplete,
/// duplicate or inconsistent original list is missing evidence, as is a lost or
/// incomplete candidate list; reported candidate faults and missing fates such
/// as an unmeasured failure stay visible with that missing evidence.
pub fn decide(
    original: Option<&[TestList]>,
    candidate: Option<&TestList>,
    context: &Context,
) -> Report {
    let Some(candidate) = candidate else {
        return Report::lost();
    };
    let outcomes = candidate_outcomes(candidate);
    let recorded = original.map(recorded_identities).unwrap_or_default();
    let (valid_original, states) = match original.and_then(original_states) {
        Some(states) => (true, states),
        None => (false, original.map(partial_states).unwrap_or_default()),
    };
    if !valid_original || !candidate.complete {
        // Missing evidence does not erase a reported candidate fault or a
        // missing fate such as an unmeasured failure or a never_run identity.
        // With a complete candidate list, an old identity recorded in any
        // original run and absent from the candidate is also a fault.
        let mut identities: BTreeSet<Identity> = outcomes.keys().cloned().collect();
        if candidate.complete {
            identities.extend(recorded.iter().cloned());
        }
        identities.extend(context.never_run.iter().cloned());
        identities.extend(context.approved_replacements.iter().cloned());
        let fates = identities
            .iter()
            .filter_map(|identity| {
                let fate = classify(
                    identity,
                    states.get(identity).copied(),
                    recorded.contains(identity),
                    outcomes.get(identity).map(Vec::as_slice),
                    context,
                    valid_original,
                    candidate.complete,
                );
                let effect = fate.effect();
                (effect.is_fault() || effect.is_missing()).then(|| TestFate {
                    identity: identity.clone(),
                    fate,
                })
            })
            .collect();
        return Report {
            evidence: Evidence::Missing,
            fates,
        };
    }
    let contradicted = context
        .never_run
        .iter()
        .any(|identity| outcomes.contains_key(identity) || recorded.contains(identity));
    let identities: BTreeSet<Identity> = states
        .keys()
        .cloned()
        .chain(outcomes.keys().cloned())
        .chain(context.never_run.iter().cloned())
        .chain(context.approved_replacements.iter().cloned())
        .collect();
    let fates = identities
        .into_iter()
        .map(|identity| {
            let fate = classify(
                &identity,
                states.get(&identity).copied(),
                recorded.contains(&identity),
                outcomes.get(&identity).map(Vec::as_slice),
                context,
                true,
                true,
            );
            TestFate { identity, fate }
        })
        .collect();
    Report {
        evidence: if contradicted {
            Evidence::Missing
        } else {
            Evidence::Complete
        },
        fates,
    }
}
