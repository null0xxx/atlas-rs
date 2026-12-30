//! Replay newline-delimited typed events. Require a separately supplied final head.
#![forbid(unsafe_code)]
#[cfg(target_os = "linux")]
mod intent;
#[cfg(target_os = "linux")]
mod native;
use atlas_kernel::{Contract, Event, Id, Kernel};
use std::io::{self, BufRead, Read};

fn line(input: &mut impl BufRead, buf: &mut Vec<u8>) -> Result<bool, String> {
    buf.clear();
    let size = input
        .take(8193)
        .read_until(b'\n', buf)
        .map_err(|_| "read failure")?;
    if size == 0 {
        return Ok(false);
    }
    if size > 8192 || buf.last() != Some(&b'\n') {
        return Err("oversized or torn record".into());
    }
    Ok(true)
}
#[cfg(target_os = "linux")]
fn config<T: serde::de::DeserializeOwned>(path: &str, limit: u64) -> Result<T, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|_| "configuration read failed")?;
    if bytes.len() as u64 > limit {
        return Err("configuration too large".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "invalid host configuration".into())
}

#[cfg(target_os = "linux")]
fn owner() -> Result<String, String> {
    std::env::var("ATLAS_RECOVERY_OWNER").map_err(|_| "ATLAS_RECOVERY_OWNER required".into())
}
#[cfg(target_os = "linux")]
fn checkpoint(dir: &str) -> Result<atlas_kernel::recovery::Store, String> {
    let s = atlas_kernel::recovery::Store::open(std::path::Path::new(dir), &owner()?)?;
    if let Some(expected) = std::env::var_os("ATLAS_EXPECT_HEAD") {
        let head = s
            .head()
            .0
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        if expected.to_str() != Some(head.as_str()) {
            return Err("checkpoint head mismatch".into());
        }
    }
    Ok(s)
}
#[cfg(target_os = "linux")]
use atlas_kernel::{agents, context, router, skills};

