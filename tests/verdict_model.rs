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
/// Every kind of check once: replaced, single, never allowed, never required,
/// and one with an attempt between its first and its last. More checks or more
/// attempts than these are not explored.
static WORLDS: [World; 3] = [
    World {
        required: &[("review", 3)],
        names: &["review"],
        attempts: 3,
    },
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

/// What happened. Progress and verdict are worked out from it when asked.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Model {
    world: &'static World,
    began: BTreeMap<&'static str, Vec<Id>>,
    /// Answers of the latest attempt while its check was open.
    answered: BTreeMap<Id, BTreeSet<Outcome>>,
    failed_attempts: BTreeSet<Id>,
    faults_told: BTreeSet<&'static str>,
    given_up: BTreeSet<&'static str>,
}
impl Model {
    fn most(&self, name: &str) -> Option<usize> {
        let (_, most) = self.world.required.iter().find(|(n, _)| *n == name)?;
        Some(usize::from(*most))
    }
    fn attempts(&self, name: &str) -> &[Id] {
        self.began.get(name).map_or(&[], Vec::as_slice)
    }
    fn conclusive(&self, name: &str) -> bool {
        let answers = self
            .attempts(name)
            .iter()
            .filter_map(|a| self.answered.get(a));
        answers.flatten().any(|o| *o != Outcome::Inconclusive)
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
                if self.attempts(name).last() == Some(attempt) && self.is_open(name) {
                    self.answered.entry(*attempt).or_default().insert(*outcome);
                }
                if *outcome == Outcome::Failed {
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

/// Whether two events lead to the same state in both orders.
fn commute<R: Rules>(state: &R, first: &Event, second: &Event) -> bool {
    let after = |events: [&Event; 2]| {
        let mut rules = state.clone();
        for event in events {
            rules.accepts(event);
        }
        rules
    };
    after([first, second]) == after([second, first])
}
/// A pass shows: results, faults and doubts have the same effect in any order,
/// because swapping two neighbours leads from any order to any other. The
/// record decides about three things instead, rule 20 and decision L5: when an
/// attempt begins, when the work ends, and whether the last attempt that is
/// allowed was unusable before it gave a result, because the check is given up
/// there.
#[test]
fn results_have_the_same_effect_in_any_order() {
    let same_attempt = |a: &Event, b: &Event| {
        let of = |e: &Event| match e {
            Event::Report { attempt, .. } => Some(*attempt),
            _ => None,
        };
        of(a).is_some() && of(a) == of(b)
    };
    let gives_up = |state: &Judgement, event: &Event| {
        let mut after = state.clone();
        after.accepts(event);
        after.report().missing != state.report().missing
    };
    for world in &WORLDS {
        let news = news(world);
        explore(world, rules(world), |state, first, _| {
            let Some(at) = news.iter().position(|e| e == first) else {
                return Ok(());
            };
            for second in &news[at + 1..] {
                let decided_by_the_record = same_attempt(first, second)
                    && (gives_up(state, first) || gives_up(state, second));
                if !decided_by_the_record && !commute(state, first, second) {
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
fn planted(world: &World, lie: Lie) -> Planted {
    Planted {
        rules: rules(world),
        lie,
        ends: 0,
        forgiven: false,
        refused: false,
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
        let found = WORLDS
            .iter()
            .find_map(|world| explore(world, planted(world, lie), |_, _, _| Ok(())).err());
        println!("{lie:?}: {found:?}");
        assert!(found.is_some(), "{lie:?} was not noticed");
    }
}
/// The model would find these first, so the two other checks get their own.
#[test]
fn an_improved_verdict_and_an_effect_of_the_order_are_found() {
    let report = |verdict, faults: &[&'static str], missing: &[&'static str]| Report {
        verdict: Some(verdict),
        faults: faults.iter().copied().collect(),
        missing: missing.iter().copied().collect(),
        open: BTreeSet::new(),
    };
    let blocked = report(Verdict::Blocked, &["suite"], &["review"]);
    assert!(never_better(&blocked, &blocked).is_ok());
    for better in [
        report(Verdict::Ready, &["suite"], &["review"]),
        report(Verdict::Blocked, &[], &["review"]),
        report(Verdict::Blocked, &["suite"], &[]),
        Report {
            verdict: None,
            ..report(Verdict::Blocked, &["suite"], &["review"])
        },
    ] {
        assert!(never_better(&blocked, &better).is_err(), "{better:?}");
    }

    let late = Event::Report {
        attempt: attempt(0),
        outcome: Outcome::Failed,
    };
    let begin = Event::Begin {
        check: check("suite"),
        attempt: attempt(0),
    };
    let doubt = Event::Unproved {
        check: check("suite"),
    };
    let world = &WORLDS[2];
    let mut honest = rules(world);
    let mut lying = planted(world, Lie::LateFailureIgnored);
    assert!(honest.accepts(&begin) && lying.accepts(&begin));
    assert!(commute(&honest, &late, &doubt));
    assert!(!commute(&lying, &late, &doubt));
}
