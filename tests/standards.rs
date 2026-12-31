#![cfg(target_os = "linux")]
//! The quality critic must know the project's own rules without seeing the request.
//! Each test names what a pass shows and which planted fault it refuses.

use atlas_kernel::standards::{
    Context, MAX_SOURCE_BYTES, MAX_TOTAL_BYTES, Mode, RULES_WIN, SkipReason, collect,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{PermissionsExt, symlink};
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

fn skipped(context: &Context) -> Vec<(&str, SkipReason)> {
    context
        .skipped
        .iter()
        .map(|entry| (entry.path.as_str(), entry.reason))
        .collect()
}

/// Pass shows: each of the seven fixed v5 standards names is read from the project root under
/// its own repo-relative path with its exact text, is not marked truncated, and turns the mode
/// to repo_plus_baseline.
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
        assert!(!context.sources[0].truncated, "{name}");
        assert!(context.skipped.is_empty(), "{name}");
    }
}

/// Pass shows: the fixed candidates and every direct regular *.md file in docs/standards are
/// collected in deterministic path-sorted order, ignoring nested, non-markdown entries and
/// reporting a non-regular *.md entry in skipped with its path and reason. Missing fixed
/// candidates simply leave no source and no skipped entry.
/// Planted faults: missing docs/standards/*.md, collecting nested or non-markdown entries,
/// keeping filesystem order instead of a deterministic sort, or dropping a skipped entry
/// silently.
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
        .map(|s| (s.path.as_str(), s.text.as_str(), s.truncated))
        .collect();
    assert_eq!(
        got,
        [
            ("AGENTS.md", "text for AGENTS.md", false),
            ("CLAUDE.md", "text for CLAUDE.md", false),
            ("CODING_STANDARDS.md", "text for CODING_STANDARDS.md", false),
            ("CONTRIBUTING.md", "text for CONTRIBUTING.md", false),
            ("STYLEGUIDE.md", "text for STYLEGUIDE.md", false),
            (
                "docs/coding_standards.md",
                "text for docs/coding_standards.md",
                false
            ),
            ("docs/standards.md", "text for docs/standards.md", false),
            ("docs/standards/a.md", "a text", false),
            ("docs/standards/m.md", "m text", false),
            ("docs/standards/z.md", "z text", false),
        ]
    );
    assert_eq!(
        skipped(&first),
        [("docs/standards/folder.md", SkipReason::NotRegularFile)]
    );
    assert_eq!(first, collect(root).unwrap());
}

/// Pass shows: the quality-critic context contains only the collected standards as data, the
/// twelve named Fowler smells each with a nonempty fix, the rules-win statement and an empty
/// skipped list; collect takes only the project root and the context has no request field or
/// request-like content.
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
    assert_eq!(keys, ["mode", "rules_win", "skipped", "smells", "sources"]);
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
        json!([{"path": "CONTRIBUTING.md", "text": rule, "truncated": false}])
    );
    assert_eq!(value["skipped"], json!([]));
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
/// alone: mode baseline_only, all twelve smells, no sources and no skipped entries.
/// Planted faults: returning repo_plus_baseline, failing or returning no context without
/// sources, dropping the baseline smells, or inventing a skipped entry for an absent name.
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
    assert!(context.skipped.is_empty());
    let value = serde_json::to_value(&context).unwrap();
    assert_eq!(value["mode"], json!("baseline_only"));
    assert_eq!(value["sources"], json!([]));
    assert_eq!(value["skipped"], json!([]));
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
/// source, whether it is a candidate name, the docs/standards directory or a file inside it,
/// and each refused path is returned in skipped with its repo-relative path and symlink reason.
/// Planted fault: following a symlink outside the root and including its text, or dropping the
/// refused links without telling the caller.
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
    assert!(context.sources.is_empty());
    assert_eq!(
        skipped(&context),
        [
            ("AGENTS.md", SkipReason::Symlink),
            ("docs/standards", SkipReason::Symlink),
        ]
    );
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
    assert_eq!(
        skipped(&context),
        [
            ("docs/standards/broken.md", SkipReason::Symlink),
            ("docs/standards/link.md", SkipReason::Symlink),
        ]
    );
    let serialized = serde_json::to_string(&context).unwrap();
    assert!(!serialized.contains("OUTSIDE_SECRET_FILE"));
}