#[cfg(target_os = "linux")]
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    job: agents::Job,
    facts: skills::Facts,
    #[serde(default)]
    context: context::Policy,
}
#[cfg(target_os = "linux")]
fn host_job(
    root: &str,
    policy: &str,
    task: &str,
    parallel: bool,
    recover: Option<(&str, bool, usize)>,
    registry: Option<&str>,
) -> Result<u8, String> {
    let input: Input = config(task, 524288)?;
    let routing: router::Policy = config(policy, 32768)?;
    let local = registry
        .map(|path| atlas_kernel::hosts::Local::new(config(path, 32768)?, &routing))
        .transpose()?;
    run_job(root, input, routing, parallel, recover, local, None)
}
#[cfg(target_os = "linux")]
fn run_job(
    root: &str,
    input: Input,
    routing: router::Policy,
    parallel: bool,
    recover: Option<(&str, bool, usize)>,
    local: Option<atlas_kernel::hosts::Local>,
    frozen: Option<&std::path::Path>,
) -> Result<u8, String> {
    use serde_json::json;
    let source = match frozen {
        Some(p) => p.to_str().ok_or("invalid snapshot path")?,
        None => root,
    };
    let bridge = router::bridge::Bridge {
        parallel,
        input: io::stdin().lock(),
        output: io::stdout().lock(),
    };
    fn execute<B: router::Backend>(
        backend: B,
        routing: &router::Policy,
        root: &str,
        input: &Input,
    ) -> Result<(Result<agents::ResultCard, String>, router::Ledger), String> {
        let mut host = router::Router::new(backend, routing, input.job.regions.len())?;
        let result = agents::run_with_skills(
            std::path::Path::new(root),
            &input.job,
            &mut host,
            &input.context,
            &input.facts,
        );
        Ok((result, host.into_parts().1))
    }
    let mut store = None;
    let (result, ledger) = if let Some((dir, fresh, grant)) = recover {
        let project = std::path::Path::new(root);
        let run = input.job.run;
        routing.plan(input.job.regions.len())?;
        store = Some(if fresh {
            atlas_kernel::recovery::Store::create(
                std::path::Path::new(dir),
                project,
                &owner()?,
                run,
            )?
        } else {
            checkpoint(dir)?
        });
        let s = store.as_mut().unwrap();
        if let Some(local) = local {
            let identity = local.identity()?;
            let backend = s
                .attach(atlas_kernel::weave::Weave(local), project, run, grant)?
                .bind_local(identity);
            execute(backend, &routing, source, &input)?
        } else {
            execute(
                s.attach(bridge, project, run, grant)?,
                &routing,
                root,
                &input,
            )?
        }
    } else {
        execute(bridge, &routing, root, &input)?
    };
    let summary = json!({"charged_tokens":ledger.charged().to_string(),"unattempted_tokens":ledger.unattempted()});
    match result {
        Ok(card) => {
            let mut out = json!({"type":"atlas.result.v1","ledger":ledger,"accounting":summary,"result":card,"applied":false});
            if let Some(mut s) = store {
                s.finish(out.clone())?;
                out["checkpoint"] = s.status();
            }
            println!("{out}");
            Ok(u8::from(card.phase != atlas_kernel::Phase::Ready))
        }
        Err(reason) => {
            if let Some(s) = store {
                eprintln!(
                    "{}",
                    serde_json::json!({"type":"atlas.recovery.v1","reason":reason,"checkpoint":s.status(),"applied":false})
                );
                if reason == "local allowance exhausted" {
                    return Ok(3);
                }
                return Err(reason);
            }
            eprintln!(
                "{}",
                json!({"type":"atlas.error.v1","ledger":ledger,"accounting":summary,"applied":false})
            );
            Err(reason)
        }
    }
}
/// Return the exit code: 0 success, 1 a negative verdict, 3 a pause for more calls. `main`
/// turns an error into 2. Callers may hold private copies that only a normal return removes.
fn run() -> Result<u8, String> {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(target_os = "linux")]
    if args.get(1).is_some_and(|a| a == "__atlas_worker") {
        return atlas_kernel::execution::service(&args[2..]).map(|()| 0);
    }
    #[cfg(target_os = "linux")]
    match &args[1..] {
        [cmd, rest @ ..]
            if matches!(
                cmd.as_str(),
                "ask" | "draft" | "approve" | "continue" | "review" | "check"
            ) =>
        {
            return intent::run(cmd, rest);
        }
        [cmd, rest @ ..] if cmd == "native" => return native::run(rest).map(|()| 0),
        [cmd, rest @ ..] if cmd == "__atlas_launch" => {
            return atlas_kernel::governor::launch(rest).map(|()| 0);
        }
        [cmd, root, cache, file, name, depth, bytes] if cmd == "focus" => {
            println!(
                "{}",
                atlas_kernel::semantic::focus(
                    root.as_ref(),
                    cache.as_ref(),
                    file,
                    name,
                    depth.parse().map_err(|_| "depth 1..4")?,
                    bytes.parse().map_err(|_| "invalid context budget")?
                )?
            );
            return Ok(0);
        }
        [cmd, root, cache, file, name, depth] if cmd == "graph" => {
            println!(
                "{}",
                atlas_kernel::semantic::persistent(
                    root.as_ref(),
                    cache.as_ref(),
                    file,
                    name,
                    depth.parse().map_err(|_| "depth 1..4")?
                )?
            );
            return Ok(0);
        }
        [cmd, root, file, name, depth] if cmd == "affected" => {
            println!(
                "{}",
                atlas_kernel::semantic::affected(
                    root.as_ref(),
                    file,
                    name,
                    depth.parse().map_err(|_| "depth 1..4")?
                )?
            );
            return Ok(0);
        }
        [cmd, root] if cmd == "discover" => {
            println!("{}", atlas_kernel::semantic::report(root.as_ref(), None)?);
            return Ok(0);
        }
        [cmd, root, file, name] if cmd == "impact" => {
            println!(
                "{}",
                atlas_kernel::semantic::report(root.as_ref(), Some((file, name)))?
            );
            return Ok(0);
        }
        [cmd] if cmd == "resources" => {
            println!(
                "{}",
                serde_json::to_string(&atlas_kernel::governor::inspect()?).unwrap()
            );
            return Ok(0);
        }
        [cmd, root, policy, task, dir, grant, registry]
            if cmd == "local-start" || cmd == "local-resume" =>
        {
            let n: usize = grant.parse().map_err(|_| "invalid allowance")?;
            if n > 12 {
                return Err("max 12 calls per invocation".into());
            }
            return host_job(
                root,
                policy,
                task,
                true,
                Some((dir, cmd == "local-start", n)),
                Some(registry),
            );
        }
        [cmd, root, policy, task, dir, grant] if cmd == "start" || cmd == "resume" => {
            let n: usize = grant.parse().map_err(|_| "invalid allowance")?;
            if n > 12 {
                return Err("max 12 calls per invocation".into());
            }
            return host_job(
                root,
                policy,
                task,
                true,
                Some((dir, cmd == "start", n)),
                None,
            );
        }
        [cmd, dir, path] if cmd == "quota-refusal" => {
            let mut s = checkpoint(dir)?;
            s.quota_refusal(config(path, 4096)?)?;
            println!("{}", s.status());
            return Ok(0);
        }
        [cmd, dir] if matches!(cmd.as_str(), "status" | "result" | "receipt") => {
            let mut store = checkpoint(dir)?;
            if cmd == "receipt" {
                let mut bridge = atlas_kernel::router::bridge::Bridge {
                    parallel: false,
                    input: io::stdin().lock(),
                    output: io::sink(),
                };
                store.reconcile(bridge.receive()?)?;
            }
            if cmd == "result" {
                println!("{}", store.result().ok_or("no terminal result")?);
            } else {
                println!("{}", store.status());
            }
            return Ok(0);
        }
        [cmd, policy, n] if cmd == "route" => {
            let p: atlas_kernel::router::Policy = config(policy, 32768)?;
            let plan = p.plan(n.parse().map_err(|_| "invalid slot count")?)?;
            println!(
                "{}",
                serde_json::to_string(&plan).map_err(|_| "route encoding")?
            );
            return Ok(0);
        }
        [cmd, root, policy, task] if cmd == "host" || cmd == "weave-host" => {
            return host_job(root, policy, task, cmd == "weave-host", None, None);
        }
        _ => {}
    }
    #[cfg(target_os = "linux")]
    if args
        .get(1)
        .is_some_and(|a| a == "verify" || a == "verify-bash")
    {
        let [root, pattern, ram, secs] = &args[2..] else {
            return Err("verify PROJECT 'test*.py' RAM_MIB TIMEOUT_SECONDS".into());
        };
        let receipt = atlas_kernel::execution::Plan::prepare_profile(
            std::path::Path::new(root),
            pattern,
            ram.parse().map_err(|_| "invalid memory")?,
            secs.parse().map_err(|_| "invalid timeout")?,
            args[1] == "verify-bash",
        )?
        .probe()?;
        println!(
            "{}",
            serde_json::json!({"receipt":receipt,"finding":receipt.finding(),"applied":false})
        );
        let passed = matches!(receipt.finding(), atlas_kernel::Finding::TestRun { .. });
        return Ok(u8::from(!passed));
    }
    if args.get(1).map(String::as_str) == Some("audit") && matches!(args.len(), 3 | 4) {
        let report = atlas_kernel::evidence::audit(
            std::path::Path::new(&args[2]),
            args.get(3).map(String::as_str),
        )?;
        println!(
            "{}",
            serde_json::json!({"audit":report,"advisory_only":true,"applied":false})
        );
        return Ok(u8::from(
            report.outcome != atlas_kernel::evidence::Outcome::Consistent,
        ));
    }
    if args.len() != 3 || args[1] != "replay" {
        return Err("usage: atlas-kernel audit RUN_DIR [CAPTURE_HEX] or atlas-kernel replay EXPECTED_HEAD_HEX < history.jsonl".into());
    }
    let mut raw = [0; 32];
    if args[2].len() != 64 || !args[2].as_bytes().iter().all(u8::is_ascii_hexdigit) {
        return Err("invalid anchor".into());
    }
    for (i, d) in raw.iter_mut().enumerate() {
        *d = u8::from_str_radix(&args[2][i * 2..i * 2 + 2], 16).map_err(|_| "invalid anchor")?;
    }
    let anchor = Id(raw);
    let mut input = io::stdin().lock();
    let mut buf = Vec::new();
    if !line(&mut input, &mut buf)? {
        return Err("missing contract".into());
    }
    let contract: Contract = serde_json::from_slice(&buf).map_err(|_| "invalid contract")?;
    let mut state = Kernel::freeze(contract).map_err(|_| "invalid bounds or identity")?;
    let mut count = 0;
    while line(&mut input, &mut buf)? {
        count += 1;
        let e: Event =
            serde_json::from_slice(&buf).map_err(|_| format!("invalid event {count}"))?;
        state
            .apply(e)
            .map_err(|why| format!("event {count} refused: {why:?}"))?;
    }
    if state.head() != anchor {
        return Err("history differs from expected head".into());
    }
    println!(
        "{}",
        serde_json::json!({"events":count,"phase":state.phase(),"tokens_left":state.remaining_tokens(),"applied":false})
    );
    Ok(0)
}
fn main() -> std::process::ExitCode {
    let code = run().unwrap_or_else(|msg| {
        eprintln!("{msg}");
        2
    });
    code.into()
}
