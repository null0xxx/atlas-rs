//! C2 decisions about written files and C3 result identity, at the public seam.
//! Each test states what a pass shows and which planted fault it refuses.

use atlas_kernel::writes::*;
use std::collections::BTreeMap;

fn environment() -> Environment {
    Environment {
        locale: "en_US.UTF-8".into(),
        time_zone: "UTC".into(),
        variables: BTreeMap::from([("CI".into(), "1".into()), ("LANG".into(), "C.UTF-8".into())]),
    }
}

fn identity() -> ResultIdentity {
    ResultIdentity {
        run: "run-1".into(),
        candidate: "candidate-1".into(),
        contract: "contract-1".into(),
        environment: environment(),
    }
}

/// Pass shows: a cache or build product the profile knows and Git does not
/// track leaves the check unaffected, so its pass and failure both count and
/// the report does not name it.
/// Planted fault: treating a written cache as handed over, replacing a check,
/// or missing a check.
#[test]
fn known_cache_or_build_product_has_no_effect() {
    let effect = decide_write(&WrittenFile::KnownCacheOrBuildProduct);
    assert_eq!(effect, WriteEffect::None);
    assert!(effect.pass_counts());
    assert!(effect.failure_counts());
    assert!(!effect.check_missing());
    assert!(!effect.names_file());
    assert!(!effect.replaced_part());
}

/// Pass shows: a handed-over file whose write the example did not declare as
/// stored data fails to count a pass, turns the check missing, still counts a
/// failure, and is named in the report.
/// Planted fault: counting a handed-over pass as passing, hiding the missing
/// check, discarding a failure, or omitting the file name.
#[test]
fn handed_over_file_pass_does_not_count_and_failure_still_counts() {
    let effect = decide_write(&WrittenFile::HandedOver {
        read_by_example: false,
    });
    assert_eq!(effect, WriteEffect::PassDoesNotCount);
    assert!(!effect.pass_counts());
    assert!(effect.failure_counts());
    assert!(effect.check_missing());
    assert!(effect.names_file());
    assert!(!effect.replaced_part());
}

/// Pass shows: a handed-over file named with `read` as stored data by the
/// example is allowed for that example, so its pass and failure count and the
/// report does not name it.
/// Planted fault: denying a write the example declared it reads as stored
/// data.
#[test]
fn handed_over_file_read_by_example_is_allowed() {
    let effect = decide_write(&WrittenFile::HandedOver {
        read_by_example: true,
    });
    assert_eq!(effect, WriteEffect::AllowedForExample);
    assert!(effect.pass_counts());
    assert!(effect.failure_counts());
    assert!(!effect.check_missing());
    assert!(!effect.names_file());
    assert!(!effect.replaced_part());
}

/// Pass shows: a new file written on the original is a named replaced part
/// even when the approval flag is false, because the original is discovered
/// and named in approval regardless of the flag.
/// Planted fault: treating an original new file as not a replaced part, or
/// letting the approval flag downgrade it to an unnamed file.
#[test]
fn new_file_on_original_is_named_replaced_part_without_approval_name() {
    let effect = decide_write(&WrittenFile::NewFile {
        side: Side::Original,
        named_in_approval: false,
    });
    assert_eq!(effect, WriteEffect::NamedReplacedPart);
    assert!(effect.pass_counts());
    assert!(effect.failure_counts());
    assert!(!effect.check_missing());
    assert!(effect.names_file());
    assert!(effect.replaced_part());
}

/// Pass shows: a new file written on the original is a named replaced part
/// when the approval names it, and its pass and failure both count while the
/// report names it and marks it as a replaced part.
/// Planted fault: treating an approved original new file as no effect or as
/// missing checks instead of a replaced part.
#[test]
fn new_file_on_original_is_named_replaced_part_when_approval_names_it() {
    let effect = decide_write(&WrittenFile::NewFile {
        side: Side::Original,
        named_in_approval: true,
    });
    assert_eq!(effect, WriteEffect::NamedReplacedPart);
    assert!(effect.pass_counts());
    assert!(effect.failure_counts());
    assert!(!effect.check_missing());
    assert!(effect.names_file());
    assert!(effect.replaced_part());
}

/// Pass shows: a new file written on the candidate and named in the approval
/// is a replaced part whose pass and failure still count and whose file is
/// named in the report.
/// Planted fault: failing to recognize a candidate file named in approval as
/// a replaced part.
#[test]
fn new_file_on_candidate_named_in_approval_is_replaced_part() {
    let effect = decide_write(&WrittenFile::NewFile {
        side: Side::Candidate,
        named_in_approval: true,
    });
    assert_eq!(effect, WriteEffect::NamedReplacedPart);
    assert!(effect.pass_counts());
    assert!(effect.failure_counts());
    assert!(!effect.check_missing());
    assert!(effect.names_file());
    assert!(effect.replaced_part());
}

/// Pass shows: a new file written on the candidate and not named in approval
/// makes the checks that ran with it missing, neither pass nor failure counts,
/// and the report names the file.
/// Planted fault: counting an unnamed new candidate file as a passing or
/// failing check, or omitting the file name.
#[test]
fn new_file_on_candidate_unnamed_makes_checks_missing() {
    let effect = decide_write(&WrittenFile::NewFile {
        side: Side::Candidate,
        named_in_approval: false,
    });
    assert_eq!(effect, WriteEffect::ChecksMissing);
    assert!(!effect.pass_counts());
    assert!(!effect.failure_counts());
    assert!(effect.check_missing());
    assert!(effect.names_file());
    assert!(!effect.replaced_part());
}

