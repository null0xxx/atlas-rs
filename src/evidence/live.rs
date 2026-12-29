//! Trusted host interface. No serde or public constructors for captured results.
//! The supervisor owns the runner connection and verifies the actual worktree.
//! A command string received from an archive must never enter this interface.
use super::Run;
use crate::{Action, Actor, Check, Cost, Event, Finding, Id, Kernel, Refusal};
use serde::Deserialize;
#[derive(Debug, PartialEq, Eq)]
pub enum CaptureError {
    InvalidCommand,
    Stale,
    Kernel(Refusal),
}
#[must_use = "a started request must be executed or reconciled"]
pub struct TestRequest {
    ticket: Id,
    lease: Id,
    command: String,
}
#[must_use = "record the capture or reconcile its outstanding lease"]
#[derive(Debug)]
pub struct TestCapture {
    ticket: Id,
    lease: Id,
    artifact: Id,
    finding: Finding,
}
#[derive(Deserialize)]
struct Limits {
    cap_exceeded: serde_json::Value,
    revert_red: bool,
    timed_out: bool,
    timeout_s: u64,
    mem_limit_mb: u64,
    mem_backend: String,
}
impl TestRequest {
    /// The supervisor must select a frozen command and persist the returned event
    /// before dispatch. Do not run after a persistence failure.
    pub fn start(k: &mut Kernel, command: &str, cost: Cost) -> Result<(Self, Event), CaptureError> {
        if !super::unittest(command)
            || command.trim().is_empty()
            || command.len() > 8192
            || command.contains('\0')
        {
            return Err(CaptureError::InvalidCommand);
        }
        let ticket = k.ticket().ok_or(CaptureError::Stale)?;
        let e = Event {
            previous: k.head(),
            actor: Actor::Supervisor,
            action: Action::StartRuncheck {
                ticket,
                command: Id::digest(command.as_bytes()),
                cost,
            },
        };
        let lease = k.apply(e).map_err(CaptureError::Kernel)?;
        Ok((
            Self {
                ticket,
                lease,
                command: command.to_owned(),
            },
            e,
        ))
    }
    /// Invoke a trusted synchronous transport exactly once. It supplies the
    /// actual CLI status and at most 64 KiB of stdout. Lost or malformed data
    /// yields Unknown rather than a second dispatch.
    pub fn collect(
        self,
        k: &Kernel,
        transport: impl FnOnce(&str) -> Option<(i32, Vec<u8>)>,
    ) -> Result<TestCapture, CaptureError> {
        if k.ticket() != Some(self.ticket) || k.lease(Check::Tests) != Some(self.lease) {
            return Err(CaptureError::Stale);
        }
        let response = transport(&self.command);
        let (exit, bytes) = response
            .as_ref()
            .map_or((None, &[][..]), |(code, b)| (Some(*code), b.as_slice()));
        let finding = classify(exit, bytes).unwrap_or(Finding::Unknown);
        let artifact = crate::commit(&(
            "runcheck/v1",
            self.ticket,
            self.lease,
            Id::digest(self.command.as_bytes()),
            exit,
            Id::digest(bytes),
        ))
        .map_err(CaptureError::Kernel)?;
        Ok(TestCapture {
            ticket: self.ticket,
            lease: self.lease,
            artifact,
            finding,
        })
    }
}
fn classify(exit: Option<i32>, bytes: &[u8]) -> Option<Finding> {
    if bytes.len() > 65536 {
        return None;
    }
    let run: Run = serde_json::from_slice(bytes).ok()?;
    let limits: Limits = serde_json::from_slice(bytes).ok()?;
    if run.success() != run.ok
        || exit? != i32::from(!run.green())
        || !limits.cap_exceeded.is_null()
        || limits.revert_red
        || limits.timed_out
        || run.cap_exceeded.is_some()
        || limits.timeout_s == 0
        || limits.mem_limit_mb == 0
        || !matches!(limits.mem_backend.as_str(), "cgroup" | "ulimit")
        || run.revert_red
    {
        return None;
    }
    let passed = if run.green() { run.active_passes()? } else { 0 };
    Some(Finding::TestRun {
        runner_ok: run.ok,
        passed,
        collected: run.new_tests_collected && passed > 0,
    })
}
impl TestCapture {
    pub fn finding(&self) -> Finding {
        self.finding
    }
    pub fn record(self, k: &mut Kernel) -> Result<Event, CaptureError> {
        if k.ticket() != Some(self.ticket) || k.lease(Check::Tests) != Some(self.lease) {
            return Err(CaptureError::Stale);
        }
        let e = Event {
            previous: k.head(),
            actor: Actor::Runner,
            action: Action::Report {
                lease: self.lease,
                check: Check::Tests,
                finding: self.finding,
                artifact: self.artifact,
            },
        };
        k.apply(e).map_err(CaptureError::Kernel)?;
        Ok(e)
    }
}
