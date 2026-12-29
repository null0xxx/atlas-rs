#![cfg(target_os = "linux")]
use Role::*;
use Skill::*;
use atlas_kernel::{Id, agents::*, context::Policy, skills::*};
use std::path::Path;
fn job_facts() -> Facts {
    Facts {
        kind: Kind::Bugfix,
        intent: Intent::Settled,
        resume: false,
        interface_change: false,
        terminology_change: false,
        approved_paths: vec!["scripts/x.py".into()],
        domain_excerpt: String::new(),
        needs_external_fact: false,
    }
}
#[test]
fn role_boundaries() {
    let mut f = job_facts();
    f.interface_change = true;
    f.terminology_change = true;
    f.domain_excerpt = "An invoice is a claim.".into();
    let plan = f.plan(2);
    assert_eq!(plan.workflow, AtlasWeave);
    assert_eq!(
        plan.select(ContextScout).unwrap().guidance,
        [DomainModeling]
    );
    assert_eq!(plan.select(Planner).unwrap().guidance, [CodebaseDesign]);
    let coder = plan.select(EliteCoder).unwrap();
    assert_eq!(coder.laws, [AtlasWeave, Tdd, DiagnosingBugs]);
    assert_eq!(coder.guidance, [DiagnosingBugs, CodebaseDesign]);
    for role in [
        CorrectnessCritic,
        CodeQualityCritic,
        SecurityCritic,
        IntegrationCritic,
    ] {
        let s = plan.select(role).unwrap();
        assert!(s.guidance.is_empty());
        assert_eq!(
            s.laws.contains(&CodeReview),
            matches!(role, CorrectnessCritic | CodeQualityCritic)
        );
        assert_eq!(s.compliance, "not_assessed");
    }
    assert!(!serde_json::to_string(&plan).unwrap().contains("invoice"));
}
#[test]
fn metadata_only_and_path_rules() {
    for path in [
        "packages/a/docs/adr/001.md",
        "src/a/GLOSSARY.md",
        "Context.MD",
        "glossary-MAP.md",
        "ADR/",
    ] {
        let mut f = job_facts();
        f.approved_paths.push(path.into());
        assert_eq!(f.plan(1).stop, Some(Stop::MissingDomainContext));
        f.domain_excerpt = "Public definition".into();
        assert_eq!(
            f.plan(1).select(ContextScout).unwrap().guidance,
            [DomainModeling]
        );
    }
    for path in [
        "../x", "a//b", "./a", "/a", "C:\\a", "a/..", "a\nfile", "a//",
    ] {
        let mut f = job_facts();
        f.approved_paths.push(path.into());
        assert_eq!(f.plan(1).stop, Some(Stop::InvalidPath));
    }
    let mut f = job_facts();
    f.approved_paths.push("src/myglossary.md".into());
    assert!(!f.plan(1).domain);
}
#[test]
fn strictly_typed_facts() {
    for (k, v) in [
        ("kind", "fix"),
        ("kind", ""),
        ("extra", "tdd"),
        ("intent", "unknown"),
    ] {
        let mut value = serde_json::to_value(job_facts()).unwrap();
        value[k] = v.into();
        assert!(serde_json::from_value::<Facts>(value).is_err());
    }
    let obj = serde_json::to_value(job_facts()).unwrap();
    for key in obj.as_object().unwrap().keys() {
        let mut altered = obj.clone();
        altered[key] = serde_json::Value::Null;
        assert!(serde_json::from_value::<Facts>(altered.clone()).is_err());
        altered.as_object_mut().unwrap().remove(key);
        assert!(serde_json::from_value::<Facts>(altered).is_err());
    }
}
#[test]
fn stop_before_dispatch() {
    struct Never;
    impl Transport for Never {
        fn ask(&mut self, _: Role, _: Id, _: &str) -> Result<Reply, String> {
            panic!("unexpected model call")
        }
    }
    let job = Job {
        run: Id::digest(b"run"),
        goal: "research resume fix tdd".into(),
        regions: vec![Region {
            file: "x.py".into(),
            original: "x".into(),
            criterion: "x".into(),
            context: String::new(),
            regression: "x".into(),
        }],
        suite: "test*.py".into(),
        min_tests: 1,
        max_calls: 6,
        max_prompt_bytes: 2000,
    };
    for (facts, reason) in [
        (
            Facts {
                intent: Intent::InteractiveQuestion,
                ..job_facts()
            },
            Stop::AskUser,
        ),
        (
            Facts {
                intent: Intent::HeadlessQuestion,
                ..job_facts()
            },
            Stop::HeadlessAmbiguity,
        ),
        (
            Facts {
                resume: true,
                ..job_facts()
            },
            Stop::ResumeNeedsLedger,
        ),
        (
            Facts {
                needs_external_fact: true,
                ..job_facts()
            },
            Stop::ResearchNeedsEvidence,
        ),
        (
            Facts {
                kind: Kind::Refactor,
                ..job_facts()
            },
            Stop::UnsupportedRefactor,
        ),
        (
            Facts {
                kind: Kind::Test,
                ..job_facts()
            },
            Stop::UnsupportedTestOnly,
        ),
        (
            Facts {
                approved_paths: vec![],
                ..job_facts()
            },
            Stop::InvalidScope,
        ),
    ] {
        let result = run_with_skills(
            Path::new("/nonexistent"),
            &job,
            &mut Never,
            &Policy::default(),
            &facts,
        );
        assert_eq!(result.unwrap_err(), format!("skill stop {reason:?}"));
    }
}
#[test]
fn feature_has_no_diagnosis() {
    let mut f = job_facts();
    f.kind = Kind::Feature;
    let p = f.plan(1);
    assert_eq!(p.workflow, Atlas);
    assert_eq!(p.select(EliteCoder).unwrap().laws, [Atlas, Tdd]);
    assert!(p.select(EliteCoder).unwrap().guidance.is_empty());
    assert_eq!(f.plan(0).stop, Some(Stop::InvalidScope));
    assert_eq!(f.plan(7).stop, Some(Stop::InvalidScope));
}
