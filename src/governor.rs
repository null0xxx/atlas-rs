//! Local Linux service budget. The coordinator stays outside the worker pool.
use crate::{
    execution,
    weave::{WORKER_MIB, width},
};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};
const MIB: u64 = 1 << 20;
const HARD: u64 = 7168;
const MAX_WORKER: u64 = 3072;
const MARGIN: u64 = 256;
pub(crate) const SLICE_ARG: &str = "--slice=app-atlasflex.slice";
pub(crate) fn pool() -> PathBuf {
    execution::slice().join("app-atlasflex.slice")
}
fn read(dir: &Path, key: &str) -> Result<String, String> {
    fs::read_to_string(dir.join(key)).map_err(|_| format!("missing pool {key}"))
}
fn num(dir: &Path, key: &str) -> Result<u64, String> {
    read(dir, key)?
        .trim()
        .parse()
        .map_err(|_| format!("invalid {key}"))
}
pub(crate) fn validate(dir: &Path) -> Result<(), String> {
    if num(dir, "memory.max")? != HARD * MIB || num(dir, "memory.swap.max")? != 0 {
        return Err("pool limit mismatch".into());
    }
    Ok(())
}
// Called under the per-user lock. Never change an existing slice's limits.
pub(crate) fn ensure() -> Result<(), String> {
    let dir = pool();
    if !dir.try_exists().map_err(|_| "pool inaccessible")? {
        let result = std::process::Command::new("/usr/bin/busctl")
            .env_clear()
            .env(
                "XDG_RUNTIME_DIR",
                format!("/run/user/{}", rustix::process::getuid().as_raw()),
            )
            .args([
                "--user",
                "--timeout=4s",
                "call",
                "org.freedesktop.systemd1",
                "/org/freedesktop/systemd1",
                "org.freedesktop.systemd1.Manager",
                "StartTransientUnit",
                "ssa(sv)a(sa(sv))",
                "app-atlasflex.slice",
                "fail",
                "2",
                "MemoryMax",
                "t",
                &(HARD * MIB).to_string(),
                "MemorySwapMax",
                "t",
                "0",
                "0",
            ])
            .output()
            .map_err(|_| "cannot create worker pool")?;
        if !result.status.success() {
            return Err("slice creation refused".into());
        }
        for _ in 0..100 {
            if validate(&dir).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    validate(&dir)?;
    let events = read(&dir, "cgroup.events")?;
    if !["populated 0", "frozen 0"]
        .iter()
        .all(|key| events.lines().any(|line| line == *key))
    {
        return Err("pool occupied or frozen".into());
    }
    Ok(())
}
// Recheck membership and limits inside the service immediately before exec.
pub fn launch(args: &[String]) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    let [unit, limit, env, rest @ ..] = args else {
        return Err("missing service arguments".into());
    };
    if !unit.starts_with("atlas-rs-weave-")
        || unit.contains('/')
        || !unit.ends_with(".service")
        || env != "/usr/bin/env"
    {
        return Err("invalid worker".into());
    }
    let mib = limit
        .parse::<u64>()
        .ok()
        .filter(|v| (WORKER_MIB..=MAX_WORKER).contains(v))
        .ok_or("invalid worker limit")?;
    let dir = pool().join(unit);
    validate(&pool())?;
    let group = fs::read_to_string("/proc/self/cgroup").map_err(|_| "missing cgroup")?;
    if group.trim()
        != format!(
            "0::/{}",
            dir.strip_prefix("/sys/fs/cgroup")
                .map_err(|_| "invalid group")?
                .display()
        )
        || num(&dir, "memory.max")? != mib * MIB
        || num(&dir, "memory.swap.max")? != 0
    {
        return Err("worker outside budget".into());
    }
    Err(std::process::Command::new(env)
        .args(rest)
        .exec()
        .to_string())
}
fn pressure(text: &str) -> Result<u32, String> {
    let line = text
        .lines()
        .find(|l| l.starts_with("full "))
        .ok_or("missing full PSI")?;
    let value = |key: &str| -> Result<u32, String> {
        let v = line
            .split_whitespace()
            .find_map(|s| s.strip_prefix(key))
            .ok_or("missing PSI average")?;
        let (a, b) = v.split_once('.').ok_or("invalid PSI")?;
        if b.len() != 2 || !v.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
            return Err("invalid PSI".into());
        }
        format!("{a}{b}")
            .parse::<u32>()
            .ok()
            .filter(|n| *n <= 10000)
            .ok_or("invalid PSI range".into())
    };
    Ok(value("avg10=")?.max(value("avg60=")?))
}
#[derive(Serialize, Debug)]
pub struct Decision {
    pub ready: usize,
    pub headroom_mib: u64,
    pub pool_used_mib: u64,
    pub admission_mib: u64,
    pub hard_mib: u64,
    pub full_psi_hundredths: u32,
    pub worker_mib: u64,
    pub retryable: bool,
    pub width: usize,
}
pub(crate) fn decide(ready: usize, headroom: u64, used: u64, budget: u64, psi: u32) -> Decision {
    let slots = budget.saturating_sub(used).saturating_sub(MARGIN) / WORKER_MIB;
    let limit = match psi {
        2000.. => 0,
        500.. => 1,
        _ => usize::MAX,
    };
    let n = width(ready, headroom).min(slots as usize).min(limit);
    let available = budget
        .saturating_sub(used)
        .saturating_sub(MARGIN)
        .min(crate::weave::usable(headroom));
    Decision {
        worker_mib: available.checked_div(n as u64).unwrap_or(0).min(MAX_WORKER),
        retryable: n == 0 && ready > 0 && budget >= WORKER_MIB + MARGIN,
        ready,
        headroom_mib: headroom,
        pool_used_mib: used,
        admission_mib: budget,
        hard_mib: HARD,
        full_psi_hundredths: psi,
        width: n,
    }
}
pub(crate) fn sample(ready: usize) -> Result<Decision, String> {
    let budget = match std::env::var_os("ATLAS_WORKER_MIB") {
        None => HARD,
        Some(s) => s
            .to_str()
            .and_then(|v| v.parse().ok())
            .filter(|n| (0..=HARD).contains(n))
            .ok_or("invalid ATLAS_WORKER_MIB")?,
    };
    let psi =
        pressure(&fs::read_to_string("/proc/pressure/memory").map_err(|_| "PSI unavailable")?)?;
    let local = pressure(&read(&execution::slice(), "memory.pressure")?)?;
    Ok(decide(
        ready,
        execution::available_mib().ok_or("no headroom measurement")?,
        num(&pool(), "memory.current")?.div_ceil(MIB),
        budget,
        psi.max(local),
    ))
}
pub fn inspect() -> Result<Decision, String> {
    let _lock = execution::acquire()?;
    sample(3)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries() {
        for (available, used, budget, psi, n) in [
            (1535, 0, 3072, 0, 0),
            (1536, 0, 3072, 0, 1),
            (8192, 0, 3072, 499, 2),
            (8192, 0, 3072, 500, 1),
            (8192, 0, 3072, 2000, 0),
            (8192, 1, 1280, 0, 0),
            (8192, 768, 3072, 0, 2),
            (8192, 769, 3072, 0, 1),
            (8192, u64::MAX, 3072, 0, 0),
        ] {
            assert_eq!(decide(9, available, used, budget, psi).width, n);
        }
    }
    #[test]
    fn allocations_never_exceed_either_budget() {
        for ready in 0..=5 {
            for a in [0, 1536, 2048, 4096, 8192, 16384, u64::MAX] {
                for budget in [0, 1536, 3072, HARD] {
                    for used in [0, 128, 4096, u64::MAX] {
                        let d = decide(ready, a, used, budget, 0);
                        assert!(d.width <= ready.min(3));
                        let reserved = d.width as u64 * d.worker_mib;
                        assert!(reserved <= crate::weave::usable(a));
                        assert!(reserved <= budget.saturating_sub(used).saturating_sub(MARGIN));
                        assert!(if d.width > 0 {
                            (WORKER_MIB..=MAX_WORKER).contains(&d.worker_mib)
                        } else {
                            d.worker_mib == 0
                        });
                    }
                }
            }
        }
        let d = decide(3, 16384, 0, HARD, 0);
        assert_eq!((d.width, d.worker_mib), (3, 2304));
    }
    #[test]
    fn psi_is_conservative() {
        assert_eq!(
            pressure("some avg10=99.00\nfull avg10=1.01 avg60=5.02 total=3").unwrap(),
            502
        );
        for s in [
            "",
            "full avg10=NaN avg60=0.00",
            "full avg10=101.00 avg60=0.00",
        ] {
            assert!(pressure(s).is_err())
        }
    }
    #[test]
    fn pool_must_enforce_both_limits() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path();
        fs::write(p.join("memory.max"), (HARD * MIB).to_string()).unwrap();
        assert!(validate(p).is_err());
        fs::write(p.join("memory.swap.max"), "1").unwrap();
        assert!(validate(p).is_err());
        fs::write(p.join("memory.swap.max"), "0").unwrap();
        validate(p).unwrap();
        fs::write(p.join("memory.max"), "max").unwrap();
        assert!(validate(p).is_err());
    }
}
