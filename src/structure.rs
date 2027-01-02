//! Decision T7: new public names, commands and addresses that no criterion
//! covers.
//!
//! This is pure code over already-collected sets and answers, not connected to
//! the runner. Whether a change contains new behavior cannot be decided in
//! general, so the module reports every new public name, command and address
//! that no criterion covers and marks the result unverified when the evidence
//! is not complete. A new command or address makes the result unverified. Each
//! new public name is answered by the correctness critic as new behavior or
//! only moved code; new behavior or no answer makes the result unverified.
//!
//! String matching is exact and case-sensitive: no trimming, case folding or
//! normalization is applied. The three categories are matched independently, so
//! the same text covered as a public name is still uncovered as a command or an
//! address.
use crate::evidence::old_tests::{Identity, Outcome, TestList};
use std::collections::{BTreeMap, BTreeSet};

/// Items that the criteria already cover, one set per category.
///
/// Matching is exact and case-sensitive without trimming or normalization.
/// Each set covers only its own category: a name never covers a command or an
/// address, and a command never covers an address.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Covered {
    /// Public names that a criterion already covers.
    pub names: BTreeSet<String>,
    /// Commands that a criterion already covers.
    pub commands: BTreeSet<String>,
    /// Addresses that a criterion already covers.
    pub addresses: BTreeSet<String>,
}

/// New items a change adds, one set per category.
///
/// Matching against [`Covered`] is exact and case-sensitive without trimming or
/// normalization. Each category is compared only with the covering set of the
/// same category.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewItems {
    /// New public names added by the change.
    pub public_names: BTreeSet<String>,
    /// New commands added by the change.
    pub commands: BTreeSet<String>,
    /// New addresses added by the change.
    pub addresses: BTreeSet<String>,
}

/// The correctness critic's answer for one uncovered new public name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CriticAnswer {
    /// The name introduces behavior that no criterion covers.
    NewBehavior,
    /// The name only moves code that existed before.
    MovedCode,
}

/// The T7 result recorded for one uncovered new public name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameResult {
    /// The correctness critic answered that the name is only moved code.
    MovedCode,
    /// The correctness critic answered that the name is new behavior.
    NewBehavior,
    /// No answer was given for the name.
    NoAnswer,
}

/// One uncovered new public name and its T7 result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameReport {
    /// The uncovered new public name, exactly as given.
    pub name: String,
    /// The result derived from the critic's answer.
    pub result: NameResult,
}

/// The T7 report for one change.
///
/// Every uncovered new item is named, including names answered as moved code.
/// Covered items and answers for covered or unmeasured names never appear.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// Every uncovered new public name, sorted by name.
    pub names: Vec<NameReport>,
    /// Every uncovered new command, sorted.
    pub commands: Vec<String>,
    /// Every uncovered new address, sorted.
    pub addresses: Vec<String>,
    /// Whether the change is unverified under T7.
    pub unverified: bool,
}

/// Decides T7 for one change.
///
/// Coverage is compared category by category, and strings match exactly and
/// case-sensitively without trimming or normalization: a public name is
/// compared only with covered names, a command only with covered commands and
/// an address only with covered addresses. Covered items are omitted from the
/// report and need no answer.
///
/// `answers` maps each uncovered new public name to the correctness critic's
/// answer; a missing entry means no answer and yields [`NameResult::NoAnswer`].
/// Answers for covered or unmeasured names are ignored and never appear in the
/// report.
///
/// Every uncovered new public name receives exactly one [`NameReport`], with
/// [`CriticAnswer::MovedCode`] yielding [`NameResult::MovedCode`] and
/// [`CriticAnswer::NewBehavior`] yielding [`NameResult::NewBehavior`]. Every
/// uncovered new command and address is listed in sorted order. The report is
/// unverified exactly when an uncovered command or address exists, or when any
/// name result is [`NameResult::NewBehavior`] or [`NameResult::NoAnswer`].
/// Uncovered names all answered as moved code with no uncovered command or
/// address leave the result verified. All output lists are sorted and contain
/// no duplicates, and the inputs are not mutated.
pub fn decide(
    covered: &Covered,
    new: &NewItems,
    answers: &BTreeMap<String, CriticAnswer>,
) -> Report {
    let names: Vec<NameReport> = new
        .public_names
        .difference(&covered.names)
        .map(|name| NameReport {
            name: name.clone(),
            result: match answers.get(name) {
                Some(CriticAnswer::MovedCode) => NameResult::MovedCode,
                Some(CriticAnswer::NewBehavior) => NameResult::NewBehavior,
                None => NameResult::NoAnswer,
            },
        })
        .collect();
    let commands: Vec<String> = new
        .commands
        .difference(&covered.commands)
        .cloned()
        .collect();
    let addresses: Vec<String> = new
        .addresses
        .difference(&covered.addresses)
        .cloned()
        .collect();
    let unverified = !commands.is_empty()
        || !addresses.is_empty()
        || names
            .iter()
            .any(|entry| entry.result != NameResult::MovedCode);
    Report {
        names,
        commands,
        addresses,
        unverified,
    }
}

/// Returns whether at least one named example has an active pass in the
/// original test list.
///
/// A named example has an active pass only when `original.complete` is true
/// and the list contains exactly one entry with that [`Identity`] and its
/// outcome is [`Outcome::Passed`]. The identity equality is the T4 identity of
/// file, name and ordered parameters. Skipped, expected-failure and failed
/// outcomes are not active passes. An incomplete original list returns `false`
/// even when it contains a passing entry, because a lost or incomplete list is
/// missing evidence. An example with no entry or with duplicate entries is not
/// a clear active pass for that identity, but another named example with
/// exactly one passing entry still returns `true`. Empty `examples` returns
/// `false`.
pub fn existing_examples_have_active_pass(original: &TestList, examples: &[Identity]) -> bool {
    original.complete
        && examples.iter().any(|example| {
            let mut matches = original
                .tests
                .iter()
                .filter(|test| &test.identity == example);
            matches!(
                matches.next(),
                Some(test) if test.outcome == Outcome::Passed
            ) && matches.next().is_none()
        })
}
