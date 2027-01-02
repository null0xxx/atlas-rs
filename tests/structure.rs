//! Decision T7: new public names, commands and addresses that no criterion covers.
//!
//! Each test below plants one T7 scenario and asserts the exact report and
//! unverified flag the rule must return. Every test names what a pass shows and
//! the planted fault it refuses.
use atlas_kernel::evidence::old_tests::{Identity, Outcome, RecordedTest, TestList};
use atlas_kernel::structure::*;
use std::collections::BTreeMap;

fn covered(names: &[&str], commands: &[&str], addresses: &[&str]) -> Covered {
    Covered {
        names: names.iter().map(|value| value.to_string()).collect(),
        commands: commands.iter().map(|value| value.to_string()).collect(),
        addresses: addresses.iter().map(|value| value.to_string()).collect(),
    }
}

fn new_items(names: &[&str], commands: &[&str], addresses: &[&str]) -> NewItems {
    NewItems {
        public_names: names.iter().map(|value| value.to_string()).collect(),
        commands: commands.iter().map(|value| value.to_string()).collect(),
        addresses: addresses.iter().map(|value| value.to_string()).collect(),
    }
}

fn answers(entries: &[(&str, CriticAnswer)]) -> BTreeMap<String, CriticAnswer> {
    entries
        .iter()
        .map(|(name, answer)| (name.to_string(), *answer))
        .collect()
}

fn identity(file: &str, name: &str) -> Identity {
    Identity::new(file, name)
}

fn with_params(file: &str, name: &str, params: &[&str]) -> Identity {
    Identity::new(file, name).with_parameters(params.iter().copied())
}

fn recorded(identity: &Identity, outcome: Outcome) -> RecordedTest {
    RecordedTest::new(identity.clone(), outcome)
}

/// Pass shows: a new command no criterion covers makes the result unverified
/// and is listed in sorted order.
/// Planted fault: the uncovered command does not make the result unverified or
/// is dropped from the report.
#[test]
fn an_uncovered_new_command_makes_the_result_unverified() {
    let report = decide(
        &Covered::default(),
        &new_items(&[], &["cargo test", "cargo build"], &[]),
        &BTreeMap::new(),
    );
    assert_eq!(
        report.commands,
        vec!["cargo build".to_string(), "cargo test".to_string()]
    );
    assert!(report.names.is_empty());
    assert!(report.addresses.is_empty());
    assert!(report.unverified);
}

/// Pass shows: a new address no criterion covers makes the result unverified
/// and is listed in sorted order.
/// Planted fault: the uncovered address does not make the result unverified or
/// is dropped from the report.
#[test]
fn an_uncovered_new_address_makes_the_result_unverified() {
    let report = decide(
        &Covered::default(),
        &new_items(
            &[],
            &[],
            &["http://127.0.0.1:8080/health", "http://127.0.0.1:8080/"],
        ),
        &BTreeMap::new(),
    );
    assert_eq!(
        report.addresses,
        vec![
            "http://127.0.0.1:8080/".to_string(),
            "http://127.0.0.1:8080/health".to_string()
        ]
    );
    assert!(report.names.is_empty());
    assert!(report.commands.is_empty());
    assert!(report.unverified);
}

/// Pass shows: covered commands and addresses are not listed and leave the
/// result not unverified.
/// Planted fault: a covered command or address is listed in the report or
/// counts as uncovered.
#[test]
fn covered_commands_and_addresses_are_not_listed_or_unverified() {
    let covered = covered(&[], &["cargo test"], &["http://127.0.0.1:8080/health"]);
    let new = new_items(&[], &["cargo test"], &["http://127.0.0.1:8080/health"]);
    let report = decide(&covered, &new, &BTreeMap::new());
    assert!(report.names.is_empty());
    assert!(
        report.commands.is_empty(),
        "covered command must not be listed"
    );
    assert!(
        report.addresses.is_empty(),
        "covered address must not be listed"
    );
    assert!(
        !report.unverified,
        "covered command or address must not force unverified"
    );
}

