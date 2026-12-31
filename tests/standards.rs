#![cfg(target_os = "linux")]
//! The quality critic must know the project's own rules without seeing the request.
//! Each test names what a pass shows and which planted fault it refuses.

use atlas_kernel::standards::{Mode, RULES_WIN, collect};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

const FIXED: [&str; 7] = [
    "CONTRIBUTING.md",
    "AGENTS.md",
    "CLAUDE.md",
    "CODING_STANDARDS.md",
    "STYLEGUIDE.md",
    "docs/standards.md",
    "docs/coding_standards.md",
];

const SMELL_NAMES: [&str; 12] = [
    "Mysterious Name",
    "Duplicated Code",
    "Feature Envy",
    "Data Clumps",
    "Primitive Obsession",
    "Repeated Switches",
    "Shotgun Surgery",
    "Divergent Change",
    "Speculative Generality",
    "Message Chains",
    "Middle Man",
    "Refused Bequest",
];

fn collect_json(root: &Path) -> Value {
    serde_json::to_value(collect(root).unwrap()).unwrap()
}

/// Pass shows: each of the seven fixed v5 standards names is read from the project root under
/// its own repo-relative path with its exact text, and turns the mode to repo_plus_baseline.
/// Planted fault: dropping any one v5 name (for example STYLEGUIDE.md) leaves no source.
#[test]
fn every_fixed_v5_candidate_is_collected() {
    for name in FIXED {
        let tmp = tempfile::tempdir().unwrap();
        let body = format!("rules for {name}");
        let file = tmp.path().join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, &body).unwrap();
        let context = collect(tmp.path()).unwrap();
        assert_eq!(context.mode, Mode::RepoPlusBaseline, "{name}");
        assert_eq!(context.sources.len(), 1, "{name}");
        assert_eq!(context.sources[0].path, name, "{name}");
        assert_eq!(context.sources[0].text, body, "{name}");
    }
}

/// Pass shows: the fixed candidates and every direct regular *.md file in docs/standards are
/// collected in deterministic path-sorted order, ignoring nested, non-markdown and non-regular
/// entries. Missing fixed candidates simply leave no source.
/// Planted faults: missing docs/standards/*.md, collecting nested or non-markdown entries, or
/// keeping filesystem order instead of a deterministic sort.
#[test]
fn all_sources_are_collected_in_deterministic_sorted_order() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    for name in FIXED {
        let file = root.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, format!("text for {name}")).unwrap();
    }
    let dir = root.join("docs/standards");
    fs::create_dir_all(dir.join("nested")).unwrap();
    fs::write(dir.join("z.md"), "z text").unwrap();
    fs::write(dir.join("a.md"), "a text").unwrap();
    fs::write(dir.join("m.md"), "m text").unwrap();
    fs::write(dir.join("notes.txt"), "not markdown").unwrap();
    fs::write(dir.join("upper.MD"), "wrong extension").unwrap();
    fs::write(dir.join("nested/deep.md"), "nested").unwrap();
    fs::create_dir(dir.join("folder.md")).unwrap();
    let first = collect(root).unwrap();
    assert_eq!(first.mode, Mode::RepoPlusBaseline);
    let got: Vec<_> = first
        .sources
        .iter()
        .map(|s| (s.path.as_str(), s.text.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("AGENTS.md", "text for AGENTS.md"),
            ("CLAUDE.md", "text for CLAUDE.md"),
            ("CODING_STANDARDS.md", "text for CODING_STANDARDS.md"),
            ("CONTRIBUTING.md", "text for CONTRIBUTING.md"),
            ("STYLEGUIDE.md", "text for STYLEGUIDE.md"),
            (
                "docs/coding_standards.md",
                "text for docs/coding_standards.md"
            ),
            ("docs/standards.md", "text for docs/standards.md"),
            ("docs/standards/a.md", "a text"),
            ("docs/standards/m.md", "m text"),
            ("docs/standards/z.md", "z text"),
        ]
    );
    assert_eq!(first, collect(root).unwrap());
    assert_eq!(collect_json(root), collect_json(root));
}

