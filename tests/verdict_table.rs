//! The table of all verdicts that a person can read, docs/verdicts.md.
//!
//! A pass shows: the table in the repository is what the rules say today, and
//! every order in which the results arrive gives the same row. That a row is
//! right is checked by `verdict_model.rs` and by the person who reads it.
use atlas_kernel::{
    Id,
    verdict::{Check, Event, Judgement, Outcome, Verdict},
};

/// Two reviews, because one can be given up while another has a High finding.
const CHECKS: [(&str, [&str; 3]); 4] = [
    ("Test suite", ["passed", "**failed**", "no result"]),
    ("First review", ["no High", "**High finding**", GIVEN_UP]),
    ("Second review", ["no High", "**High finding**", GIVEN_UP]),
    ("Network command", ["passed", "**failed**", "cut off"]),
];
const GIVEN_UP: &str = "given up";
const PASSED: usize = 0;
const FAILED: usize = 1;

fn check(i: usize) -> Check {
    Check(CHECKS[i].0.into())
}
/// Each check may run once. A review is given up, anything else is cut off.
fn result(i: usize, end: usize) -> Event {
    let attempt = Id::digest(&[i as u8]);
    let outcome = match end {
        PASSED => Outcome::Passed,
        FAILED => Outcome::Failed,
        _ if CHECKS[i].1[end] == GIVEN_UP => return Event::Unproved { check: check(i) },
        _ => Outcome::Inconclusive,
    };
    Event::Report { attempt, outcome }
}
fn orders(left: &[usize]) -> Vec<Vec<usize>> {
    if left.is_empty() {
        return vec![vec![]];
    }
    let mut all = vec![];
    for first in left {
        let rest: Vec<_> = left.iter().copied().filter(|i| i != first).collect();
        for mut order in orders(&rest) {
            order.insert(0, *first);
            all.push(order);
        }
    }
    all
}
fn judge(ends: [usize; 4], order: &[usize]) -> Judgement {
    let mut j = Judgement::new((0..4).map(|i| (check(i), 1))).unwrap();
    for i in 0..4 {
        j.apply(&Event::Begin {
            check: check(i),
            attempt: Id::digest(&[i as u8]),
        })
        .unwrap();
    }
    for i in order {
        assert_eq!(j.verdict(), None, "a verdict before {} ended", CHECKS[*i].0);
        j.apply(&result(*i, ends[*i])).unwrap();
    }
    j
}
fn list<'a>(checks: impl Iterator<Item = &'a Check>) -> String {
    let names: Vec<_> = checks.map(|c| c.0.as_str()).collect();
    if names.is_empty() {
        "none".into()
    } else {
        names.join(", ")
    }
}
fn table() -> String {
    let orders = orders(&[0, 1, 2, 3]);
    assert_eq!(orders.len(), 24);
    let mut rows = vec![];
    for n in 0..81 {
        let ends = [n / 27 % 3, n / 9 % 3, n / 3 % 3, n % 3];
        let j = judge(ends, &orders[0]);
        for order in &orders {
            assert_eq!(judge(ends, order), j, "{ends:?} depends on the order");
        }
        let cells: Vec<_> = (0..4).map(|i| CHECKS[i].1[ends[i]]).collect();
        let verdict = j.verdict().expect("every check has ended");
        let row = format!(
            "| {verdict:?} | {} | {} | {} |\n",
            cells.join(" | "),
            list(j.faults()),
            list(j.missing())
        );
        rows.push((verdict, row));
    }
    rows.sort_by_key(|(verdict, _)| *verdict);
    let count = |v: Verdict| rows.iter().filter(|(verdict, _)| *verdict == v).count();
    let mut text = format!(
        "# Every verdict\n\n\
        Generated from the rules in `src/verdict.rs` by `tests/verdict_table.rs`. Do not edit it by hand. \
        To write it again, run `WRITE_VERDICTS=1 cargo test --locked --test verdict_table`.\n\n\
        Four required checks stand for all others. Each one ends as passed, failed or missing, which gives 81 combinations. \
        Every row was reached in all 24 orders in which the four results can arrive. \
        Not shown: a check can also be missing and have a fault, for example a given-up review with a late High finding. \
        That is Blocked, and the report names it as both.\n\n\
        1. A known fault gives **Blocked**. Rows: {}.\n\
        2. Otherwise anything missing gives **Unverified**. Rows: {}.\n\
        3. Otherwise it is **Ready**. Rows: {}.\n\n| Verdict |",
        count(Verdict::Blocked),
        count(Verdict::Unverified),
        count(Verdict::Ready),
    );
    for (name, _) in CHECKS {
        text += &format!(" {name} |");
    }
    text += " Named as fault | Named as missing |\n|";
    text += &" --- |".repeat(7);
    text += "\n";
    text.extend(rows.into_iter().map(|(_, row)| row));
    text
}
#[test]
fn the_table_in_the_repository_is_what_the_rules_say() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/verdicts.md");
    let table = table();
    if std::env::var_os("WRITE_VERDICTS").is_some() {
        std::fs::write(path, &table).unwrap();
    }
    let kept = std::fs::read_to_string(path).unwrap_or_default();
    assert_eq!(difference(&kept, &table), None, "docs/verdicts.md is old");
}
/// The first line that differs, or that only one of the two has.
fn difference(kept: &str, table: &str) -> Option<usize> {
    let (kept, table): (Vec<_>, Vec<_>) = (kept.lines().collect(), table.lines().collect());
    (0..kept.len().max(table.len())).find(|n| kept.get(*n) != table.get(*n))
}
#[test]
fn a_planted_verdict_in_the_table_is_found() {
    let table = table();
    let planted = table.replacen("| Unverified |", "| Ready |", 1);
    let shorter = table.trim_end().rsplit_once('\n').unwrap().0;
    assert!(difference(&planted, &table).is_some());
    assert!(difference(shorter, &table).is_some());
}