/// Pass shows: coverage matching is exact and case-sensitive with no trimming
/// or normalization.
/// Planted fault: a differently cased or padded name, command or address
/// counts as covered.
#[test]
fn coverage_matching_is_exact_and_case_sensitive() {
    let covered = covered(&["Serve"], &["cargo test"], &["/Health"]);
    let new = new_items(
        &["serve", " Serve"],
        &["Cargo test", "cargo test "],
        &["/health", "/Health "],
    );
    let report = decide(&covered, &new, &BTreeMap::new());
    assert_eq!(
        report.names,
        vec![
            NameReport {
                name: " Serve".to_string(),
                result: NameResult::NoAnswer,
            },
            NameReport {
                name: "serve".to_string(),
                result: NameResult::NoAnswer,
            },
        ]
    );
    assert_eq!(
        report.commands,
        vec!["Cargo test".to_string(), "cargo test ".to_string()]
    );
    assert_eq!(
        report.addresses,
        vec!["/Health ".to_string(), "/health".to_string()]
    );
    assert!(report.unverified);
}

/// Pass shows: uncovered new public names answered as moved code are all
/// reported by name and leave the result not unverified.
/// Planted fault: a moved-code name forces unverified or is dropped from the
/// report.
#[test]
fn uncovered_names_answered_moved_code_are_named_but_not_unverified() {
    let new = new_items(&["beta", "alpha"], &[], &[]);
    let report = decide(
        &Covered::default(),
        &new,
        &answers(&[
            ("alpha", CriticAnswer::MovedCode),
            ("beta", CriticAnswer::MovedCode),
        ]),
    );
    assert_eq!(
        report.names,
        vec![
            NameReport {
                name: "alpha".to_string(),
                result: NameResult::MovedCode,
            },
            NameReport {
                name: "beta".to_string(),
                result: NameResult::MovedCode,
            },
        ]
    );
    assert!(report.commands.is_empty());
    assert!(report.addresses.is_empty());
    assert!(!report.unverified);
}

/// Pass shows: a new name the correctness critic calls new behavior makes the
/// result unverified.
/// Planted fault: new behavior is treated like moved code.
#[test]
fn a_new_behavior_answer_makes_the_result_unverified() {
    let report = decide(
        &Covered::default(),
        &new_items(&["serve"], &[], &[]),
        &answers(&[("serve", CriticAnswer::NewBehavior)]),
    );
    assert_eq!(
        report.names,
        vec![NameReport {
            name: "serve".to_string(),
            result: NameResult::NewBehavior,
        }]
    );
    assert!(report.unverified);
}

/// Pass shows: an uncovered new name without a critic answer is reported as no
/// answer and makes the result unverified.
/// Planted fault: a missing answer is silently accepted.
#[test]
fn a_missing_answer_is_no_answer_and_unverified() {
    let report = decide(
        &Covered::default(),
        &new_items(&["serve"], &[], &[]),
        &BTreeMap::new(),
    );
    assert_eq!(
        report.names,
        vec![NameReport {
            name: "serve".to_string(),
            result: NameResult::NoAnswer,
        }]
    );
    assert!(report.unverified);
}

/// Pass shows: mixed uncovered names, commands and addresses are all reported
/// and make the result unverified.
/// Planted fault: only some categories are reported or a category does not
/// force unverified.
#[test]
fn mixed_names_commands_and_addresses_are_all_reported() {
    let report = decide(
        &Covered::default(),
        &new_items(&["zeta", "alpha"], &["run"], &["/new"]),
        &answers(&[
            ("alpha", CriticAnswer::MovedCode),
            ("zeta", CriticAnswer::MovedCode),
        ]),
    );
    assert_eq!(
        report.names,
        vec![
            NameReport {
                name: "alpha".to_string(),
                result: NameResult::MovedCode,
            },
            NameReport {
                name: "zeta".to_string(),
                result: NameResult::MovedCode,
            },
        ]
    );
    assert_eq!(report.commands, vec!["run".to_string()]);
    assert_eq!(report.addresses, vec!["/new".to_string()]);
    assert!(report.unverified);
}

/// Pass shows: categories are covered independently, so the same text covered
/// in one category stays uncovered in another.
/// Planted fault: a covered name covers a command or address with the same
/// text, or a covered command covers an address.
#[test]
fn categories_are_covered_independently() {
    let report = decide(
        &covered(&["build"], &[], &[]),
        &new_items(&["build"], &["build"], &["build"]),
        &answers(&[("build", CriticAnswer::MovedCode)]),
    );
    assert!(report.names.is_empty(), "covered name must not be reported");
    assert_eq!(report.commands, vec!["build".to_string()]);
    assert_eq!(report.addresses, vec!["build".to_string()]);
    assert!(report.unverified);

    let report = decide(
        &covered(&[], &["build"], &[]),
        &new_items(&["build"], &[], &["build"]),
        &BTreeMap::new(),
    );
    assert_eq!(
        report.names,
        vec![NameReport {
            name: "build".to_string(),
            result: NameResult::NoAnswer,
        }]
    );
    assert!(report.commands.is_empty());
    assert_eq!(report.addresses, vec!["build".to_string()]);
    assert!(report.unverified);
}

