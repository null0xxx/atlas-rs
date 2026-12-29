use super::*;
use std::io::Read;

const LOG_LIMIT: usize = 65536;
fn number(path: &Path) -> Result<u64, String> {
    fs::read_to_string(path)
        .map_err(|_| "missing controller")?
        .trim()
        .parse()
        .map_err(|_| "invalid counter".into())
}
fn event(path: &Path, key: &str) -> Result<u64, String> {
    fs::read_to_string(path)
        .map_err(|_| "missing events")?
        .lines()
        .find_map(|s| {
            let (k, v) = s.split_once(' ')?;
            (k == key).then(|| v.parse().ok()).flatten()
        })
        .ok_or_else(|| "missing event".into())
}
pub(super) fn headroom(dir: &Path) -> Result<u64, String> {
    let text = fs::read_to_string("/proc/meminfo").map_err(|_| "missing meminfo")?;
    let mut bytes = text
        .lines()
        .find_map(|s| {
            s.strip_prefix("MemAvailable:")?
                .split_whitespace()
                .next()?
                .parse::<u64>()
                .ok()
        })
        .ok_or("unknown memory")?
        .saturating_mul(1024);
    for parent in dir
        .ancestors()
        .take_while(|p| *p != Path::new("/sys/fs/cgroup"))
    {
        let max =
            fs::read_to_string(parent.join("memory.max")).map_err(|_| "missing parent limit")?;
        if max.trim() != "max" {
            let ceiling = max
                .trim()
                .parse::<u64>()
                .map_err(|_| "invalid parent limit")?;
            bytes = bytes.min(ceiling.saturating_sub(number(&parent.join("memory.current"))?));
        }
    }
    Ok(bytes / MIB)
}
fn validate(group: &Path, ram: u64) -> Result<(), String> {
    crate::governor::validate(&crate::governor::pool())?;
    let actual = fs::read_to_string("/proc/self/cgroup").map_err(|_| "missing cgroup")?;
    let cpu = fs::read_to_string(group.join("cpu.max")).map_err(|_| "missing CPU quota")?;
    let quota: Vec<u64> = cpu
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .map_err(|_| "invalid CPU quota")?;
    if quota.len() != 2
        || quota[0] != quota[1]
        || actual.trim().strip_prefix("0::")
            != group
                .to_str()
                .and_then(|s| s.strip_prefix("/sys/fs/cgroup"))
        || number(&group.join("memory.max"))? != ram * MIB
        || number(&group.join("memory.swap.max"))? != 0
        || number(&group.join("memory.oom.group"))? != 1
        || number(&group.join("pids.max"))? != TASKS
        || headroom(group.parent().ok_or("invalid parent")?)? < ram + RESERVE
    {
        return Err("limits or admission not confirmed".into());
    }
    Ok(())
}
fn drain(mut pipe: impl Read) -> std::io::Result<(Vec<u8>, u64)> {
    let mut kept = Vec::new();
    let mut total = 0u64;
    let mut buf = [0; 8192];
    loop {
        let n = pipe.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total = total.saturating_add(n as u64);
        kept.extend_from_slice(&buf[..n.min(LOG_LIMIT - kept.len())])
    }
    Ok((kept, total))
}
fn groups(text: &str) -> Option<(u64, Vec<String>)> {
    let mut lines = text
        .lines()
        .filter_map(|s| s.strip_prefix("ATLAS-TESTS-2 "));
    let (count, mut values, events, parents): (u64, Vec<String>, u64, u64) =
        serde_json::from_str(lines.next()?).ok()?;
    let active = crate::evidence::summary(text, None, Some((events, parents)))?;
    if lines.next().is_some()
        || count != active
        || count > 65536
        || values.len() > 512
        || values.len() as u64 > count
        || values.is_empty() != (count == 0)
        || values
            .iter()
            .any(|v| v.len() != 64 || !v.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return None;
    }
    values.sort_unstable();
    if values.windows(2).any(|w| w[0] == w[1]) {
        return None;
    }
    Some((active, values))
}
fn run(
    source: &Path,
    pattern: &str,
    ram: u64,
    group: &Path,
    profile: &str,
) -> Result<Observation, String> {
    validate(group, ram)?;
    let mut cmd = Command::new("/usr/bin/bwrap");
    cmd.env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .args([
            "--unshare-user",
            "--unshare-pid",
            "--unshare-ipc",
            "--unshare-net",
            "--unshare-uts",
            "--disable-userns",
            "--new-session",
            "--die-with-parent",
            "--cap-drop",
            "ALL",
            "--clearenv",
            "--ro-bind",
            "/usr/lib",
            "/usr/lib",
            "--ro-bind",
            "/usr/lib64",
            "/usr/lib64",
            "--symlink",
            "usr/lib",
            "lib",
            "--symlink",
            "usr/lib64",
            "lib64",
            "--ro-bind",
            "/usr/bin/python3",
            "/usr/bin/python3",
            "--ro-bind",
            "/usr/bin/git",
            "/usr/bin/git",
        ]);
    if profile != "minimal" {
        if hex(&fs::read("/usr/bin/bash").map_err(|_| "bash unavailable")?) != profile {
            return Err("bash changed".into());
        }
        cmd.args([
            "--ro-bind",
            "/usr/bin/bash",
            "/usr/bin/bash",
            "--symlink",
            "usr/bin",
            "bin",
        ]);
    }
    cmd.args([
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--size",
        "4194304",
        "--tmpfs",
        "/dev/shm",
        "--size",
        "16777216",
        "--tmpfs",
        "/tmp",
        "--ro-bind",
    ])
    .arg(source)
    .args([
        "/src",
        "--remount-ro",
        "/",
        "--chdir",
        "/src",
        "--setenv",
        "HOME",
        "/tmp",
        "--setenv",
        "PATH",
        "/usr/bin",
        "--setenv",
        "LANG",
        "C.UTF-8",
        "--setenv",
        "TMPDIR",
        "/tmp",
        "/usr/bin/python3",
        "-I",
        "-B",
        "-S",
        "-c",
        include_str!("bootstrap.py"),
        pattern,
    ]);
    for ns in ["user", "pid", "mnt", "net", "ipc", "uts"] {
        cmd.arg(fs::read_link(format!("/proc/self/ns/{ns}")).map_err(|_| "missing namespace")?);
    }
    let mut child = cmd.spawn().map_err(|_| "bubblewrap unavailable")?;
    let out = child.stdout.take().ok_or("stdout")?;
    let err = child.stderr.take().ok_or("stderr")?;
    let stdout = std::thread::spawn(move || drain(out));
    let stderr = std::thread::spawn(move || drain(err));
    let status = child.wait().map_err(|_| "wait failure")?;
    let (o, olen) = stdout
        .join()
        .map_err(|_| "stdout panic")?
        .map_err(|_| "stdout lost")?;
    let (e, elen) = stderr
        .join()
        .map_err(|_| "stderr panic")?
        .map_err(|_| "stderr lost")?;
    let mut active = None;
    let mut passed_groups = vec![];
    let reason = if event(&group.join("memory.events"), "oom")? > 0 {
        Reason::Memory
    } else if event(&group.join("pids.events"), "max")? > 0 {
        Reason::Tasks
    } else if olen > LOG_LIMIT as u64 || elen > LOG_LIMIT as u64 {
        Reason::OutputLimit
    } else if let Ok(text) = std::str::from_utf8(&e) {
        match status.code() {
            Some(5)
                if text.trim_end().ends_with("NO TESTS RAN")
                    && matches!(groups(text), Some((0, _))) =>
            {
                active = Some(0);
                Reason::NoTests
            }
            Some(0) => {
                active = groups(text).map(|(n, ids)| {
                    passed_groups = ids;
                    n
                });
                match active {
                    Some(0) => Reason::NoTests,
                    Some(_) => Reason::TestSignal,
                    None => Reason::Unconfirmed,
                }
            }
            Some(1)
                if text.lines().any(|s| s.starts_with("Ran "))
                    && text.trim_end().lines().last().is_some_and(|s| {
                        s.starts_with("FAILED (failures=") && !s.contains("errors=")
                    }) =>
            {
                Reason::TestFailure
            }
            _ => Reason::Unconfirmed,
        }
    } else {
        Reason::Unconfirmed
    };
    let failure_signature = if reason == Reason::TestFailure {
        let text = std::str::from_utf8(&e).map_err(|_| "invalid diagnostic")?;
        let lines: Vec<_> = text
            .lines()
            .filter(|s| s.starts_with("FAIL: ") || s.starts_with("AssertionError"))
            .collect();
        lines
            .iter()
            .any(|s| s.starts_with("FAIL: "))
            .then(|| Id::digest(lines.join("\n").as_bytes()))
    } else {
        None
    };
    Ok(Observation {
        passed_groups,
        failure_signature,
        reason,
        active,
        peak_bytes: Some(number(&group.join("memory.peak"))?),
        tasks_peak: Some(number(&group.join("pids.peak"))?),
        stdout_bytes: Some(olen),
        stderr_bytes: Some(elen),
        stream_prefixes: Some([hex(&o), hex(&e)]),
    })
}
#[doc(hidden)]
pub fn service(args: &[String]) -> Result<(), String> {
    let [source, pattern, ram, unit, profile] = args else {
        return Err("incorrect service args".into());
    };
    let ram = ram.parse().map_err(|_| "bad ram")?;
    check(pattern, ram, 1)?;
    if !unit.starts_with("atlas-rs-") || !unit.ends_with(".service") || unit.contains('/') {
        return Err("bad unit".into());
    }
    let obs = run(
        Path::new(source),
        pattern,
        ram,
        &crate::governor::pool().join(unit),
        profile,
    )?;
    println!(
        "{}",
        serde_json::to_string(&obs).map_err(|_| "serialization")?
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manifests_are_bounded_unambiguous_and_counted() {
        let good = "a".repeat(64);
        let manifest = |n: u64, ids: &[String]| {
            format!(
                "ATLAS-TESTS-2 {}\nRan {n} tests in 0.1s\n\nOK",
                serde_json::json!([n, ids, 0, 0])
            )
        };
        let ok = manifest(1, std::slice::from_ref(&good));
        assert_eq!(groups(&ok), Some((1, vec![good.clone()])));
        assert!(groups(&ok.replace("Ran 1", "Ran 2")).is_none());
        assert!(groups(&ok.replace("OK", "OK (skipped=1)")).is_none());
        assert!(groups(&format!("{ok}\n{ok}")).is_none());
        assert!(groups(&manifest(2, &[good.clone(), good.clone()])).is_none());
        assert!(groups(&manifest(1, &["short".into()])).is_none());
        assert!(groups(&manifest(65537, &[good])).is_none());
        assert!(groups("no manifest").is_none());
    }
    #[test]
    fn bounded() {
        let (b, total) = drain(std::io::repeat(1).take(10_000_000)).unwrap();
        assert_eq!(b.len(), LOG_LIMIT);
        assert_eq!(total, 10_000_000)
    }
}
