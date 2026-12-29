//! Explicit Linux CLI adapters for a trusted operator. No host discovery or fallback.
use crate::{
    Id,
    agents::Reply,
    router::{Answer, Host, Policy, Ticket, Usage},
    weave::Worker,
};
use Host::*;
use serde::{Deserialize, Serialize};
use serde_json::Value as V;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
};
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registration {
    path: PathBuf,
    sha256: String,
    #[serde(default)]
    allow_requested_only: bool,
}
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
/// Registry, worker memory limit and whether a call changed the Claude directory.
pub struct Local(BTreeMap<Host, Registration>, AtomicU64, AtomicBool);
fn check(ok: bool, reason: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(reason.into()) }
}
impl Registration {
    fn verify(&self) -> Result<(), String> {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        let mut file = File::open(&self.path).map_err(|_| "CLI unavailable")?;
        std::io::copy(&mut file, &mut h).map_err(|_| "CLI read failed")?;
        check(
            format!("{:x}", h.finalize()) == self.sha256,
            "CLI digest mismatch",
        )
    }
}
impl Local {
    pub fn new(items: BTreeMap<Host, Registration>, policy: &Policy) -> Result<Self, String> {
        let required: BTreeSet<_> = policy.profiles.iter().map(|p| p.host).collect();
        check(
            items.keys().copied().eq(required),
            "host registration mismatch",
        )?;
        for (&h, r) in &items {
            check(
                r.path.is_absolute() && r.path.canonicalize().as_ref().ok() == Some(&r.path),
                "canonical CLI path required",
            )?;
            check(
                h == Claude || r.allow_requested_only,
                "requested-only identity not authorized",
            )?;
            r.verify()?;
        }
        for p in &policy.profiles {
            check(
                !p.model.starts_with('-') && !p.model.contains(".."),
                "invalid model",
            )?;
            if p.host == OpenCode {
                check(
                    p.model.starts_with("opencode-go/") || p.model.starts_with("opencode/"),
                    "OpenCode provider mismatch",
                )?;
            }
        }
        Ok(Self(items, AtomicU64::new(0), AtomicBool::new(false)))
    }
    pub fn identity(&self) -> Result<Id, String> {
        crate::commit(&("local/v1", &self.0)).map_err(|_| "registry encoding".into())
    }
}
fn number(v: &V) -> Result<u64, String> {
    v.as_u64().ok_or_else(|| "missing usage".into())
}
fn string(v: &V) -> Result<&str, String> {
    v.as_str()
        .filter(|x| !x.trim().is_empty())
        .ok_or_else(|| "missing text".into())
}
fn lines(bytes: &[u8]) -> Result<Vec<V>, String> {
    std::str::from_utf8(bytes)
        .map_err(|_| "invalid encoding")?
        .lines()
        .map(|line| serde_json::from_str(line).map_err(|_| "invalid stream frame".into()))
        .collect()
}
fn one(v: &mut Option<String>, value: &V) -> Result<(), String> {
    check(v.is_none(), "duplicate stream item")?;
    *v = Some(string(value)?.to_owned());
    Ok(())
}
fn parse(t: &Ticket, id: Id, bytes: &[u8]) -> Result<Answer, String> {
    let (session, text, usage) = match t.host {
        Claude | Agy => {
            let v: V = serde_json::from_slice(bytes).map_err(|_| "invalid CLI JSON")?;
            let u = &v["usage"];
            let input = number(&u["input_tokens"])?;
            let output = number(&u["output_tokens"])?;
            if t.host == Claude {
                check(
                    v["is_error"] == false
                        && v["subtype"] == "success"
                        && v["num_turns"] == 1
                        && v.get("stop_reason")
                            .is_none_or(|reason| reason == "end_turn"),
                    "Claude did not finish cleanly",
                )?;
                let models = v["modelUsage"].as_object().ok_or("missing model")?;
                check(
                    models.len() == 1 && models.contains_key(&t.model),
                    "Claude model mismatch",
                )?;
                (
                    string(&v["session_id"])?.to_owned(),
                    string(&v["result"])?.to_owned(),
                    Usage {
                        input,
                        output,
                        cache_read: number(&u["cache_read_input_tokens"])?,
                        cache_write: number(&u["cache_creation_input_tokens"])?,
                    },
                )
            } else {
                check(
                    v["status"] == "SUCCESS" && v["num_turns"] == 1,
                    "AGY did not finish cleanly",
                )?;
                let total = number(&u["total_tokens"])?;
                let cached = number(&u["cache_read_tokens"])?;
                let inc = total.checked_sub(output).ok_or("invalid AGY total")?;
                check(
                    inc == input || input.checked_add(cached) == Some(inc),
                    "inconsistent AGY usage",
                )?;
                (
                    string(&v["conversation_id"])?.to_owned(),
                    string(&v["response"])?.to_owned(),
                    Usage {
                        input: inc.checked_sub(cached).ok_or("AGY cache overflow")?,
                        cache_read: cached,
                        output,
                        cache_write: 0,
                    },
                )
            }
        }
        Codex => {
            let (mut sid, mut body, mut used) = (None, None, None);
            let mut started = false;
            for v in lines(bytes)? {
                check(used.is_none(), "event after terminal")?;
                match string(&v["type"])? {
                    "thread.started" => one(&mut sid, &v["thread_id"])?,
                    "turn.started" if sid.is_some() && !started => started = true,
                    "item.completed"
                        if started
                            && v["item"]["type"] == "agent_message"
                            && v["item"]["phase"] == "final_answer" =>
                    {
                        one(&mut body, &v["item"]["text"])?
                    }
                    "item.completed" if started && v["item"]["type"] == "reasoning" => (),
                    "turn.completed" if body.is_some() => {
                        let u = &v["usage"];
                        let read = number(&u["cached_input_tokens"])?;
                        let write = number(&u["cache_write_input_tokens"])?;
                        let input = number(&u["input_tokens"])?
                            .checked_sub(read)
                            .and_then(|n| n.checked_sub(write))
                            .ok_or("cache overflow")?;
                        used = Some(Usage {
                            input,
                            cache_read: read,
                            cache_write: write,
                            output: number(&u["output_tokens"])?,
                        });
                    }
                    _ => return Err("unexpected Codex event".into()),
                }
            }
            (
                sid.ok_or("missing thread")?,
                body.ok_or("missing answer")?,
                used.ok_or("missing turn completion")?,
            )
        }
        OpenCode => open_events(bytes)?,
    };
    let raw = text.trim();
    let body = raw
        .strip_prefix("```json")
        .or_else(|| raw.strip_prefix("```"))
        .and_then(|v| v.strip_suffix("```"))
        .unwrap_or(raw)
        .trim();
    check(
        body.len() <= 16384 && !body.is_empty() && usage.total().is_some_and(|n| n > 0),
        "invalid response",
    )?;
    let session = crate::commit(&(t.host, session)).map_err(|_| "session encoding")?;
    Ok(Answer {
        host: t.host,
        model: t.model.clone(),
        usage: Some(usage),
        reply: Reply {
            request: id,
            session,
            body: body.into(),
            provider: if t.host == Claude {
                "model_reported"
            } else {
                "requested_only"
            }
            .into(),
        },
    })
}
fn open_events(bytes: &[u8]) -> Result<(String, String, Usage), String> {
    let (mut sid, mut body, mut used) = (None, None, None);
    for v in lines(bytes)? {
        check(used.is_none(), "event after terminal")?;
        let part = &v["part"];
        let session = string(&v["sessionID"])?;
        check(
            sid.as_deref().is_none_or(|s| s == session) && part["sessionID"] == session,
            "session mismatch",
        )?;
        match string(&v["type"])? {
            "step_start" => one(&mut sid, &v["sessionID"])?,
            "text" if sid.is_some() => one(&mut body, &part["text"])?,
            "reasoning" if sid.is_some() => (),
            "step_finish" if body.is_some() && part["reason"] == "stop" => {
                let u = &part["tokens"];
                used = Some(Usage {
                    input: number(&u["input"])?,
                    output: number(&u["output"])?
                        .checked_add(number(&u["reasoning"])?)
                        .ok_or("overflow")?,
                    cache_read: number(&u["cache"]["read"])?,
                    cache_write: number(&u["cache"]["write"])?,
                });
            }
            _ => return Err("unexpected OpenCode event".into()),
        }
    }
    Ok((
        sid.ok_or("missing session")?,
        body.ok_or("missing answer")?,
        used.ok_or("missing finish")?,
    ))
}
fn configure(cmd: &mut Command, r: &Registration, t: &Ticket, prompt: &str) -> Result<(), String> {
    let home = std::env::var("HOME").map_err(|_| "HOME required")?;
    cmd.args([
        "/usr/bin/env",
        "-i",
        "LANG=C.UTF-8",
        "PATH=/usr/local/bin:/usr/bin:/bin",
    ]);
    if t.host == OpenCode {
        cmd.args([
            "OPENCODE_DISABLE_AUTOUPDATE=true",
            "OPENCODE_DISABLE_EXTERNAL_SKILLS=true",
            "OPENCODE_DISABLE_CLAUDE_CODE=true",
            r#"OPENCODE_CONFIG_CONTENT={"permission":"deny","share":"disabled"}"#,
        ]);
    }
    {
        cmd.arg(format!("HOME={home}")).arg(format!(
            "USER={}",
            std::env::var("USER").map_err(|_| "USER required")?
        ));
        cmd.arg(format!(
            "XDG_RUNTIME_DIR=/run/user/{}",
            rustix::process::getuid().as_raw()
        ));
    }
    cmd.arg(&r.path);
    match t.host {
        Claude => {
            cmd.args([
                "-p",
                "--model",
                &t.model,
                "--output-format",
                "json",
                "--tools",
                "",
                "--strict-mcp-config",
                "--disable-slash-commands",
                "--setting-sources",
                "",
                "--no-session-persistence",
                "--max-budget-usd",
                "0.75",
            ]);
        }
        Codex => {
            cmd.args([
                "exec",
                "--ephemeral",
                "--ignore-user-config",
                "--skip-git-repo-check",
                "--sandbox",
                "read-only",
                "-m",
                &t.model,
                "-c",
                "model_reasoning_effort=\"low\"",
                "--json",
                "-",
            ]);
        }
        Agy => {
            cmd.args([
                "--no-server",
                "--disable-slash-commands",
                "--sandbox",
                "--model",
                &t.model,
                "--output-format",
                "json",
                "--print-timeout",
                "85s",
                "-p",
                prompt,
            ]);
        }
        OpenCode => {
            cmd.args([
                "run",
                "--standalone",
                "--archived",
                "--format",
                "json",
                "-m",
                &t.model,
            ]);
        }
    }
    Ok(())
}
/// Claude includes the working directory in its context. A constant path lets
/// calls share a cached prefix. Workers get no tools and nothing may be stored here.
fn workspace() -> PathBuf {
    format!(
        "/run/user/{}/atlas-rs-workspace",
        rustix::process::getuid().as_raw()
    )
    .into()
}
/// Create the directory if missing. Never repair or empty an existing one.
fn prepare(dir: &Path) -> Result<(), String> {
    use std::os::unix::fs::DirBuilderExt;
    match fs::DirBuilder::new().mode(0o500).create(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => {
            Err("worker directory unavailable".into())
        }
        _ => vacant(dir),
    }
}
fn vacant(dir: &Path) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    let m = fs::symlink_metadata(dir).map_err(|_| "worker directory unavailable")?;
    check(
        m.is_dir()
            && m.uid() == rustix::process::getuid().as_raw()
            && m.mode() & 0o7777 == 0o500
            && fs::read_dir(dir).is_ok_and(|mut items| items.next().is_none()),
        "worker directory altered",
    )
}
impl Worker for Local {
    fn ready(&self) -> Result<(), String> {
        if self.0.contains_key(&Claude) {
            check(!self.2.load(Ordering::Acquire), "worker directory altered")?;
            prepare(&workspace())?;
        }
        Ok(())
    }
    fn allocate(&self, mib: u64) {
        self.1.store(mib, Ordering::Release);
    }
    fn run(&self, index: usize, t: &Ticket, id: Id, prompt: &str) -> Result<Answer, String> {
        check(
            prompt.len() <= 32768 && !prompt.contains('\0'),
            "bad prompt",
        )?;
        let mib = self.1.load(Ordering::Acquire);
        check(mib > 0, "missing worker budget")?;
        let r = self.0.get(&t.host).ok_or("host disabled")?;
        r.verify()?;
        // Hold the scratch directory of the other hosts until the call ends.
        let scratch = (t.host != Claude)
            .then(tempfile::tempdir)
            .transpose()
            .map_err(|_| "scratch unavailable")?;
        let cwd = scratch.as_ref().map_or_else(workspace, |d| d.path().into());
        let unit = format!(
            "atlas-rs-weave-{}.service",
            id.0.iter().map(|b| format!("{b:02x}")).collect::<String>()
        );
        let mut cmd = Command::new("/usr/bin/timeout");
        cmd.args([
            "-k",
            "3",
            "148",
            "/usr/bin/systemd-run",
            "--user",
            "--no-ask-password",
            "--quiet",
            "--wait",
            "--pipe",
            "--collect",
            "--unit",
            &unit,
            "--service-type=exec",
            "--expand-environment=no",
            crate::governor::SLICE_ARG,
            "-p",
            &format!("MemoryMax={mib}M"),
            "-p",
            "MemorySwapMax=0",
            "-p",
            "TasksMax=96",
            "-p",
            "RuntimeMaxSec=135",
            "-p",
            "TimeoutStartSec=5",
            "-p",
            "TimeoutStopSec=3",
            "-p",
            "NoNewPrivileges=yes",
            "-p",
            "KillMode=control-group",
            "-p",
            "OOMPolicy=kill",
            "--working-directory",
        ])
        .arg(&cwd)
        .arg("--")
        .arg(std::env::current_exe().map_err(|_| "missing supervisor")?)
        .arg("__atlas_launch")
        .arg(&unit)
        .arg(mib.to_string());
        configure(&mut cmd, r, t, prompt)?;
        eprintln!("Atlas dispatch {index} {:?} {:?}", t.host, t.role);
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "CLI start failed")?;
        let mut input = child.stdin.take().ok_or("missing stdin")?;
        let output = child.stdout.take().ok_or("missing stdout")?;
        let mut bytes = Vec::new();
        let ok = thread::scope(|s| {
            let writer = s.spawn(move || {
                if t.host == Agy {
                    Ok(())
                } else {
                    input.write_all(prompt.as_bytes())
                }
            });
            let read = output.take(524289).read_to_end(&mut bytes);
            writer.join().is_ok_and(|v| v.is_ok()) && read.is_ok()
        });
        let success = child.wait().is_ok_and(|v| v.success());
        if !success {
            let _ = Command::new("/usr/bin/timeout")
                .args(["8", "/usr/bin/systemctl", "--user", "stop", &unit])
                .output();
        }
        let slice = crate::governor::pool();
        let empty = match fs::read_to_string(slice.join(&unit).join("cgroup.events")) {
            Ok(events) => events.lines().any(|v| v == "populated 0"),
            Err(e) => e.kind() == std::io::ErrorKind::NotFound && slice.is_dir(),
        };
        check(empty, "unconfirmed CLI teardown")?;
        // Keep a paid reply. The next admission refuses before reserving calls.
        if t.host == Claude && vacant(&workspace()).is_err() {
            self.2.store(true, Ordering::Release);
            eprintln!("Atlas worker directory altered. The next dispatch will stop");
        }
        check(
            success && ok && bytes.len() <= 524288,
            "CLI failed or exceeded output limit",
        )?;
        parse(t, id, &bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::Role;
    use serde_json::json;
    fn ticket(host: Host) -> Ticket {
        Ticket {
            host,
            role: Role::Planner,
            model: "m".into(),
            family: "f".into(),
            tokens: 100,
        }
    }
    fn read(host: Host, frames: &[V]) -> Result<Answer, String> {
        let data = frames
            .iter()
            .map(V::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        parse(&ticket(host), Id::digest(b"x"), data.as_bytes())
    }
    #[test]
    fn claude_rejects_incomplete_turns_and_model_substitution() {
        let mut msg = json!({"is_error":false,"subtype":"success","num_turns":1,"session_id":"a","result":"{}","modelUsage":{"m":{}},"usage":{"input_tokens":1,"output_tokens":2,"cache_read_input_tokens":3,"cache_creation_input_tokens":4}});
        assert_eq!(
            read(Claude, &[msg.clone()]).unwrap().usage.unwrap().total(),
            Some(10)
        );
        for stop in [json!("max_tokens"), json!("tool_use"), json!(null)] {
            msg["stop_reason"] = stop;
            assert!(read(Claude, &[msg.clone()]).is_err());
        }
        msg["stop_reason"] = json!("end_turn");
        assert!(read(Claude, &[msg.clone()]).is_ok());
        msg["modelUsage"] = json!({"other":{}});
        assert!(read(Claude, &[msg.clone()]).is_err());
        msg["modelUsage"]["m"] = json!({});
        assert!(read(Claude, &[msg]).is_err());
    }
    #[test]
    fn agy_total_is_not_thinking_plus_output() {
        let mut msg = json!({"conversation_id":"z","status":"SUCCESS","response":"{}","num_turns":1,"usage":{"input_tokens":10,"cache_read_tokens":3,"output_tokens":5,"thinking_tokens":4,"total_tokens":15}});
        let a = read(Agy, &[msg.clone()]).unwrap();
        assert_eq!(a.usage.unwrap().total(), Some(15));
        assert_eq!(a.reply.provider, "requested_only");
        msg["usage"]["total_tokens"] = json!(14);
        assert!(read(Agy, &[msg]).is_err());
    }
    #[test]
    fn codex_strict_turn_and_cache() {
        let mut f = vec![
            json!({"type":"thread.started","thread_id":"s"}),
            json!({"type":"turn.started"}),
            json!({"type":"item.completed","item":{"type":"agent_message","phase":"final_answer","text":"{}"}}),
            json!({"type":"turn.completed","usage":{"input_tokens":12,"cache_write_input_tokens":0,"cached_input_tokens":4,"output_tokens":3}}),
        ];
        assert_eq!(read(Codex, &f).unwrap().usage.unwrap().total(), Some(15));
        assert!(read(Codex, &f[..3]).is_err());
        f.push(f[3].clone());
        assert!(read(Codex, &f).is_err());
        f.pop();
        f[3]["usage"]["cached_input_tokens"] = json!(18);
        assert!(read(Codex, &f).is_err());
    }
    #[test]
    fn opencode_single_session_single_answer() {
        let mut f = vec![
            json!({"type":"step_start","sessionID":"a","part":{"sessionID":"a"}}),
            json!({"type":"text","sessionID":"a","part":{"sessionID":"a","text":"{}"}}),
            json!({"type":"step_finish","sessionID":"a","part":{"sessionID":"a","reason":"stop","tokens":{"input":1,"output":2,"reasoning":3,"cache":{"read":4,"write":5}}}}),
        ];
        assert_eq!(read(OpenCode, &f).unwrap().usage.unwrap().total(), Some(15));
        f[1]["part"]["sessionID"] = json!("b");
        assert!(read(OpenCode, &f).is_err());
        f[1]["part"]["sessionID"] = json!("a");
        f[2]["part"]["tokens"]["output"] = json!(u64::MAX);
        assert!(read(OpenCode, &f).is_err());
    }
    #[test]
    fn altered_worker_directory_is_refused() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let tmp = tempfile::tempdir().unwrap();
        let mode = |p: &Path, m| fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap();
        let dir = tmp.path().join("work");
        assert!(vacant(&dir).is_err());
        assert!(!dir.exists());
        prepare(&dir).unwrap();
        assert_eq!(
            fs::metadata(&dir).unwrap().permissions().mode() & 0o7777,
            0o500
        );
        vacant(&dir).unwrap();
        mode(&dir, 0o700);
        assert!(vacant(&dir).is_err());
        fs::write(dir.join("left"), b"").unwrap();
        mode(&dir, 0o500);
        assert!(vacant(&dir).is_err());
        mode(&dir, 0o700);
        fs::remove_file(dir.join("left")).unwrap();
        mode(&dir, 0o500);
        vacant(&dir).unwrap();
        let link = tmp.path().join("link");
        symlink(&dir, &link).unwrap();
        assert!(prepare(&link).is_err());
        let file = tmp.path().join("file");
        fs::write(&file, b"").unwrap();
        assert!(prepare(&file).is_err());
    }
    #[test]
    fn pinned_cli_change_refused_before_launch() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cli");
        fs::write(&path, b"").unwrap();
        let r = Registration {
            path: path.clone(),
            allow_requested_only: false,
            sha256: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".into(),
        };
        r.verify().unwrap();
        fs::write(path, b"modified").unwrap();
        assert!(r.verify().is_err())
    }
}