/// Pass shows: the quality-critic context contains only the collected standards as data, the
/// twelve named Fowler smells each with a nonempty fix, and the rules-win statement; collect
/// takes only the project root and the context has no request field or request-like content.
/// Planted faults: wrong smell count or missing smell, a smell without a fix, a missing
/// rules-win statement, an added request input or field, or collecting a request-like file.
#[test]
fn quality_context_contains_only_standards_smells_and_rules_win() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let rule = "PROJECT_RULE_keep_one_concept_together";
    fs::write(root.join("CONTRIBUTING.md"), rule).unwrap();
    fs::write(root.join("REQUEST.md"), "PRIVATE_REQUEST_do_not_reveal").unwrap();
    let value = collect_json(root);
    let object = value.as_object().unwrap();
    let mut keys: Vec<_> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["mode", "rules_win", "smells", "sources"]);
    assert!(!object.contains_key("request"));
    assert_eq!(value["mode"], json!("repo_plus_baseline"));
    assert_eq!(
        value["rules_win"],
        json!("The project's own rules win over the general smells.")
    );
    assert_eq!(
        RULES_WIN,
        "The project's own rules win over the general smells."
    );
    assert_eq!(
        value["sources"],
        json!([{"path": "CONTRIBUTING.md", "text": rule}])
    );
    let smells = value["smells"].as_array().unwrap();
    assert_eq!(smells.len(), 12);
    let names: Vec<_> = smells.iter().map(|s| s["name"].as_str().unwrap()).collect();
    assert_eq!(names, SMELL_NAMES);
    let mut fixes = BTreeSet::new();
    for smell in smells {
        assert_eq!(smell.as_object().unwrap().len(), 2);
        let fix = smell["fix"].as_str().unwrap();
        assert!(fix.len() >= 20, "{fix}");
        assert_ne!(fix, smell["name"].as_str().unwrap());
        assert!(fixes.insert(fix), "duplicate fix: {fix}");
    }
    let serialized = serde_json::to_string(&collect(root).unwrap()).unwrap();
    assert!(!serialized.contains("PRIVATE_REQUEST"));
    assert!(!serialized.contains("REQUEST.md"));
}

/// Pass shows: a project with no standards files is still reviewed with the general smells
/// alone: mode baseline_only, all twelve smells, no sources.
/// Planted faults: returning repo_plus_baseline, failing or returning no context without
/// sources, or dropping the baseline smells.
#[test]
fn project_without_standards_is_baseline_only() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("README.md"), "ordinary project readme").unwrap();
    fs::create_dir(root.join("docs")).unwrap();
    fs::write(root.join("docs/notes.md"), "not a standards directory").unwrap();
    let context = collect(root).unwrap();
    assert_eq!(context.mode, Mode::BaselineOnly);
    assert!(context.sources.is_empty());
    let value = serde_json::to_value(&context).unwrap();
    assert_eq!(value["mode"], json!("baseline_only"));
    assert_eq!(value["sources"], json!([]));
    assert_eq!(
        value["rules_win"],
        json!("The project's own rules win over the general smells.")
    );
    let names: Vec<_> = value["smells"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, SMELL_NAMES);
}

