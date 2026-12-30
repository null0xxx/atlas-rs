use super::*;
use crate::{
    recovery::{Durable, Store},
    router::{Answer, Backend, Failure, Host, Invocation, Policy, Receipt, Router, Ticket, Usage},
    weave::Permit,
};
use Role::*;
use std::{cell::RefCell, collections::BTreeMap};

const CRITICS: [Role; 4] = [
    CorrectnessCritic,
    CodeQualityCritic,
    SecurityCritic,
    IntegrationCritic,
];
/// A scripted host. A `None` body is a worker that never answers.
#[derive(Clone)]
struct Desk<'a> {
    width: usize,
    parallel: bool,
    /// Arrival order of a full wave.
    order: [usize; 3],
    bodies: BTreeMap<Role, Option<String>>,
    batches: &'a RefCell<Vec<Vec<Role>>>,
    prompts: &'a RefCell<Vec<String>>,
}
fn answer(t: &Ticket, request: Id, prompt: &str, body: String) -> Answer {
    Answer {
        host: t.host,
        model: t.model.clone(),
        usage: Some(Usage {
            input: 1,
            output: 1,
            cache_write: 0,
            cache_read: 0,
        }),
        reply: Reply {
            request,
            session: Id::digest(prompt.as_bytes()),
            provider: "test".into(),
            body,
        },
    }
}
impl Backend for Desk<'_> {
    fn parallel(&self) -> bool {
        self.parallel
    }
    fn capacity(&self, ready: usize) -> Result<Permit, String> {
        Ok(Permit::of(ready.min(self.width)))
    }
    fn call(&mut self, _: &Ticket, _: Id, _: &str) -> Result<Answer, Failure> {
        unreachable!()
    }
    fn deliver(
        &mut self,
        _: usize,
        work: &[Invocation<'_>],
        save: &mut dyn FnMut(Receipt) -> Result<(), String>,
    ) -> Result<(), String> {
        self.batches
            .borrow_mut()
            .push(work.iter().map(|(t, _, _)| t.role).collect());
        let arrived = self.order.iter().filter_map(|&i| work.get(i));
        let mut lost = Ok(());
        for (t, id, p) in arrived {
            self.prompts.borrow_mut().push(p.to_string());
            match self.bodies.get(&t.role).cloned() {
                Some(None) => lost = Err("lost".to_string()),
                Some(Some(body)) => save(Ok(answer(t, *id, p, body)))?,
                None => save(Ok(answer(t, *id, p, "{}".into())))?,
            }
        }
        lost
    }
}
fn verdict(n: usize, severity: Option<&str>) -> Option<String> {
    let issues: Vec<_> = severity
        .iter()
        .map(|s| json!({"slot":0,"severity":s,"evidence":"peer secret"}))
        .collect();
    Some(json!({"examined":(0..n).collect::<Vec<_>>(),"issues":issues}).to_string())
}
fn clean(n: usize) -> BTreeMap<Role, Option<String>> {
    CRITICS.map(|r| (r, verdict(n, None))).into()
}
struct Trial {
    n: usize,
    width: usize,
    parallel: bool,
    /// Arrival order of a full wave.
    order: [usize; 3],
    grant: usize,
    bodies: BTreeMap<Role, Option<String>>,
    available: fn() -> Option<u64>,
}
impl Trial {
    fn new(n: usize) -> Self {
        Self {
            n,
            width: 3,
            parallel: true,
            order: [0, 1, 2],
            grant: 12,
            bodies: clean(n),
            available: || Some(4096),
        }
    }
}
#[derive(Debug, PartialEq)]
struct Done {
    phase: Phase,
    head: Id,
    requests: Vec<Id>,
    findings: Vec<Role>,
}
struct Seen {
    result: Result<Done, String>,
    batches: Vec<Vec<Role>>,
    prompts: Vec<String>,
}
struct Bench {
    dir: tempfile::TempDir,
}
impl Bench {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("project")).unwrap();
        Self { dir }
    }
    fn store(&self) -> Store {
        let (state, project) = (
            self.dir.path().join("state"),
            self.dir.path().join("project"),
        );
        if state.exists() {
            Store::open(&state, "owner").unwrap()
        } else {
            Store::create(&state, &project, "owner", Id::digest(b"run")).unwrap()
        }
    }
    /// Supply the receipt of the only uncertain call.
    fn settle(&self) -> Role {
        let mut store = self.store();
        let status = store.status();
        let [pending] = status["pending"].as_array().unwrap().as_slice() else {
            panic!("one uncertain call expected")
        };
        let ticket: Ticket = serde_json::from_value(pending["ticket"].clone()).unwrap();
        let request = serde_json::from_value(pending["request"].clone()).unwrap();
        store
            .reconcile(answer(&ticket, request, "late", verdict(2, None).unwrap()))
            .unwrap();
        ticket.role
    }
    /// Take a candidate with green machine checks through its review.
    fn run(&self, t: Trial) -> Seen {
        let (batches, prompts) = Default::default();
        let mut store = self.store();
        let desk = Desk {
            width: t.width,
            parallel: t.parallel,
            order: t.order,
            bodies: t.bodies.clone(),
            batches: &batches,
            prompts: &prompts,
        };
        let project = self.dir.path().join("project");
        let durable = store
            .attach(desk, &project, Id::digest(b"run"), t.grant)
            .unwrap();
        let result = trial(durable, &t);
        let first = batches
            .borrow()
            .iter()
            .position(|b| CRITICS.contains(&b[0]))
            .unwrap_or(batches.borrow().len());
        Seen {
            result,
            batches: batches.into_inner().split_off(first),
            prompts: prompts.into_inner(),
        }
    }
}
fn trial(durable: Durable<'_, Desk<'_>>, t: &Trial) -> Result<Done, String> {
    let n = t.n;
    let policy: Policy = serde_json::from_str(include_str!(
        "../../../fixtures/hosts/claude.multi.policy.json"
    ))
    .unwrap();
    assert_eq!(policy.profiles[0].host, Host::Claude);
    let mut host = Router::new(durable, &policy, n)?;
    let id = Id::digest(b"id");
    let contract = Contract {
        run: id,
        task: id,
        snapshot: Snapshot {
            baseline: id,
            policy: id,
            environment: id,
        },
        combined: n > 1,
        protected: false,
        total_tokens: 100,
        verification_reserve: 16,
        keep_free_mib: 512,
    };
    host.pin(id)?;
    let job = Job {
        run: id,
        goal: "goal".into(),
        regions: vec![],
        suite: String::new(),
        min_tests: 1,
        max_calls: 12,
        max_prompt_bytes: 100_000,
    };
    let context = context::Policy::default();
    let mut b = Broker {
        plan: None,
        host: &mut host,
        job: &job,
        frozen: id,
        calls: vec![],
        used: 0,
        compact: true,
        memory: context::Memory::open(Path::new("."), id, &context).unwrap(),
        scope: id,
        available: t.available,
    };
    for role in [ContextScout, Planner]
        .into_iter()
        .chain(std::iter::repeat_n(EliteCoder, n))
    {
        let _: Value = b.ask(role, id, "", json!({"call":b.calls.len()}))?;
    }
    let mut k = Kernel::freeze(contract).unwrap();
    let mut history = vec![];
    let cost = Cost {
        available_mib: Some(4096),
        peak_mib: 256,
        tokens: 1,
    };
    let draft = push(
        &mut k,
        &mut history,
        Actor::Supervisor,
        Action::StartDraft { cost },
    )?;
    let tree = Id::digest(b"tree");
    let ticket = push(
        &mut k,
        &mut history,
        Actor::Supervisor,
        Action::Submit { draft, tree },
    )?;
    let machine = |k: &mut Kernel, history: &mut Vec<Event>, check, finding| {
        let action = Action::StartCheck {
            ticket,
            check,
            cost,
        };
        let lease = push(k, history, Actor::Supervisor, action)?;
        finish(k, history, check, lease, finding, tree)
    };
    let green = Finding::TestRun {
        runner_ok: true,
        passed: 1,
        collected: true,
    };
    machine(&mut k, &mut history, Check::Tests, green)?;
    for check in contract.required() {
        if matches!(
            check,
            Check::Scope | Check::Adequacy | Check::Coverage | Check::Differential
        ) {
            machine(&mut k, &mut history, check, Finding::Pass)?;
        }
    }
    let catalogue = vec![json!({}); n];
    let findings = Candidate {
        catalogue: &catalogue,
        edits: &[],
        nodes: &[],
        active_tests: 1,
    }
    .run(&mut b, &mut k, &mut history)?;
    machine(&mut k, &mut history, Check::Schema, Finding::Pass)?;
    Ok(Done {
        phase: k.phase(),
        head: k.head(),
        requests: b.calls[2 + n..].iter().map(|c| c.request).collect(),
        findings: findings.into_iter().map(|(r, _)| r).collect(),
    })
}