/// Pass shows: non-regular entries and files that cannot be decoded as text are refused without
/// failing collection or suppressing valid sources, and each refused source is reported in
/// skipped with its repo-relative path and reason.
/// Planted faults: opening a directory as a standards file, keeping invalid UTF-8, aborting
/// the whole context because one candidate is unreadable, or dropping a skipped source
/// silently.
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
    assert_eq!(
        skipped(&context),
        [
            ("CLAUDE.md", SkipReason::NotRegularFile),
            ("CODING_STANDARDS.md", SkipReason::InvalidUtf8),
        ]
    );
}

/// Pass shows: fixed candidates under a parent path that is a regular file (ENOTDIR) are
/// treated as missing, not reported in skipped, and the project stays baseline_only.
/// Planted fault: reporting a name that does not exist as a skipped source, or failing
/// collection when docs is a regular file.
#[test]
fn candidate_under_non_directory_parent_is_not_reported_skipped() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("docs"), "regular file where a directory would be").unwrap();
    let context = collect(root).unwrap();
    assert_eq!(context.mode, Mode::BaselineOnly);
    assert!(context.sources.is_empty());
    assert!(context.skipped.is_empty());
}

/// Pass shows: the owner's symlinked CONTRIBUTING.md (a link to the project's own
/// .github/CONTRIBUTING.md) is reported in skipped with path CONTRIBUTING.md and reason
/// symlink, the project stays baseline_only with no sources, and the linked text is not read.
/// Planted faults: following the symlink and collecting its target as a source, or reporting
/// a project with rules as if it had none without saying the source was skipped.
#[test]
fn project_symlinked_contributing_is_reported_as_skipped() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join(".github")).unwrap();
    fs::write(
        root.join(".github/CONTRIBUTING.md"),
        "PROJECT_RULE_hidden_behind_link",
    )
    .unwrap();
    symlink(".github/CONTRIBUTING.md", root.join("CONTRIBUTING.md")).unwrap();
    let context = collect(root).unwrap();
    assert_eq!(context.mode, Mode::BaselineOnly);
    assert!(context.sources.is_empty());
    assert_eq!(
        skipped(&context),
        [("CONTRIBUTING.md", SkipReason::Symlink)]
    );
    let value = serde_json::to_value(&context).unwrap();
    assert_eq!(
        value["skipped"],
        json!([{"path": "CONTRIBUTING.md", "reason": "symlink"}])
    );
    let serialized = serde_json::to_string(&context).unwrap();
    assert!(!serialized.contains("PROJECT_RULE_hidden_behind_link"));
}

/// Pass shows: the owner's AGENTS.md with an invalid UTF-8 byte is reported in skipped with
/// path AGENTS.md and reason invalid_utf8, while the project stays baseline_only with no
/// collected source.
/// Planted faults: decoding invalid bytes lossily, keeping the file as a source, or dropping
/// the skipped source without telling the caller.
#[test]
fn invalid_utf8_agents_is_reported_as_skipped() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("AGENTS.md"), b"rule one \xff end").unwrap();
    let context = collect(root).unwrap();
    assert_eq!(context.mode, Mode::BaselineOnly);
    assert!(context.sources.is_empty());
    assert_eq!(skipped(&context), [("AGENTS.md", SkipReason::InvalidUtf8)]);
    let value = serde_json::to_value(&context).unwrap();
    assert_eq!(
        value["skipped"],
        json!([{"path": "AGENTS.md", "reason": "invalid_utf8"}])
    );
}

/// Pass shows: a source containing a NUL byte is refused as binary and reported in skipped
/// with its path, while a valid source is still collected and the mode stays
/// repo_plus_baseline.
/// Planted fault: accepting a file with a NUL byte as a standards source.
#[test]
fn nul_byte_source_is_reported_binary_and_valid_sources_remain() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("AGENTS.md"), b"NUL_SOURCE_CONTENT\0rest").unwrap();
    fs::write(root.join("STYLEGUIDE.md"), "valid style").unwrap();
    let context = collect(root).unwrap();
    assert_eq!(context.mode, Mode::RepoPlusBaseline);
    let paths: Vec<_> = context.sources.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(paths, ["STYLEGUIDE.md"]);
    assert_eq!(context.sources[0].text, "valid style");
    assert_eq!(skipped(&context), [("AGENTS.md", SkipReason::Binary)]);
    let value = serde_json::to_value(&context).unwrap();
    assert_eq!(
        value["skipped"],
        json!([{"path": "AGENTS.md", "reason": "binary"}])
    );
    let serialized = serde_json::to_string(&context).unwrap();
    assert!(!serialized.contains("NUL_SOURCE_CONTENT"));
}