/// Pass shows: an example test writing a cache, build product or temporary
/// file the profile knows and Git does not track has no effect.
/// Planted fault: making a known example cache write invalidate the run.
#[test]
fn example_write_from_known_cache_build_or_temporary_has_no_effect() {
    assert_eq!(decide_example_write(true), ExampleWriteEffect::None);
}

/// Pass shows: an example test writing any other file runs passed by E5 do not
/// count and leave the criterion unverified, on the original and candidate
/// alike.
/// Planted fault: counting an example write of another file as a passing run.
#[test]
fn example_write_of_any_other_file_makes_run_not_count() {
    assert_eq!(
        decide_example_write(false),
        ExampleWriteEffect::RunDoesNotCount
    );
}

/// Pass shows: two result identities with equal run, candidate, contract and
/// environment count as the same result.
/// Planted fault: an implementation whose equality rejects identical
/// identities.
#[test]
fn identical_result_identities_count() {
    assert!(result_counts(&identity(), &identity()));
}

/// Pass shows: a result from another run is not reused, even when candidate,
/// contract and environment are equal.
/// Planted fault: an implementation that ignores the run in the identity.
#[test]
fn result_from_another_run_does_not_count() {
    let current = ResultIdentity {
        run: "run-2".into(),
        ..identity()
    };
    assert!(!result_counts(&identity(), &current));
}

/// Pass shows: a result for another candidate does not count.
/// Planted fault: an implementation that ignores the candidate in the
/// identity.
#[test]
fn result_for_another_candidate_does_not_count() {
    let current = ResultIdentity {
        candidate: "candidate-2".into(),
        ..identity()
    };
    assert!(!result_counts(&identity(), &current));
}

/// Pass shows: a result from another contract does not count.
/// Planted fault: an implementation that ignores the contract in the
/// identity.
#[test]
fn result_for_another_contract_does_not_count() {
    let current = ResultIdentity {
        contract: "contract-2".into(),
        ..identity()
    };
    assert!(!result_counts(&identity(), &current));
}

/// Pass shows: any environment difference makes identities differ, so a result
/// counted under another locale is not reused.
/// Planted fault: an implementation that ignores the environment or its
/// locale.
#[test]
fn result_with_another_locale_does_not_count() {
    let mut env = environment();
    env.locale = "ka_GE.UTF-8".into();
    let current = ResultIdentity {
        environment: env,
        ..identity()
    };
    assert!(!result_counts(&identity(), &current));
}

/// Pass shows: a changed time zone makes identities differ.
/// Planted fault: an implementation that ignores the time zone.
#[test]
fn result_with_another_time_zone_does_not_count() {
    let mut env = environment();
    env.time_zone = "Asia/Tbilisi".into();
    let current = ResultIdentity {
        environment: env,
        ..identity()
    };
    assert!(!result_counts(&identity(), &current));
}

/// Pass shows: changing a variable name (and so the variable set) makes
/// identities differ.
/// Planted fault: an implementation that ignores variable names or the set of
/// variables.
#[test]
fn result_with_another_variable_name_does_not_count() {
    let mut env = environment();
    env.variables.remove("CI");
    env.variables.insert("OTHER".into(), "1".into());
    let current = ResultIdentity {
        environment: env,
        ..identity()
    };
    assert!(!result_counts(&identity(), &current));
}

/// Pass shows: adding a variable makes identities differ.
/// Planted fault: an implementation that ignores added variables.
#[test]
fn result_with_an_added_variable_does_not_count() {
    let mut env = environment();
    env.variables.insert("EXTRA".into(), "1".into());
    let current = ResultIdentity {
        environment: env,
        ..identity()
    };
    assert!(!result_counts(&identity(), &current));
}

/// Pass shows: changing a variable value makes identities differ.
/// Planted fault: an implementation that ignores variable values.
#[test]
fn result_with_another_variable_value_does_not_count() {
    let mut env = environment();
    env.variables.insert("CI".into(), "0".into());
    let current = ResultIdentity {
        environment: env,
        ..identity()
    };
    assert!(!result_counts(&identity(), &current));
}

/// Pass shows: environments with the same locale, time zone and variable pairs
/// are equal and their results count, whatever order the variables were
/// inserted in.
/// Planted fault: an implementation whose environment equality depends on
/// insertion order.
#[test]
fn environment_variable_insertion_order_is_irrelevant() {
    let mut reversed = Environment {
        locale: "en_US.UTF-8".into(),
        time_zone: "UTC".into(),
        variables: BTreeMap::new(),
    };
    reversed.variables.insert("LANG".into(), "C.UTF-8".into());
    reversed.variables.insert("CI".into(), "1".into());
    assert_eq!(environment(), reversed);
    let current = ResultIdentity {
        environment: reversed,
        ..identity()
    };
    assert!(result_counts(&identity(), &current));
}

/// Pass shows: the empty default environment is valid and equality
/// distinguishes it from an environment carrying a variable.
/// Planted fault: an implementation that treats the default environment as
/// equal to one with variables.
#[test]
fn default_environment_is_empty_and_distinct() {
    let empty = Environment::default();
    assert_eq!(empty.locale, "");
    assert_eq!(empty.time_zone, "");
    assert!(empty.variables.is_empty());
    let mut env = environment();
    env.variables.clear();
    env.locale.clear();
    env.time_zone.clear();
    assert_eq!(empty, env);
    let current = ResultIdentity {
        environment: Environment::default(),
        ..identity()
    };
    assert!(!result_counts(&identity(), &current));
}
