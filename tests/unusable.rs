#![cfg(target_os = "linux")]
//! A reply without usable content still costs what it reports, and never answers anything.
use atlas_kernel::{
    Id,
    agents::{Reply, Role, Transport},
    recovery::{QuotaProof, Store},
    router::{Answer, Backend, Failure, Host, Policy, Router, Ticket, Usage, bridge::Bridge},
    weave::{Weave, Worker},
};
use serde_json::{Value, json};
use std::io::Cursor;

const WINDOW: u64 = 100;
fn ticket() -> Ticket {
    Ticket {
        role: Role::ContextScout,
        host: Host::Claude,
        model: "m".into(),
        family: "f".into(),
        tokens: WINDOW,
    }
}
fn frame(model: &str, request: &Value, session: u8, body: &str, output: u64) -> Vec<u8> {
    let usage = json!({"input":1,"cache_read":2,"cache_write":3,"output":output});
    let reply = json!({"host":"claude","model":model,"request":request,"session":Id::digest(&[session]),"usage":usage,"body":body});
    format!("{reply}\n").into_bytes()
}
struct Run {
    root: tempfile::TempDir,
    id: Id,
}
impl Run {
    fn fresh() -> (Self, Store) {
        let root = tempfile::tempdir().unwrap();
        let id = Id::digest(b"run");
        std::fs::create_dir(root.path().join("project")).unwrap();
        let store = Store::create(
            &root.path().join("state"),
            &root.path().join("project"),
            "owner",
            id,
        )
        .unwrap();
        (Self { root, id }, store)
    }
    /// One reserved call whose reply never arrived.
    fn uncertain() -> (Self, Store) {
        let (run, mut store) = Self::fresh();
        run.attempt(&mut store).unwrap();
        (run, store)
    }
    fn project(&self) -> std::path::PathBuf {
        self.root.path().join("project")
    }
    fn attempt(&self, store: &mut Store) -> Result<(), String> {
        let silent = Bridge {
            parallel: false,
            input: Cursor::new(vec![]),
            output: std::io::sink(),
        };
        let mut b = store.attach(silent, &self.project(), self.id, 1)?;
        b.pin(self.id)?;
        let t = ticket();
        let work = [(&t, self.id, "p")];
        b.reserve(0, &work)?;
        assert!(b.batch(0, &work)[0].is_err());
        Ok(())
    }
    fn reopen(&self) -> Store {
        Store::open(&self.root.path().join("state"), "owner").unwrap()
    }
}
fn deliver(store: &mut Store, session: u8, body: &str, output: u64) -> Result<(), String> {
    let request = store.status()["pending"][0]["request"].clone();
    receive(store, &frame("m", &request, session, body, output))
}
fn receive(store: &mut Store, bytes: &[u8]) -> Result<(), String> {
    let mut b = Bridge {
        parallel: false,
        input: bytes,
        output: std::io::sink(),
    };
    store.reconcile(b.receive()?)
}
#[test]
fn unusable_receipt_records_its_real_usage_and_no_answer() {
    for body in [
        &"x".repeat(16385),
        &"x".repeat(600_000),
        "",
        " \n",
        "```json\n```",
    ] {
        let (run, mut store) = Run::uncertain();
        assert_eq!(store.status()["charged_tokens"], "100");
        deliver(&mut store, 1, body, 4).unwrap();
        drop(store);
        let mut store = run.reopen();
        let status = store.status();
        assert_eq!(status["charged_tokens"], "10");
        assert_eq!(status["answered"], 0);
        assert_eq!(status["pending"], json!([]));
        assert_eq!(status["phase"], "unusable");
        assert_eq!(status["unusable"][0]["usage"]["output"], 4);
        let refused = run.attempt(&mut store).unwrap_err();
        assert!(refused.starts_with("unusable reply"), "{refused}");
        assert!(store.finish(json!({"result":{"calls":[{}]}})).is_err());
        assert_eq!(store.status(), status);
    }
}
#[test]
fn usage_above_the_reservation_is_recorded_and_closes_the_run() {
    let (run, mut store) = Run::uncertain();
    deliver(&mut store, 1, "", 500).unwrap();
    assert_eq!(store.status()["charged_tokens"], "506");
    assert_eq!(store.status()["phase"], "overrun");
    assert!(run.attempt(&mut store).is_err());
}
#[test]
fn a_settled_call_takes_no_second_receipt_and_no_refund() {
    let (_run, mut store) = Run::uncertain();
    let request = store.status()["pending"][0]["request"].clone();
    // Usage of another model is not the usage of this call.
    let foreign = frame("other", &request, 1, "", 4);
    assert!(receive(&mut store, &foreign).is_err());
    assert_eq!(store.status()["charged_tokens"], "100");
    receive(&mut store, &frame("m", &request, 1, "", 4)).unwrap();
    let settled = store.status();
    for body in ["", "{}"] {
        assert!(receive(&mut store, &frame("m", &request, 2, body, 1)).is_err());
    }
    let refund = QuotaProof {
        request: serde_json::from_value(request).unwrap(),
        host: Host::Claude,
        model: "m".into(),
        executed: false,
        charged_tokens: 0,
        evidence: Id::digest(b"proof"),
    };
    assert!(store.quota_refusal(refund).is_err());
    assert_eq!(store.status(), settled);
}
/// Answers each call of a wave with the next body and leaves the last call out.
struct Wave(&'static [&'static str]);
impl Worker for Wave {
    fn run(&self, i: usize, t: &Ticket, id: Id, _: &str) -> Result<Answer, Failure> {
        let body = self.0.get(i - 1).ok_or("lost")?;
        Ok(Answer {
            host: t.host,
            model: t.model.clone(),
            usage: Some(Usage {
                input: 1,
                cache_read: 2,
                cache_write: 3,
                output: 4,
            }),
            reply: Reply {
                request: id,
                session: Id::digest(&[i as u8]),
                provider: "test".into(),
                body: body.to_string(),
            },
        })
    }
}
#[test]
fn a_wave_keeps_the_bill_beside_its_answer_and_its_lost_call() {
    let (run, mut store) = Run::fresh();
    let t = ticket();
    let work = [1, 2, 3].map(|x| (&t, Id::digest(&[x]), "p"));
    let mut b = store
        .attach(Weave(Wave(&["", "{}"])), &run.project(), run.id, 3)
        .unwrap();
    b.pin(run.id).unwrap();
    b.reserve(0, &work).unwrap();
    let out = b.batch(0, &work);
    assert!(matches!(&out[0], Err(Failure::Unusable(b)) if b.reported.reply.request == work[0].1));
    assert_eq!(out[1].as_ref().unwrap().reply.body, "{}");
    assert!(matches!(&out[2], Err(Failure::Lost(_))));
    drop(store);
    let status = run.reopen().status();
    assert_eq!(status["charged_tokens"], "120");
    assert_eq!(status["phase"], "uncertain");
    assert_eq!(status["answered"], 1);
    assert_eq!(status["unusable"].as_array().unwrap().len(), 1);
}
#[test]
fn the_ledger_of_a_run_shows_the_same_bill() {
    let policy: Policy =
        serde_json::from_str(include_str!("../fixtures/router/claude.json")).unwrap();
    for (body, output, charged, state) in [
        ("", 4, 10, "unusable"),
        ("", 10000, 10006, "overrun"),
        ("{}", 4, 10, "reported"),
    ] {
        let id = Id::digest(b"a");
        let model = &policy.profiles[0].model;
        let bytes = frame(model, &json!(id), 1, body, output);
        let bridge = Bridge {
            parallel: false,
            input: &bytes[..],
            output: std::io::sink(),
        };
        let mut router = Router::new(bridge, &policy, 2).unwrap();
        let reply = router.ask(Role::ContextScout, id, "x");
        assert_eq!(reply.is_ok(), state == "reported");
        assert_eq!(router.ledger().charged(), charged);
        assert_eq!(router.ledger().attempts[0].status, state);
        assert_eq!(router.ledger().attempts[0].usage.unwrap().output, output);
        // An unusable reply closes the route like a lost one.
        let next = router.ask(Role::Planner, Id::digest(b"b"), "y");
        assert!(next.is_err());
        assert_eq!(
            router.ledger().attempts.len(),
            if state == "reported" { 2 } else { 1 }
        );
    }
}
#[test]
fn records_without_an_unusable_reply_keep_their_old_form() {
    let (run, mut store) = Run::uncertain();
    deliver(&mut store, 1, "{}", 4).unwrap();
    let saved = std::fs::read_to_string(run.root.path().join("state/checkpoint.json")).unwrap();
    assert!(!saved.contains("unusable"));
    assert_eq!(store.status()["answered"], 1);
}
