#![cfg(target_os = "linux")]
//! A proof that a call was never carried out is always accepted. Only another attempt is limited.
use atlas_kernel::{
    Id,
    agents::{Reply, Role},
    recovery::{QuotaProof, Store},
    router::{Answer, Backend, Failure, Host, Ticket, Usage},
    weave::{Weave, Worker},
};
use serde_json::{Value, json};
use std::{
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

/// Answers the first calls of a physical batch and never hears back about the others.
struct Silent<'a> {
    answers: usize,
    sent: &'a AtomicUsize,
}
impl Worker for Silent<'_> {
    fn run(&self, i: usize, t: &Ticket, id: Id, _: &str) -> Result<Answer, Failure> {
        self.sent.fetch_add(1, Ordering::SeqCst);
        if i > self.answers {
            return Err("lost".into());
        }
        Ok(answer(t, id))
    }
}
fn answer(t: &Ticket, request: Id) -> Answer {
    Answer {
        host: t.host,
        model: t.model.clone(),
        usage: Some(Usage {
            input: 1,
            cache_read: 2,
            cache_write: 3,
            output: 4,
        }),
        reply: Reply {
            request,
            session: Id::digest(&request.0),
            provider: "test".into(),
            body: "{}".into(),
        },
    }
}
struct Run {
    root: tempfile::TempDir,
    id: Id,
    ticket: Ticket,
    sent: AtomicUsize,
}
impl Run {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let id = Id::digest(b"run");
        let project = root.path().join("project");
        std::fs::create_dir(&project).unwrap();
        Store::create(&root.path().join("state"), &project, "owner", id).unwrap();
        let ticket = Ticket {
            role: Role::ContextScout,
            host: Host::Claude,
            model: "m".into(),
            family: "f".into(),
            tokens: 100,
        };
        Self {
            root,
            id,
            ticket,
            sent: AtomicUsize::new(0),
        }
    }
    fn open(&self) -> Store {
        Store::open(&self.root.path().join("state"), "owner").unwrap()
    }
    fn status(&self) -> Value {
        self.open().status()
    }
    fn sent(&self) -> usize {
        self.sent.load(Ordering::SeqCst)
    }
    /// Sends one physical batch of `size` calls, of which the first `answers` are answered.
    fn attempt(&self, size: u8, answers: usize) -> Result<(), String> {
        let mut store = self.open();
        let worker = Weave(Silent {
            answers,
            sent: &self.sent,
        });
        let mut b = store.attach(worker, &self.root.path().join("project"), self.id, 12)?;
        b.pin(self.id)?;
        let work: Vec<_> = (1..=size)
            .map(|x| (&self.ticket, Id::digest(&[x]), "p"))
            .collect();
        b.reserve(0, &work)?;
        b.batch(0, &work);
        Ok(())
    }
    /// The proof for the last open call. Every proof has its own evidence.
    fn proof(&self, evidence: u8) -> QuotaProof {
        let pending = self.status()["pending"].as_array().unwrap().clone();
        QuotaProof {
            request: serde_json::from_value(pending.last().unwrap()["request"].clone()).unwrap(),
            host: Host::Claude,
            model: "m".into(),
            executed: false,
            charged_tokens: 0,
            evidence: Id::digest(&[evidence]),
        }
    }
    fn refuse(&self, evidence: u8) {
        let proof = self.proof(evidence);
        self.open().quota_refusal(proof).unwrap();
    }
}
#[test]
fn the_fourth_refusal_is_accepted_and_no_fifth_attempt_starts() {
    let run = Run::new();
    for n in 1..=4 {
        run.attempt(1, 0).unwrap();
        assert_eq!(run.sent(), usize::from(n));
        run.refuse(n);
        let phase = if n < 4 { "paused" } else { "refused" };
        assert_eq!(run.status()["phase"], phase);
    }
    let ended = run.status();
    assert_eq!(ended["charged_tokens"], "0");
    assert_eq!(ended["confirmed_no_charge"], 4);
    assert_eq!(ended["pending"], json!([]));
    assert_eq!(ended["refused"].as_array().unwrap().len(), 1);
    assert_eq!(
        ended["refused"][0]["reason"],
        "refused 4 times without being carried out, no attempt is left"
    );
    let reason = run.attempt(1, 0).unwrap_err();
    assert!(reason.starts_with("no attempt left"), "{reason}");
    assert_eq!(run.sent(), 4);
    assert_eq!(run.status(), ended);
}
/// The pre-#70 reader checks version == 1 before replay. Changing only
/// the phase would leave a resumable checkpoint for that reader.
#[test]
fn the_fourth_proof_closes_the_old_checkpoint_format() {
    let run = Run::new();
    for n in 1..=4 {
        run.attempt(1, 0).unwrap();
        run.refuse(n);
        let bytes = std::fs::read(run.root.path().join("state/checkpoint.json")).unwrap();
        let frame: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(frame["state"]["version"], if n == 4 { 2 } else { 1 });
        assert_eq!(run.status()["confirmed_no_charge"], n);
    }
    assert_eq!(run.sent(), 4);
}

