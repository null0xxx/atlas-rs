#![cfg(target_os = "linux")]
use Host::*;
use atlas_kernel::{
    Id,
    agents::{Reply, Role::*, Transport},
    router::*,
};
fn base() -> Policy {
    serde_json::from_str(include_str!("../fixtures/router/claude.json")).unwrap()
}
#[test]
fn single_host_covers_all_roles() {
    for h in [Claude, Codex, Agy, OpenCode] {
        let mut p = base();
        p.mode = Mode::Only(h);
        p.profiles[0].host = h;
        let one = p.plan(1).unwrap();
        assert_eq!(one.tickets.len(), 6);
        assert!(
            one.tickets
                .iter()
                .all(|t| t.host == h && t.role != IntegrationCritic)
        );
        let two = p.plan(2).unwrap();
        assert_eq!(two.tickets.len(), 8);
        assert_eq!((two.reserved, two.review_reserve), (112000, 60000));
        assert!(two.reviewer_shares_coder_family);
        p.max_tokens = 200000;
        p.max_calls = 12;
        p.profiles[0].calls = 12;
        assert_eq!(p.plan(6).unwrap().tickets.len(), 12);
    }
}
#[test]
fn no_implicit_pool_or_unfunded_run() {
    for mode in 0..8 {
        let mut p = base();
        match mode {
            0 => p.max_tokens -= 1,
            1 => p.max_calls -= 1,
            2 => p.profiles[0].calls -= 1,
            3 => p.profiles[0].host = Agy,
            4 => {
                p.windows.remove(&SecurityCritic);
            }
            5 => {
                p.windows.insert(ContextScout, u64::MAX);
            }
            6 => {
                p.profiles[0].grants.remove(&IntegrationCritic);
            }
            _ => p.profiles.clear(),
        }
        assert!(p.plan(2).is_err());
    }
}
#[test]
fn reserve_the_only_qualified_reviewer() {
    let mut p = base();
    let mut other = p.profiles[0].clone();
    p.profiles[0].calls = 1;
    other.host = OpenCode;
    other.weight = 2;
    other.grants.remove(&SecurityCritic);
    p.profiles.push(other);
    assert!(p.plan(2).is_err());
    p.mode = Mode::Shared([Claude, OpenCode].into());
    let a = p.plan(2).unwrap();
    p.profiles.reverse();
    assert_eq!(a.binding, p.plan(2).unwrap().binding);
    assert_eq!(a.preference_score, 15);
    assert_eq!(a.tickets[6].host, Claude);
    assert_eq!(a.distinct_review_families, 1);
    assert!(a.reviewer_shares_coder_family);
}
#[test]
fn lightweight_scout_only_by_grant() {
    let mut p = base();
    let mut cheap = p.profiles[0].clone();
    cheap.model = "small".into();
    cheap.grants = [ContextScout].into();
    cheap.weight = 0;
    p.profiles.push(cheap);
    let a = p.plan(2).unwrap();
    assert_eq!(a.tickets[0].model, "small");
    assert!(a.tickets[1..].iter().all(|t| t.model != "small"));
}
struct Fake(u8);
impl Backend for Fake {
    fn call(&mut self, t: &Ticket, id: Id, _: &str) -> Result<Answer, Failure> {
        if self.0 == 1 {
            return Err("unavailable".into());
        }
        Ok(Answer {
            host: if self.0 == 2 { Codex } else { t.host },
            model: if self.0 == 3 {
                "unexpected".into()
            } else {
                t.model.clone()
            },
            usage: if self.0 == 4 {
                None
            } else {
                Some(Usage {
                    input: 1,
                    cache_read: 2,
                    cache_write: 3,
                    output: match self.0 {
                        5 => t.tokens,
                        6 => u64::MAX,
                        _ => 4,
                    },
                })
            },
            reply: Reply {
                request: if self.0 == 7 { Id::digest(b"late") } else { id },
                session: Id::digest(b"same"),
                body: "{}".into(),
                provider: "untrusted".into(),
            },
        })
    }
}
#[test]
fn refused_attempt_is_charged_and_closed() {
    for scenario in 1..=7 {
        let mut r = Router::new(Fake(scenario), &base(), 2).unwrap();
        assert!(r.ask(ContextScout, Id::digest(b"a"), "x").is_err());
        assert!(r.ask(Planner, Id::digest(b"b"), "y").is_err());
        assert_eq!(r.ledger().attempts.len(), 1);
        assert_eq!(
            r.ledger().charged(),
            if scenario == 5 { 10006 } else { 10000 }
        );
        assert_eq!(r.ledger().unattempted(), 102000);
    }
}
#[test]
fn no_session_or_request_reuse() {
    for duplicate in [true, false] {
        let mut r = Router::new(Fake(0), &base(), 2).unwrap();
        assert!(r.check_slots(1).is_err());
        let id = Id::digest(b"a");
        assert_eq!(r.ask(ContextScout, id, "a").unwrap().provider, "Claude");
        assert_eq!(r.ledger().charged(), 10);
        assert!(r.check_slots(2).is_err());
        assert!(
            r.ask(Planner, if duplicate { id } else { Id::digest(b"b") }, "b")
                .is_err()
        );
        assert_eq!(r.ledger().attempts.len(), if duplicate { 1 } else { 2 });
    }
}
#[test]
fn no_dispatch_for_wrong_role_or_oversize() {
    for (role, text) in [
        (SecurityCritic, String::new()),
        (ContextScout, "x".repeat(32769)),
    ] {
        let mut r = Router::new(Fake(0), &base(), 2).unwrap();
        assert!(r.ask(role, Id::digest(b"a"), &text).is_err());
        assert!(r.ledger().attempts.is_empty());
    }
}

#[test]
fn remediation_never_borrows_a_review_window() {
    let mut p: Policy =
        serde_json::from_str(include_str!("../fixtures/router/remediation.json")).unwrap();
    let plan = p.plan(2).unwrap();
    assert_eq!(plan.review_reserve, 60000);
    assert_eq!(plan.reserved, 128000);
    assert_eq!(plan.standby.unwrap().role, EliteCoder);
    assert_eq!(plan.tickets.len(), 8);
    p.max_tokens -= 1;
    assert!(p.plan(2).is_err());
    p.max_tokens = 300000;
    p.max_calls = 8;
    assert!(p.plan(2).is_err());
    p.max_calls = 13;
    p.profiles[0].calls = 8;
    assert!(p.plan(2).is_err());
    p.profiles[0].calls = 13;
    assert!(p.plan(6).is_err());
    p.repair_once = false;
    assert!(p.plan(6).is_ok());
}

#[test]
fn graph_revision_funds_both_planner_and_maximum_branch() {
    let mut p: Policy =
        serde_json::from_str(include_str!("../fixtures/router/replanning.json")).unwrap();
    let plan = p.plan(2).unwrap();
    assert_eq!(plan.reserved, 154000);
    assert_eq!(plan.review_reserve, 60000);
    assert_eq!(plan.planner_reserve.unwrap().role, Planner);
    assert_eq!(plan.extra_coders.len(), 1);
    assert_eq!(plan.standby.unwrap().role, EliteCoder);
    p.max_tokens -= 1;
    assert!(p.plan(2).is_err());
    p.max_tokens = 500000;
    p.max_calls = 20;
    p.profiles[0].calls = 20;
    assert!(p.plan(3).is_ok());
    assert!(p.plan(4).is_err());
    for k in [0, 3, 255] {
        p.replan_slots = Some(k);
        assert!(p.plan(2).is_err())
    }
    p.replan_slots = Some(1);
    p.repair_once = false;
    assert!(p.plan(2).is_err());
}
