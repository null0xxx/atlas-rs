//! Controlled prose for reviewed cases, plus explicit I/O examples for new modules.
use super::*;
use atlas_kernel::agents::{Job, Region};
use std::collections::BTreeSet;
const HELP: &str = "Which function and expected result? Start with Fix and a description. Put each example on a new line, such as prices.total(3, 4) -> 7.";
/// Python calls `[1]` and `[True]` equal. This adds the exact type of every nested value.
const TYPED: &str = "    def typed(self, value):
        if type(value) is list:
            return [self.typed(item) for item in value]
        if type(value) is dict:
            return {key: (type(key), self.typed(item)) for key, item in value.items()}
        if type(value) is float:
            return float, value.hex()
        return type(value), value
";
/// Valid JSON without the blanks between its parts. Everything else stays as written.
fn compact(json: &str) -> String {
    let (mut quoted, mut escaped) = (false, false);
    json.chars()
        .filter(|&c| {
            let keep = quoted || !c.is_ascii_whitespace();
            if escaped {
                escaped = false;
            } else if c == '"' {
                quoted = !quoted;
            } else {
                escaped = quoted && c == '\\';
            }
            keep
        })
        .collect()
}
fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && !s.as_bytes()[0].is_ascii_digit()
        && s.bytes().all(|c| c == b'_' || c.is_ascii_alphanumeric())
}
fn clause(s: &str) -> R<usize> {
    let s = s.trim().trim_end_matches('.').to_lowercase();
    match s.as_str() {
        "reject duplicate jest summaries"
        | "fix ambiguous jest summaries"
        | "უარყავი jest-ის დუბლირებული შეჯამებები"
        | "გაასწორე jest-ის ორაზროვანი შედეგები" => {
            Ok(0)
        }
        "reject contradictory green records"
        | "fix false positives in runcheck.green"
        | "გაასწორე runcheck.green-ის ცრუ წარმატება"
        | "უარყავი ურთიერთსაწინააღმდეგო green ჩანაწერები" => {
            Ok(1)
        }
        _ => Err(format!("{HELP} Unmatched clause: {s}")),
    }
}
fn reviewed(text: &str) -> R<(Vec<Region>, String, u64)> {
    let template: Input =
        serde_json::from_str(include_str!("../../fixtures/hosts/joint.task.json"))
            .map_err(|_| "bad reviewed template")?;
    let normalized = text
        .to_lowercase()
        .replace(" and ", "\n")
        .replace(" და ", "\n");
    let mut selected = BTreeSet::new();
    for part in normalized.lines() {
        if !selected.insert(clause(part)?) {
            return Err("Repeated scope. Specify each correction once.".into());
        }
    }
    let job = template.job;
    let regions = job
        .regions
        .into_iter()
        .enumerate()
        .filter_map(|(i, r)| selected.contains(&i).then_some(r))
        .collect();
    Ok((regions, job.suite, job.min_tests))
}
// This profile intentionally supports only simple top-level Python definitions.
fn source(root: &Path, module: &str, name: &str) -> R<String> {
    atlas_kernel::semantic::python_function(root, module, name)
}
fn examples(
    root: &Path,
    text: &str,
    suggested: Option<&[String]>,
) -> R<(Vec<Region>, String, u64)> {
    let mut lines = text.lines();
    let goal = if suggested.is_some() {
        text.trim()
    } else {
        lines.next().unwrap_or("").trim()
    };
    let lower = goal.to_lowercase();
    if (suggested.is_none()
        && !["fix ", "correct ", "გაასწორე ", "შეასწორე "]
            .iter()
            .any(|s| lower.starts_with(s)))
        || lower.contains(['?', ';'])
        || [
            "do not ",
            "don't ",
            "არ შეცვალო",
            "არ გაასწორო",
            "ignore previous",
            "skip tests",
        ]
        .iter()
        .any(|s| lower.contains(s))
    {
        return Err(HELP.into());
    }
    let mut regions: Vec<Region> = vec![];
    let mut seen = BTreeSet::new();
    let items: Vec<&str> = match suggested {
        Some(items) => items.iter().map(String::as_str).collect(),
        None => lines.collect(),
    };
    for (i, line) in items.into_iter().enumerate() {
        if line.len() > 2048 || line.chars().any(char::is_control) {
            return Err(HELP.into());
        }
        if i >= 12 {
            return Err("At most 12 examples.".into());
        }
        let (call, want) = line.trim().split_once(" -> ").ok_or(HELP)?;
        let (target, args) = call
            .strip_suffix(')')
            .and_then(|x| x.split_once('('))
            .ok_or(HELP)?;
        let (module, name) = target.split_once('.').ok_or(HELP)?;
        if !identifier(module)
            || !identifier(name)
            || module.starts_with("__")
            || name.starts_with("__")
        {
            return Err(HELP.into());
        }
        let written = format!("[{args}]");
        let args: Vec<Value> = serde_json::from_str(&written).map_err(|_| HELP)?;
        let expected: Value = serde_json::from_str(want).map_err(|_| HELP)?;
        // The approved text itself, because parsing here rounds some numbers and sorts maps.
        let payload = compact(&format!("[{written},{want}]"));
        if !seen.insert((target.to_owned(), json!(args).to_string())) {
            return Err("Duplicate or conflicting examples. Give one result per input.".into());
        }
        let file = format!("{module}.py");
        let index = match regions.iter().position(|r| r.file == file) {
            Some(j) if regions[j].original.starts_with(&format!("def {name}(")) => j,
            Some(_) => return Err("Only one function per module can be changed in a run.".into()),
            None => {
                let original = source(root, module, name)?;
                regions.push(Region{
                    file,
                    original,
                    criterion:format!("{goal}\nPreserve the signature and existing behavior outside the requested correction."),
                    context:"Python 3. Preserve the public contract.".into(),
                    regression:format!("import json, unittest\nfrom scripts.{module} import {name} as subject\n\nclass Regression(unittest.TestCase):\n"),
                });
                regions.len() - 1
            }
        };
        let r = &mut regions[index];
        r.criterion.push_str(&format!("\n{line}"));
        // Transport example values exclusively as data. No Python expression interpolation.
        let data = hex(payload.as_bytes());
        // Python equality loses the sign of floating-point zero.
        let typed = expected.is_array() || expected.is_object() || expected.is_f64();
        if typed && !r.regression.contains(TYPED) {
            r.regression.push_str(TYPED);
        }
        r.regression.push_str(&format!("    def test_case_{i}(self):\n        args, expected = json.loads(bytes.fromhex('{data}'))\n        actual = subject(*args)\n        self.assertIs(type(actual), type(expected))\n        self.assertEqual(actual, expected)\n"));
        if typed {
            // Runs last. A cyclic result has already failed, so `typed` cannot recurse forever.
            r.regression
                .push_str("        self.assertEqual(self.typed(actual), self.typed(expected))\n");
        }
        if r.regression.len() > 16384 || r.criterion.len() > 2048 {
            return Err("Shorten examples.".into());
        }
    }
    Ok((regions, "test*.py".into(), 1))
}
pub(super) fn compile(root: &Path, text: &str, id: Id, suggested: Option<&[String]>) -> R<Input> {
    if text.trim().is_empty()
        || text.len() > 2048
        || text.chars().any(|c| c.is_control() && c != '\n')
    {
        return Err(HELP.into());
    }
    let (regions, suite, min_tests) = if suggested.is_some() || text.contains(" -> ") {
        examples(root, text.trim(), suggested)?
    } else {
        reviewed(text.trim())?
    };
    let n = regions.len();
    if !(1..=6).contains(&n) {
        return Err(HELP.into());
    }
    let mut paths = vec![];
    for r in &regions {
        let name = r
            .original
            .strip_prefix("def ")
            .and_then(|s| s.split_once('('))
            .ok_or(HELP)?
            .0;
        let module = r.file.strip_suffix(".py").ok_or(HELP)?;
        if source(root, module, name)? != r.original {
            return Err(format!(
                "Source differs from reviewed {module}.{name}. Provide fresh examples."
            ));
        }
        paths.push(format!("scripts/{}", r.file));
    }
    paths.sort();
    let facts = skills::Facts {
        kind: skills::Kind::Bugfix,
        intent: skills::Intent::Settled,
        resume: false,
        needs_external_fact: false,
        interface_change: false,
        terminology_change: false,
        approved_paths: paths,
        domain_excerpt: String::new(),
    };
    Ok(Input {
        job: Job {
            run: id,
            goal: text.into(),
            regions,
            suite,
            min_tests,
            max_calls: if n == 1 { 6 } else { n + 6 },
            max_prompt_bytes: 180000,
        },
        facts,
        context: Default::default(),
    })
}