/// Pass shows: answers for covered or unmeasured names are ignored and never
/// appear in the report and never make the result unverified.
/// Planted fault: an answer for a covered or absent name creates a report entry
/// or forces unverified.
#[test]
fn answers_for_covered_or_unmeasured_names_are_ignored() {
    let report = decide(
        &covered(&["existing"], &[], &[]),
        &new_items(&["existing", "fresh"], &[], &[]),
        &answers(&[
            ("existing", CriticAnswer::NewBehavior),
            ("unmeasured", CriticAnswer::NewBehavior),
            ("fresh", CriticAnswer::MovedCode),
        ]),
    );
    assert_eq!(
        report.names,
        vec![NameReport {
            name: "fresh".to_string(),
            result: NameResult::MovedCode,
        }]
    );
    assert!(!report.unverified);
}

/// Pass shows: empty inputs produce empty lists and a not unverified report.
/// Planted fault: empty inputs produce unverified or a non-empty list.
#[test]
fn empty_inputs_produce_an_empty_verified_report() {
    let report = decide(&Covered::default(), &NewItems::default(), &BTreeMap::new());
    assert_eq!(
        report,
        Report {
            names: Vec::new(),
            commands: Vec::new(),
            addresses: Vec::new(),
            unverified: false,
        }
    );
    assert!(!report.unverified);
}

/// Pass shows: names, commands and addresses are reported in sorted order
/// independent of insertion order.
/// Planted fault: report order follows insertion order or is not deterministic.
#[test]
fn output_is_sorted_and_deterministic() {
    let names_answers = answers(&[
        ("a", CriticAnswer::MovedCode),
        ("b", CriticAnswer::MovedCode),
        ("c", CriticAnswer::MovedCode),
    ]);
    let first = decide(
        &Covered::default(),
        &new_items(&["b", "a", "c"], &["z", "x", "y"], &["/2", "/1"]),
        &names_answers,
    );
    let second = decide(
        &Covered::default(),
        &new_items(&["c", "b", "a"], &["y", "z", "x"], &["/1", "/2"]),
        &names_answers,
    );
    assert_eq!(first, second);
    assert_eq!(
        first
            .names
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>(),
        vec!["a", "b", "c"]
    );
    assert_eq!(
        first.commands,
        vec!["x".to_string(), "y".to_string(), "z".to_string()]
    );
    assert_eq!(first.addresses, vec!["/1".to_string(), "/2".to_string()]);
}

/// Pass shows: deciding leaves its inputs unchanged.
/// Planted fault: an input set or answer map is cleared or altered while
/// deciding.
#[test]
fn decide_does_not_mutate_its_inputs() {
    let covered = covered(&["old"], &["cmd"], &["/addr"]);
    let new = new_items(&["old", "new"], &["cmd", "newcmd"], &["/addr", "/new"]);
    let answers = answers(&[
        ("new", CriticAnswer::NewBehavior),
        ("old", CriticAnswer::MovedCode),
    ]);
    let covered_before = covered.clone();
    let new_before = new.clone();
    let answers_before = answers.clone();
    let report = decide(&covered, &new, &answers);
    assert_eq!(covered, covered_before);
    assert_eq!(new, new_before);
    assert_eq!(answers, answers_before);
    assert!(report.unverified);
}

/// Pass shows: a named example with exactly one passing entry in a complete
/// original list has an active pass.
/// Planted fault: a recorded pass is not recognized as an active pass.
#[test]
fn one_actively_passed_example_is_an_active_pass() {
    let example = identity("tests/test_example.rs", "example_serves");
    let original = TestList::complete([recorded(&example, Outcome::Passed)]);
    assert!(existing_examples_have_active_pass(&original, &[example]));
}

/// Pass shows: skipped, expected-failure and failed entries are not active
/// passes.
/// Planted fault: a non-passing outcome counts as an active pass.
#[test]
fn non_passing_outcomes_are_not_active_passes() {
    let example = identity("tests/test_example.rs", "example_serves");
    for outcome in [Outcome::Skipped, Outcome::ExpectedFailure, Outcome::Failed] {
        let original = TestList::complete([recorded(&example, outcome)]);
        assert!(
            !existing_examples_have_active_pass(&original, std::slice::from_ref(&example)),
            "{outcome:?}"
        );
    }
}