#[test]
fn critics_fill_waves_of_at_most_three() {
    let seen = Bench::new().run(Trial::new(2));
    assert_eq!(seen.result.unwrap().phase, Phase::Ready);
    assert_eq!(seen.batches, [CRITICS[..3].to_vec(), CRITICS[3..].to_vec()]);
    let seen = Bench::new().run(Trial::new(1));
    assert_eq!(seen.result.unwrap().phase, Phase::Ready);
    assert_eq!(seen.batches, [CRITICS[..3].to_vec()]);
}
#[test]
fn width_and_arrival_order_leave_no_trace() {
    // Each critic answers differently, so a swapped reply would change the head.
    let severities = [Some("Medium"), Some("Low"), None, Some("Low")];
    let run = |width, order| {
        let mut bodies: BTreeMap<_, _> = CRITICS
            .into_iter()
            .zip(severities.map(|s| verdict(2, s)))
            .collect();
        bodies.insert(
            CodeQualityCritic,
            Some(r#"{"examined":[1,0],"issues":[]}"#.into()),
        );
        Bench::new()
            .run(Trial {
                width,
                order,
                bodies,
                ..Trial::new(2)
            })
            .result
            .unwrap()
    };
    let serial = run(1, [0, 1, 2]);
    assert_eq!(serial.phase, Phase::Ready);
    assert_eq!(serial.findings, CRITICS);
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        assert_eq!(run(3, order), serial);
        assert_eq!(run(2, order), serial);
    }
}
#[test]
fn any_blocking_critic_wins_and_every_critic_still_reports() {
    for role in CRITICS {
        for severity in ["High", "Critical"] {
            let mut bodies = clean(2);
            bodies.insert(role, verdict(2, Some(severity)));
            let seen = Bench::new().run(Trial {
                bodies,
                ..Trial::new(2)
            });
            let done = seen.result.unwrap();
            assert_eq!(done.phase, Phase::Blocked);
            assert_eq!(done.findings, CRITICS);
            assert!(!seen.prompts.iter().any(|p| p.contains("peer secret")));
        }
    }
}
#[test]
fn missing_or_malformed_review_never_completes() {
    let partial = json!({"examined":[0],"issues":[]}).to_string();
    for role in CRITICS {
        for body in [None, Some("{}".into()), Some(partial.clone())] {
            let mut bodies = clean(2);
            bodies.insert(role, body);
            let seen = Bench::new().run(Trial {
                bodies,
                ..Trial::new(2)
            });
            assert!(seen.result.is_err());
        }
    }
}
#[test]
fn lost_critic_keeps_siblings_and_resumes_at_another_width() {
    let bench = Bench::new();
    let mut bodies = clean(2);
    bodies.insert(CorrectnessCritic, None);
    let seen = bench.run(Trial {
        bodies,
        ..Trial::new(2)
    });
    assert!(seen.result.is_err());
    assert_eq!(seen.batches, [CRITICS[..3].to_vec()]);
    assert_eq!(bench.store().status()["answered"], 6);
    assert_eq!(bench.settle(), CorrectnessCritic);
    let seen = bench.run(Trial {
        width: 1,
        ..Trial::new(2)
    });
    assert_eq!(seen.result.unwrap().phase, Phase::Ready);
    assert_eq!(seen.batches, [vec![IntegrationCritic]]);
}
#[test]
fn run_interrupted_at_one_width_continues_at_another() {
    for (before, after, first, rest) in [
        (1, 3, vec![CorrectnessCritic], vec![CRITICS[1..].to_vec()]),
        (
            2,
            1,
            CRITICS[..2].to_vec(),
            vec![vec![SecurityCritic], vec![IntegrationCritic]],
        ),
    ] {
        let bench = Bench::new();
        let mut bodies = clean(2);
        bodies.insert(CorrectnessCritic, None);
        let seen = bench.run(Trial {
            width: before,
            bodies,
            ..Trial::new(2)
        });
        assert!(seen.result.is_err());
        assert_eq!(seen.batches, [first]);
        bench.settle();
        let seen = bench.run(Trial {
            width: after,
            ..Trial::new(2)
        });
        assert_eq!(seen.result.unwrap().phase, Phase::Ready);
        assert_eq!(seen.batches, rest);
    }
}
#[test]
fn allowance_can_end_inside_the_review() {
    let bench = Bench::new();
    let seen = bench.run(Trial {
        grant: 6,
        ..Trial::new(2)
    });
    assert_eq!(seen.result.unwrap_err(), "local allowance exhausted");
    assert_eq!(seen.batches, [CRITICS[..2].to_vec()]);
    assert_eq!(bench.store().status()["phase"], "paused");
    let seen = bench.run(Trial {
        grant: 2,
        ..Trial::new(2)
    });
    assert_eq!(seen.result.unwrap().phase, Phase::Ready);
    assert_eq!(seen.batches, [CRITICS[2..].to_vec()]);
}
#[test]
fn only_critics_that_may_overlap_count_against_memory() {
    // 512 MiB stay free and every running critic holds 256 MiB. A sequential host
    // needs no more than one critic at a time.
    type Sample = fn() -> Option<u64>;
    let cases: [(bool, Sample, bool); 3] = [
        (true, || Some(512 + 3 * 256), true),
        (true, || Some(512 + 3 * 256 - 1), false),
        (false, || Some(512 + 256), true),
    ];
    for (parallel, available, ok) in cases {
        let seen = Bench::new().run(Trial {
            parallel,
            width: if parallel { 3 } else { 1 },
            available,
            ..Trial::new(2)
        });
        assert_eq!(seen.result.is_ok(), ok);
        assert_eq!(seen.batches.is_empty(), !ok);
    }
}