/// Pass shows: a symlink that reaches outside the project root leaks no content and adds no
/// source, whether it is a candidate name, the docs/standards directory or a file inside it.
/// Planted fault: following a symlink outside the root and including its text.
#[test]
fn escaping_symlinks_never_leak_content() {
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.md"), "OUTSIDE_SECRET_FILE").unwrap();
    fs::create_dir(outside.path().join("standards")).unwrap();
    fs::write(
        outside.path().join("standards/leak.md"),
        "OUTSIDE_SECRET_DIRECTORY",
    )
    .unwrap();

    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    symlink(outside.path().join("secret.md"), root.join("AGENTS.md")).unwrap();
    fs::create_dir(root.join("docs")).unwrap();
    symlink(
        outside.path().join("standards"),
        root.join("docs/standards"),
    )
    .unwrap();
    let context = collect(root).unwrap();
    assert_eq!(context.mode, Mode::BaselineOnly);
    let serialized = serde_json::to_string(&context).unwrap();
    assert!(!serialized.contains("OUTSIDE_SECRET_FILE"));
    assert!(!serialized.contains("OUTSIDE_SECRET_DIRECTORY"));

    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let dir = root.join("docs/standards");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("ok.md"), "inside text").unwrap();
    symlink(outside.path().join("secret.md"), dir.join("link.md")).unwrap();
    symlink(outside.path().join("missing.md"), dir.join("broken.md")).unwrap();
    let context = collect(root).unwrap();
    let paths: Vec<_> = context.sources.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(paths, ["docs/standards/ok.md"]);
    let serialized = serde_json::to_string(&context).unwrap();
    assert!(!serialized.contains("OUTSIDE_SECRET_FILE"));
    assert!(!serialized.contains("link.md"));
    assert!(!serialized.contains("broken.md"));
}

/// Pass shows: non-regular entries and files that cannot be decoded as text are skipped without
/// failing collection or suppressing valid sources.
/// Planted faults: opening a directory as a standards file, keeping invalid UTF-8, or aborting
/// the whole context because one candidate is unreadable.
#[test]
fn unreadable_sources_are_skipped_without_failing() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("CLAUDE.md")).unwrap();
    fs::write(root.join("CODING_STANDARDS.md"), [0xff, 0xfe, 0xc3, 0x28]).unwrap();
    fs::write(root.join("STYLEGUIDE.md"), "valid style").unwrap();
    let context = collect(root).unwrap();
    assert_eq!(context.mode, Mode::RepoPlusBaseline);
    let paths: Vec<_> = context.sources.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(paths, ["STYLEGUIDE.md"]);
    assert_eq!(context.sources[0].text, "valid style");
}

/// Pass shows: each source text is capped at 32 KiB, an ASCII tail past the cap is dropped, a
/// multibyte UTF-8 character cut by the cap is trimmed instead of corrupted, and a file exactly
/// at the cap is read whole.
/// Planted faults: unbounded reads, a wrong cap, or returning invalid or replacement text at
/// the truncation boundary.
#[test]
fn oversized_sources_are_bounded_at_32_kib() {
    let cap = 32 * 1024;
    assert_eq!(atlas_kernel::standards::MAX_SOURCE_BYTES, cap);
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let long = format!("{}TAIL_MARKER", "a".repeat(40_000));
    fs::write(root.join("AGENTS.md"), long).unwrap();
    let exact = "e".repeat(cap);
    fs::write(root.join("CLAUDE.md"), &exact).unwrap();
    let context = collect(root).unwrap();
    let agents = context
        .sources
        .iter()
        .find(|s| s.path == "AGENTS.md")
        .unwrap();
    assert_eq!(agents.text, "a".repeat(cap));
    assert!(!agents.text.contains("TAIL_MARKER"));
    let claude = context
        .sources
        .iter()
        .find(|s| s.path == "CLAUDE.md")
        .unwrap();
    assert_eq!(claude.text, exact);

    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("AGENTS.md"), "a".repeat(cap - 1) + "ღtail").unwrap();
    let context = collect(tmp.path()).unwrap();
    let text = &context.sources[0].text;
    assert!(text.len() <= cap);
    assert!(!text.contains('\u{fffd}'));
    assert_eq!(text, &"a".repeat(cap - 1));
}

/// Pass shows: an absent root or a regular file passed as root is refused rather than treated
/// as a project with no standards.
/// Planted fault: silently returning baseline_only for an invalid root.
#[test]
fn missing_or_non_directory_root_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(collect(&tmp.path().join("missing")).is_err());
    let file = tmp.path().join("not-a-dir");
    fs::write(&file, "x").unwrap();
    assert!(collect(&file).is_err());
}
