//! Normalized observations from a trusted protector. The adapter must bind both
//! probe sets to one immutable manifest. Positive weights make a strict superset
//! of passing probes strictly better. Zero-to-zero still needs human approval.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comparison {
    pub law_unchanged: bool,
    pub protected_paths_unchanged: bool,
    pub previously_passing: u64,
    pub still_passing: u64,
    pub newly_passing: u64,
    pub total: u64,
}
impl Comparison {
    pub fn admissible(self) -> bool {
        self.law_unchanged
            && self.protected_paths_unchanged
            && self.total > 0
            && self.previously_passing == self.still_passing
            && self.previously_passing <= self.total
            && self.newly_passing <= self.total - self.previously_passing
            && (self.newly_passing > 0 || self.previously_passing == self.total)
    }
}
