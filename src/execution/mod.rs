//! Linux, verifier-only profile. See docs/execution.md for trust boundaries.
pub(crate) mod snapshot;
mod worker;
use crate::{Action, Actor, Check, Cost, Event, Finding, Id, Kernel};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
pub use snapshot::Private;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Instant,
};
pub use worker::service;

const TASKS: u64 = 32;
const MIB: u64 = 1 << 20;
const RESERVE: u64 = 512;
fn hex(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn uid() -> u32 {
    rustix::process::getuid().as_raw()
}
pub(crate) fn slice() -> PathBuf {
    let id = uid();
    format!("/sys/fs/cgroup/user.slice/user-{id}.slice/user@{id}.service/app.slice").into()
}
pub fn check(pattern: &str, ram: u64, secs: u64) -> Result<(), String> {
    if pattern.len() > 128
        || !pattern.ends_with(".py")
        || !pattern.starts_with("test")
        || !pattern
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-*?".contains(&b))
        || !(64..=2048).contains(&ram)
        || !(1..=300).contains(&secs)
    {
        Err("expected test*.py pattern, 64..2048 MiB, 1..300 seconds".into())
    } else {
        Ok(())
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Reason {
    TestSignal,
    NoTests,
    TestFailure,
    Unconfirmed,
    Memory,
    Tasks,
    OutputLimit,
    Timeout,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Observation {
    pub reason: Reason,
    pub active: Option<u64>,
    pub peak_bytes: Option<u64>,
    pub tasks_peak: Option<u64>,
    pub stdout_bytes: Option<u64>,
    pub stderr_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_signature: Option<Id>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passed_groups: Vec<String>,
    pub stream_prefixes: Option<[String; 2]>,
}
#[derive(Debug, Serialize)]
pub struct Receipt {
    pub tree: Id,
    pub policy: Id,
    pub unit: String,
    pub ram_mib: u64,
    pub seconds: u64,
    pub elapsed_ms: u64,
    pub observation: Observation,
    pub group_empty: bool,
}
impl Receipt {
    pub fn finding(&self) -> Finding {
        if !self.group_empty {
            return Finding::Unknown;
        }
        match self.observation.reason {
            Reason::TestSignal if self.observation.active.is_some_and(|n| n > 0) => {
                Finding::TestRun {
                    runner_ok: true,
                    passed: self.observation.active.unwrap(),
                    collected: true,
                }
            }
            Reason::NoTests | Reason::TestFailure => Finding::Fail,
            Reason::Timeout => Finding::Infrastructure,
            _ => Finding::Unknown,
        }
    }
}
pub struct Plan {
    snapshot: snapshot::Snapshot,
    pattern: String,
    ram: u64,
    secs: u64,
    policy: Id,
    bash: Option<String>,
    _guard: fs::File,
}
fn cmd(tool: &str, seconds: u64) -> Command {
    let mut c = Command::new("/usr/bin/timeout");
    c.env_clear()
        .env("PATH", "/usr/bin")
        .env("XDG_RUNTIME_DIR", format!("/run/user/{}", uid()))
        .args([
            "-k",
            "1",
            &seconds.to_string(),
            tool,
            "--user",
            "--no-ask-password",
        ])
        .stdin(Stdio::null());
    c
}
fn stopped(dir: &Path) -> Result<bool, String> {
    match fs::read_to_string(dir.join("cgroup.events")) {
        Ok(t) => Ok(t.lines().any(|l| l == "populated 0")),
        Err(e)
            if e.kind() == std::io::ErrorKind::NotFound
                && dir.parent().is_some_and(Path::is_dir) =>
        {
            Ok(true)
        }
        _ => Err("cannot verify teardown".into()),
    }
}
fn failed(unit: &str) -> Result<Observation, String> {
    let out = cmd("/usr/bin/systemctl", 4)
        .args(["show", unit, "-p", "Result", "-p", "MemoryPeak"])
        .output()
        .map_err(|_| "unit inspection failed")?;
    let details = String::from_utf8_lossy(&out.stdout);
    let peak_bytes = details
        .lines()
        .find_map(|l| l.strip_prefix("MemoryPeak=")?.parse().ok());
    let reason = match details.lines().find_map(|l| l.strip_prefix("Result=")) {
        Some("oom-kill") => Reason::Memory,
        Some("timeout") => Reason::Timeout,
        _ => Reason::Unconfirmed,
    };
    let _ = cmd("/usr/bin/systemctl", 4)
        .args(["reset-failed", unit])
        .output();
    Ok(Observation {
        reason,
        active: None,
        peak_bytes,
        tasks_peak: None,
        stdout_bytes: None,
        stderr_bytes: None,
        failure_signature: None,
        passed_groups: vec![],
        stream_prefixes: None,
    })
}
impl Plan {
    pub fn prepare(path: &Path, pattern: &str, ram: u64, secs: u64) -> Result<Self, String> {
        Self::prepare_profile(path, pattern, ram, secs, false)
    }
    /// Host-only capability. The default agent workflow cannot request a shell.
    pub fn prepare_profile(
        path: &Path,
        pattern: &str,
        ram: u64,
        secs: u64,
        with_bash: bool,
    ) -> Result<Self, String> {
        check(pattern, ram, secs)?;
        let bash = if with_bash {
            Some(hex(
                &fs::read("/usr/bin/bash").map_err(|_| "bash unavailable")?
            ))
        } else {
            None
        };
        let guard = acquire()?;
        if worker::headroom(&crate::governor::pool())? < ram + RESERVE {
            return Err("insufficient memory".into());
        }
        let snapshot = snapshot::take(path).map_err(|e| format!("snapshot refused: {e}"))?;
        if !snapshot.dir.path().join("tests").is_dir() {
            return Err("missing tests directory".into());
        }
        let policy = crate::commit(&(
            "atlas-execution/v3",
            &bash,
            pattern,
            ram,
            secs,
            TASKS,
            RESERVE,
            hex(include_bytes!("bootstrap.py")),
            hex(include_bytes!("worker.rs")),
            hex(include_bytes!("../governor.rs")),
            hex(include_bytes!("mod.rs")),
            hex(include_bytes!("snapshot.rs")),
            hex(&fs::read("/usr/bin/git").map_err(|_| "git unavailable")?),
            hex(&fs::read("/usr/bin/python3").map_err(|_| "python unavailable")?),
            hex(&fs::read("/usr/bin/bwrap").map_err(|_| "bubblewrap unavailable")?),
        ))
        .map_err(|_| "policy encoding")?;
        Ok(Self {
            snapshot,
            pattern: pattern.into(),
            ram,
            secs,
            policy,
            bash,
            _guard: guard,
        })
    }
    pub fn tree(&self) -> Id {
        self.snapshot.tree
    }
    pub fn policy(&self) -> Id {
        self.policy
    }
    /// Bind an already submitted candidate. The host must persist the start
    /// event before run() and reconcile uncertain effects rather than reissue.
    pub fn begin(self, k: &mut Kernel, cost: Cost) -> Result<(Pending, Event), String> {
        if k.trees.last() != Some(&self.tree())
            || cost.peak_mib != self.ram
            || k.contract.snapshot.policy != self.policy
        {
            return Err("candidate, cost or policy mismatch".into());
        }
        let ticket = k.ticket().ok_or("missing ticket")?;
        let event = Event {
            previous: k.head(),
            actor: Actor::Supervisor,
            action: Action::StartRuncheck {
                ticket,
                command: self.policy,
                cost,
            },
        };
        let lease = k.apply(event).map_err(|e| format!("{e:?}"))?;
        Ok((Pending { plan: self, lease }, event))
    }
    /// A standalone probe produces no kernel transition.
    pub fn probe(self) -> Result<Receipt, String> {
        let begin = Instant::now();
        let source = self.snapshot.dir.path();
        let unit = format!(
            "{}.service",
            source
                .file_name()
                .and_then(|f| f.to_str())
                .ok_or("invalid temporary name")?
        );
        let dir = crate::governor::pool().join(&unit);
        let exe = std::env::current_exe().map_err(|_| "missing supervisor binary")?;
        // A rebuild can unlink a running supervisor. Never relaunch a different
        // executable or misreport the missing worker as a test observation.
        use std::os::unix::fs::MetadataExt;
        let running = fs::metadata("/proc/self/exe").map_err(|_| "missing running image")?;
        let disk = fs::metadata(&exe).map_err(|_| "supervisor binary changed")?;
        if (running.dev(), running.ino()) != (disk.dev(), disk.ino()) {
            return Err("supervisor binary changed".into());
        }
        let out = cmd("/usr/bin/systemd-run", self.secs + 12)
            .args([
                "--quiet",
                "--wait",
                "--pipe",
                "--service-type=exec",
                "--expand-environment=no",
                crate::governor::SLICE_ARG,
                "--unit",
                &unit,
                "-p",
                &format!("MemoryMax={}M", self.ram),
                "-p",
                "MemorySwapMax=0",
                "-p",
                "OOMPolicy=kill",
                "-p",
                &format!("TasksMax={TASKS}"),
                "-p",
                "CPUQuota=100%",
                "-p",
                "LimitCORE=0",
                "-p",
                "NoNewPrivileges=yes",
                "-p",
                "KillMode=control-group",
                "-p",
                "TimeoutStopSec=1s",
                "-p",
                "TimeoutStartSec=5s",
                "-p",
                &format!("RuntimeMaxSec={}s", self.secs),
                "--",
            ])
            .arg(exe)
            .arg("__atlas_worker")
            .arg(source)
            .arg(&self.pattern)
            .arg(self.ram.to_string())
            .arg(&unit)
            .arg(self.bash.as_deref().unwrap_or("minimal"))
            .output()
            .map_err(|_| "manager unavailable")?;
        if !out.status.success() && !stopped(&dir)? {
            let _ = cmd("/usr/bin/systemctl", 4).args(["stop", &unit]).output();
        }
        if !stopped(&dir)? {
            return Err("process group still active".into());
        }
        let observation = if out.status.success() {
            serde_json::from_slice::<Observation>(&out.stdout)
                .map_err(|_| "worker report missing")?
        } else {
            failed(&unit)?
        };
        Ok(Receipt {
            tree: self.tree(),
            policy: self.policy,
            unit,
            ram_mib: self.ram,
            seconds: self.secs,
            elapsed_ms: begin.elapsed().as_millis() as u64,
            observation,
            group_empty: true,
        })
    }
}
#[must_use]
pub struct Pending {
    plan: Plan,
    lease: Id,
}
impl Pending {
    pub fn run(self, k: &mut Kernel) -> Result<(Event, Receipt), String> {
        if k.lease(Check::Tests) != Some(self.lease) {
            return Err("stale test lease".into());
        }
        let receipt = self.plan.probe()?;
        let artifact = crate::commit(&("atlas-execution/receipt/v1", self.lease, &receipt))
            .map_err(|_| "receipt encoding")?;
        let event = Event {
            previous: k.head(),
            actor: Actor::Runner,
            action: Action::Report {
                check: Check::Tests,
                lease: self.lease,
                artifact,
                finding: receipt.finding(),
            },
        };
        k.apply(event).map_err(|e| format!("{e:?}"))?;
        Ok((event, receipt))
    }
}

pub(crate) fn available_mib() -> Option<u64> {
    worker::headroom(&slice()).ok()
}

pub(crate) fn acquire() -> Result<fs::File, String> {
    let guard = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(format!("/run/user/{}/atlas-rs-verify.lock", uid()))
        .map_err(|_| "no local user runtime")?;
    guard.try_lock().map_err(|_| "resource busy")?;
    let units = cmd("/usr/bin/systemctl", 4)
        .args([
            "list-units",
            "--no-legend",
            "--plain",
            "--no-pager",
            "--state=activating,active,deactivating,reloading",
            "atlas-rs-*.service",
        ])
        .output()
        .map_err(|_| "user unit inspection failed")?;
    if !units.status.success() {
        return Err("user unit inspection failed".into());
    }
    if !units.stdout.is_empty() {
        return Err("active Atlas unit".into());
    }
    // A dead supervisor releases its lock before the service deadline.
    // Never overlap its surviving unit with a new verification.
    for entry in fs::read_dir(slice()).map_err(|_| "cannot inspect user slice")? {
        let item = entry.map_err(|_| "cannot read slice entry")?;
        let name = item.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("atlas-rs-") && name.ends_with(".service") && !stopped(&item.path())? {
            return Err("resource busy".into());
        }
    }
    crate::governor::ensure()?;
    // No unit is left that could still read an abandoned copy.
    let removed = snapshot::sweep(
        &snapshot::folder_of_copies(),
        std::time::Duration::from_secs(60),
    );
    if removed > 0 {
        eprintln!("Atlas removed {removed} abandoned snapshots");
    }
    Ok(guard)
}

/// Give the compiler a private, validated copy. Keep it alive through dispatch.
pub fn frozen_project(root: &Path) -> Result<(snapshot::Private, Id), String> {
    let s = snapshot::take(root).map_err(|e| format!("snapshot refused: {e}"))?;
    Ok((s.dir, s.tree))
}
