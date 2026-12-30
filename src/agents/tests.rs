use super::*;
#[test]
fn ordered_total_plan() {
    let node = |slot, after| Node { slot, after };
    assert!(validate(&[node(1, vec![]), node(0, vec![1])], 2).is_ok());
    for bad in [
        vec![node(0, vec![1]), node(1, vec![0])],
        vec![node(0, vec![]), node(0, vec![])],
        vec![node(0, vec![])],
        vec![node(0, vec![]), node(1, vec![0, 0])],
    ] {
        assert!(validate(&bad, 2).is_err());
    }
    assert!(!all(&[0, 0], 2));
    assert!(!all(&[1, 2], 2));
}
#[test]
fn scope_preimage_and_overlapping_matches() {
    let id = Id::digest(b"aaa");
    assert!(replace("aaa", "aa", "x", id).is_err());
    assert!(replace("baa", "aa", "x", id).is_err());
    assert!(replace("aaa", "aaa", "aaa", id).is_err());
    assert_eq!(replace("aaa", "aaa", "x", id).unwrap(), "x");
}
#[test]
fn no_extra_authority() {
    assert!(
        serde_json::from_str::<Proposal>(r#"{"replacement":"a","file":"tests/x.py"}"#).is_err()
    );
    assert!(
        serde_json::from_str::<Review>(r#"{"issues":[],"examined":[0],"approve":true}"#).is_err()
    );
    assert!(serde_json::from_str::<Schedule>(r#"{"nodes":[],"command":"echo"}"#).is_err());
}
#[test]
fn deny_escape_and_symlink() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("scripts")).unwrap();
    fs::write(root.join("a.py"), "a").unwrap();
    std::os::unix::fs::symlink("../a.py", root.join("scripts/link.py")).unwrap();
    for path in ["../a.py", "link.py", "/a.py"] {
        let r = Region {
            file: path.into(),
            original: "a".into(),
            criterion: String::new(),
            regression: String::new(),
            context: String::new(),
        };
        assert!(file(root, &r.file).is_err());
    }
}
struct Mock(usize);
impl Transport for Mock {
    fn ask(&mut self, _: Role, request: Id, _: &str) -> Result<Reply, String> {
        self.0 += 1;
        Ok(Reply {
            request: if self.0 == 1 {
                Id::digest(b"stale")
            } else {
                request
            },
            session: Id::digest(b"same"),
            provider: "test".into(),
            body: r#"{"selected":[0]}"#.into(),
        })
    }
}
#[test]
fn fence_stale_and_duplicate_replies() {
    let id = Id::digest(b"x");
    let job = Job {
        run: id,
        goal: String::new(),
        regions: vec![],
        suite: String::new(),
        min_tests: 1,
        max_calls: 3,
        max_prompt_bytes: 2048,
    };
    let policy = context::Policy::default();
    let mut b = Broker {
        plan: None,
        scope: id,
        memory: context::Memory::open(Path::new("."), id, &policy).unwrap(),
        job: &job,
        host: &mut Mock(0),
        frozen: id,
        calls: vec![],
        used: 0,
        compact: true,
        available: || Some(768),
    };
    let ask = |b: &mut Broker<Mock>| b.ask::<Selection>(Role::ContextScout, id, "", json!({}));
    assert!(ask(&mut b).is_err());
    assert!(ask(&mut b).is_ok());
    assert!(ask(&mut b).is_err());
    assert_eq!(b.calls.len(), 1);
    b.available = || None;
    assert!(ask(&mut b).is_err());
    b.available = || Some(768);
    b.used = 2048;
    assert!(ask(&mut b).is_err());
    assert_eq!(b.host.0, 3);
}

#[test]
fn optional_context_reaches_only_authorized_dispatch() {
    struct Echo;
    impl Transport for Echo {
        fn ask(&mut self, role: Role, request: Id, prompt: &str) -> Result<Reply, String> {
            assert_eq!(
                prompt.contains("verified_source"),
                role == Role::IntegrationCritic
            );
            assert!(prompt.contains("mandatory"));
            assert!(!prompt.contains("preimage"));
            Ok(Reply {
                request,
                session: request,
                provider: "test".into(),
                body: r#"{"examined":[0],"issues":[]}"#.into(),
            })
        }
    }
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("scripts")).unwrap();
    let body = "verified_source";
    fs::write(dir.path().join("scripts/a.py"), body).unwrap();
    let role = Role::IntegrationCritic;
    let policy = context::Policy {
        semantic: None,
        spans: vec![context::Span {
            file: "a.py".into(),
            start: 0,
            end: body.len(),
            hash: Id::digest(body.as_bytes()),
            roles: [role].into(),
        }],
        queries: [(role, "verified".into())].into(),
        cache_bytes: 16,
        extra_per_call: 128,
        extra_total: 128,
    };
    let id = Id::digest(b"job");
    let job = Job {
        run: id,
        goal: "goal".into(),
        regions: vec![],
        suite: String::new(),
        min_tests: 1,
        max_calls: 2,
        max_prompt_bytes: 2000,
    };
    let mut broker = Broker {
        plan: None,
        host: &mut Echo,
        job: &job,
        frozen: id,
        calls: vec![],
        used: 0,
        compact: true,
        memory: context::Memory::open(dir.path(), id, &policy).unwrap(),
        scope: id,
        available: || Some(900),
    };
    for r in [role, Role::SecurityCritic] {
        let _: Review = broker
            .ask(
                r,
                id,
                "",
                json!({"changes":[{"original":"mandatory","preimage":[1]}]}),
            )
            .unwrap();
    }
    assert_eq!(broker.calls[0].context[0].reason, "included");
    assert!(broker.calls[1].context.is_empty());
}

#[test]
fn dependency_waves_preserve_fan_out_and_join() {
    let nodes = [(0, vec![]), (1, vec![0]), (2, vec![0]), (3, vec![1, 2])]
        .map(|(slot, after)| Node { slot, after });
    validate(&nodes, 4).unwrap();
    assert_eq!(waves(&nodes), [vec![0], vec![1, 2], vec![3]]);
}
