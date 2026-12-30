//! The verdict rules against an independent model, in every reachable state.
//!
//! The model is written from the architecture (rules 10, 12, 19, 20) and from
//! V1, V4 and L5 of the milestone 1 specification, not from `src/verdict.rs`.
//! It keeps what happened and works out every answer from that. The rules under
//! test keep a progress for each check instead.
//!
//! A pass shows: for this contract, these attempts and these events, in every
//! order and of any length, rules and model accept the same events and give the
//! same report. It does not show that both understood the architecture rightly.
use atlas_kernel::{
    Id,
    verdict::{Check, Event, Judgement, Outcome, Verdict},
};
use std::collections::{BTreeMap, BTreeSet};

/// A small contract and what can happen under it.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct World {
    required: &'static [(&'static str, u8)],
    names: &'static [&'static str],
    attempts: u8,
}
/// Every kind of check once: replaced, single, never allowed, never required.
/// Two small worlds stand for a large one, because checks share only the list
/// of known attempts and the verdict.
static WORLDS: [World; 2] = [
    World {
        required: &[("review", 2), ("suite", 1)],
        names: &["review", "suite"],
        attempts: 3,
    },
    World {
        required: &[("network", 0), ("suite", 1)],
        names: &["network", "suite", "unasked"],
        attempts: 2,
    },
];

fn attempt(n: u8) -> Id {
    Id::digest(&[n])
}
fn check(name: &str) -> Check {
    Check(name.into())
}

fn known(check: &Check) -> &'static str {
    let mut names = WORLDS.iter().flat_map(|w| w.names);
    names.find(|n| **n == check.0).unwrap()
}

#[derive(Debug, PartialEq, Eq)]
struct Report {
    verdict: Option<Verdict>,
    faults: BTreeSet<&'static str>,
    missing: BTreeSet<&'static str>,
    open: BTreeSet<&'static str>,
}
trait Rules: Clone + Ord {
    fn accepts(&mut self, event: &Event) -> bool;
    fn report(&self) -> Report;
}
impl Rules for Judgement {
    fn accepts(&mut self, event: &Event) -> bool {
        self.apply(event).is_ok()
    }
    fn report(&self) -> Report {
        Report {
            verdict: self.verdict(),
            faults: self.faults().map(known).collect(),
            missing: self.missing().map(known).collect(),
            open: self.open().map(known).collect(),
        }
    }
}

/// What happened, and nothing worked out from it.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Model {
    world: &'static World,
    began: BTreeMap<&'static str, Vec<Id>>,
    /// The first answer of an attempt that nobody had replaced or given up.
    answered: BTreeMap<Id, u8>,
    failed_attempts: BTreeSet<Id>,
    faults_told: BTreeSet<&'static str>,
    given_up: BTreeSet<&'static str>,
}
const PASS: u8 = 0;
const FAIL: u8 = 1;
const NOTHING: u8 = 2;
impl Model {
    fn most(&self, name: &str) -> Option<usize> {
        let (_, most) = self.world.required.iter().find(|(n, _)| *n == name)?;
        Some(usize::from(*most))
    }
    fn attempts(&self, name: &str) -> &[Id] {
        self.began.get(name).map_or(&[], Vec::as_slice)
    }
    fn conclusive(&self, name: &str) -> bool {
        self.attempts(name)
            .iter()
            .any(|a| matches!(self.answered.get(a), Some(&PASS | &FAIL)))
    }
    fn is_missing(&self, name: &str) -> bool {
        let used_up = self.most(name).is_some_and(|most| {
            let all = self.attempts(name);
            all.len() == most && all.last().is_none_or(|a| self.answered.contains_key(a))
        });
        self.given_up.contains(name) || used_up && !self.conclusive(name)
    }
    fn is_open(&self, name: &str) -> bool {
        self.most(name).is_some() && !self.is_missing(name) && !self.conclusive(name)
    }
    fn has_fault(&self, name: &str) -> bool {
        self.faults_told.contains(name)
            || self
                .attempts(name)
                .iter()
                .any(|a| self.failed_attempts.contains(a))
    }
    fn those(&self, which: impl Fn(&Self, &str) -> bool) -> BTreeSet<&'static str> {
        self.world
            .names
            .iter()
            .filter(|n| which(self, n))
            .copied()
            .collect()
    }
}
impl Rules for Model {
    fn accepts(&mut self, event: &Event) -> bool {
        match event {
            Event::Begin { check, attempt } => {
                let name = known(check);
                let fresh = !self.began.values().flatten().any(|a| a == attempt);
                let left = self
                    .most(name)
                    .is_some_and(|m| self.attempts(name).len() < m);
                let accepted = fresh && left && self.is_open(name);
                if accepted {
                    self.began.entry(name).or_default().push(*attempt);
                }
                accepted
            }
            Event::Report { attempt, outcome } => {
                let Some(name) = self
                    .world
                    .names
                    .iter()
                    .find(|n| self.attempts(n).contains(attempt))
                    .copied()
                else {
                    return false;
                };
                let awaited = self.attempts(name).last() == Some(attempt)
                    && !self.answered.contains_key(attempt)
                    && !self.given_up.contains(name);
                let answer = match outcome {
                    Outcome::Passed => PASS,
                    Outcome::Failed => FAIL,
                    Outcome::Inconclusive => NOTHING,
                };
                if awaited {
                    self.answered.insert(*attempt, answer);
                }
                if answer == FAIL {
                    self.failed_attempts.insert(*attempt);
                }
                true
            }
            Event::Fault { check } => {
                self.faults_told.insert(known(check));
                true
            }
            Event::Unproved { check } => {
                self.given_up.insert(known(check));
                true
            }
            Event::End => {
                let open = self.those(Self::is_open);
                self.given_up.extend(open);
                true
            }
        }
    }
    fn report(&self) -> Report {
        let faults = self.those(Self::has_fault);
        let missing = self.those(Self::is_missing);
        let open = self.those(Self::is_open);
        let verdict = match (open.len(), faults.len(), missing.len()) {
            (1.., _, _) => None,
            (0, 1.., _) => Some(Verdict::Blocked),
            (0, 0, 1..) => Some(Verdict::Unverified),
            (0, 0, 0) => Some(Verdict::Ready),
        };
        Report {
            verdict,
            faults,
            missing,
            open,
        }
    }
}

