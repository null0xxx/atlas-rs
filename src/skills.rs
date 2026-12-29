//! Trusted, typed job facts select bounded guidance. No model controls this policy.
use crate::{Id, agents::Role};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Skill {
    Atlas,
    AtlasResume,
    AtlasWeave,
    Tdd,
    DiagnosingBugs,
    CodebaseDesign,
    CodeReview,
    DomainModeling,
    Research,
    Grilling,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Bugfix,
    Feature,
    Refactor,
    Test,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Intent {
    Settled,
    InteractiveQuestion,
    HeadlessQuestion,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Facts {
    pub kind: Kind,
    pub intent: Intent,
    pub resume: bool,
    pub needs_external_fact: bool,
    pub interface_change: bool,
    pub terminology_change: bool,
    /// Authorized metadata only. Reading a path or granting access is never implied.
    pub approved_paths: Vec<String>,
    /// Pinned, host-approved terminology. Empty when not needed.
    pub domain_excerpt: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Stop {
    ResumeNeedsLedger,
    AskUser,
    HeadlessAmbiguity,
    ResearchNeedsEvidence,
    UnsupportedRefactor,
    UnsupportedTestOnly,
    InvalidPath,
    InvalidScope,
    MissingDomainContext,
}
#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    pub workflow: Skill,
    pub kind: Kind,
    pub domain: bool,
    #[serde(skip)]
    pub(crate) domain_excerpt: String,
    pub design: bool,
    pub stop: Option<Stop>,
    pub pending: Option<Skill>,
}
#[derive(Debug, Serialize)]
pub struct Selection {
    pub laws: Vec<Skill>,
    pub guidance: Vec<Skill>,
    pub compliance: &'static str,
}
use Skill::*;
fn domain_path(path: &str) -> bool {
    let x = path.to_ascii_lowercase();
    let parts: Vec<_> = x.trim_end_matches('/').split('/').collect();
    matches!(
        parts.last().copied(),
        Some("glossary.md" | "context.md" | "glossary-map.md" | "adr")
    ) || parts.windows(2).any(|w| w == ["docs", "adr"])
}
fn valid(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 512
        && !path.contains(['\\', ':'])
        && !path.chars().any(char::is_control)
        && path
            .strip_suffix('/')
            .unwrap_or(path)
            .split('/')
            .all(|p| !matches!(p, "" | "." | ".."))
}
impl Facts {
    pub fn plan(&self, n: usize) -> Plan {
        let workflow = if self.resume {
            AtlasResume
        } else if n > 1 {
            AtlasWeave
        } else {
            Atlas
        };
        let domain = self.terminology_change || self.approved_paths.iter().any(|p| domain_path(p));
        use Stop::*;
        let (stop, pending) = if !(1..=6).contains(&n) {
            (Some(InvalidScope), None)
        } else if self.approved_paths.len() > 128 || !self.approved_paths.iter().all(|p| valid(p)) {
            (Some(InvalidPath), None)
        } else if self.resume {
            (Some(ResumeNeedsLedger), Some(AtlasResume))
        } else if self.intent == Intent::InteractiveQuestion {
            (Some(AskUser), Some(Grilling))
        } else if self.intent == Intent::HeadlessQuestion {
            (Some(HeadlessAmbiguity), Some(Grilling))
        } else if self.needs_external_fact {
            (Some(ResearchNeedsEvidence), Some(Research))
        } else if domain
            && (self.domain_excerpt.trim().is_empty() || self.domain_excerpt.len() > 4096)
        {
            (Some(MissingDomainContext), Some(DomainModeling))
        } else if self.kind == Kind::Refactor {
            (Some(UnsupportedRefactor), Some(CodebaseDesign))
        } else if self.kind == Kind::Test {
            (Some(UnsupportedTestOnly), Some(Tdd))
        } else {
            (None, None)
        };
        Plan {
            workflow,
            kind: self.kind,
            domain,
            domain_excerpt: if domain && stop.is_none() {
                self.domain_excerpt.clone()
            } else {
                String::new()
            },
            design: self.interface_change || self.kind == Kind::Refactor,
            stop,
            pending,
        }
    }
}
impl Plan {
    pub fn select(&self, role: Role) -> Result<Selection, Stop> {
        if let Some(stop) = self.stop {
            return Err(stop);
        }
        use Role::*;
        let mut laws = vec![self.workflow];
        let mut guidance = vec![];
        match role {
            ContextScout if self.domain => guidance.push(DomainModeling),
            Planner if self.design => guidance.push(CodebaseDesign),
            EliteCoder => {
                laws.push(Tdd);
                if self.kind == Kind::Bugfix {
                    laws.push(DiagnosingBugs);
                    guidance.push(DiagnosingBugs);
                }
                if self.design {
                    guidance.push(CodebaseDesign)
                }
            }
            CorrectnessCritic | CodeQualityCritic => laws.push(CodeReview),
            _ => {}
        }
        Ok(Selection {
            laws,
            guidance,
            compliance: "not_assessed",
        })
    }
}
impl Selection {
    pub(crate) fn attach(&self, data: &mut Value) {
        if self.guidance.is_empty() {
            return;
        }
        data["engineering_guidance"]=Value::Array(self.guidance.iter().map(|s|{
            let note=match s{
                DiagnosingBugs=>"Trace a minimal failing input through the old branch. Fix the cause. Check the opposite case and preserve valid inputs.",
                DomainModeling=>"Use the supplied domain terms to prioritize relevant slots. Do not invent definitions or write documentation.",
                CodebaseDesign=>"Keep the public boundary stable. Localize the invariant and avoid speculative abstractions.",
                _=>unreachable!("only compiled guidance")
            };
            json!({"skill":s,"note":note})
        }).collect())
    }
}
pub(crate) fn version() -> Id {
    Id::digest(include_bytes!("skills.rs"))
}

/// Read-only comparison with the original Atlas contract. Never authorizes a dispatch.
pub mod legacy;