/// Pass shows: a NUL byte at the first byte past the per-file cap is still seen as binary:
/// AGENTS.md is reported in skipped as binary and the project stays baseline_only.
/// Planted fault: truncating to the cap before scanning for NUL bytes, which would keep the
/// source as valid text marked truncated.
#[test]
fn nul_byte_just_past_per_file_cap_is_still_binary() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(
        root.join("AGENTS.md"),
        format!("{}\0", "a".repeat(MAX_SOURCE_BYTES)),
    )
    .unwrap();
    let context = collect(root).unwrap();
    assert_eq!(context.mode, Mode::BaselineOnly);
    assert!(context.sources.is_empty());
    assert_eq!(skipped(&context), [("AGENTS.md", SkipReason::Binary)]);
}

/// Pass shows: a source that exists but cannot be opened is reported in skipped as unreadable
/// and leaves the project baseline_only; collection does not fail.
/// Planted fault: aborting collection on an EACCES open, or dropping the unreadable source
/// without reporting it.
#[test]
fn unreadable_source_is_reported_as_skipped() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let path = root.join("AGENTS.md");
    fs::write(&path, "unreadable rule").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::File::open(&path).is_ok() {
        // A privileged test process can open mode 000 files; nothing to assert there.
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        return;
    }
    let context = collect(root).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(context.mode, Mode::BaselineOnly);
    assert!(context.sources.is_empty());
    assert_eq!(skipped(&context), [("AGENTS.md", SkipReason::Unreadable)]);
    let value = serde_json::to_value(&context).unwrap();
    assert_eq!(
        value["skipped"],
        json!([{"path": "AGENTS.md", "reason": "unreadable"}])
    );
}

/// Pass shows: an existing docs/standards that cannot be opened because it has no permissions
/// is reported in skipped with path docs/standards and reason unreadable, while absent fixed
/// candidates stay unreported.
/// Planted fault: ending the docs/standards listing silently on an open error.
#[test]
fn docs_standards_open_error_is_reported_unreadable() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let dir = root.join("docs/standards");
    fs::create_dir_all(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read_dir(&dir).is_ok() {
        // A privileged test process can open mode 000 directories.
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }
    let context = collect(root).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(context.mode, Mode::BaselineOnly);
    assert!(context.sources.is_empty());
    assert_eq!(
        skipped(&context),
        [("docs/standards", SkipReason::Unreadable)]
    );
}

/// Pass shows: an existing docs/standards that is not a directory is reported in skipped with
/// path docs/standards and a stable reason, while absent docs/standards produces no skipped
/// entry.
/// Planted faults: quietly ending the docs/standards listing on an open error, or reporting
/// an absent docs/standards directory as skipped.
#[test]
fn docs_standards_non_directory_is_reported_skipped() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("docs")).unwrap();
    fs::write(root.join("docs/standards"), "regular file, not a directory").unwrap();
    let context = collect(root).unwrap();
    assert_eq!(context.mode, Mode::BaselineOnly);
    assert!(context.sources.is_empty());
    assert_eq!(
        skipped(&context),
        [("docs/standards", SkipReason::NotDirectory)]
    );
    let value = serde_json::to_value(&context).unwrap();
    assert_eq!(
        value["skipped"],
        json!([{"path": "docs/standards", "reason": "not_directory"}])
    );

    let tmp = tempfile::tempdir().unwrap();
    fs::create_dir(tmp.path().join("docs")).unwrap();
    let context = collect(tmp.path()).unwrap();
    assert_eq!(context.mode, Mode::BaselineOnly);
    assert!(context.sources.is_empty());
    assert!(context.skipped.is_empty());
}

/// Pass shows: a project with standards only in docs/standards/*.md is repo_plus_baseline,
/// while a project whose only standards file is skipped stays baseline_only and returns the
/// skipped entry.
/// Planted faults: requiring a fixed candidate for repo_plus_baseline, or losing the skipped
/// entry when no source survives.
#[test]
fn docs_standards_only_project_uses_repo_plus_baseline() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let dir = root.join("docs/standards");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.md"), "docs-only rule").unwrap();
    let context = collect(root).unwrap();
    assert_eq!(context.mode, Mode::RepoPlusBaseline);
    assert_eq!(context.sources.len(), 1);
    assert_eq!(context.sources[0].path, "docs/standards/a.md");
    assert_eq!(context.sources[0].text, "docs-only rule");
    assert!(context.skipped.is_empty());

    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let dir = root.join("docs/standards");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("bad.md"), [0xff, 0xfe]).unwrap();
    let context = collect(root).unwrap();
    assert_eq!(context.mode, Mode::BaselineOnly);
    assert!(context.sources.is_empty());
    assert_eq!(
        skipped(&context),
        [("docs/standards/bad.md", SkipReason::InvalidUtf8)]
    );
}