/// Pass shows: one named example without a passing result does not hide another
/// named example that passes.
/// Planted fault: the first non-passing example ends the check.
#[test]
fn another_uniquely_passing_example_still_counts() {
    let skipped = identity("tests/test_example.rs", "example_skipped");
    let passed = identity("tests/test_example.rs", "example_passed");
    let original = TestList::complete([
        recorded(&skipped, Outcome::Skipped),
        recorded(&passed, Outcome::Passed),
    ]);
    assert!(existing_examples_have_active_pass(
        &original,
        &[skipped, passed]
    ));
}

/// Pass shows: an incomplete original list has no active pass even when it
/// contains a passing entry.
/// Planted fault: an incomplete list is treated as evidence of an active pass.
#[test]
fn an_incomplete_original_list_has_no_active_pass() {
    let example = identity("tests/test_example.rs", "example_serves");
    let original = TestList::incomplete([recorded(&example, Outcome::Passed)]);
    assert!(!existing_examples_have_active_pass(&original, &[example]));
}

/// Pass shows: a duplicated identity entry is not a clear active pass, though
/// another uniquely passing example still counts.
/// Planted fault: duplicate entries are treated as one active pass.
#[test]
fn duplicate_entries_are_not_a_clean_active_pass() {
    let duplicated = identity("tests/test_example.rs", "example_serves");
    let unique = identity("tests/test_example.rs", "example_other");
    let twice_passed = TestList::complete([
        recorded(&duplicated, Outcome::Passed),
        recorded(&duplicated, Outcome::Passed),
    ]);
    assert!(!existing_examples_have_active_pass(
        &twice_passed,
        std::slice::from_ref(&duplicated)
    ));
    let mixed = TestList::complete([
        recorded(&duplicated, Outcome::Passed),
        recorded(&duplicated, Outcome::Failed),
    ]);
    assert!(!existing_examples_have_active_pass(
        &mixed,
        std::slice::from_ref(&duplicated)
    ));
    let with_unique = TestList::complete([
        recorded(&duplicated, Outcome::Passed),
        recorded(&duplicated, Outcome::Passed),
        recorded(&unique, Outcome::Passed),
    ]);
    assert!(existing_examples_have_active_pass(
        &with_unique,
        &[duplicated, unique]
    ));
}

/// Pass shows: no named examples means no active pass, and a named example
/// without an entry in the original list is not an active pass.
/// Planted fault: an unnamed passing test or a missing entry counts.
#[test]
fn empty_examples_and_missing_entries_have_no_active_pass() {
    let other = identity("tests/test_example.rs", "example_other");
    let original = TestList::complete([recorded(&other, Outcome::Passed)]);
    assert!(!existing_examples_have_active_pass(&original, &[]));
    let missing = identity("tests/test_example.rs", "example_missing");
    assert!(!existing_examples_have_active_pass(&original, &[missing]));
}

/// Pass shows: file, name and ordered parameters are part of the example
/// identity.
/// Planted fault: a pass for another file, another name or another parameter
/// list counts as the named example.
#[test]
fn example_identity_differences_are_respected() {
    let params = with_params("tests/test_example.rs", "example_serves", &["1", "2"]);
    let other_file = identity("tests/test_other.rs", "example_serves");
    let other_name = identity("tests/test_example.rs", "example_other");
    let original = TestList::complete([
        recorded(&params, Outcome::Passed),
        recorded(&other_file, Outcome::Passed),
        recorded(&other_name, Outcome::Passed),
    ]);
    assert!(existing_examples_have_active_pass(
        &original,
        std::slice::from_ref(&params)
    ));
    let one_param = with_params("tests/test_example.rs", "example_serves", &["1"]);
    assert!(!existing_examples_have_active_pass(&original, &[one_param]));
    let reversed = with_params("tests/test_example.rs", "example_serves", &["2", "1"]);
    assert!(!existing_examples_have_active_pass(&original, &[reversed]));
    let no_params = identity("tests/test_example.rs", "example_serves");
    assert!(!existing_examples_have_active_pass(&original, &[no_params]));
    let recorded_file = identity("tests/test_other.rs", "example_serves");
    assert!(existing_examples_have_active_pass(
        &original,
        &[recorded_file]
    ));
}