#[test]
fn an_answer_to_the_last_attempt_still_continues_the_run() {
    let run = Run::new();
    for n in 1..=3 {
        run.attempt(1, 0).unwrap();
        run.refuse(n);
    }
    run.attempt(1, 1).unwrap();
    let status = run.status();
    assert_eq!(status["phase"], "open");
    assert_eq!(status["answered"], 1);
    assert_eq!(status["confirmed_no_charge"], 3);
    assert_eq!(status["refused"], json!([]));
    // The next call of the run has all of its own attempts.
    run.attempt(2, 0).unwrap();
    run.refuse(4);
    assert_eq!(run.status()["phase"], "paused");
    run.attempt(2, 0).unwrap();
}
#[test]
fn a_run_without_attempts_still_settles_its_other_open_call() {
    let run = Run::new();
    run.attempt(2, 0).unwrap();
    // The second call is refused. The first one is settled only at the end.
    let first = run.status()["pending"][0].clone();
    run.refuse(1);
    assert!(run.attempt(2, 0).unwrap_err().starts_with("uncertain"));
    let first = serde_json::from_value(first["request"].clone()).unwrap();
    let mut proof = run.proof(2);
    proof.request = first;
    run.open().quota_refusal(proof).unwrap();
    for n in [3, 5, 7] {
        run.attempt(2, 0).unwrap();
        run.refuse(n);
        if n < 7 {
            run.refuse(n + 1);
        }
    }
    let status = run.status();
    assert_eq!(status["phase"], "uncertain");
    assert_eq!(status["refused"].as_array().unwrap().len(), 1);
    let reason = run.attempt(2, 0).unwrap_err();
    assert!(reason.starts_with("no attempt left"), "{reason}");
    let open = serde_json::from_value(status["pending"][0]["request"].clone()).unwrap();
    run.open().reconcile(answer(&run.ticket, open)).unwrap();
    let ended = run.status();
    assert_eq!(ended["phase"], "refused");
    assert_eq!(ended["answered"], 1);
    assert_eq!(ended["charged_tokens"], "10");
    assert_eq!(run.sent(), 8);
}
#[test]
fn a_false_or_repeated_proof_is_still_not_accepted() {
    let run = Run::new();
    for n in 1..=3 {
        run.attempt(1, 0).unwrap();
        run.refuse(n);
    }
    run.attempt(1, 0).unwrap();
    let before = run.status();
    let changes: [fn(&mut QuotaProof); 5] = [
        |p| p.executed = true,
        |p| p.charged_tokens = 1,
        |p| p.model = "other".into(),
        |p| p.host = Host::Codex,
        |p| p.evidence = Id::digest(&[3]),
    ];
    for change in changes {
        let mut proof = run.proof(4);
        change(&mut proof);
        assert!(run.open().quota_refusal(proof).is_err());
    }
    assert_eq!(run.status(), before);
    let proof = run.proof(4);
    let again = run.proof(5);
    run.open().quota_refusal(proof).unwrap();
    let ended = run.status();
    assert!(run.open().quota_refusal(again).is_err());
    assert_eq!(run.status(), ended);
}
#[test]
fn the_command_line_accepts_the_last_proof_and_resume_states_the_reason() {
    let run = Run::new();
    let root = run.root.path();
    let atlas = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_atlas-kernel"))
            .args(args)
            .current_dir(root)
            .env("ATLAS_RECOVERY_OWNER", "owner")
            .env_remove("ATLAS_EXPECT_HEAD")
            .output()
            .unwrap();
        (out.status.code(), out.stdout, out.stderr)
    };
    for n in 1..=4 {
        run.attempt(1, 0).unwrap();
        std::fs::write(
            root.join("proof"),
            serde_json::to_vec(&run.proof(n)).unwrap(),
        )
        .unwrap();
        let (code, out, _) = atlas(&["quota-refusal", "state", "proof"]);
        assert_eq!(code, Some(0));
        assert_eq!(serde_json::from_slice::<Value>(&out).unwrap(), run.status());
    }
    let task = json!({
        "job":{"run":run.id,"goal":"g","suite":"test*.py","min_tests":1,"max_calls":8,"max_prompt_bytes":32768,
            "regions":[{"file":"a.py","original":"","criterion":"","context":"","regression":""}]},
        "facts":{"kind":"bugfix","intent":"settled","resume":false,"needs_external_fact":false,
            "interface_change":false,"terminology_change":false,"approved_paths":[],"domain_excerpt":""}});
    std::fs::write(root.join("task"), task.to_string()).unwrap();
    let policy = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/router/claude.json");
    let (code, out, err) = atlas(&["resume", "project", policy, "task", "state", "1"]);
    assert_eq!((code, out.as_slice()), (Some(2), &b""[..]));
    assert!(err.starts_with(b"no attempt left"));
    assert_eq!(run.status()["phase"], "refused");
}