/// Pass shows: a docs/standards entry whose name is not valid UTF-8 but ends in the raw
/// bytes `.md` is reported in skipped with a valid UTF-8 repo-relative path and reason
/// invalid_name, valid sibling sources are still collected, and a non-markdown non-UTF-8
/// entry is ignored.
/// Planted fault: silently dropping a non-UTF-8 `*.md` name, which would make a project with
/// rules look like a project without any.
#[test]
fn non_utf8_markdown_name_is_reported_invalid_name() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let dir = root.join("docs/standards");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("ok.md"), "valid rule").unwrap();
    let bad_md = OsString::from_vec(b"\xff.md".to_vec());
    fs::write(dir.join(&bad_md), "unreadable name rule").unwrap();
    let bad_other = OsString::from_vec(b"\xfe.txt".to_vec());
    fs::write(dir.join(&bad_other), "not markdown").unwrap();
    let context = collect(root).unwrap();
    assert_eq!(context.mode, Mode::RepoPlusBaseline);
    let paths: Vec<_> = context.sources.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(paths, ["docs/standards/ok.md"]);
    assert_eq!(context.sources[0].text, "valid rule");
    let expected = format!(
        "{}/{}",
        "docs/standards",
        String::from_utf8_lossy(bad_md.as_bytes())
    );
    assert_eq!(
        skipped(&context),
        [(expected.as_str(), SkipReason::InvalidName)]
    );
    assert!(std::str::from_utf8(context.skipped[0].path.as_bytes()).is_ok());
    let value = serde_json::to_value(&context).unwrap();
    assert_eq!(
        value["skipped"],
        json!([{"path": expected, "reason": "invalid_name"}])
    );
    let serialized = serde_json::to_string(&context).unwrap();
    assert!(!serialized.contains("unreadable name rule"));
}

/// Pass shows: each source text is capped at 32 KiB, an ASCII tail past the cap is dropped and
/// marked truncated, a multibyte UTF-8 character cut by the cap is trimmed instead of corrupted
/// and still marked truncated, and a file exactly at the cap is read whole and marked not
/// truncated.
/// Planted faults: unbounded reads, a wrong cap, a missing truncation mark, or returning
/// invalid or replacement text at the truncation boundary.
#[test]
fn oversized_sources_are_bounded_at_32_kib() {
    let cap = MAX_SOURCE_BYTES;
    assert_eq!(cap, 32 * 1024);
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
    assert!(agents.truncated);
    let claude = context
        .sources
        .iter()
        .find(|s| s.path == "CLAUDE.md")
        .unwrap();
    assert_eq!(claude.text, exact);
    assert!(!claude.truncated);

    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("AGENTS.md"), "a".repeat(cap - 1) + "ღtail").unwrap();
    let context = collect(tmp.path()).unwrap();
    let text = &context.sources[0].text;
    assert!(text.len() <= cap);
    assert!(!text.contains('\u{fffd}'));
    assert_eq!(text, &"a".repeat(cap - 1));
    assert!(context.sources[0].truncated);
}

/// Pass shows: the total returned source text never exceeds MAX_TOTAL_BYTES; sources are taken
/// whole in deterministic processing order (fixed candidates then sorted docs/standards), each
/// left-out file is reported in skipped with its path and reason total_limit, and repeating
/// collection yields the same partition.
/// Planted faults: applying only the per-file cap without a total limit, including a partial
/// file, processing in filesystem order, or silently dropping files beyond the budget.
#[test]
fn total_limit_caps_returned_bytes_and_reports_left_out_sources() {
    assert_eq!(MAX_TOTAL_BYTES, 256 * 1024);
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let cap = MAX_SOURCE_BYTES;
    fs::write(root.join("AGENTS.md"), "a".repeat(cap)).unwrap();
    fs::write(root.join("CLAUDE.md"), "c".repeat(cap)).unwrap();
    let dir = root.join("docs/standards");
    fs::create_dir_all(&dir).unwrap();
    for i in 0..8u8 {
        fs::write(
            dir.join(format!("f{i}.md")),
            ((b'a' + i) as char).to_string().repeat(cap),
        )
        .unwrap();
    }
    let context = collect(root).unwrap();
    let total: usize = context.sources.iter().map(|s| s.text.len()).sum();
    assert_eq!(total, MAX_TOTAL_BYTES);
    let paths: Vec<_> = context.sources.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "AGENTS.md",
            "CLAUDE.md",
            "docs/standards/f0.md",
            "docs/standards/f1.md",
            "docs/standards/f2.md",
            "docs/standards/f3.md",
            "docs/standards/f4.md",
            "docs/standards/f5.md",
        ]
    );
    assert!(
        context.sources.iter().all(|s| s.text.len() == cap),
        "each included source is returned whole"
    );
    assert_eq!(
        skipped(&context),
        [
            ("docs/standards/f6.md", SkipReason::TotalLimit),
            ("docs/standards/f7.md", SkipReason::TotalLimit),
        ]
    );
    assert_eq!(context, collect(root).unwrap());
}