fn news(world: &World) -> Vec<Event> {
    let mut all = vec![];
    for name in world.names {
        all.push(Event::Fault { check: check(name) });
        all.push(Event::Unproved { check: check(name) });
    }
    for n in 0..world.attempts {
        for outcome in [Outcome::Passed, Outcome::Failed, Outcome::Inconclusive] {
            all.push(Event::Report {
                attempt: attempt(n),
                outcome,
            });
        }
    }
    all
}
fn every_event(world: &World) -> Vec<Event> {
    let mut all = news(world);
    all.push(Event::End);
    for name in world.names {
        for n in 0..world.attempts {
            all.push(Event::Begin {
                check: check(name),
                attempt: attempt(n),
            });
        }
    }
    all
}

/// Walks through every state that the events can reach and hands each step to
/// `inspect`. Two states count as one only if the rules and the model are equal
/// in every field, private ones included. Both are pure, so every later event
/// then has the same effect in both. An equal report would not be enough.
fn explore<R: Rules>(
    world: &'static World,
    start: R,
    mut inspect: impl FnMut(&R, &Event, &R) -> Result<(), String>,
) -> Result<usize, String> {
    let model = Model {
        world,
        began: BTreeMap::new(),
        answered: BTreeMap::new(),
        failed_attempts: BTreeSet::new(),
        faults_told: BTreeSet::new(),
        given_up: BTreeSet::new(),
    };
    let first = (start, model);
    let mut seen = BTreeSet::from([first.clone()]);
    let mut todo = vec![first];
    let events = every_event(world);
    while let Some((rules, model)) = todo.pop() {
        for event in &events {
            let (mut r, mut m) = (rules.clone(), model.clone());
            let (rule, expected) = (r.accepts(event), m.accepts(event));
            if rule != expected {
                return Err(format!("{event:?}: accepted {rule}, expected {expected}"));
            }
            if !rule && r != rules {
                return Err(format!("{event:?} was refused and changed the state"));
            }
            if r.report() != m.report() {
                return Err(format!(
                    "{event:?}: {:?} is not {:?}",
                    r.report(),
                    m.report()
                ));
            }
            inspect(&rules, event, &r)?;
            let next = (r, m);
            if !seen.contains(&next) {
                seen.insert(next.clone());
                todo.push(next);
            }
        }
    }
    Ok(seen.len())
}
fn rules(world: &World) -> Judgement {
    let required = world.required.iter();
    Judgement::new(required.map(|(name, most)| (check(name), *most))).unwrap()
}

#[test]
fn rules_and_model_agree_in_every_state() {
    for world in &WORLDS {
        let states = explore(world, rules(world), |_, _, _| Ok(())).unwrap();
        println!(
            "{states} states, {} events in each",
            every_event(world).len()
        );
        assert!(states > 100, "the walk stopped early: {states}");
    }
}