/// Re-encode a real exhausted record in the exact pre-upgrade wire format.
/// Exercise the CLI so the expected head is checked against the input record.
#[test]
fn a_pinned_legacy_checkpoint_upgrades_only_after_validation() {
    let run = Run::new();
    for n in 1..=4 {
        run.attempt(1, 0).unwrap();
        run.refuse(n);
    }
    let file = run.root.path().join("state/checkpoint.json");
    let current = std::fs::read_to_string(&file).unwrap();
    let state = current
        .split_once("\"state\":")
        .unwrap()
        .1
        .strip_suffix('}')
        .unwrap()
        .replacen("\"version\":2", "\"version\":1", 1);
    let head = Id::digest(format!("atlas-kernel/v1\0{state}").as_bytes());
    let legacy = format!(
        "{{\"head\":{},\"state\":{state}}}",
        serde_json::to_string(&head).unwrap()
    );
    std::fs::write(&file, &legacy).unwrap();
    let status = |pin: &str| {
        Command::new(env!("CARGO_BIN_EXE_atlas-kernel"))
            .current_dir(run.root.path())
            .args(["status", "state"])
            .env("ATLAS_RECOVERY_OWNER", "owner")
            .env("ATLAS_EXPECT_HEAD", pin)
            .output()
            .unwrap()
    };
    let stale = status(&"0".repeat(64));
    assert!(stale.stderr.starts_with(b"checkpoint head mismatch"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), legacy);
    let pin = head
        .0
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let valid = status(&pin);
    assert!(valid.status.success(), "{valid:?}");
    let upgraded: Value = serde_json::from_slice(&valid.stdout).unwrap();
    assert_eq!(upgraded["confirmed_no_charge"], 4);
    assert_ne!(upgraded["head"], json!(head));
    assert_eq!(run.status(), upgraded);
    let frame: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    assert_eq!(frame["state"]["version"], 2);
    assert_eq!(frame["state"]["previous"], json!(head));
}
