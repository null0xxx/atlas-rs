//! Explicit opt-in Claude trial on pinned public snippets. No tool grants.
use atlas_kernel::{agents::*, *};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
mod parallel;
struct Host<'a> {
    last: Value,
    probe: Option<context::Memory<'a>>,
    samples: Vec<Value>,
    dir: PathBuf,
    live: bool,
    i: usize,
}
impl Transport for Host<'_> {
    fn ask(&mut self, role: Role, request: Id, prompt: &str) -> Result<Reply, String> {
        self.i += 1;
        eprintln!("{} {role:?}", self.i);
        let path = self.dir.join(format!("{}.json", self.i));
        let prompt_id = Id::digest(prompt.as_bytes());
        let item: Value = if self.live {
            let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
            let mut child = Command::new("/usr/bin/timeout")
                .args([
                    "-k",
                    "3",
                    "100",
                    "claude",
                    "-p",
                    "--model",
                    "sonnet",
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
                ])
                .current_dir(tmp.path())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| e.to_string())?;
            let mut input = child.stdin.take().unwrap();
            let mut stdout = child.stdout.take().unwrap();
            let mut bytes = Vec::new();
            let transfer = std::thread::scope(|scope| {
                let writer = scope.spawn(move || input.write_all(prompt.as_bytes()));
                let read = (&mut stdout).take(131073).read_to_end(&mut bytes);
                drop(stdout);
                writer.join().unwrap().and(read)
            });
            let status = child.wait().map_err(|e| e.to_string())?;
            if transfer.is_err() || !status.success() || bytes.len() > 131072 {
                return Err(format!("transport failed {role:?} {:?}", status.code()));
            }
            let v: Value = serde_json::from_slice(&bytes).map_err(|_| "bad CLI response")?;
            if v["is_error"] != false {
                return Err("CLI reported error".into());
            }
            let id = v["session_id"]
                .as_str()
                .filter(|x| !x.is_empty())
                .ok_or("missing session")?;
            let s = v["result"].as_str().ok_or("missing result")?.trim();
            let body = s
                .strip_prefix("```json")
                .or_else(|| s.strip_prefix("```"))
                .and_then(|s| s.strip_suffix("```"))
                .unwrap_or(s)
                .trim();
            let item = json!({"usage":{"input":v["usage"]["input_tokens"],"output":v["usage"]["output_tokens"],"cache_read":v["usage"]["cache_read_input_tokens"],"cache_write":v["usage"]["cache_creation_input_tokens"]},"role":role,"prompt":prompt_id,"session":Id::digest(id.as_bytes()),"body":body,"models":v["modelUsage"].as_object().map(|m|m.keys().collect::<Vec<_>>())});
            fs::File::create_new(path)
                .and_then(|mut f| f.write_all(item.to_string().as_bytes()))
                .map_err(|e| e.to_string())?;
            item
        } else {
            let mut bytes = Vec::new();
            fs::File::open(path)
                .and_then(|f| f.take(131073).read_to_end(&mut bytes))
                .map_err(|e| e.to_string())?;
            if bytes.len() > 131072 {
                return Err("oversized recording".into());
            }
            serde_json::from_slice(&bytes).map_err(|_| "missing replay")?
        };
        if item["prompt"] != json!(prompt_id) || item["role"] != json!(role) {
            return Err("replay input changed".into());
        }
        if let Some(mem) = &mut self.probe {
            let (head, body) = prompt.split_once("\nDATA\n").unwrap();
            let prefix = format!("{head}\nDATA\n");
            let mut data: Value = serde_json::from_str(body).unwrap();
            compact_data(&mut data);
            let compact = format!("{prefix}{data}");
            let ranked = mem.inspect(role, &prefix, data)?;
            self.samples.push(json!({"role":role,"original":prompt,"compact":compact,"ranked":ranked.prompt,"decisions":ranked.decisions}));
        }
        if !self.live && self.probe.is_none() {
            let (_, body) = prompt.split_once("\nDATA\n").unwrap();
            let mut data: Value = serde_json::from_str(body).unwrap();
            if let Some(g) = data.as_object_mut().unwrap().remove("engineering_guidance") {
                self.samples
                    .push(json!({"guidance":g,"added_bytes":body.len()-data.to_string().len()}));
            }
        }
        self.last = item.clone();
        Ok(Reply {
            request,
            provider: if self.live {
                "Claude"
            } else {
                "Offline simulation"
            }
            .into(),
            session: serde_json::from_value(item["session"].clone()).map_err(|_| "missing id")?,
            body: item["body"].as_str().ok_or("bad answer")?.to_owned(),
        })
    }
}
impl router::Backend for &mut Host<'_> {
    fn call(
        &mut self,
        t: &router::Ticket,
        request: Id,
        prompt: &str,
    ) -> Result<router::Answer, String> {
        if t.host != router::Host::Claude || t.model != "claude-sonnet-5-6" {
            return Err("unsupported Claude profile".into());
        }
        let reply = self.ask(t.role, request, prompt)?;
        let models = self.last["models"]
            .as_array()
            .filter(|m| m.len() == 1)
            .ok_or("ambiguous model")?;
        let model = models[0].as_str().ok_or("unreported model")?.to_string();
        Ok(router::Answer {
            host: router::Host::Claude,
            model,
            usage: serde_json::from_value(self.last["usage"].clone()).ok(),
            reply,
        })
    }
}
fn module(root: &Path, file: &str) -> String {
    let out = Command::new("git")
        .args([
            "show",
            &format!("d66321e6041818658060c9a20f03aeaf040b6032:scripts/{file}"),
        ])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap()
}
fn function(root: &Path, file: &str, start: &str, end: &str) -> String {
    let text = module(root, file);
    let a = text.find(start).unwrap();
    let z = text[a..].find(end).unwrap();
    text[a..a + z].trim_end().to_string()
}
fn corpus(root: &Path) -> context::Policy {
    use Role::*;
    let mut policy = context::Policy {
        cache_bytes: 8192,
        extra_per_call: 1800,
        extra_total: 3600,
        ..Default::default()
    };
    policy.queries.insert(
        CorrectnessCritic,
        "unittest passed failures skipped expected counter".into(),
    );
    policy.queries.insert(
        IntegrationCritic,
        "test_count new_tests_collected returncode timed_out cap_exceeded".into(),
    );
    for (file, first, last) in [
        ("runsignal.py", 607, 635),
        ("runcheck.py", 298, 327),
        ("runsignal.py", 363, 384),
        ("runcheck.py", 153, 174),
        ("runsignal.py", 501, 510),
    ] {
        let text = module(root, file);
        let mut offsets: Vec<_> = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        offsets.push(text.len());
        let (start, end) = (offsets[first - 1], offsets[last]);
        policy.spans.push(context::Span {
            file: file.into(),
            start,
            end,
            hash: Id::digest(&text.as_bytes()[start..end]),
            roles: policy.queries.keys().copied().collect(),
        });
    }
    policy
}
fn execute_route<B: router::Backend>(
    backend: B,
    routing: &router::Policy,
    root: &Path,
    job: &Job,
    policy: &context::Policy,
    facts: &skills::Facts,
    ledger: &mut Value,
) -> Result<ResultCard, String> {
    let mut host = router::Router::new(backend, routing, job.regions.len())?;
    let result = run_with_skills(root, job, &mut host, policy, facts);
    let report = host.ledger();
    *ledger = serde_json::to_value(report).unwrap();
    ledger["unattempted_tokens"] = json!(report.unattempted());
    ledger["charged_tokens"] = json!(report.charged().to_string());
    if let Err(reason) = &result {
        eprintln!("{}", json!({"error":reason,"ledger":ledger}));
    }
    result
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|x| x == "__weave_session") {
        parallel::session(&args[2..]).expect("session refused");
        return;
    }
    if args.get(1).is_some_and(|x| x == "__atlas_worker") {
        execution::service(&args[2..]).unwrap();
        return;
    }
    let [_, mode, project, dir] = args.as_slice() else {
        panic!(
            "agent_trial MODE ATLAS_V5 RESPONSE_DIR (see docs/skills-ka.md and docs/context-ka.md)"
        )
    };
    let root = Path::new(project);
    let durable = matches!(mode.as_str(), "--live-save" | "--live-resume");
    let parallel = durable || matches!(mode.as_str(), "--live-weave" | "--weave");
    let routed = parallel || matches!(mode.as_str(), "--live-router" | "--router" | "--export-job");
    let live = match mode.as_str() {
        "--live-save" | "--live-resume" | "--live-claude" | "--live-skills" | "--live-router"
        | "--live-weave" => true,
        "--weave" | "--router" | "--export-job" | "--skills" | "--skills-fixed"
        | "--skills-challenge" | "--simulate" | "--simulate-compact" | "--challenge"
        | "--measure" => false,
        _ => panic!("unknown mode"),
    };
    if live && mode != "--live-resume" {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .mode(0o700)
            .create(dir)
            .expect("use a new output directory")
    }
    let policy = if mode == "--measure" {
        corpus(root)
    } else {
        context::Policy::default()
    };
    let mut host = Host {
        last: Value::Null,
        probe: (mode == "--measure").then(|| context::Memory::preview(root, &policy).unwrap()),
        samples: vec![],
        dir: dir.into(),
        live,
        i: 0,
    };
    let mut job=Job{run:Id::digest(format!("{:?}-{:?}",std::time::SystemTime::now(),std::process::id()).as_bytes()),
      goal:"Harden two functions on the Atlas Python unittest verification path. Prevent optimistic green results. Preserve honest legacy inputs and the public signatures.".into(),
      regions:vec![
        Region{file:"runsignal.py".into(),original:function(root,"runsignal.py","def _count_unittest(","\n\ndef "),criterion:"Count actual active passes only from one standard final Python unittest Ran N tests in DURATION then OK or FAILED summary. Exclude skipped, expected failures, failures, errors and unexpected successes. FAILED must have positive failure count even without details. Valid terminal lines can have trailing whitespace. Reject malformed or ambiguous summaries without throwing, e.g. overlong integers, unknown fields, duplicate counts, impossible totals. Plain OK stays supported. Return (passed, failures).".into(),
        context:"Module imports re. Single suite profile, text lines already bounded to 8192 characters, total 2M. Public count() reports collected iff passed>0 and no failures across runners. Keep regex linear. No existing helpers required. Use Python 3.11.".into(),regression:include_str!("../fixtures/agents/active.py").into()},
        Region{file:"runcheck.py".into(),original:function(root,"runcheck.py","def green(result:","\n\ndef run("),criterion:"green(result) must be False for malformed input, require exact True ok and new_tests_collected plus strictly positive non-bool integer test_count. If optional returncode, timed_out or cap_exceeded is present, require respectively exact integer 0, exact False, or None. Accept omitted optional keys for compatibility.".into(),context:"Python 3.11. test_count and new_tests_collected come from runsignal.count. Return bool; do not mutate input.".into(),regression:include_str!("../fixtures/agents/green.py").into()}
      ],suite:"test_runsignal*.py".into(),min_tests:85,max_calls:8,max_prompt_bytes:100000};
    let skill_trial = routed
        || matches!(
            mode.as_str(),
            "--live-skills" | "--skills" | "--skills-fixed" | "--skills-challenge"
        );
    if skill_trial {
        job.goal="Fix false green verification in Atlas: reject ambiguous Jest summaries and contradictory run records. Preserve signatures and valid legacy results.".into();
        job.regions[0]=Region{file:"runsignal.py".into(),original:function(root,"runsignal.py","def _count_jest(","\n\ndef "),criterion:"Single Jest run. Require exactly one Tests: summary and at most one Test Suites: summary. Ambiguous duplicates in any order or missing Tests: must yield (0,0). On valid input retain the original (passed, failed tests plus failed suites) semantics.".into(),context:"Python 3.11. Existing _JEST_TESTS_LINE_RE and _JEST_SUITES_LINE_RE are compiled re.MULTILINE regexes anchored at line start and end, no capturing groups. _last_int(regex,text) extracts the last matching number or zero. Keep existing helpers.".into(),regression:include_str!("../fixtures/skills/jest.py").into()};
        job.regions[1].regression = include_str!("../fixtures/skills/green.py").into();
        if routed || live || mode == "--skills-fixed" {
            job.regions[0].criterion.push_str(" Also reject duplicate passed or failed counts within one summary line and overlong counts (more than 9 digits) with (0,0). Bound temporary storage for duplicate lines. Do not change count() or other functions.");
        }
        if mode != "--skills" {
            job.regions[0]
                .regression
                .push_str(include_str!("../fixtures/skills/extra.py"));
            if mode != "--skills-challenge" {
                job.regions[0]
                    .regression
                    .push_str(include_str!("../fixtures/skills/counts.py"));
            }
        }
    } else if live || mode == "--challenge" {
        job.regions[0].regression.push('\n');
        job.regions[0]
            .regression
            .push_str(include_str!("../fixtures/agents/fixture_skip.py"));
    }
    let mut ledger = Value::Null;
    let card = if skill_trial {
        let facts = skills::Facts {
            kind: skills::Kind::Bugfix,
            intent: skills::Intent::Settled,
            resume: false,
            needs_external_fact: false,
            interface_change: false,
            terminology_change: false,
            domain_excerpt: String::new(),
            approved_paths: vec!["scripts/runcheck.py".into(), "scripts/runsignal.py".into()],
        };
        if mode == "--export-job" {
            println!("{}", json!({"job":job,"facts":facts}));
            return;
        } else if routed {
            let routing: router::Policy =
                serde_json::from_str(include_str!("../fixtures/router/claude.json")).unwrap();
            if parallel {
                let backend = weave::Weave(parallel::Sessions {
                    dir: dir.into(),
                    live,
                });
                if durable {
                    let state = Path::new(dir).join("state");
                    let owner =
                        std::env::var("ATLAS_RECOVERY_OWNER").expect("host session required");
                    let quota: usize = std::env::var("ATLAS_NEW_CALLS")
                        .expect("local allowance required")
                        .parse()
                        .unwrap();
                    let mut store = if mode == "--live-save" {
                        recovery::Store::create(&state, root, &owner, job.run)
                    } else {
                        recovery::Store::open(&state, &owner)
                    }
                    .expect("checkpoint");
                    job.run = store.run();
                    let guarded = store
                        .attach(backend, root, job.run, quota)
                        .expect("resume refused");
                    let r =
                        execute_route(guarded, &routing, root, &job, &policy, &facts, &mut ledger);
                    if let Ok(card) = &r {
                        store
                            .finish(
                                json!({"result":card,"ledger":ledger,"applied":false,"live":true}),
                            )
                            .unwrap();
                    }
                    println!(
                        "{}",
                        json!({"checkpoint":store.status(),"result":store.result()})
                    );
                    if let Err(e) = r {
                        eprintln!("{e}");
                        std::process::exit(if e == "local allowance exhausted" {
                            3
                        } else {
                            2
                        })
                    }
                    return;
                }
                execute_route(backend, &routing, root, &job, &policy, &facts, &mut ledger)
            } else {
                execute_route(
                    &mut host,
                    &routing,
                    root,
                    &job,
                    &policy,
                    &facts,
                    &mut ledger,
                )
            }
        } else {
            run_with_skills(root, &job, &mut host, &policy, &facts)
        }
    } else {
        run_profile(
            root,
            &job,
            &mut host,
            live || mode == "--simulate-compact" || mode == "--challenge",
        )
    }
    .expect("broker refused");
    if let Some(probe) = host.probe {
        println!("{}", json!({"samples":host.samples,"stats":probe.stats()}));
        return;
    }
    let mut replay = Kernel::freeze(card.contract).unwrap();
    for e in &card.history {
        replay.apply(*e).unwrap();
    }
    assert_eq!(card.head, replay.head());
    println!(
        "{}",
        serde_json::to_string_pretty(
            &json!({"live":live,"ledger":ledger,"applied":false,"result":card,"offline_guidance":host.samples})
        )
        .unwrap()
    )
}
