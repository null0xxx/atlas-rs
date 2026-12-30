//! The supervisor sends only one bounded request to each transient service.
use super::*;
use std::time::{SystemTime, UNIX_EPOCH};
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_micros() as u64
}
fn group(unit: &str) -> PathBuf {
    let id = rustix::process::getuid().as_raw();
    format!("/sys/fs/cgroup/user.slice/user-{id}.slice/user@{id}.service/app.slice/{unit}").into()
}
fn metric(dir: &Path, name: &str) -> Result<u64, String> {
    fs::read_to_string(dir.join(name))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .ok_or(format!("missing {name}"))
}
pub fn session(args: &[String]) -> Result<(), String> {
    let [unit, role] = args else {
        return Err("bad job".into());
    };
    let role: Role = serde_json::from_str(role).map_err(|_| "role")?;
    let dir = group(unit);
    let actual = fs::read_to_string("/proc/self/cgroup").map_err(|_| "no cgroup")?;
    if !unit.starts_with("atlas-rs-weave-")
        || unit.contains('/')
        || format!(
            "/sys/fs/cgroup{}",
            actual.trim().strip_prefix("0::").ok_or("not unified")?
        ) != dir.to_string_lossy()
        || metric(&dir, "memory.max")? != weave::WORKER_MIB * 1048576
        || metric(&dir, "memory.swap.max")? != 0
        || metric(&dir, "pids.max")? != 96
    {
        return Err("invalid group limits".into());
    }
    let mut prompt = String::new();
    std::io::stdin()
        .take(32769)
        .read_to_string(&mut prompt)
        .map_err(|_| "bad prompt")?;
    if prompt.len() > 32768 || prompt.is_empty() {
        return Err("bad size".into());
    }
    let tmp = tempfile::tempdir().map_err(|_| "session tempdir")?;
    let mut h = Host {
        last: Value::Null,
        probe: None,
        samples: vec![],
        dir: tmp.path().into(),
        live: true,
        i: 0,
    };
    let start = now();
    h.ask(role, Id::digest(prompt.as_bytes()), &prompt)?;
    let end = now();
    let events = fs::read_to_string(dir.join("memory.events")).map_err(|_| "events")?;
    if !events.lines().any(|l| l == "oom 0")
        || !events.lines().any(|l| l == "oom_kill 0")
        || !fs::read_to_string(dir.join("pids.events"))
            .is_ok_and(|s| s.lines().any(|l| l == "max 0"))
    {
        return Err("worker resource failure".into());
    }
    h.last["worker"] = json!({"unit":unit,"start_us":start,"end_us":end,"peak_bytes":metric(&dir,"memory.peak")?,"limit_mib":weave::WORKER_MIB,"swap_bytes":0,"tasks_max":96});
    println!("{}", h.last);
    Ok(())
}
pub struct Sessions {
    pub dir: PathBuf,
    pub live: bool,
}
impl weave::Worker for Sessions {
    fn run(
        &self,
        i: usize,
        t: &router::Ticket,
        id: Id,
        prompt: &str,
    ) -> Result<router::Answer, router::Failure> {
        if t.host != router::Host::Claude || t.model != "claude-sonnet-5-6" {
            return Err("only Claude supported".into());
        }
        eprintln!("Weave {i} {:?}", t.role);
        if self.live {
            let unit = format!(
                "atlas-rs-weave-{}-{i}-{}.service",
                std::process::id(),
                now()
            );
            let tmp = tempfile::tempdir().map_err(|_| "scratch")?;
            let mut child = Command::new("/usr/bin/timeout")
                .args([
                    "-k",
                    "2",
                    "136",
                    "/usr/bin/systemd-run",
                    "--user",
                    "--no-ask-password",
                    "--quiet",
                    "--wait",
                    "--pipe",
                    "--collect",
                    "--unit",
                    &unit,
                    "-p",
                    "MemoryMax=1024M",
                    "-p",
                    "MemorySwapMax=0",
                    "-p",
                    "TasksMax=96",
                    "-p",
                    "RuntimeMaxSec=120",
                    "-p",
                    "TimeoutStopSec=4",
                    "-p",
                    "KillMode=control-group",
                    "-p",
                    "OOMPolicy=kill",
                    "--working-directory",
                ])
                .arg(tmp.path())
                .arg(std::env::current_exe().map_err(|_| "exe")?)
                .args([
                    "__weave_session",
                    &unit,
                    &serde_json::to_string(&t.role).unwrap(),
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn()
                .map_err(|_| "unit start")?;
            let mut input = child.stdin.take().unwrap();
            let mut output = child.stdout.take().unwrap();
            let mut bytes = Vec::new();
            let io = std::thread::scope(|scope| {
                let writer = scope.spawn(move || input.write_all(prompt.as_bytes()));
                let read = (&mut output).take(131073).read_to_end(&mut bytes);
                drop(output);
                writer.join().unwrap().and(read)
            });
            let ok = child.wait().is_ok_and(|s| s.success()) && io.is_ok() && bytes.len() <= 131072;
            if !ok {
                let _ = Command::new("/usr/bin/timeout")
                    .args(["8", "/usr/bin/systemctl", "--user", "stop", &unit])
                    .status();
            }
            let dir = group(&unit);
            match fs::read_to_string(dir.join("cgroup.events")) {
                Ok(t) if t.lines().any(|l| l == "populated 0") => {}
                Err(e)
                    if e.kind() == std::io::ErrorKind::NotFound
                        && dir.parent().is_some_and(Path::is_dir) => {}
                _ => return Err("teardown unconfirmed".into()),
            }
            if !ok {
                return Err(format!("session {i} failed, remote state unknown").into());
            }
            fs::File::create_new(self.dir.join(format!("{i}.json")))
                .and_then(|mut f| f.write_all(&bytes))
                .map_err(|_| "recording failure")?;
        }
        let mut h = Host {
            last: Value::Null,
            probe: None,
            samples: vec![],
            dir: self.dir.clone(),
            live: false,
            i: i - 1,
        };
        router::Backend::call(&mut &mut h, t, id, prompt)
    }
}
