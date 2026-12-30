//! The rules of the conductor for one sealed candidate, at the interface of the kernel.
use atlas_kernel::{
    Id,
    verdict::{
        Check, Event,
        Event::*,
        Judgement,
        Outcome::{self, *},
        Refusal::{self, *},
        Verdict::*,
    },
};
fn check(name: &str) -> Check {
    Check(name.into())
}
fn id(n: u8) -> Id {
    Id::digest(&[n])
}
fn judge(required: &[(&str, u8)]) -> Judgement {
    Judgement::new(required.iter().map(|(n, most)| (check(n), *most))).unwrap()
}
fn start(name: &str, attempt: u8) -> Event {
    Begin {
        check: check(name),
        attempt: id(attempt),
    }
}
fn begin(j: &mut Judgement, name: &str, attempt: u8) {
    j.apply(&start(name, attempt)).unwrap()
}
fn refuse(j: &mut Judgement, event: Event, why: Refusal) {
    let before = j.clone();
    assert_eq!(j.apply(&event), Err(why));
    assert_eq!(*j, before);
}
fn report(j: &mut Judgement, attempt: u8, outcome: Outcome) {
    j.apply(&Report {
        attempt: id(attempt),
        outcome,
    })
    .unwrap()
}
fn names<'a>(checks: impl Iterator<Item = &'a Check>) -> Vec<&'a str> {
    checks.map(|c| c.0.as_str()).collect()
}
#[test]
fn ready_needs_a_pass_of_every_required_check() {
    let mut j = judge(&[("suite", 1), ("scope", 1)]);
    begin(&mut j, "suite", 1);
    begin(&mut j, "scope", 2);
    report(&mut j, 1, Passed);
    assert_eq!(j.verdict(), None);
    report(&mut j, 2, Passed);
    assert_eq!(j.verdict(), Some(Ready));
}
#[test]
fn a_fault_goes_before_a_missing_check_and_both_are_named() {
    let mut j = judge(&[("suite", 1), ("security", 1), ("scan", 1)]);
    begin(&mut j, "suite", 1);
    begin(&mut j, "security", 2);
    begin(&mut j, "scan", 3);
    report(&mut j, 1, Passed);
    report(&mut j, 2, Inconclusive);
    report(&mut j, 3, Passed);
    assert_eq!(j.verdict(), Some(Unverified));
    assert_eq!(names(j.missing()), ["security"]);
    assert_eq!(names(j.faults()), [""; 0]);

    let mut j = judge(&[("suite", 1), ("security", 1)]);
    begin(&mut j, "suite", 1);
    begin(&mut j, "security", 2);
    report(&mut j, 1, Failed);
    assert_eq!(j.verdict(), None, "rule 20: every check ends first");
    assert_eq!(
        names(j.faults()),
        ["suite"],
        "a known fault is never hidden"
    );
    report(&mut j, 2, Inconclusive);
    assert_eq!(j.verdict(), Some(Blocked));
    assert_eq!(names(j.faults()), ["suite"]);
    assert_eq!(names(j.missing()), ["security"]);
}
#[test]
fn only_an_attempt_without_a_result_is_followed_by_another() {
    let mut j = judge(&[("suite", 2)]);
    begin(&mut j, "suite", 1);
    report(&mut j, 1, Inconclusive);
    assert_eq!(names(j.open()), ["suite"]);
    begin(&mut j, "suite", 2);
    report(&mut j, 2, Passed);
    assert_eq!(j.verdict(), Some(Ready));

    let mut j = judge(&[("suite", 2)]);
    begin(&mut j, "suite", 1);
    report(&mut j, 1, Failed);
    refuse(&mut j, start("suite", 2), Ended);
    assert_eq!(j.verdict(), Some(Blocked));

    let mut j = judge(&[("suite", 1), ("network", 0)]);
    assert_eq!(names(j.missing()), ["network"], "no attempt is allowed");
    refuse(&mut j, start("network", 1), Ended);
    begin(&mut j, "suite", 1);
    refuse(&mut j, start("suite", 2), NoAttemptLeft);
}
#[test]
fn a_replaced_reply_fulfils_nothing_and_its_finding_still_counts() {
    for (late, verdict) in [(Passed, Unverified), (Failed, Blocked)] {
        let mut j = judge(&[("security", 2)]);
        begin(&mut j, "security", 1);
        begin(&mut j, "security", 2);
        report(&mut j, 1, late);
        assert_eq!(j.verdict(), None, "only the replacement ends the duty");
        report(&mut j, 2, Inconclusive);
        assert_eq!(j.verdict(), Some(verdict));
        assert_eq!(names(j.missing()), ["security"]);
    }
}
/// L5: a complete reply counts until a replacement or giving up is recorded.
#[test]
fn an_unusable_reply_leaves_its_attempt_awaited() {
    let mut j = judge(&[("security", 3)]);
    begin(&mut j, "security", 1);
    report(&mut j, 1, Inconclusive);
    report(&mut j, 1, Passed);
    assert_eq!(j.verdict(), Some(Ready));

    let mut j = judge(&[("security", 3)]);
    begin(&mut j, "security", 1);
    report(&mut j, 1, Inconclusive);
    report(&mut j, 1, Failed);
    refuse(&mut j, start("security", 2), Ended);
    assert_eq!(j.verdict(), Some(Blocked));

    let mut j = judge(&[("security", 1)]);
    begin(&mut j, "security", 1);
    report(&mut j, 1, Inconclusive);
    report(&mut j, 1, Passed);
    assert_eq!(j.verdict(), Some(Unverified), "given up, none was left");
}
/// Decision L5 names no loss of the pass. A finding in either answer counts.
#[test]
fn a_damaged_second_answer_does_not_void_a_pass() {
    for most in [1, 2] {
        let mut j = judge(&[("security", most)]);
        begin(&mut j, "security", 1);
        report(&mut j, 1, Passed);
        report(&mut j, 1, Inconclusive);
        assert_eq!(j.verdict(), Some(Ready));
        j.apply(&Fault {
            check: check("security"),
        })
        .unwrap();
        assert_eq!(j.verdict(), Some(Blocked));
    }
}
#[test]
fn a_finding_in_a_damaged_reply_blocks_and_the_check_is_missing() {
    let mut j = judge(&[("security", 1)]);
    begin(&mut j, "security", 1);
    j.apply(&Fault {
        check: check("security"),
    })
    .unwrap();
    report(&mut j, 1, Inconclusive);
    assert_eq!(j.verdict(), Some(Blocked));
    assert_eq!(names(j.faults()), ["security"]);
    assert_eq!(names(j.missing()), ["security"]);
}
#[test]
fn new_information_only_makes_a_verdict_worse() {
    let mut j = judge(&[("quality", 1), ("example", 1)]);
    begin(&mut j, "quality", 1);
    begin(&mut j, "example", 2);
    report(&mut j, 1, Passed);
    report(&mut j, 2, Passed);
    assert_eq!(j.verdict(), Some(Ready));
    let unproved = Unproved {
        check: check("example"),
    };
    j.apply(&unproved).unwrap();
    assert_eq!(j.verdict(), Some(Unverified));
    report(&mut j, 2, Passed);
    assert_eq!(
        j.verdict(),
        Some(Unverified),
        "a repeated reply proves no more"
    );
    report(&mut j, 1, Failed);
    assert_eq!(j.verdict(), Some(Blocked), "two receipts for one attempt");
    report(&mut j, 1, Passed);
    assert_eq!(j.verdict(), Some(Blocked));
    assert_eq!(names(j.missing()), ["example"]);
    assert_eq!(names(j.faults()), ["quality"]);
}
#[test]
fn a_check_that_nobody_required_can_still_make_it_worse() {
    let mut j = judge(&[("suite", 1)]);
    begin(&mut j, "suite", 1);
    report(&mut j, 1, Passed);
    let new = check("new command");
    j.apply(&Unproved { check: new.clone() }).unwrap();
    assert_eq!(j.verdict(), Some(Unverified));
    assert_eq!(names(j.missing()), ["new command"]);
    j.apply(&Fault { check: new }).unwrap();
    assert_eq!(j.verdict(), Some(Blocked));
    assert_eq!(names(j.faults()), ["new command"]);
    refuse(&mut j, start("new command", 2), Ended);
}
#[test]
fn an_ended_run_counts_open_checks_as_missing() {
    let mut j = judge(&[("scope", 1), ("suite", 2), ("security", 2)]);
    begin(&mut j, "scope", 1);
    report(&mut j, 1, Passed);
    begin(&mut j, "suite", 2);
    j.apply(&End).unwrap();
    assert_eq!(j.verdict(), Some(Unverified));
    assert_eq!(names(j.missing()), ["security", "suite"]);
    report(&mut j, 2, Passed);
    assert_eq!(j.verdict(), Some(Unverified), "given up before the reply");
    report(&mut j, 2, Failed);
    assert_eq!(j.verdict(), Some(Blocked));
}
#[test]
fn a_refused_event_changes_nothing() {
    let mut j = judge(&[("suite", 3), ("scope", 1)]);
    begin(&mut j, "suite", 1);
    refuse(&mut j, start("suite", 1), KnownAttempt);
    refuse(&mut j, start("scope", 1), KnownAttempt);
    refuse(&mut j, start("spelling", 2), NotRequired);
    let nameless = Begin {
        check: check("suite"),
        attempt: Id([0; 32]),
    };
    refuse(&mut j, nameless, NoIdentity);
    let stranger = Report {
        attempt: id(9),
        outcome: Passed,
    };
    refuse(&mut j, stranger, UnknownAttempt);
}
#[test]
fn a_contract_that_would_be_ready_for_nothing_is_refused() {
    assert_eq!(Judgement::new([]), Err(NothingRequired));
    let twice = [(check("suite"), 1), (check("suite"), 1)];
    assert_eq!(Judgement::new(twice), Err(RequiredTwice));
}