/// Pass shows: a source that would overflow the remaining total budget is refused whole as
/// total_limit both when its metadata size shows it cannot fit and when an oversized file is
/// only known to overflow after the per-file cap is applied, while a later smaller source still
/// fits; no partial source is ever returned.
/// Planted fault: accepting a truncated or partial source past the remaining budget, or
/// dropping the refused source without a total_limit entry.
#[test]
fn total_limit_refuses_oversized_source_after_read_and_keeps_later_small_source() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let dir = root.join("docs/standards");
    fs::create_dir_all(&dir).unwrap();
    let cap = MAX_SOURCE_BYTES;
    for i in 0..7u8 {
        fs::write(
            dir.join(format!("{}.md", (b'a' + i) as char)),
            "a".repeat(cap),
        )
        .unwrap();
    }
    fs::write(dir.join("h.md"), "h".repeat(100)).unwrap();
    fs::write(dir.join("i.md"), "i".repeat(cap + 10_000)).unwrap();
    fs::write(dir.join("j.md"), "tail").unwrap();
    fs::write(dir.join("k.md"), "k".repeat(cap)).unwrap();
    fs::write(dir.join("l.md"), "z").unwrap();
    let context = collect(root).unwrap();
    let total: usize = context.sources.iter().map(|s| s.text.len()).sum();
    assert_eq!(total, 7 * cap + 100 + 4 + 1);
    let paths: Vec<_> = context.sources.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "docs/standards/a.md",
            "docs/standards/b.md",
            "docs/standards/c.md",
            "docs/standards/d.md",
            "docs/standards/e.md",
            "docs/standards/f.md",
            "docs/standards/g.md",
            "docs/standards/h.md",
            "docs/standards/j.md",
            "docs/standards/l.md",
        ]
    );
    assert_eq!(
        skipped(&context),
        [
            ("docs/standards/i.md", SkipReason::TotalLimit),
            ("docs/standards/k.md", SkipReason::TotalLimit),
        ]
    );
    assert_eq!(context, collect(root).unwrap());
}

/// Pass shows: with 3,000 docs/standards files the collection stays bounded by MAX_TOTAL_BYTES,
/// includes a deterministic prefix in sorted order, and reports every left-out file in skipped
/// with reason total_limit instead of returning about 98 MB.
/// Planted faults: no total limit, including files past the total limit in the returned context,
/// processing in filesystem order, or dropping the extra files without reporting them.
#[test]
fn total_limit_bounds_many_docs_standards_files() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let dir = root.join("docs/standards");
    fs::create_dir_all(&dir).unwrap();
    for i in 0..3000 {
        fs::write(dir.join(format!("f{i:04}.md")), "x".repeat(100)).unwrap();
    }
    let context = collect(root).unwrap();
    let total: usize = context.sources.iter().map(|s| s.text.len()).sum();
    assert!(total <= MAX_TOTAL_BYTES);
    let fit = MAX_TOTAL_BYTES / 100;
    assert_eq!(context.sources.len(), fit);
    assert_eq!(total, fit * 100);
    assert_eq!(
        context.sources.first().unwrap().path,
        "docs/standards/f0000.md"
    );
    assert_eq!(
        context.sources.last().unwrap().path,
        format!("docs/standards/f{:04}.md", fit - 1)
    );
    assert_eq!(context.skipped.len(), 3000 - fit);
    assert!(
        context
            .skipped
            .iter()
            .all(|entry| entry.reason == SkipReason::TotalLimit)
    );
    assert_eq!(
        context.skipped.first().unwrap().path,
        format!("docs/standards/f{:04}.md", fit)
    );
    assert_eq!(
        context.skipped.last().unwrap().path,
        "docs/standards/f2999.md"
    );
    assert_eq!(context, collect(root).unwrap());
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