/// No event improves a verdict, clears a fault or finds a missing check.
fn never_better(before: &Report, after: &Report) -> Result<(), String> {
    let kept = before.verdict.is_none_or(|v| after.verdict >= Some(v))
        && before.faults.is_subset(&after.faults)
        && before.missing.is_subset(&after.missing);
    kept.then_some(())
        .ok_or_else(|| format!("{before:?} became {after:?}"))
}
#[test]
fn a_verdict_only_gets_worse() {
    for world in &WORLDS {
        explore(world, rules(world), |before, _, after| {
            never_better(&before.report(), &after.report())
        })
        .unwrap();
    }
    let worse = [None, Some(Verdict::Ready), Some(Verdict::Unverified)];
    assert!(worse.is_sorted() && worse[2] < Some(Verdict::Blocked));
}

/// Swapping two neighbours leads from any order to any other, so it is enough
/// to swap two in every state. Two answers of the same attempt are left out: the
/// first one counts, decision L5.
#[test]
fn news_has_the_same_effect_in_any_order() {
    let same_attempt = |a: &Event, b: &Event| matches!((a, b), (Event::Report { attempt: a, .. }, Event::Report { attempt: b, .. }) if a == b);
    for world in &WORLDS {
        let news = news(world);
        explore(world, rules(world), |state, first, after| {
            let Some(at) = news.iter().position(|e| e == first) else {
                return Ok(());
            };
            for second in &news[at + 1..] {
                if same_attempt(first, second) {
                    continue;
                }
                let (mut one, mut other) = (after.clone(), state.clone());
                one.accepts(second);
                other.accepts(second);
                other.accepts(first);
                if one != other {
                    return Err(format!("{first:?} and {second:?} depend on their order"));
                }
            }
            Ok(())
        })
        .unwrap();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Lie {
    MissingIsReady,
    MissingHidesAFault,
    VerdictBeforeTheEnd,
    LateFailureIgnored,
    PassAfterAFailure,
    RefusalLeavesATrace,
    /// The report stays the same at first, so merging equal reports misses it.
    ForgetsAfterTheSecondEnd,
}
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Planted {
    rules: Judgement,
    lie: Lie,
    ends: u8,
    forgiven: bool,
    refused: bool,
}
impl Rules for Planted {
    fn accepts(&mut self, event: &Event) -> bool {
        let ended = self.rules.verdict().is_some();
        if let Event::Report { outcome, .. } = event {
            let forgets = self.lie == Lie::ForgetsAfterTheSecondEnd && self.ends == 2;
            let ignores = self.lie == Lie::LateFailureIgnored && ended;
            if *outcome == Outcome::Failed && (forgets || ignores) {
                return self.rules.clone().accepts(event);
            }
        }
        let accepted = self.rules.accepts(event);
        let passed = matches!(
            event,
            Event::Report {
                outcome: Outcome::Passed,
                ..
            }
        );
        self.forgiven |= self.lie == Lie::PassAfterAFailure && ended && passed && accepted;
        self.refused |= self.lie == Lie::RefusalLeavesATrace && !accepted;
        if self.lie == Lie::ForgetsAfterTheSecondEnd && *event == Event::End {
            self.ends = (self.ends + 1).min(2);
        }
        accepted
    }
    fn report(&self) -> Report {
        let mut report = self.rules.report();
        match self.lie {
            Lie::MissingIsReady if report.verdict == Some(Verdict::Unverified) => {
                report.verdict = Some(Verdict::Ready)
            }
            Lie::MissingHidesAFault if report.verdict.is_some() && !report.missing.is_empty() => {
                report.verdict = Some(Verdict::Unverified)
            }
            Lie::VerdictBeforeTheEnd if !report.faults.is_empty() => {
                report.verdict = Some(Verdict::Blocked)
            }
            Lie::PassAfterAFailure if self.forgiven => report.faults.clear(),
            _ => {}
        }
        report
    }
}
#[test]
fn every_planted_fault_is_found() {
    for lie in [
        Lie::MissingIsReady,
        Lie::MissingHidesAFault,
        Lie::VerdictBeforeTheEnd,
        Lie::LateFailureIgnored,
        Lie::PassAfterAFailure,
        Lie::RefusalLeavesATrace,
        Lie::ForgetsAfterTheSecondEnd,
    ] {
        let found = WORLDS.iter().find_map(|world| {
            let planted = Planted {
                rules: rules(world),
                lie,
                ends: 0,
                forgiven: false,
                refused: false,
            };
            explore(world, planted, |_, _, _| Ok(())).err()
        });
        println!("{lie:?}: {found:?}");
        assert!(found.is_some(), "{lie:?} was not noticed");
    }
}
