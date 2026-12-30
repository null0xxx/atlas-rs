//! Natural-language proposal and operator-controlled handoff to durable execution.
use super::{Id, Input, Read, router, skills};
use atlas_kernel::{execution, hosts::Local};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::Path,
};
mod compile;
mod review;
type R<T> = Result<T, String>;
fn io(e: io::Error) -> String {
    e.to_string()
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn digest(p: &Path) -> R<String> {
    let mut file = fs::File::open(p).map_err(io)?;
    if !file.metadata().map_err(io)?.is_file() {
        return Err("regular file required".into());
    }
    let mut h = Sha256::new();
    io::copy(&mut file, &mut h).map_err(io)?;
    Ok(format!("{:x}", h.finalize()))
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    host: String,
    root: String,
    cli: String,
    text: String,
    suite: Option<String>,
    suggested: Option<Vec<String>>,
    run: Id,
}
struct Proposal {
    input: Input,
    policy: router::Policy,
    local: Local,
    copy: execution::Private,
    preview: Value,
    approval: String,
}
fn canonical(s: &str) -> R<String> {
    fs::canonicalize(s)
        .map_err(io)?
        .into_os_string()
        .into_string()
        .map_err(|_| "invalid path".into())
}
/// Compile the frozen request against a project copy that holds the original code.
fn task(q: &Request, copy: &Path) -> R<Input> {
    let mut input = compile::compile(copy, &q.text, q.run, q.suggested.as_deref())?;
    if let Some(pattern) = &q.suite {
        if (q.suggested.is_none() && !q.text.contains(" -> "))
            || !matches!(pattern.as_str(), "test*.py" | "test_runsignal*.py")
        {
            return Err("Use test*.py or test_runsignal*.py with example-based requests.".into());
        }
        input.job.suite = pattern.clone();
    }
    Ok(input)
}
fn build(q: &Request, dir: &Path) -> R<Proposal> {
    let root = Path::new(&q.root);
    if dir.starts_with(root) || canonical(&q.root)? != q.root || canonical(&q.cli)? != q.cli {
        return Err("Use a stable project and separate session directory.".into());
    }
    let (copy, tree) = execution::frozen_project(root)?;
    let input = task(q, copy.path())?;
    let n = input.job.regions.len();
    let policy = super::native::only(&q.host, &q.root, n)?;
    let plan = policy.plan(n)?;
    let cli = Path::new(&q.cli);
    if !cli.is_file() || cli.metadata().map_err(io)?.mode() & 0o111 == 0 {
        return Err("CLI is not executable".into());
    }
    let registered = json!({(q.host.clone()):{"path":q.cli,"sha256":digest(cli)?,"allow_requested_only":q.host!="claude"}});
    let local = Local::new(
        serde_json::from_value(registered.clone()).map_err(|_| "invalid registration")?,
        &policy,
    )?;
    let preview = json!({"version":"atlas.proposal.v1","session":dir,"project":q.root,"tree":hex(&tree.0),
        "suggested_examples":q.suggested,"kernel":digest(Path::new("/proc/self/exe"))?,"registry":registered,"task":input,"skills":input.facts.plan(n),
        "policy":policy,"route":plan,"scope":"Only the displayed Python function regions. No writes to the original project. Check all requirements before approving.",
        "verification":{"python_unittest":input.job.suite,"ram_mib":256,"seconds_per_probe":20},
        "applied":false});
    let approval =
        hex(&Id::digest(&serde_json::to_vec(&preview).map_err(|_| "preview encoding")?).0);
    Ok(Proposal {
        input,
        policy,
        local,
        copy,
        preview,
        approval,
    })
}
fn ask(
    host: &str,
    root: &str,
    path: &str,
    cli: &str,
    suite: Option<String>,
    examples: Option<&str>,
) -> R<()> {
    let mut text = String::new();
    io::stdin()
        .take(2049)
        .read_to_string(&mut text)
        .map_err(io)?;
    if text.len() > 2048 {
        return Err("request exceeds 2048 bytes".into());
    }
    let mut run = [0; 32];
    fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut run))
        .map_err(io)?;
    let q = Request {
        host: host.into(),
        root: canonical(root)?,
        cli: canonical(cli)?,
        text,
        suggested: examples.map(|p| super::config(p, 16384)).transpose()?,
        suite,
        run: Id(run),
    };
    let path = Path::new(path);
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(io)?;
    let dir = parent.join(path.file_name().ok_or("missing session name")?);
    let p = match build(&q, &dir) {
        Ok(p) => p,
        Err(reason) => {
            println!(
                "{}",
                json!({"phase":"NeedsReview","request":q.text,"reason":reason,"calls":0,"applied":false})
            );
            return Err("request not compiled".into());
        }
    };
    fs::DirBuilder::new().mode(0o700).create(&dir).map_err(io)?;
    let mut file = fs::File::create_new(dir.join("request.json")).map_err(io)?;
    file.write_all(&serde_json::to_vec(&q).map_err(|_| "encoding")?)
        .map_err(io)?;
    file.sync_all().map_err(io)?;
    println!(
        "{}",
        serde_json::to_string_pretty(
            &json!({"phase":"AwaitingApproval","approval":p.approval,"preview":p.preview})
        )
        .map_err(|_| "encoding")?
    );
    Ok(())
}
/// Open a private session directory and its frozen request.
fn session(dir: &str) -> R<(std::path::PathBuf, Request)> {
    let dir = Path::new(dir);
    let m = dir.symlink_metadata().map_err(io)?;
    if !m.is_dir() || m.mode() & 0o077 != 0 || m.uid() != rustix::process::getuid().as_raw() {
        return Err("private session required".into());
    }
    let dir = dir.canonicalize().map_err(io)?;
    let request = dir.join("request.json");
    if !request.symlink_metadata().map_err(io)?.is_file() {
        return Err("invalid request file".into());
    }
    let q = super::config(request.to_str().ok_or("session path")?, 32768)?;
    Ok((dir, q))
}
pub fn run(action: &str, args: &[String]) -> R<u8> {
    match (action, args) {
        ("ask", [host, root, dir, cli, optional @ ..]) if optional.len() <= 1 => {
            ask(host, root, dir, cli, optional.first().cloned(), None).map(|()| 0)
        }
        ("draft", [host, root, dir, cli, examples, optional @ ..]) if optional.len() <= 1 => ask(
            host,
            root,
            dir,
            cli,
            optional.first().cloned(),
            Some(examples),
        )
        .map(|()| 0),
        ("approve" | "continue", [dir, expected, grant]) => {
            let grant = grant.parse::<usize>().map_err(|_| "invalid grant")?;
            let (dir, q) = session(dir)?;
            let p = build(&q, &dir)?;
            if p.approval != *expected || grant > p.input.job.max_calls {
                return Err("approval mismatch or excessive grant".into());
            }
            let state = dir.join("state");
            super::run_job(
                &q.root,
                p.input,
                p.policy,
                true,
                Some((
                    state.to_str().ok_or("state path")?,
                    action == "approve",
                    grant,
                )),
                Some(p.local),
                Some(p.copy.path()),
            )
        }
        ("review", [dir]) => review::review(dir),
        ("check", [dir]) => review::check(dir),
        _ => Err(USAGE.into()),
    }
}

const USAGE: &str = "ask HOST PROJECT NEW_SESSION CLI [SUITE] < request.txt | draft HOST PROJECT NEW_SESSION CLI EXAMPLES.json [SUITE] < request.txt | approve|continue SESSION APPROVAL GRANT | review|check SESSION";
