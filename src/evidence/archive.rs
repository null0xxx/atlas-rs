//! Offline, read-only audit. The caller chooses a stable, trusted parent directory.
//! No commands or paths declared by artifacts are ever evaluated.
use super::Run;
use rustix::fs::{Mode, OFlags, open, openat};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};

pub const FILES: [&str; 8] = [
    "state.json",
    "log.jsonl",
    "diff.patch",
    "det_evidence.json",
    "critic_correctness.json",
    "critic_code_quality.json",
    "critic_security.json",
    "merged_critic.json",
];
const DIMS: [&str; 6] = [
    "CORRECTNESS",
    "CODE-QUALITY",
    "SECURITY",
    "TEST-ADEQUACY",
    "DOES-IT-RUN",
    "REQUIREMENTS-COVERAGE",
];
const LIMIT: u64 = 1024 * 1024;
#[derive(Debug, Serialize, PartialEq, Eq)]
pub enum Outcome {
    Consistent,
    Blocked,
    Incomplete,
    Contradiction,
}
#[derive(Debug, Serialize)]
pub struct Audit {
    pub outcome: Outcome,
    pub capture: String,
    pub tests: u64,
    pub refine: u8,
    pub duplicate_critic_bytes: bool,
    pub issues: Vec<&'static str>,
    pub recorded_output: Option<String>,
}
#[derive(Deserialize)]
struct Stage {
    status: String,
}
type Stages = std::collections::BTreeMap<String, Stage>;
fn unique_stages<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Stages, D::Error> {
    struct Unique;
    impl<'de> serde::de::Visitor<'de> for Unique {
        type Value = Stages;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("unique stages")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Stages, A::Error> {
            let mut result = Stages::new();
            while let Some((key, value)) = map.next_entry()? {
                if result.insert(key, value).is_some() || result.len() > 9 {
                    return Err(serde::de::Error::custom("invalid stages"));
                }
            }
            Ok(result)
        }
    }
    d.deserialize_map(Unique)
}
#[derive(Deserialize)]
struct State {
    #[serde(deserialize_with = "unique_stages")]
    stages: Stages,
    run_id: String,
    baseline_sha: String,
    current_state: String,
    refine_passes: u8,
    verify_cmd: String,
    intent: String,
    scope_paths: Vec<String>,
    success_criteria: Vec<String>,
}
#[derive(Deserialize)]
struct Entry {
    run_id: String,
    stage: String,
    verdict: Option<String>,
}
#[derive(Deserialize, PartialEq, Eq, PartialOrd, Ord, Clone)]
#[serde(deny_unknown_fields)]
struct Defect {
    id: String,
    category: String,
    severity: String,
    location: String,
    fix: String,
    description: Option<String>,
}
impl Defect {
    fn blocking(&self) -> bool {
        matches!(self.severity.as_str(), "HIGH" | "CRITICAL")
    }
    fn valid(&self) -> bool {
        DIMS.contains(&self.category.as_str())
            && (self.blocking() || matches!(self.severity.as_str(), "LOW" | "MEDIUM"))
            && [&self.id, &self.location, &self.fix]
                .iter()
                .all(|x| !x.trim().is_empty())
    }
}
#[derive(Deserialize)]
struct Floor {
    verify_cmd: String,
    runcheck: Run,
    runcheck_green: bool,
    docs_clean: bool,
    lint_defects: Vec<Defect>,
    reqcoverage_defects: Vec<Defect>,
    pathcheck_defects: Vec<Defect>,
    sast_defects: Vec<Defect>,
    astlens_defects: Vec<Defect>,
    syntaxlens_defects: Vec<Defect>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Dimensions {
    #[serde(rename = "CORRECTNESS")]
    correctness: String,
    #[serde(rename = "CODE-QUALITY")]
    quality: String,
    #[serde(rename = "SECURITY")]
    security: String,
    #[serde(rename = "TEST-ADEQUACY")]
    adequacy: String,
    #[serde(rename = "DOES-IT-RUN")]
    run: String,
    #[serde(rename = "REQUIREMENTS-COVERAGE")]
    coverage: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Critic {
    verdict: String,
    dimensions: Dimensions,
    defects: Vec<Defect>,
    pass: Option<u8>,
}
impl Critic {
    fn agrees(&self) -> bool {
        let d = &self.dimensions;
        let votes = [
            &d.correctness,
            &d.quality,
            &d.security,
            &d.adequacy,
            &d.run,
            &d.coverage,
        ];
        votes.iter().zip(DIMS).all(|(vote, category)| {
            let blocked = self
                .defects
                .iter()
                .any(|x| x.category == category && x.blocking());
            vote.as_str() == if blocked { "no" } else { "yes" }
        }) && self.verdict
            == if self.defects.iter().any(Defect::blocking) {
                "FAIL"
            } else {
                "OK"
            }
    }
}
fn read(path: &Path) -> Result<(Vec<Vec<u8>>, String), String> {
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
    let dir = open(path, flags | OFlags::DIRECTORY, Mode::empty())
        .map_err(|_| "cannot open run directory")?;
    let mut all = Vec::new();
    let mut hash = Sha256::new();
    hash.update(b"atlas-archive/v1\0");
    for name in FILES {
        let err = || format!("missing, oversized or unsafe {name}");
        let file = File::from(openat(&dir, name, flags, Mode::empty()).map_err(|_| err())?);
        let meta = file.metadata().map_err(|_| err())?;
        if !meta.is_file() || meta.len() > LIMIT {
            return Err(err());
        }
        let mut bytes = Vec::new();
        file.take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| err())?;
        if bytes.len() as u64 != meta.len() {
            return Err(err());
        }
        hash.update(name);
        hash.update([0]);
        hash.update(meta.len().to_be_bytes());
        hash.update(&bytes);
        all.push(bytes)
    }
    Ok((all, format!("{:x}", hash.finalize())))
}
fn parse<T: serde::de::DeserializeOwned>(all: &[Vec<u8>], i: usize) -> Result<T, String> {
    serde_json::from_slice(&all[i]).map_err(|_| format!("malformed {}", FILES[i]))
}
fn ledger(raw: &[u8], s: &State) -> Result<(String, Option<String>, u8), String> {
    let text = std::str::from_utf8(raw).map_err(|_| "invalid journal encoding")?;
    if !text.ends_with('\n') {
        return Err("torn log.jsonl".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut last = String::new();
    let mut last_verified = None;
    let mut output = None;
    let mut passes = 0u8;
    for line in text.lines() {
        let e: Entry = serde_json::from_str(line).map_err(|_| "malformed log.jsonl")?;
        if e.run_id != s.run_id {
            return Err("foreign run_id".into());
        }
        let st = e.stage.as_str();
        if s.stages.get(st).is_none_or(|item| item.status != "done") {
            return Err("stage not recorded as done".into());
        }
        seen.insert(e.stage.clone());
        if !matches!(
            (last.as_str(), st),
            ("", "INIT")
                | ("INIT", "INTENT_CAPTURED")
                | ("INTENT_CAPTURED", "CLARIFY" | "TRIAGED")
                | ("CLARIFY", "TRIAGED")
                | ("TRIAGED", "GROUNDED")
                | ("GROUNDED" | "REFINE", "CODED")
                | ("CODED", "VERIFIED")
                | ("VERIFIED", "OUTPUT" | "REFINE")
        ) {
            return Err("illegal stage order".into());
        }
        if matches!(st, "VERIFIED" | "OUTPUT")
            && !matches!(e.verdict.as_deref(), Some("OK" | "UNVERIFIED"))
        {
            return Err("missing or invalid verdict".into());
        }
        match st {
            "REFINE" => {
                passes += 1;
                if passes > 2 {
                    return Err("refine limit".into());
                }
            }
            "VERIFIED" => last_verified = Some((e.verdict.unwrap(), passes)),
            "OUTPUT" => output = e.verdict,
            _ => (),
        }
        last = e.stage;
    }
    if seen.len() != s.stages.len() || last != s.current_state || passes != s.refine_passes {
        return Err("state and journal disagree".into());
    }
    let (v, p) = last_verified.ok_or("no verification")?;
    Ok((v, output, p))
}
/// The optional reference must come from OUTSIDE the audited directory.
/// Its only meaning is byte equality with a prior capture.
pub fn audit(path: &Path, expected: Option<&str>) -> Result<Audit, String> {
    let (files, capture) = read(path)?;
    if expected.is_some_and(|e| e != capture) {
        return Err("capture mismatch".into());
    }
    let s: State = parse(&files, 0)?;
    if s.run_id.trim().is_empty()
        || s.intent.trim().is_empty()
        || s.verify_cmd.trim().is_empty()
        || [&s.scope_paths, &s.success_criteria]
            .iter()
            .any(|list| list.is_empty() || list.iter().any(|v| v.trim().is_empty()))
        || !matches!(s.baseline_sha.len(), 40 | 64)
        || !s.baseline_sha.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("missing or malformed frozen context".into());
    }
    let (verified, output, verified_pass) = ledger(&files[1], &s)?;
    let floor: Floor = parse(&files, 3)?;
    let merged: Critic = parse(&files, 7)?;
    let run = &floor.runcheck;
    let mut issues = Vec::new();
    let mut conflict = false;
    let mut blocked = false;
    let patch = std::str::from_utf8(&files[2]).map_err(|_| "unsupported diff encoding")?;
    if !patch.starts_with("diff --git ") || !patch.lines().any(|l| l.starts_with("@@ ")) {
        issues.push("missing_git_diff");
        blocked = true
    }
    for header in patch
        .lines()
        .filter_map(|line| line.strip_prefix("diff --git "))
    {
        let (a, b) = header.split_once(" b/").ok_or("unsupported patch header")?;
        for path in [a.strip_prefix("a/").ok_or("unsupported patch prefix")?, b] {
            if path.starts_with('/')
                || path.split('/').any(|s| matches!(s, "" | "." | ".."))
                || !s.scope_paths.iter().any(|p| {
                    p == "."
                        || path == p
                        || path
                            .strip_prefix(p.trim_end_matches('/'))
                            .is_some_and(|rest| rest.starts_with('/'))
                })
            {
                issues.push("patch_out_of_scope");
                conflict = true;
                break;
            }
        }
        if conflict {
            break;
        }
    }
    if floor.verify_cmd != s.verify_cmd {
        issues.push("command_mismatch");
        conflict = true
    }
    if run.success() != run.ok || run.green() != floor.runcheck_green {
        issues.push("runcheck_contradiction");
        conflict = true
    }
    if run.green()
        && super::unittest(&floor.verify_cmd)
        && run.active_passes().is_none_or(|n| n == 0)
    {
        issues.push("unconfirmed_test_summary");
        conflict = true;
    }
    if !run.green() {
        issues.push("tests_not_green");
        blocked = true
    }
    if !floor.docs_clean || !floor.pathcheck_defects.is_empty() {
        issues.push("docs_or_path_failure");
        blocked = true
    }
    let mut defects = Vec::new();
    let mut stale = Vec::new();
    for (i, dim) in DIMS[..3].iter().enumerate() {
        let critic: Critic = parse(&files, 4 + i)?;
        if !critic.agrees() {
            issues.push("critic_dissent");
            conflict = true
        }
        if critic.pass != Some(verified_pass) {
            stale.push(format!("critic-stale:{}", dim.to_ascii_lowercase()));
            issues.push(["stale_correctness", "stale_quality", "stale_security"][i]);
            blocked = true;
        }
        defects.extend(critic.defects);
    }
    for list in [
        floor.lint_defects,
        floor.reqcoverage_defects,
        floor.pathcheck_defects,
        floor.sast_defects,
        floor.astlens_defects,
        floor.syntaxlens_defects,
    ] {
        defects.extend(list)
    }
    if defects.iter().chain(&merged.defects).any(|d| !d.valid()) {
        return Err("invalid defect".into());
    }
    if defects.iter().any(Defect::blocking) {
        issues.push("blocking_defect");
        blocked = true
    }
    if !merged.agrees() {
        issues.push("merged_dissent");
        conflict = true
    }
    let mut reported = merged.defects;
    for id in stale {
        if let Some(i) = reported.iter().position(|d| {
            d.id == id
                && d.severity == "CRITICAL"
                && id == format!("critic-stale:{}", d.category.to_ascii_lowercase())
        }) {
            reported.remove(i);
        } else {
            conflict = true;
            issues.push("stale_not_reported")
        }
    }
    defects.sort();
    reported.sort();
    if defects != reported {
        issues.push("defect_mismatch");
        conflict = true
    }
    let decision = if blocked { "UNVERIFIED" } else { "OK" };
    if verified != decision
        || output.as_deref().is_some_and(|x| x != decision)
        || merged.verdict != if blocked { "FAIL" } else { "OK" }
    {
        issues.push("decision_mismatch");
        conflict = true;
    }
    if output.is_none() {
        issues.push("no_output")
    }
    let outcome = if conflict {
        Outcome::Contradiction
    } else if output.is_none() {
        Outcome::Incomplete
    } else if blocked {
        Outcome::Blocked
    } else {
        Outcome::Consistent
    };
    Ok(Audit {
        outcome,
        capture,
        tests: run.test_count,
        refine: s.refine_passes,
        duplicate_critic_bytes: files[4] == files[5]
            || files[4] == files[6]
            || files[5] == files[6],
        issues,
        recorded_output: output,
    })
}
