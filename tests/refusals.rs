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
    fn checkpoint(&self) -> Value {
        let bytes = std::fs::read(self.root.path().join("state/checkpoint.json")).unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }
    /// Rewrites an exhausted record in the exact wire format that builds before #70 accepted.
    fn as_legacy_version_one(&self) -> Id {
        let path = self.root.path().join("state/checkpoint.json");
        let text = std::fs::read_to_string(&path).unwrap();
        let (_, state) = text.split_once("\"state\":").unwrap();
        let state = state.strip_suffix('}').unwrap();
        assert!(state.starts_with("{\"version\":2"), "{state}");
        let state = state.replacen("\"version\":2", "\"version\":1", 1);
        let head = Id::digest(format!("atlas-kernel/v1\0{state}").as_bytes());
        let legacy = format!(
            "{{\"head\":{},\"state\":{state}}}",
            serde_json::to_string(&head).unwrap()
        );
        std::fs::write(&path, &legacy).unwrap();
        head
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
fn hex(id: Id) -> String {
    id.0.iter().map(|b| format!("{b:02x}")).collect()
}
/// The pre-#70 reader accepted only version 1 and had no exhausted-call check.
/// Returning `Ok` means it would reserve and send a fifth request.
fn pre_70_would_resume(run: &Run) -> Result<(), String> {
    let bytes = std::fs::read(run.root.path().join("state/checkpoint.json")).unwrap();
    let frame: Value = serde_json::from_slice(&bytes).map_err(|_| "unreadable checkpoint")?;
    if frame["state"]["version"] != 1 {
        return Err("damaged checkpoint".into());
    }
    run.sent.fetch_add(1, Ordering::SeqCst);
    Ok(())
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
#[test]
fn the_fourth_proof_writes_the_version_fence_with_its_accounting() {
    let run = Run::new();
    for n in 1..=4 {
        run.attempt(1, 0).unwrap();
        assert_eq!(run.sent(), usize::from(n));
        run.refuse(n);
        let frame = run.checkpoint();
        assert_eq!(frame["state"]["version"], if n == 4 { 2 } else { 1 });
        assert_eq!(run.status()["confirmed_no_charge"], n);
    }
    let ended = run.status();
    assert_eq!(ended["phase"], "refused");
    assert_eq!(ended["confirmed_no_charge"], 4);
    assert_eq!(ended["charged_tokens"], "0");
    assert_eq!(ended["pending"], json!([]));
    let refused = ended["refused"].as_array().unwrap();
    assert_eq!(refused.len(), 1);
    assert_eq!(
        refused[0]["reason"],
        "refused 4 times without being carried out, no attempt is left"
    );
    let frame = run.checkpoint();
    assert_eq!(frame["state"]["version"], 2);
    assert_eq!(
        refused[0]["request"],
        frame["state"]["entries"][0]["original"]
    );
    assert_eq!(
        frame["state"]["entries"][0]["refusals"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(run.sent(), 4);
}
#[test]
fn a_pre_70_reader_refuses_the_fourth_proof_before_a_fifth_dispatch() {
    let run = Run::new();
    // A run created before #70 kept its first three proofs in version 1.
    for n in 1..=3 {
        run.attempt(1, 0).unwrap();
        run.refuse(n);
        assert_eq!(run.checkpoint()["state"]["version"], 1);
    }
    // A build with #70 accepts the fourth proof and publishes the fence with it.
    run.attempt(1, 0).unwrap();
    run.refuse(4);
    assert_eq!(run.checkpoint()["state"]["version"], 2);
    let before = run.sent();
    assert_eq!(pre_70_would_resume(&run), Err("damaged checkpoint".into()));
    assert_eq!(
        run.sent(),
        before,
        "the old build dispatched a fifth request"
    );
    // The current build also refuses before any dispatch.
    let reason = run.attempt(1, 0).unwrap_err();
    assert!(reason.starts_with("no attempt left"), "{reason}");
    assert_eq!(run.sent(), 4);
    let ended = run.status();
    assert_eq!(ended["phase"], "refused");
    assert_eq!(ended["confirmed_no_charge"], 4);
    assert_eq!(ended["charged_tokens"], "0");
    assert_eq!(ended["pending"], json!([]));
    assert_eq!(
        ended["refused"][0]["request"],
        run.checkpoint()["state"]["entries"][0]["original"]
    );
}
#[test]
fn a_validated_open_upgrades_an_exhausted_version_one_record_once() {
    let run = Run::new();
    for n in 1..=4 {
        run.attempt(1, 0).unwrap();
        run.refuse(n);
    }
    let legacy_head = run.as_legacy_version_one();
    let state = run.root.path().join("state");
    let before = run.checkpoint();
    let before_generation = before["state"]["generation"].as_u64().unwrap();
    let status = Store::open(&state, "owner").unwrap().status();
    let upgraded = run.checkpoint();
    assert_eq!(upgraded["state"]["version"], 2);
    assert_eq!(upgraded["state"]["previous"], json!(legacy_head));
    assert_eq!(upgraded["state"]["generation"], before_generation + 1);
    assert_ne!(status["head"], json!(legacy_head));
    assert_eq!(status["phase"], "refused");
    assert_eq!(status["confirmed_no_charge"], 4);
    assert_eq!(status["charged_tokens"], "0");
    assert_eq!(status["pending"], json!([]));
    let refused = status["refused"].as_array().unwrap();
    assert_eq!(refused.len(), 1);
    assert_eq!(
        refused[0]["request"],
        upgraded["state"]["entries"][0]["original"]
    );
    assert_eq!(
        upgraded["state"]["entries"][0]["refusals"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    // Another open of the already upgraded record does not move the head again.
    let reopened = Store::open(&state, "owner").unwrap().status();
    assert_eq!(reopened, status);
    assert_eq!(run.checkpoint(), upgraded);
    // The old reader now refuses before calling any worker.
    let before_sent = run.sent();
    assert_eq!(pre_70_would_resume(&run), Err("damaged checkpoint".into()));
    assert_eq!(run.sent(), before_sent);
    let reason = run.attempt(1, 0).unwrap_err();
    assert!(reason.starts_with("no attempt left"), "{reason}");
    assert_eq!(run.sent(), 4);
    assert_eq!(run.status(), status);
}
#[test]
fn the_cli_validates_the_expected_head_before_upgrading_a_legacy_record() {
    let run = Run::new();
    for n in 1..=4 {
        run.attempt(1, 0).unwrap();
        run.refuse(n);
    }
    let legacy_head = run.as_legacy_version_one();
    let path = run.root.path().join("state/checkpoint.json");
    let legacy = std::fs::read(&path).unwrap();
    let inode = || {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(&path).unwrap().ino()
    };
    let original_inode = inode();
    let atlas = |args: &[&str], pin: &str| {
        Command::new(env!("CARGO_BIN_EXE_atlas-kernel"))
            .args(args)
            .current_dir(run.root.path())
            .env("ATLAS_RECOVERY_OWNER", "owner")
            .env("ATLAS_EXPECT_HEAD", pin)
            .output()
            .unwrap()
    };
    let stale = atlas(&["status", "state"], &"0".repeat(64));
    assert_eq!(stale.status.code(), Some(2));
    assert!(stale.stdout.is_empty());
    assert!(
        stale.stderr.starts_with(b"checkpoint head mismatch"),
        "{stale:?}"
    );
    assert_eq!(std::fs::read(&path).unwrap(), legacy);
    assert_eq!(
        inode(),
        original_inode,
        "a stale pin rewrote the checkpoint"
    );
    let valid = atlas(&["status", "state"], &hex(legacy_head));
    assert!(valid.status.success(), "{valid:?}");
    let upgraded: Value = serde_json::from_slice(&valid.stdout).unwrap();
    assert_eq!(upgraded["phase"], "refused");
    assert_eq!(upgraded["confirmed_no_charge"], 4);
    assert_eq!(upgraded["charged_tokens"], "0");
    assert_eq!(upgraded["pending"], json!([]));
    let after_valid = run.checkpoint();
    assert_eq!(after_valid["state"]["version"], 2);
    assert_eq!(after_valid["state"]["previous"], json!(legacy_head));
    assert_ne!(upgraded["head"], json!(legacy_head));
    let new_head: Id = serde_json::from_value(upgraded["head"].clone()).unwrap();
    let again = atlas(&["status", "state"], &hex(new_head));
    assert!(again.status.success(), "{again:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&again.stdout).unwrap(),
        upgraded
    );
    assert_eq!(run.checkpoint(), after_valid);
    let old = atlas(&["status", "state"], &hex(legacy_head));
    assert_eq!(old.status.code(), Some(2));
    assert!(old.stderr.starts_with(b"checkpoint head mismatch"));
    assert_eq!(run.status(), upgraded);
}
#[test]
fn an_unexhausted_version_one_record_stays_readable_without_upgrade() {
    let run = Run::new();
    run.attempt(1, 0).unwrap();
    run.refuse(1);
    let before = run.checkpoint();
    assert_eq!(before["state"]["version"], 1);
    let status = run.status();
    assert_eq!(run.checkpoint(), before);
    assert_eq!(status["phase"], "paused");
    assert_eq!(status["confirmed_no_charge"], 1);
    assert_eq!(status["charged_tokens"], "0");
    assert_eq!(status["answered"], 0);
    assert_eq!(status["pending"], json!([]));
    // The call can still be answered and the run continues in its old format.
    run.attempt(1, 1).unwrap();
    let answered = run.status();
    assert_eq!(answered["phase"], "open");
    assert_eq!(answered["answered"], 1);
    assert_eq!(answered["confirmed_no_charge"], 1);
    assert_eq!(run.checkpoint()["state"]["version"], 1);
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
