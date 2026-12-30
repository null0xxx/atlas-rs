//! Explicit Linux CLI adapters for a trusted operator. No host discovery or fallback.
use crate::{
    Id,
    agents::Reply,
    router::{Answer, Failure, Host, MAX_REPORT, Policy, Ticket, Usage},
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
/// The reply text. It may be empty, because its usage still counts.
fn content(v: &mut Option<String>, value: &V) -> Result<(), String> {
    check(v.is_none(), "duplicate stream item")?;
    *v = Some(value.as_str().ok_or("missing text")?.to_owned());
    Ok(())
}
/// How the host says a reply ended.
#[derive(Clone, Copy, PartialEq)]
enum End {
    Complete,
    /// The model stopped too early. The usage is final.
    Cut,
    /// The call did not end as one finished turn. The usage may miss a part.
    Error,
}
/// `clean` means that the CLI took the whole prompt and exited without an error.
fn parse(t: &Ticket, id: Id, bytes: &[u8], clean: bool) -> Result<Answer, Failure> {
    let (session, text, usage, end) = match t.host {
        Claude | Agy => {
            let v: V = serde_json::from_slice(bytes).map_err(|_| "invalid CLI JSON")?;
            let u = &v["usage"];
            let input = number(&u["input_tokens"])?;
            let output = number(&u["output_tokens"])?;
            if t.host == Claude {
                let end = match v.get("stop_reason") {
                    _ if v["is_error"] != false
                        || v["subtype"] != "success"
                        || v["num_turns"] != 1 =>
                    {
                        End::Error
                    }
                    None => End::Complete,
                    Some(V::String(reason)) if reason == "end_turn" => End::Complete,
                    // A stop reason arrives together with the final usage.
                    Some(V::String(_)) => End::Cut,
                    Some(_) => End::Error,
                };
                let models = v["modelUsage"].as_object().ok_or("missing model")?;
                check(
                    models.len() == 1 && models.contains_key(&t.model),
                    "Claude model mismatch",
                )?;
                (
                    string(&v["session_id"])?.to_owned(),
                    v["result"].as_str().unwrap_or_default().to_owned(),
                    Usage {
                        input,
                        output,
                        cache_read: number(&u["cache_read_input_tokens"])?,
                        cache_write: number(&u["cache_creation_input_tokens"])?,
                    },
                    end,
                )
            } else {
                let end = if v["status"] == "SUCCESS" && v["num_turns"] == 1 {
                    End::Complete
                } else {
                    End::Error
                };
                let total = number(&u["total_tokens"])?;
                let cached = number(&u["cache_read_tokens"])?;
                let inc = total.checked_sub(output).ok_or("invalid AGY total")?;
                check(
                    inc == input || input.checked_add(cached) == Some(inc),
                    "inconsistent AGY usage",
                )?;
                (
                    string(&v["conversation_id"])?.to_owned(),
                    v["response"].as_str().unwrap_or_default().to_owned(),
                    Usage {
                        input: inc.checked_sub(cached).ok_or("AGY cache overflow")?,
                        cache_read: cached,
                        output,
                        cache_write: 0,
                    },
                    end,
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
                        content(&mut body, &v["item"]["text"])?
                    }
                    "item.completed" if started && v["item"]["type"] == "reasoning" => (),
                    "turn.completed" if started => {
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
                body.unwrap_or_default(),
                used.ok_or("missing turn completion")?,
                End::Complete,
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
    let total = usage.total().filter(|n| *n > 0).ok_or("missing usage")?;
    // The usage of an error is a lower bound. It may raise the charge above the
    // reservation, but never lower it.
    if end == End::Error && total <= t.tokens {
        return Err("host error without final usage".into());
    }
    let session = crate::commit(&(t.host, session)).map_err(|_| "session encoding")?;
    let answer = Answer {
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
    };
    match end {
        End::Complete => {
            let answer = answer.usable()?;
            check(clean, "CLI failed after a complete reply")?;
            Ok(answer)
        }
        End::Cut => Err(answer.unusable("reply cut off").into()),
        End::Error => Err(answer.unusable("host error, the usage is a minimum").into()),
    }
}
fn open_events(bytes: &[u8]) -> Result<(String, String, Usage, End), String> {
    let (mut sid, mut body, mut used) = (None, None, None);
    let mut end = End::Complete;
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
            "text" if sid.is_some() => content(&mut body, &part["text"])?,
            "reasoning" if sid.is_some() => (),
            "step_finish" if sid.is_some() => {
                end = match part["reason"].as_str() {
                    Some("stop") => End::Complete,
                    Some("length") => End::Cut,
                    _ => End::Error,
                };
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
        body.unwrap_or_default(),
        used.ok_or("missing finish")?,
        end,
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
    fn run(&self, index: usize, t: &Ticket, id: Id, prompt: &str) -> Result<Answer, Failure> {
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
            let read = output.take(MAX_REPORT as u64 + 1).read_to_end(&mut bytes);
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
        check(bytes.len() <= MAX_REPORT, "CLI exceeded output limit")?;
        parse(t, id, &bytes, success && ok)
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
    fn read(host: Host, frames: &[V]) -> Result<Answer, Failure> {
        exited(host, frames, true)
    }
    fn exited(host: Host, frames: &[V], clean: bool) -> Result<Answer, Failure> {
        let data = frames
            .iter()
            .map(V::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        parse(&ticket(host), Id::digest(b"x"), data.as_bytes(), clean)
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
    /// The recorded total of a reply that answers nothing. `None` is a lost reply.
    fn billed(result: Result<Answer, Failure>) -> Option<u64> {
        match Failure::separate(result) {
            Ok(Err(bill)) => {
                assert_eq!(bill.reported.reply.body, "");
                bill.reported.usage.unwrap().total()
            }
            Ok(Ok(_)) => panic!("unusable content became an answer"),
            Err(_) => None,
        }
    }
    fn reply(host: Host, text: &str, output: u64) -> Vec<V> {
        match host {
            Claude => vec![
                json!({"is_error":false,"subtype":"success","num_turns":1,"stop_reason":"end_turn","session_id":"a","result":text,"modelUsage":{"m":{}},"usage":{"input_tokens":1,"output_tokens":output,"cache_read_input_tokens":3,"cache_creation_input_tokens":4}}),
            ],
            Agy => vec![
                json!({"conversation_id":"z","status":"SUCCESS","response":text,"num_turns":1,"usage":{"input_tokens":5,"cache_read_tokens":3,"output_tokens":output,"total_tokens":output+8}}),
            ],
            Codex => vec![
                json!({"type":"thread.started","thread_id":"s"}),
                json!({"type":"turn.started"}),
                json!({"type":"item.completed","item":{"type":"agent_message","phase":"final_answer","text":text}}),
                json!({"type":"turn.completed","usage":{"input_tokens":8,"cache_write_input_tokens":0,"cached_input_tokens":4,"output_tokens":output}}),
            ],
            OpenCode => vec![
                json!({"type":"step_start","sessionID":"a","part":{"sessionID":"a"}}),
                json!({"type":"text","sessionID":"a","part":{"sessionID":"a","text":text}}),
                json!({"type":"step_finish","sessionID":"a","part":{"sessionID":"a","reason":"stop","tokens":{"input":1,"output":output,"reasoning":0,"cache":{"read":3,"write":4}}}}),
            ],
        }
    }
    #[test]
    fn unusable_text_keeps_its_reported_usage_on_every_host() {
        for host in [Claude, Agy, Codex, OpenCode] {
            assert!(read(host, &reply(host, "{}", 2)).is_ok());
            for text in ["", " ", "```json\n```", "```json\n", &"x".repeat(16385)] {
                assert_eq!(billed(read(host, &reply(host, text, 2))), Some(10));
                assert_eq!(billed(read(host, &reply(host, text, 200))), Some(208));
            }
            // A failed CLI may still have left a good text. It stays open, so
            // that the original receipt can settle it.
            assert_eq!(billed(exited(host, &reply(host, "{}", 2), false)), None);
            assert_eq!(billed(exited(host, &reply(host, "", 2), false)), Some(10));
            assert_eq!(
                billed(read(host, &reply(host, "", u64::MAX - 8))),
                Some(u64::MAX)
            );
        }
        for host in [Codex, OpenCode] {
            let mut silent = reply(host, "", 2);
            silent.remove(silent.len() - 2);
            assert_eq!(billed(read(host, &silent)), Some(10));
        }
    }
    #[test]
    fn cut_off_reply_is_billed_only_with_its_final_usage() {
        let mut claude = reply(Claude, "{", 2);
        claude[0]["stop_reason"] = json!("max_tokens");
        assert_eq!(billed(read(Claude, &claude)), Some(10));
        let mut open = reply(OpenCode, "{", 2);
        open[2]["part"]["reason"] = json!("length");
        assert_eq!(billed(read(OpenCode, &open)), Some(10));
        // An error may report less than was used. It never lowers the reservation.
        for (output, bill) in [(2, None), (93, Some(101))] {
            let mut claude = reply(Claude, "", output);
            claude[0]["is_error"] = json!(true);
            claude[0]["stop_reason"] = json!(null);
            assert_eq!(billed(read(Claude, &claude)), bill);
            claude[0].as_object_mut().unwrap().remove("result");
            assert_eq!(billed(read(Claude, &claude)), bill);
            let mut agy = reply(Agy, "", output);
            agy[0]["status"] = json!("ERROR");
            assert_eq!(billed(read(Agy, &agy)), bill);
            for host in [Claude, Agy] {
                let mut turns = reply(host, "{}", output);
                turns[0]["num_turns"] = json!(2);
                assert_eq!(billed(read(host, &turns)), bill);
            }
            for reason in ["tool-calls", "content-filter", "error"] {
                let mut open = reply(OpenCode, "{}", output);
                open[2]["part"]["reason"] = json!(reason);
                assert_eq!(billed(read(OpenCode, &open)), bill);
            }
        }
        // Zero usage is not a proof that nothing was used.
        let mut claude = reply(Claude, "", 0);
        for key in [
            "input_tokens",
            "cache_read_input_tokens",
            "cache_creation_input_tokens",
        ] {
            claude[0]["usage"][key] = json!(0);
        }
        assert_eq!(billed(read(Claude, &claude)), None);
        // Usage of another model does not settle this call.
        let mut other = reply(Claude, "", 2);
        other[0]["modelUsage"] = json!({"other":{}});
        assert_eq!(billed(read(Claude, &other)), None);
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
