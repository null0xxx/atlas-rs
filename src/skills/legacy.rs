use super::Skill::{self, *};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    pub stage: String,
    pub role: String,
    pub host: String,
    pub archetype: String,
    pub target_files: Option<Vec<String>>,
    pub interactive: bool,
    pub has_ambiguity: bool,
    pub external_fact_question: Option<String>,
}
#[derive(Serialize, Debug)]
pub struct Row {
    pub skill: Skill,
    pub status: &'static str,
}
impl Query {
    pub fn rows(&self) -> Vec<Row> {
        let mut out = vec![];
        if !matches!(
            self.host.trim().to_ascii_lowercase().as_str(),
            "claude" | "codex" | "opencode" | "antigravity" | "agy"
        ) {
            return out;
        }
        let mut add = |skill, yes| {
            out.push(Row {
                skill,
                status: if yes { "SELECTED" } else { "SKIPPED" },
            })
        };
        let kind = self.archetype.trim().to_ascii_lowercase();
        match (
            self.stage.trim().to_ascii_uppercase().as_str(),
            self.role.trim().to_ascii_lowercase().as_str(),
        ) {
            ("CODED" | "REFINE", "elite-coder") => {
                add(Tdd, true);
                match kind.as_str() {
                    "bugfix" => add(DiagnosingBugs, true),
                    "refactor" => add(CodebaseDesign, true),
                    _ => {}
                }
            }
            ("GROUNDED", "root") if kind == "bugfix" => add(DiagnosingBugs, true),
            ("GROUNDED", "context-scout") => {
                add(
                    DomainModeling,
                    self.target_files.as_ref().is_none_or(|files| {
                        files.iter().any(|p| {
                            matches!(
                                p.to_lowercase().as_str(),
                                "glossary.md"
                                    | "context.md"
                                    | "glossary-map.md"
                                    | "docs/adr"
                                    | "docs/adr/"
                                    | "adr"
                                    | "adr/"
                            )
                        })
                    }),
                );
                if self
                    .external_fact_question
                    .as_ref()
                    .is_some_and(|q| !q.is_empty())
                {
                    add(Research, true);
                }
            }
            ("CLARIFY", "root") if !self.interactive || self.has_ambiguity => {
                add(Grilling, self.interactive)
            }
            ("VERIFIED", "correctness-critic" | "code-quality-critic") => add(CodeReview, true),
            _ => {}
        }
        out
    }
}
