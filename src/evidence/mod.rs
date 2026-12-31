//! Historical audit and supervised test capture have deliberately distinct types.
//! A self-consistent archive is never a supervised observation.
//! ```compile_fail
//! use atlas_kernel::{Event,evidence::Audit};
//! fn promote(a:Audit)->Event { a.into() }
//! ```
use serde::Deserialize;
mod archive;
mod live;
pub mod old_tests;
pub mod suite;
pub use archive::{Audit, FILES, Outcome, audit};
pub use live::{CaptureError, TestCapture, TestRequest};
#[derive(Deserialize)]
struct Run {
    stderr_tail: String,
    ok: bool,
    returncode: i32,
    test_count: u64,
    new_tests_collected: bool,
    #[serde(default)]
    timed_out: bool,
    cap_exceeded: Option<String>,
    #[serde(default)]
    revert_red: bool,
}
impl Run {
    fn success(&self) -> bool {
        self.returncode == 0 && !self.timed_out && self.cap_exceeded.is_none()
    }
    fn green(&self) -> bool {
        self.ok && self.success() && self.test_count > 0 && self.new_tests_collected
    }
}

// Narrow direct unittest profile. Runner summaries can disprove a green claim,
// but they are still untrusted text. Do not infer provenance from their shape.
impl Run {
    fn active_passes(&self) -> Option<u64> {
        active(&self.stderr_tail, Some(self.test_count))
    }
}
pub(crate) fn active(text: &str, expected: Option<u64>) -> Option<u64> {
    summary(text, expected, None)
}

// Only the instrumented runner knows how many parents reported skips.
// Historical logs retain the conservative one-event-per-test rule.
pub(crate) fn summary(
    text: &str,
    expected: Option<u64>,
    events: Option<(u64, u64)>,
) -> Option<u64> {
    let mut lines = text.trim_end().lines().rev();
    let status = lines.next()?.trim();
    let summary = lines.find(|s| !s.trim().is_empty())?;
    let (raw, duration) = summary.strip_prefix("Ran ")?.split_once(" in ")?;
    let count: u64 = raw
        .strip_suffix(" tests")
        .or_else(|| raw.strip_suffix(" test"))?
        .parse()
        .ok()?;
    let seconds: f64 = duration.strip_suffix('s')?.parse().ok()?;
    if !seconds.is_finite()
        || seconds < 0.0
        || expected.is_some_and(|v| v != count)
        || lines.any(|s| s.starts_with("Ran ") || s.starts_with("FAILED"))
    {
        return None;
    }
    if status == "NO TESTS RAN" && count == 0 && events == Some((0, 0)) {
        return Some(0);
    }
    if status == "OK" {
        return events.is_none_or(|pair| pair == (0, 0)).then_some(count);
    }
    let fields = status.strip_prefix("OK (")?.strip_suffix(')')?;
    let mut skipped = 0;
    let mut expected_failures = 0;
    let mut seen = Vec::new();
    for part in fields.split(", ") {
        let (name, n) = part.split_once('=')?;
        if !matches!(name, "skipped" | "expected failures") || seen.contains(&name) {
            return None;
        }
        seen.push(name);
        if name == "skipped" {
            skipped = n.parse().ok()?
        } else {
            expected_failures = n.parse().ok()?
        }
    }
    let parents = match events {
        Some((reported, parents)) if reported == skipped && parents <= skipped => parents,
        Some(_) => return None,
        None => skipped,
    };
    count.checked_sub(parents)?.checked_sub(expected_failures)
}
fn unittest(command: &str) -> bool {
    let mut parts = command.split_whitespace();
    matches!(parts.next(), Some("python3" | "python"))
        && parts.next() == Some("-m")
        && parts.next() == Some("unittest")
}
