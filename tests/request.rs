//! The request reader is pure: it turns request text into examples, facts, faults,
//! fields, prose and questions without a model, filesystem or process.
//! Each test names what a pass shows and which planted fault it refuses.

use atlas_kernel::request::{
    CallResult, ExampleBody, Kind, Limits, MAX_MEM_LIMIT_MB, MAX_TIMEOUT_S, MIN_MAX_CALLS,
    MIN_MEM_LIMIT_MB, MIN_TIMEOUT_S, Question, Reading, RunResult, Step, read,
};
use serde_json::{Value, json};

fn one_question(reading: &Reading) -> &Question {
    assert_eq!(reading.questions.len(), 1, "{:?}", reading.questions);
    &reading.questions[0]
}

/// Pass shows: call, run, request and existing-tests forms are read with their line,
/// kind, optional name and parsed body, including returns/raises, prints/exits and
/// answers, for both changed and unchanged examples.
/// Planted fault: swapping Changed/Unchanged, dropping the name, or failing to parse
/// any of the E1 body forms.
#[test]
fn every_e1_example_form_and_kind_is_read() {
    let text = "\
example: run cargo test with input null => prints [1, 2]
example named_run: run cargo test --lib with input {\"a\": 1} => exits 0
example unchanged: request GET /health with {\"x\": 1} => answers 200 {\"ok\": true}
example unchanged total: call total::sum with (1, 2) => returns 3
example parse: call parse::read with \"x\" => raises ParseError
example unchanged: tests [\"tests/a.rs::one\", \"tests/b.rs::two::[\\\"x\\\", \\\"y\\\"]\"]
";
    let reading = read(text);
    assert!(reading.questions.is_empty(), "{:?}", reading.questions);
    assert_eq!(reading.examples.len(), 6);

    let first = &reading.examples[0];
    assert_eq!(first.line, 1);
    assert_eq!(first.kind, Kind::Changed);
    assert_eq!(first.name, None);
    assert_eq!(first.test, None);
    match &first.body {
        ExampleBody::Run {
            command,
            input,
            result,
            then,
        } => {
            assert_eq!(command, "cargo test");
            assert_eq!(input, &Value::Null);
            assert_eq!(result, &RunResult::Prints(json!([1, 2])));
            assert!(then.is_empty());
        }
        other => panic!("expected run, got {other:?}"),
    }

    let second = &reading.examples[1];
    assert_eq!(second.line, 2);
    assert_eq!(second.kind, Kind::Changed);
    assert_eq!(second.name.as_deref(), Some("named_run"));
    match &second.body {
        ExampleBody::Run {
            command,
            input,
            result,
            ..
        } => {
            assert_eq!(command, "cargo test --lib");
            assert_eq!(input, &json!({"a": 1}));
            assert_eq!(result, &RunResult::Exits(0));
        }
        other => panic!("expected run, got {other:?}"),
    }

    let third = &reading.examples[2];
    assert_eq!(third.line, 3);
    assert_eq!(third.kind, Kind::Unchanged);
    assert_eq!(third.name, None);
    match &third.body {
        ExampleBody::Request {
            method,
            path,
            values,
            status,
            result,
            then,
        } => {
            assert_eq!(method, "GET");
            assert_eq!(path, "/health");
            assert_eq!(values, &json!({"x": 1}));
            assert_eq!(*status, 200);
            assert_eq!(result, &json!({"ok": true}));
            assert!(then.is_empty());
        }
        other => panic!("expected request, got {other:?}"),
    }

    let fourth = &reading.examples[3];
    assert_eq!(fourth.line, 4);
    assert_eq!(fourth.kind, Kind::Unchanged);
    assert_eq!(fourth.name.as_deref(), Some("total"));
    match &fourth.body {
        ExampleBody::Call {
            entry,
            values,
            result,
        } => {
            assert_eq!(entry, "total::sum");
            assert_eq!(values, "(1, 2)");
            assert_eq!(result, &CallResult::Returns("3".to_string()));
        }
        other => panic!("expected call, got {other:?}"),
    }

    let fifth = &reading.examples[4];
    assert_eq!(fifth.kind, Kind::Changed);
    assert_eq!(fifth.name.as_deref(), Some("parse"));
    match &fifth.body {
        ExampleBody::Call { result, .. } => {
            assert_eq!(result, &CallResult::Raises("ParseError".to_string()));
        }
        other => panic!("expected call, got {other:?}"),
    }

    let sixth = &reading.examples[5];
    assert_eq!(sixth.kind, Kind::Unchanged);
    assert_eq!(sixth.name, None);
    match &sixth.body {
        ExampleBody::ExistingTests { tests } => {
            assert_eq!(tests.len(), 2);
            assert_eq!(tests[0].file, "tests/a.rs");
            assert_eq!(tests[0].name, "one");
            assert!(tests[0].parameters.is_empty());
            assert_eq!(tests[1].file, "tests/b.rs");
            assert_eq!(tests[1].name, "two");
            assert_eq!(tests[1].parameters, vec!["x".to_string(), "y".to_string()]);
        }
        other => panic!("expected existing tests, got {other:?}"),
    }
}

/// Pass shows: `then:` steps attach in order to the nearest preceding run or request
/// example even across blank lines, covering run, request, restart and read.
/// Planted fault: dropping a step, reordering them, or refusing a blank line between
/// an example and its `then:`.
#[test]
fn then_steps_attach_to_run_or_request_in_order() {
    let text = "\
example: run cargo test with input null => prints \"ok\"

  then: run cargo test --release with input 1 => exits 1
  then: restart
  then: read target/out.txt => contains \"done\\n\"
  then: request POST /reload with {\"force\": true} => answers 204 null
example unchanged: request GET /a with 1 => answers 200 2
then: request GET /b with 2 => answers 201 3
then: restart
";
    let reading = read(text);
    assert!(reading.questions.is_empty(), "{:?}", reading.questions);
    assert_eq!(reading.examples.len(), 2);

    match &reading.examples[0].body {
        ExampleBody::Run { then, .. } => {
            assert_eq!(
                then,
                &vec![
                    Step::Run {
                        command: "cargo test --release".to_string(),
                        input: json!(1),
                        result: RunResult::Exits(1),
                    },
                    Step::Restart,
                    Step::Read {
                        path: "target/out.txt".to_string(),
                        contains: "done\n".to_string(),
                    },
                    Step::Request {
                        method: "POST".to_string(),
                        path: "/reload".to_string(),
                        values: json!({"force": true}),
                        status: 204,
                        result: Value::Null,
                    },
                ]
            );
        }
        other => panic!("expected run with steps, got {other:?}"),
    }

    match &reading.examples[1].body {
        ExampleBody::Request { then, .. } => {
            assert_eq!(
                then,
                &vec![
                    Step::Request {
                        method: "GET".to_string(),
                        path: "/b".to_string(),
                        values: json!(2),
                        status: 201,
                        result: json!(3),
                    },
                    Step::Restart,
                ]
            );
        }
        other => panic!("expected request with steps, got {other:?}"),
    }
}

/// Pass shows: `then:` with no preceding run/request, or after a call, existing tests
/// or prose, or with a malformed step, becomes a question instead of attaching.
/// Planted fault: attaching `then:` to a call example or silently ignoring a bad step.
#[test]
fn misplaced_or_malformed_then_is_a_question() {
    let cases: Vec<(&str, &str)> = vec![
        ("then: restart", "preceding run or request"),
        (
            "example f: call f with 1 => returns 2\nthen: restart",
            "preceding run or request",
        ),
        (
            "example unchanged: tests [\"a::b\"]\nthen: restart",
            "preceding run or request",
        ),
        (
            "example: run cargo test with input null => prints 1\nprose line\nthen: restart",
            "preceding run or request",
        ),
        (
            "example: run cargo test with input null => prints 1\nthen: restart now",
            "then step",
        ),
        (
            "example: run cargo test with input null => prints 1\nthen: read x => contains 5",
            "JSON string",
        ),
    ];
    for (text, needle) in cases {
        let reading = read(text);
        assert_eq!(reading.questions.len(), 1, "input: {text:?}");
        assert!(
            reading.questions[0].missing.contains(needle),
            "missing {:?} should mention {needle:?}",
            reading.questions[0].missing
        );
        assert_eq!(reading.questions[0].text, text.lines().last().unwrap());
        if let Some(example) = reading.examples.first() {
            match &example.body {
                ExampleBody::Run { then, .. } => assert!(then.is_empty(), "input: {text:?}"),
                ExampleBody::Request { then, .. } => assert!(then.is_empty(), "input: {text:?}"),
                _ => {}
            }
        }
    }
}

/// Pass shows: an `example test` fence ties by name to checked changed and unchanged
/// call examples, keeps inner lines verbatim with multibyte text, and a call without
/// a test stays valid with test None.
/// Planted fault: not attaching by name, trimming fence text, or rejecting a call
/// without test text.
#[test]
fn example_tests_tie_by_name_and_calls_without_tests_stay_valid() {
    let ok_text = "\
example add: call add::add with (1, 2) => returns 3
example test add: \"src/add.rs\" \"adds two numbers\"
````
fn adds_two_numbers() {
    assert_eq!(add::add(1, 2), 3); // \u{00e9}\u{4e16}\u{754c}
    let ```inner = 1;
}
````
example unchanged keep: call keep::keep with () => returns ()
example test keep: \"src/keep.rs\" \"keeps \u{00b1}\"
```
assert!(true);
```
example plain: call plain::plain with () => returns ()
";
    let reading = read(ok_text);
    assert!(reading.questions.is_empty(), "{:?}", reading.questions);
    assert_eq!(reading.examples.len(), 3);
    let add_test = reading.examples[0]
        .test
        .as_ref()
        .expect("add test attached");
    assert_eq!(add_test.line, 2);
    assert_eq!(add_test.file, "src/add.rs");
    assert_eq!(add_test.test, "adds two numbers");
    assert_eq!(
        add_test.text,
        "fn adds_two_numbers() {\n    assert_eq!(add::add(1, 2), 3); // \u{00e9}\u{4e16}\u{754c}\n    let ```inner = 1;\n}"
    );
    let keep_test = reading.examples[1]
        .test
        .as_ref()
        .expect("keep test attached");
    assert_eq!(keep_test.line, 10);
    assert_eq!(keep_test.file, "src/keep.rs");
    assert_eq!(keep_test.test, "keeps \u{00b1}");
    assert_eq!(keep_test.text, "assert!(true);");
    assert_eq!(reading.examples[2].test, None);
    assert_eq!(reading.examples[0].kind, Kind::Changed);
    assert_eq!(reading.examples[1].kind, Kind::Unchanged);
}

/// Pass shows: fence failures (missing opening, short opening below three backticks,
/// missing closing, too-long backtick run, empty text, malformed header) become
/// questions and never attach a test; a short fence consumes through its closing
/// fence, and fence contents are never parsed as request directives.
/// Planted fault: skipping fence validation, parsing inner lines as facts, faults,
/// examples or prose, resuming the outer scan inside a short fence, or attaching a
/// test whose fence is broken.
#[test]
fn fence_errors_are_questions_and_inner_lines_are_data() {
    let cases: Vec<(&str, &str)> = vec![
        (
            "example add: call add with 1 => returns 2\nexample test add: \"a.rs\" \"t\"\nnot a fence\n",
            "opening fence",
        ),
        (
            "example add: call add with 1 => returns 2\nexample test add: \"a.rs\" \"t\"\n``\nfact: a does not import b\nfault: src/a.rs: \"old\" => \"new\"\nexample: run cargo test with input null => prints 1\n``\n",
            "opening fence",
        ),
        (
            "example add: call add with 1 => returns 2\nexample test add: \"a.rs\" \"t\"\n```\nfact: a does not import b\n",
            "closing fence",
        ),
        (
            "example add: call add with 1 => returns 2\nexample test add: \"a.rs\" \"t\"\n```\ncode\n````\n",
            "closing fence",
        ),
        (
            "example add: call add with 1 => returns 2\nexample test add: \"a.rs\" \"t\"\n```\ncode ```` inside\n```\n",
            "backtick run",
        ),
        (
            "example add: call add with 1 => returns 2\nexample test add: \"a.rs\" \"t\"\n```\n\n   \n```\n",
            "non-empty",
        ),
        (
            "example add: call add with 1 => returns 2\nexample test add: \"a.rs\"\n```\nfact: a does not import b\nexample: run cargo test with input null => prints 1\nfault: src/a.rs: \"old\" => \"new\"\n```\n",
            "example test header",
        ),
        (
            "example add: call add with 1 => returns 2\nexample test add: a.rs \"t\"\n```\nfact: a does not import b\nexample: run cargo test with input null => prints 1\nfault: src/a.rs: \"old\" => \"new\"\n```\n",
            "example test header",
        ),
    ];
    for (text, needle) in cases {
        let reading = read(text);
        let q = one_question(&reading);
        assert!(
            q.missing.contains(needle),
            "missing {:?} should mention {needle:?}",
            q.missing
        );
        assert_eq!(reading.examples.len(), 1, "input: {text:?}");
        assert_eq!(reading.examples[0].test, None, "input: {text:?}");
        assert!(
            reading.facts.is_empty(),
            "fence content leaked into facts: {text:?}"
        );
        assert!(
            reading.faults.is_empty(),
            "fence content leaked into faults: {text:?}"
        );
        assert_eq!(
            reading.examples.len(),
            1,
            "fence content leaked into examples: {text:?}"
        );
        assert!(
            reading.prose.iter().all(|line| line.text == "not a fence"),
            "fence content leaked into prose: {text:?}"
        );
    }
}

/// Pass shows: opening fences may be tagged (```rust), may follow blank/whitespace
/// lines after a header, and may be short (one or two backticks); a tagged or
/// blank-separated valid fence parses normally, a short fence is an opening-fence
/// question, and rejected headers or short fences consume through the matching closing
/// fence so directive-looking inner lines never leak.
/// Planted fault: requiring the opening fence on the immediately next line, rejecting
/// info strings, resuming scanning inside a short or blank-separated fence, or leaking
/// `fact:`, `fault:` or `example:` lines from fence data.
#[test]
fn fence_openings_with_tags_blanks_and_short_runs_never_leak() {
    let inner = "fact: a does not import b\nfault: src/a.rs: \"old\" => \"new\"\nexample: run cargo test with input null => prints 1";

    let tagged = format!(
        "example add: call add with 1 => returns 2\nexample test add: \"src/add.rs\" \"adds\"\n```rust\n{inner}\n```\n"
    );
    let reading = read(&tagged);
    assert!(reading.questions.is_empty(), "{:?}", reading.questions);
    assert_eq!(reading.examples.len(), 1);
    let test = reading.examples[0]
        .test
        .as_ref()
        .expect("tagged fence test");
    assert_eq!(test.file, "src/add.rs");
    assert_eq!(test.test, "adds");
    assert_eq!(test.text, inner);
    assert!(reading.facts.is_empty());
    assert!(reading.faults.is_empty());
    assert!(reading.prose.is_empty());

    let blank = format!(
        "example add: call add with 1 => returns 2\nexample test add: \"src/add.rs\" \"adds\"\n\n   \n```\n{inner}\n```\n"
    );
    let reading = read(&blank);
    assert!(reading.questions.is_empty(), "{:?}", reading.questions);
    assert_eq!(reading.examples.len(), 1);
    let test = reading.examples[0]
        .test
        .as_ref()
        .expect("blank-line fence test");
    assert_eq!(test.text, inner);
    assert_eq!(test.line, 2);
    assert!(reading.facts.is_empty());
    assert!(reading.faults.is_empty());
    assert!(reading.prose.is_empty());

    let short = format!(
        "example add: call add with 1 => returns 2\nexample test add: \"src/add.rs\" \"adds\"\n``\n{inner}\n``\n"
    );
    let reading = read(&short);
    let q = one_question(&reading);
    assert_eq!(q.line, 2);
    assert!(
        q.missing.contains("opening fence") && q.missing.contains("at least three backticks"),
        "{:?}",
        q.missing
    );
    assert_eq!(reading.examples.len(), 1);
    assert!(reading.examples[0].test.is_none());
    assert!(reading.facts.is_empty());
    assert!(reading.faults.is_empty());
    assert!(reading.prose.is_empty());

    let malformed = format!("example test add: \"src/add.rs\"\n\n   \n```\n{inner}\n```\n");
    let reading = read(&malformed);
    let q = one_question(&reading);
    assert_eq!(q.line, 1);
    assert!(q.missing.contains("example test header"), "{:?}", q.missing);
    assert!(reading.examples.is_empty());
    assert!(reading.facts.is_empty());
    assert!(reading.faults.is_empty());
    assert!(reading.prose.is_empty());

    let malformed_short = format!("example test add: \"src/add.rs\"\n\n``\n{inner}\n``\n");
    let reading = read(&malformed_short);
    let q = one_question(&reading);
    assert_eq!(q.line, 1);
    assert!(q.missing.contains("example test header"), "{:?}", q.missing);
    assert!(reading.examples.is_empty());
    assert!(reading.facts.is_empty());
    assert!(reading.faults.is_empty());
    assert!(reading.prose.is_empty());
}

/// Pass shows: when an example-test header or an example header is rejected before a
/// fenced block, the whole fence is consumed as data, even when unclosed, so directives
/// inside it never become facts, faults, examples, questions or prose.
/// Planted fault: resuming the outer scan inside the fence after a malformed or reserved
/// header and leaking its directive-looking lines.
#[test]
fn malformed_or_reserved_header_fences_never_leak_directives() {
    let cases: Vec<(&str, &str)> = vec![
        (
            "example test add: \"a.rs\"\n```\nfact: a does not import b\nexample: run cargo test with input null => prints 1\nfault: src/a.rs: \"old\" => \"new\"\n```\n",
            "example test header",
        ),
        (
            "example test: call add with 1 => returns 2\n```\nfact: a does not import b\nexample: run cargo test with input null => prints 1\nfault: src/a.rs: \"old\" => \"new\"\n```\n",
            "reserved",
        ),
        (
            "example bad name: call add with 1 => returns 2\n```\nfact: a does not import b\nexample: run cargo test with input null => prints 1\nfault: src/a.rs: \"old\" => \"new\"\n```\n",
            "example",
        ),
        (
            "example add: call add with 1 => returns 2\nexample test: call add with 1 => returns 2\n```\nfact: a does not import b\nexample: run cargo test with input null => prints 1\nfault: src/a.rs: \"old\" => \"new\"\n```\n",
            "reserved",
        ),
        (
            "example test: call add with 1 => returns 2\n```\nfact: a does not import b\nexample: run cargo test with input null => prints 1\nfault: src/a.rs: \"old\" => \"new\"\n",
            "reserved",
        ),
    ];
    for (text, needle) in cases {
        let reading = read(text);
        let q = one_question(&reading);
        assert!(q.line == 1 || q.line == 2, "input: {text:?}");
        assert!(
            q.missing.contains(needle),
            "missing {:?} should mention {needle:?}",
            q.missing
        );
        assert!(
            reading.facts.is_empty(),
            "fence content leaked into facts: {text:?}"
        );
        assert!(
            reading.faults.is_empty(),
            "fence content leaked into faults: {text:?}"
        );
        assert!(
            reading.prose.is_empty(),
            "fence content leaked into prose: {text:?}"
        );
        let first = text.lines().next().unwrap_or("");
        if first.starts_with("example add: call") {
            assert_eq!(reading.examples.len(), 1, "input: {text:?}");
        } else {
            assert!(
                reading.examples.is_empty(),
                "fence content leaked into examples: {text:?}"
            );
        }
    }
}

/// Pass shows: an `example test` with no matching call example (including a run,
/// request or existing-tests name) and a second test for one name are questions and
/// are not attached; a fence line containing a directive is ordinary text.
/// Planted fault: attaching by unknown name, overwriting the first test, or treating
/// `fact:` inside a fence as a fact.
#[test]
fn orphan_and_duplicate_example_tests_are_questions() {
    let text = "\
example: run cargo test with input null => prints 1
example test named_run: \"a.rs\" \"t\"
```
x
```
example test ghost: \"a.rs\" \"ghost\"
```
x
```
example add: call add with 1 => returns 2
example test add: \"a.rs\" \"first\"
```
first text
```
example test add: \"a.rs\" \"second\"
```
second text
```
";
    let reading = read(text);
    assert_eq!(reading.questions.len(), 3, "{:?}", reading.questions);
    let lines: Vec<usize> = reading.questions.iter().map(|q| q.line).collect();
    assert_eq!(lines, vec![2, 6, 15]);
    assert!(reading.questions[0].missing.contains("call example"));
    assert!(reading.questions[1].missing.contains("call example"));
    assert!(
        reading.questions[2]
            .missing
            .contains("only one example test")
    );
    assert_eq!(reading.examples.len(), 2);
    assert!(reading.examples[0].test.is_none());
    let attached = reading.examples[1].test.as_ref().unwrap();
    assert_eq!(attached.test, "first");
    assert_eq!(attached.text, "first text");
    assert!(reading.facts.is_empty());
}

/// Pass shows: questions are returned in source line order even when an orphan
/// example-test header on an earlier line is resolved after a later malformed body.
/// Planted fault: appending resolved example-test questions after parse-time
/// questions instead of sorting stably by line.
#[test]
fn questions_are_returned_in_source_line_order() {
    let text = "\
example test ghost: \"a.rs\" \"ghost\"
```
x
```
example bad: run cargo test with input null => yells 1
";
    let reading = read(text);
    assert_eq!(reading.questions.len(), 2, "{:?}", reading.questions);
    let lines: Vec<usize> = reading.questions.iter().map(|q| q.line).collect();
    assert_eq!(lines, vec![1, 5]);
    assert!(
        reading.questions[0].missing.contains("call example"),
        "{:?}",
        reading.questions[0].missing
    );
    assert!(
        reading.questions[1].missing.contains("prints or exits"),
        "{:?}",
        reading.questions[1].missing
    );
    assert!(reading.examples.is_empty());
    assert!(reading.prose.is_empty());
}

/// Pass shows: `fact:` reads two whitespace-free modules around the exact words and
/// keeps verified false; `fault:` splits file at the first `: ` and reads old/new as
/// JSON strings even with escaped quotes and `=>` inside them.
/// Planted fault: marking a fact verified, splitting a fault at an inner `=>`, or
/// mishandling escaped quotes.
#[test]
fn facts_and_faults_are_read_and_malformed_ones_are_questions() {
    let text = "\
fact: src/request.rs does not import src/main.rs
fault: src/a.rs: \"old \\\"=>\\\" text\" => \"new => text\"
fact: src/x.rs does not import src/y.rs
";
    let reading = read(text);
    assert!(reading.questions.is_empty(), "{:?}", reading.questions);
    assert_eq!(reading.facts.len(), 2);
    assert_eq!(reading.facts[0].line, 1);
    assert_eq!(reading.facts[0].module, "src/request.rs");
    assert_eq!(reading.facts[0].imported, "src/main.rs");
    assert!(!reading.facts[0].verified);
    assert_eq!(reading.faults.len(), 1);
    assert_eq!(reading.faults[0].line, 2);
    assert_eq!(reading.faults[0].file, "src/a.rs");
    assert_eq!(reading.faults[0].old, "old \"=>\" text");
    assert_eq!(reading.faults[0].new, "new => text");

    let bad_facts = vec![
        "fact: just one module",
        "fact: a b does not import c",
        "fact: a does not import b c",
        "fact: a does not import",
    ];
    for line in bad_facts {
        let reading = read(line);
        let q = one_question(&reading);
        assert_eq!(q.line, 1);
        assert_eq!(q.text, line);
        assert!(reading.facts.is_empty());
        assert!(
            q.missing.contains("does not import") || q.missing.contains("module"),
            "{:?}",
            q.missing
        );
    }

    let bad_faults = vec![
        "fault: src/a.rs \"old\" => \"new\"",
        "fault: src/a.rs: 5 => \"new\"",
        "fault: src/a.rs: \"old\" => 5",
        "fault: src/a.rs: \"old\" \"new\"",
        "fault: src/a.rs: \"old\" => \"new\" junk",
        "fault: src/a.rs: \"unterminated => \"new\"",
        "fault: : \"old\" => \"new\"",
    ];
    for line in bad_faults {
        let reading = read(line);
        let q = one_question(&reading);
        assert_eq!(q.line, 1);
        assert_eq!(q.text, line);
        assert!(reading.faults.is_empty());
        assert!(q.missing.contains("fault"), "{:?}", q.missing);
    }
}

/// Pass shows: verify_cmd, success, scope and limits are parsed into Fields, with
/// repeated success criteria appended and limits boundary values accepted.
/// Planted fault: dropping an argv value, treating success as a single field, or
/// rejecting the allowed limit boundaries.
#[test]
fn fields_and_limit_boundaries_are_read() {
    let text = "\
verify_cmd: [\"cargo\", \"test\", \"--locked\"]
success: tests pass
success: the response keeps the same bytes
scope: [\"src\", \"tests/request.rs\"]
limits: {\"mem_limit_mb\": 256, \"timeout_s\": 3600, \"max_calls\": 4}
";
    let reading = read(text);
    assert!(reading.questions.is_empty(), "{:?}", reading.questions);
    let fields = &reading.fields;
    assert_eq!(
        fields.verify_cmd,
        Some(vec![
            "cargo".to_string(),
            "test".to_string(),
            "--locked".to_string()
        ])
    );
    assert_eq!(fields.success.len(), 2);
    assert_eq!(fields.success[0].line, 2);
    assert_eq!(fields.success[0].text, "tests pass");
    assert_eq!(fields.success[1].line, 3);
    assert_eq!(fields.success[1].text, "the response keeps the same bytes");
    assert_eq!(
        fields.scope,
        Some(vec!["src".to_string(), "tests/request.rs".to_string()])
    );
    assert_eq!(
        fields.limits,
        Some(Limits {
            mem_limit_mb: Some(256),
            timeout_s: Some(3600),
            max_calls: Some(4),
        })
    );

    let reading = read(
        "verify_cmd: [\"true\"]\nscope: [\"a/b\"]\nlimits: {\"mem_limit_mb\": 8192, \"timeout_s\": 60}\n",
    );
    assert!(reading.questions.is_empty(), "{:?}", reading.questions);
    assert_eq!(
        reading.fields.limits,
        Some(Limits {
            mem_limit_mb: Some(8192),
            timeout_s: Some(60),
            max_calls: None,
        })
    );

    // The exported policy constants are the same bounds the reader accepts.
    let at_min = read(&format!(
        "limits: {{\"mem_limit_mb\": {MIN_MEM_LIMIT_MB}, \"timeout_s\": {MIN_TIMEOUT_S}, \"max_calls\": {MIN_MAX_CALLS}}}\n"
    ));
    assert!(at_min.questions.is_empty(), "{:?}", at_min.questions);
    assert_eq!(
        at_min.fields.limits,
        Some(Limits {
            mem_limit_mb: Some(MIN_MEM_LIMIT_MB),
            timeout_s: Some(MIN_TIMEOUT_S),
            max_calls: Some(MIN_MAX_CALLS),
        })
    );
    let at_max = read(&format!(
        "limits: {{\"mem_limit_mb\": {MAX_MEM_LIMIT_MB}, \"timeout_s\": {MAX_TIMEOUT_S}}}\n"
    ));
    assert!(at_max.questions.is_empty(), "{:?}", at_max.questions);
    assert_eq!(
        at_max.fields.limits,
        Some(Limits {
            mem_limit_mb: Some(MAX_MEM_LIMIT_MB),
            timeout_s: Some(MAX_TIMEOUT_S),
            max_calls: None,
        })
    );
}

/// Pass shows: out-of-range, mistyped, float, negative, unknown-key and empty
/// limits become questions and leave limits unset.
/// Planted fault: clamping an out-of-range limit, accepting a float/negative, or
/// accepting an unknown key.
#[test]
fn invalid_limits_are_questions() {
    let bad = vec![
        "{\"mem_limit_mb\": 255}",
        "{\"mem_limit_mb\": 8193}",
        "{\"timeout_s\": 59}",
        "{\"timeout_s\": 3601}",
        "{\"max_calls\": 3}",
        "{\"mem_limit_mb\": 512.0}",
        "{\"mem_limit_mb\": -1}",
        "{\"timeout_s\": \"60\"}",
        "{\"max_calls\": true}",
        "{\"bogus\": 1}",
        "{}",
        "[]",
        "null",
        "{not json}",
    ];
    for body in bad {
        let line = format!("limits: {body}");
        let reading = read(&line);
        let q = one_question(&reading);
        assert_eq!(q.line, 1);
        assert_eq!(q.text, line);
        assert!(reading.fields.limits.is_none(), "body: {body}");
        assert!(
            q.missing.contains("limits")
                || q.missing.contains("JSON")
                || q.missing.contains("limit"),
            "{:?}",
            q.missing
        );
    }

    let derived_bad = [
        format!("{{\"mem_limit_mb\": {}}}", MIN_MEM_LIMIT_MB - 1),
        format!("{{\"mem_limit_mb\": {}}}", MAX_MEM_LIMIT_MB + 1),
        format!("{{\"timeout_s\": {}}}", MIN_TIMEOUT_S - 1),
        format!("{{\"timeout_s\": {}}}", MAX_TIMEOUT_S + 1),
        format!("{{\"max_calls\": {}}}", MIN_MAX_CALLS - 1),
    ];
    for body in derived_bad {
        let line = format!("limits: {body}");
        let reading = read(&line);
        let q = one_question(&reading);
        assert_eq!(q.line, 1);
        assert_eq!(q.text, line);
        assert!(reading.fields.limits.is_none(), "body: {body}");
        assert!(
            q.missing.contains("limits") || q.missing.contains("limit"),
            "{:?}",
            q.missing
        );
    }
}

/// Pass shows: duplicate JSON keys in `limits:` are rejected as questions in any key
/// order with limits left unset, while single-key and multi-key limits still parse.
/// Planted fault: letting serde_json keep the last duplicate value and accepting the
/// object.
#[test]
fn duplicate_limits_keys_are_questions_in_any_order() {
    for body in [
        "{\"max_calls\": 3, \"max_calls\": 5}",
        "{\"max_calls\": 5, \"max_calls\": 3}",
        "{\"timeout_s\": 120, \"max_calls\": 5, \"timeout_s\": 60}",
    ] {
        let line = format!("limits: {body}");
        let reading = read(&line);
        let q = one_question(&reading);
        assert_eq!(q.line, 1);
        assert_eq!(q.text, line);
        assert!(reading.fields.limits.is_none(), "body: {body}");
        assert!(
            q.missing.contains("limits") && q.missing.contains("duplicate"),
            "{:?}",
            q.missing
        );
    }
}

/// Pass shows: malformed verify_cmd, scope (absolute or `..`), success, tests array
/// and duplicate single-value fields become questions; a duplicate later value is
/// ignored and the first parsed value stays, if any.
/// Planted fault: accepting `../x` or an absolute scope path, replacing the first
/// field on a duplicate, wording a duplicate as keeping a first value that was
/// invalid, or setting a field after invalid JSON.
#[test]
fn invalid_and_duplicate_fields_are_questions() {
    let bad_verify = vec![
        "\"cargo test\"",
        "[\"cargo\", 1]",
        "[\"cargo\", \"\"]",
        "[]",
        "[\"cargo\"] junk",
        "[not json]",
    ];
    for body in bad_verify {
        let line = format!("verify_cmd: {body}");
        let reading = read(&line);
        let q = one_question(&reading);
        assert_eq!(q.text, line);
        assert!(reading.fields.verify_cmd.is_none());
        assert!(
            q.missing.contains("verify_cmd") || q.missing.contains("array"),
            "{:?}",
            q.missing
        );
    }

    let bad_scope = vec![
        "\"/etc/passwd\"",
        "[\"../outside\"]",
        "[\"a/../b\"]",
        "[\"a\\u0000b\"]",
        "[]",
        "[\"\"]",
        "[\"src\"] junk",
        "{\"a\": 1}",
    ];
    for body in bad_scope {
        let line = format!("scope: {body}");
        let reading = read(&line);
        let q = one_question(&reading);
        assert_eq!(q.text, line);
        assert!(reading.fields.scope.is_none(), "body: {body}");
        assert!(
            q.missing.contains("scope") || q.missing.contains("repo-relative"),
            "{:?}",
            q.missing
        );
    }

    let reading = read("success:   \n");
    let q = one_question(&reading);
    assert!(reading.fields.success.is_empty());
    assert!(q.missing.contains("success"));

    let duplicate = "\
verify_cmd: [\"first\"]
verify_cmd: [\"second\"]
scope: [\"one\"]
scope: [\"two\"]
limits: {\"max_calls\": 5}
limits: {\"max_calls\": 6}
";
    let reading = read(duplicate);
    assert_eq!(reading.questions.len(), 3, "{:?}", reading.questions);
    assert_eq!(reading.fields.verify_cmd, Some(vec!["first".to_string()]));
    assert_eq!(reading.fields.scope, Some(vec!["one".to_string()]));
    assert_eq!(
        reading.fields.limits,
        Some(Limits {
            mem_limit_mb: None,
            timeout_s: None,
            max_calls: Some(5),
        })
    );
    for q in &reading.questions {
        assert!(q.missing.contains("only one"), "{:?}", q.missing);
        assert!(
            !q.missing.contains("keeping the first"),
            "duplicate wording claims keeping the first: {:?}",
            q.missing
        );
        assert!(q.missing.contains("ignored"), "{:?}", q.missing);
    }
    // A second field after an invalid first is still a duplicate and leaves it unset.
    let reading = read("verify_cmd: nope\nverify_cmd: [\"ok\"]\n");
    assert_eq!(reading.questions.len(), 2, "{:?}", reading.questions);
    assert!(reading.questions[0].missing.contains("verify_cmd"));
    assert!(reading.questions[1].missing.contains("only one"));
    assert!(reading.questions[1].missing.contains("ignored"));
    assert!(
        !reading.questions[1].missing.contains("keeping the first"),
        "{:?}",
        reading.questions[1].missing
    );
    assert!(reading.fields.verify_cmd.is_none());
}

/// Pass shows: unknown and non-directive non-empty lines are kept unchanged in
/// prose at their 1-based line, blank lines are skipped, and only known directives
/// with malformed content become questions.
/// Planted fault: dropping prose, trimming prose, making prose a question, or
/// turning an unknown `examples` line into an example.
#[test]
fn prose_is_kept_separately_and_never_a_question() {
    let text = "\n   \nPlease add a sum function.\n  then do the rest\nexamples are nice\nexample: bad body\n\nDone.\n";
    let reading = read(text);
    assert_eq!(reading.prose.len(), 4);
    assert_eq!(reading.prose[0].line, 3);
    assert_eq!(reading.prose[0].text, "Please add a sum function.");
    assert_eq!(reading.prose[1].line, 4);
    assert_eq!(reading.prose[1].text, "  then do the rest");
    assert_eq!(reading.prose[2].line, 5);
    assert_eq!(reading.prose[2].text, "examples are nice");
    assert_eq!(reading.prose[3].line, 8);
    assert_eq!(reading.prose[3].text, "Done.");
    // Only the known `example:` directive with a bad body is a question.
    assert_eq!(reading.questions.len(), 1);
    assert_eq!(reading.questions[0].line, 6);
    assert_eq!(reading.questions[0].text, "example: bad body");
    assert!(reading.examples.is_empty());
}

/// Pass shows: header edge cases — reserved names, a changed tests line, a duplicate
/// named example, an unnamed call and an unknown body form — each become a question
/// without losing the valid examples.
/// Planted fault: accepting `example test:` as a name, accepting changed tests,
/// replacing the first named example, or accepting a nameless call.
#[test]
fn example_header_and_body_edge_cases_are_questions() {
    let text = "\
example unchanged: run cargo test with input null => prints 1
example ok: call f with 1 => returns 2
example ok: call g with 1 => returns 2
example test: run cargo test with input null => prints 1
example: tests [\"a::b\"]
example: call f with 1 => returns 2
example badform: dance wildly
example unchanged h: call h with 1 => returns 2
";
    let reading = read(text);
    assert_eq!(reading.examples.len(), 3, "{:?}", reading.examples);
    assert_eq!(reading.examples[0].kind, Kind::Unchanged);
    assert_eq!(reading.examples[0].name, None);
    assert_eq!(reading.examples[1].name.as_deref(), Some("ok"));
    assert_eq!(reading.examples[2].name.as_deref(), Some("h"));
    assert_eq!(reading.examples[2].kind, Kind::Unchanged);

    assert_eq!(reading.questions.len(), 5, "{:?}", reading.questions);
    let lines: Vec<usize> = reading.questions.iter().map(|q| q.line).collect();
    assert_eq!(lines, vec![3, 4, 5, 6, 7]);
    assert!(reading.questions[0].missing.contains("unique"));
    assert!(reading.questions[1].missing.contains("reserved"));
    assert!(reading.questions[2].missing.contains("unchanged"));
    assert!(reading.questions[3].missing.contains("name"));
    assert!(reading.questions[4].missing.contains("body form"));
}

/// Pass shows: call values and result/error text are split at the ` => returns ` or
/// ` => raises ` clause, so arrow functions and strings containing ` => ` stay raw in
/// both positions.
/// Planted fault: splitting on the first ` => ` and misreading an arrow function or
/// `"a => b"` string inside values or results as the result clause.
#[test]
fn call_values_and_results_may_contain_arrows() {
    let text = "\
example map: call map::map with ((x) => x + 1, [1, 2]) => returns [2, 3]
example echo: call echo with \"a => b\" => returns \"a => b\"
example inc: call inc::inc with (x) => returns (x) => x + 1
example fail: call fail::fail with ((x) => x + 1) => raises Boom => bad
example fail2: call fail2::fail2 with \"a => b\" => raises Err => boom
";
    let reading = read(text);
    assert!(reading.questions.is_empty(), "{:?}", reading.questions);
    assert_eq!(reading.examples.len(), 5);
    let expected = [
        (
            "map",
            "map::map",
            "((x) => x + 1, [1, 2])",
            CallResult::Returns("[2, 3]".to_string()),
        ),
        (
            "echo",
            "echo",
            "\"a => b\"",
            CallResult::Returns("\"a => b\"".to_string()),
        ),
        (
            "inc",
            "inc::inc",
            "(x)",
            CallResult::Returns("(x) => x + 1".to_string()),
        ),
        (
            "fail",
            "fail::fail",
            "((x) => x + 1)",
            CallResult::Raises("Boom => bad".to_string()),
        ),
        (
            "fail2",
            "fail2::fail2",
            "\"a => b\"",
            CallResult::Raises("Err => boom".to_string()),
        ),
    ];
    for (index, (name, entry, values, result)) in expected.into_iter().enumerate() {
        let example = &reading.examples[index];
        assert_eq!(example.name.as_deref(), Some(name));
        match &example.body {
            ExampleBody::Call {
                entry: got_entry,
                values: got_values,
                result: got_result,
            } => {
                assert_eq!(got_entry, entry);
                assert_eq!(got_values, values);
                assert_eq!(got_result, &result);
            }
            other => panic!("expected call, got {other:?}"),
        }
    }
}

/// Pass shows: every missing or malformed call/run/request/tests part produces one
/// question with line, original text and a missing description naming that part.
/// Planted fault: accepting a line that lacks a part as an example or giving a
/// question with the wrong line or empty missing description.
#[test]
fn malformed_bodies_name_the_missing_part() {
    let cases: Vec<(&str, &str)> = vec![
        ("example: call f with 1 => returns 2", "name"),
        ("example f: call f 1 => returns 2", "with"),
        ("example f: call f with => returns 2", "values"),
        ("example f: call f with 1 returns 2", "arrow"),
        ("example f: call f with 1 => returns", "result"),
        ("example f: call f with 1 => raises", "result"),
        ("example f: call f with 1 => throws x", "returns or raises"),
        ("example: run cargo test => prints 1", "with input"),
        ("example: run cargo test with input => prints 1", "JSON"),
        (
            "example: run cargo test with input null => 1",
            "prints or exits",
        ),
        (
            "example: run cargo test with input null => prints nope",
            "JSON",
        ),
        (
            "example: run cargo test with input null => exits 1.5",
            "integer",
        ),
        (
            "example: run cargo test with input null => yells 1",
            "prints or exits",
        ),
        ("example: request GET with {} => answers 200 {}", "path"),
        ("example: request GET / {} => answers 200 {}", "with"),
        ("example: request GET / with {} answers 200 {}", "=>"),
        ("example: request GET / with => answers 200 {}", "JSON"),
        ("example: request GET / with {} => 200 {}", "answers"),
        ("example: request GET / with {} => answers two {}", "status"),
        ("example: request GET / with {} => answers 200", "JSON"),
        (
            "example: request POST /x with 1 => answers 200 nope",
            "JSON",
        ),
        (
            "example unchanged: tests [\"a::b\"] trailing",
            "test identity",
        ),
        ("example unchanged: tests {\"a\": \"b\"}", "array"),
        ("example unchanged: tests []", "test identity"),
        ("example unchanged: tests [\"nocolon\"]", "test identity"),
        ("example unchanged: tests [\"a::\"]", "test identity"),
        ("example unchanged: tests [\"a::b::5\"]", "test identity"),
        (
            "example unchanged: tests [\"a::b::[\\\"x\\\", \\\"\\\"]\"]",
            "test identity",
        ),
    ];
    for (line, needle) in cases {
        let reading = read(line);
        let q = one_question(&reading);
        assert_eq!(q.line, 1, "line: {line}");
        assert_eq!(q.text, line);
        assert!(
            q.missing.contains(needle),
            "line {line:?}: missing {:?} should contain {needle:?}",
            q.missing
        );
        assert!(reading.examples.is_empty(), "line: {line}");
    }
}

/// Pass shows: escaped quotes, `=>`, `with input` and `answers` inside JSON values
/// do not confuse splitting, and CRLF line endings are handled with accurate lines.
/// Planted fault: splitting JSON text with plain substring search or leaving `\r`
/// in lines and fence text.
#[test]
fn json_strings_with_delimiters_and_crlf_are_safe() {
    let text = concat!(
        "example: run cargo test with input \"a => prints 9 with input b\" => prints \"x => y\"\r\n",
        "example: request POST /p with {\"k\": \"=> answers 500 {}\"} => answers 201 \"ok => yes\"\r\n",
        "example: run cargo test with input null => prints 0\r\n",
        "then: read out.txt => contains \"line => contains 1\"\r\n",
        "fault: src/a.rs: \"a => b\" => \"c \\\"=>\\\" d\"\r\n",
    );
    let reading = read(text);
    assert!(reading.questions.is_empty(), "{:?}", reading.questions);
    assert_eq!(reading.examples.len(), 3);
    match &reading.examples[0].body {
        ExampleBody::Run { input, result, .. } => {
            assert_eq!(input, &json!("a => prints 9 with input b"));
            assert_eq!(result, &RunResult::Prints(json!("x => y")));
        }
        other => panic!("expected run, got {other:?}"),
    }
    match &reading.examples[1].body {
        ExampleBody::Request {
            values,
            status,
            result,
            ..
        } => {
            assert_eq!(values, &json!({"k": "=> answers 500 {}"}));
            assert_eq!(*status, 201);
            assert_eq!(result, &json!("ok => yes"));
        }
        other => panic!("expected request, got {other:?}"),
    }
    match &reading.examples[2].body {
        ExampleBody::Run { then, .. } => {
            assert_eq!(
                then,
                &vec![Step::Read {
                    path: "out.txt".to_string(),
                    contains: "line => contains 1".to_string(),
                }]
            );
        }
        other => panic!("expected run, got {other:?}"),
    }
    assert_eq!(reading.faults[0].line, 5);
    assert_eq!(reading.faults[0].old, "a => b");
    assert_eq!(reading.faults[0].new, "c \"=>\" d");

    let fence = "example f: call f with 1 => returns 2\r\nexample test f: \"a.rs\" \"t\"\r\n```\r\nline one\r\nline two\r\n```\r\n";
    let reading = read(fence);
    assert!(reading.questions.is_empty(), "{:?}", reading.questions);
    let test = reading.examples[0].test.as_ref().unwrap();
    assert_eq!(test.text, "line one\nline two");
    assert_eq!(test.line, 2);
}

/// Pass shows: a `run` command containing literal ` with input ` keeps its full
/// command by choosing the delimiter candidate whose tail parses as JSON input plus a
/// `prints` or `exits` clause, for both run examples and `then: run`; when no candidate
/// parses, the question names the missing part.
/// Planted fault: splitting on the first ` with input `, truncating the command, or
/// stopping at a candidate whose input JSON or result clause is invalid.
#[test]
fn run_commands_may_contain_the_input_delimiter() {
    let text = "\
example: run sh -c \"echo with input null\" with input null => prints \"null\"
example: run cargo test with input null => prints 1
then: run sh -c \"printf with input \" with input 2 => exits 0
example: run echo with input \"x\" => exits 0
";
    let reading = read(text);
    assert!(reading.questions.is_empty(), "{:?}", reading.questions);
    assert_eq!(reading.examples.len(), 3);
    match &reading.examples[0].body {
        ExampleBody::Run {
            command,
            input,
            result,
            ..
        } => {
            assert_eq!(command, "sh -c \"echo with input null\"");
            assert_eq!(input, &Value::Null);
            assert_eq!(
                result,
                &RunResult::Prints(Value::String("null".to_string()))
            );
        }
        other => panic!("expected run, got {other:?}"),
    }
    match &reading.examples[1].body {
        ExampleBody::Run {
            command,
            input,
            result,
            then,
        } => {
            assert_eq!(command, "cargo test");
            assert_eq!(input, &Value::Null);
            assert_eq!(result, &RunResult::Prints(json!(1)));
            assert_eq!(
                then,
                &vec![Step::Run {
                    command: "sh -c \"printf with input \"".to_string(),
                    input: json!(2),
                    result: RunResult::Exits(0),
                }]
            );
        }
        other => panic!("expected run with then, got {other:?}"),
    }
    match &reading.examples[2].body {
        ExampleBody::Run {
            command,
            input,
            result,
            ..
        } => {
            assert_eq!(command, "echo");
            assert_eq!(input, &json!("x"));
            assert_eq!(result, &RunResult::Exits(0));
        }
        other => panic!("expected run, got {other:?}"),
    }

    for (line, needle) in [
        (
            "example: run echo \"with input \" => prints 1",
            "with input",
        ),
        ("example: run echo \"a with input b\" => prints 1", "JSON"),
        (
            "example: run a with input b with input c => prints 1",
            "JSON",
        ),
        (
            "example: run a with input null with input null => yells 1",
            "prints or exits",
        ),
    ] {
        let reading = read(line);
        let q = one_question(&reading);
        assert!(
            q.missing.contains(needle),
            "line {line:?}: missing {:?} should contain {needle:?}",
            q.missing
        );
        assert!(reading.examples.is_empty(), "line: {line}");
    }
}

/// Pass shows: reading is deterministic and JSON round-trips without loss, with
/// snake_case kinds and a stable serialized shape, and handles empty input.
/// Planted fault: nondeterministic output, a non-round-tripping type, or a kind
/// serialized as `Changed` instead of `changed`.
#[test]
fn reading_is_deterministic_round_trippable_and_serializes_kind_snake_case() {
    let text = "\
example sum: call sum::sum with (1, 2) => returns 3
example unchanged: run cargo test with input null => prints null
 then: restart
verify_cmd: [\"cargo\", \"test\"]
success: works
scope: [\"src\"]
limits: {\"mem_limit_mb\": 512, \"timeout_s\": 120, \"max_calls\": 8}
fact: src/a.rs does not import src/b.rs
fault: src/a.rs: \"old\" => \"new\"
plain prose
example: call broken
";
    let first = read(text);
    let second = read(text);
    assert_eq!(first, second);

    let encoded = serde_json::to_string(&first).unwrap();
    let decoded: Reading = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded, first);

    let value = serde_json::to_value(&first).unwrap();
    assert_eq!(value["examples"][0]["kind"], json!("changed"));
    assert_eq!(value["examples"][1]["kind"], json!("unchanged"));
    assert_eq!(value["examples"][0]["line"], json!(1));
    assert!(value["fields"]["verify_cmd"].is_array());
    assert_eq!(value["fields"]["limits"]["mem_limit_mb"], json!(512));
    assert_eq!(value["questions"][0]["line"], json!(11));
    assert_eq!(value["prose"][0]["text"], json!("plain prose"));
    assert!(value["facts"].is_array());
    assert!(value["faults"].is_array());

    let empty = read("");
    assert_eq!(empty.examples, Vec::new());
    assert_eq!(empty.prose, Vec::new());
    assert_eq!(empty.questions, Vec::new());
    assert_eq!(empty.fields.verify_cmd, None);
    assert_eq!(empty.fields.scope, None);
    assert_eq!(empty.fields.limits, None);
    assert_eq!(empty.fields.success, Vec::new());
    assert_eq!(
        serde_json::to_string(&empty).unwrap(),
        serde_json::to_string(&read("")).unwrap()
    );
}

/// Pass shows: a `then:` after a valid run followed immediately by a prose line does
/// not attach, and valid examples after unrelated prose and fields still parse.
/// Planted fault: keeping then attachment open across a non-directive line.
#[test]
fn only_blank_lines_keep_then_attachment_open() {
    let text = "\
example: run cargo test with input null => prints 1

then: restart
not a directive
then: restart
example: run cargo test with input null => prints 2
success: still parsed
";
    let reading = read(text);
    assert_eq!(reading.questions.len(), 1, "{:?}", reading.questions);
    assert_eq!(reading.questions[0].line, 5);
    assert_eq!(reading.examples.len(), 2);
    match &reading.examples[0].body {
        ExampleBody::Run { then, .. } => {
            assert_eq!(then, &vec![Step::Restart]);
        }
        other => panic!("expected run, got {other:?}"),
    }
    assert_eq!(reading.prose.len(), 1);
    assert_eq!(reading.prose[0].line, 4);
    assert_eq!(reading.fields.success.len(), 1);
    assert_eq!(reading.fields.success[0].text, "still parsed");
}

/// Pass shows: absolute, parent-traversing and NUL-containing paths are questions at
/// every file-path boundary (fault, then-read, example test file, test identity and
/// scope), and no accepted item stores such a path.
/// Planted fault: validating paths only for `scope:` and accepting escaping paths elsewhere.
#[test]
fn repo_paths_reject_absolute_parent_and_nul_everywhere() {
    let bad_paths = ["/etc/passwd", "../outside", "a/../b"];
    for path in bad_paths {
        let line = format!("fault: {path}: \"old\" => \"new\"");
        let reading = read(&line);
        let q = one_question(&reading);
        assert!(reading.faults.is_empty(), "fault stored for {path}");
        assert!(
            q.missing.contains("fault") && q.missing.contains("repo-relative"),
            "{:?}",
            q.missing
        );

        let text = format!(
            "example: run cargo test with input null => prints 1\nthen: read {path} => contains \"x\""
        );
        let reading = read(&text);
        let q = one_question(&reading);
        assert_eq!(q.line, 2);
        assert_eq!(reading.examples.len(), 1);
        match &reading.examples[0].body {
            ExampleBody::Run { then, .. } => assert!(then.is_empty(), "read accepted for {path}"),
            other => panic!("expected run, got {other:?}"),
        }
        assert!(
            q.missing.contains("read") && q.missing.contains("repo-relative"),
            "{:?}",
            q.missing
        );

        let text = format!(
            "example add: call add with 1 => returns 2\nexample test add: \"{path}\" \"t\"\n```\nx\n```\n"
        );
        let reading = read(&text);
        let q = one_question(&reading);
        assert_eq!(q.line, 2);
        assert_eq!(reading.examples.len(), 1);
        assert!(
            reading.examples[0].test.is_none(),
            "test attached for {path}"
        );
        assert!(reading.prose.is_empty(), "fence leaked for {path}");
        assert!(
            q.missing.contains("example test header") && q.missing.contains("repo-relative"),
            "{:?}",
            q.missing
        );

        let line = format!("example unchanged: tests [\"{path}::t\"]");
        let reading = read(&line);
        let q = one_question(&reading);
        assert!(reading.examples.is_empty(), "identity accepted for {path}");
        assert!(
            q.missing.contains("test identity") && q.missing.contains("repo-relative"),
            "{:?}",
            q.missing
        );
    }

    let line = "fault: a\0b: \"old\" => \"new\"";
    let reading = read(line);
    let q = one_question(&reading);
    assert!(reading.faults.is_empty());
    assert!(q.missing.contains("fault") && q.missing.contains("repo-relative"));

    let text =
        "example: run cargo test with input null => prints 1\nthen: read a\0b => contains \"x\"";
    let reading = read(text);
    let q = one_question(&reading);
    assert_eq!(q.line, 2);
    assert!(q.missing.contains("read") && q.missing.contains("repo-relative"));

    let text = "example add: call add with 1 => returns 2\nexample test add: \"a\\u0000b\" \"t\"\n```\nx\n```\n";
    let reading = read(text);
    let q = one_question(&reading);
    assert_eq!(q.line, 2);
    assert!(reading.examples[0].test.is_none());
    assert!(q.missing.contains("example test header") && q.missing.contains("repo-relative"));

    let line = "example unchanged: tests [\"a\\u0000b::t\"]";
    let reading = read(line);
    let q = one_question(&reading);
    assert!(reading.examples.is_empty());
    assert!(q.missing.contains("test identity") && q.missing.contains("repo-relative"));
}

/// Pass shows: a call whose values or result contain the complete result-clause
/// text (` => returns ` or ` => raises `) has more than one valid split and becomes
/// one ambiguity question instead of silently choosing the first; no example,
/// fact, fault or tied example test leaks.
/// Planted fault: returning the first valid ` => returns ` or ` => raises ` split
/// when several distinct splits parse as valid result clauses.
#[test]
fn ambiguous_call_result_clauses_become_questions() {
    let cases = [
        "example f: call f with \"a => returns b\" => returns 2",
        "example f: call f with \"a => raises b\" => raises 2",
        "example f: call f with (x => returns (1)) => returns 2",
    ];
    for line in cases {
        let reading = read(line);
        let q = one_question(&reading);
        assert_eq!(q.line, 1, "line: {line}");
        assert_eq!(q.text, line);
        assert!(
            q.missing.contains("result clause")
                && (q.missing.contains("ambiguous") || q.missing.contains("more than one")),
            "line {line:?}: missing {:?} should name an ambiguous/more-than-one result clause",
            q.missing
        );
        assert!(reading.examples.is_empty(), "line: {line}");
        assert!(reading.facts.is_empty(), "line: {line}");
        assert!(reading.faults.is_empty(), "line: {line}");
        assert!(reading.prose.is_empty(), "line: {line}");
        assert!(
            reading
                .examples
                .iter()
                .all(|example| example.test.is_none()),
            "line: {line}"
        );
    }

    // An ambiguity question does not tie a following example test to the rejected name.
    let text = "\
example f: call f with \"a => returns b\" => returns 2
example test f: \"a.rs\" \"t\"
```
x
```
";
    let reading = read(text);
    assert_eq!(reading.questions.len(), 2, "{:?}", reading.questions);
    assert!(reading.questions[0].missing.contains("result clause"));
    assert!(reading.questions[1].missing.contains("call example"));
    assert!(reading.examples.is_empty());
    assert!(reading.facts.is_empty());
    assert!(reading.faults.is_empty());
    assert!(reading.prose.is_empty());
}

/// Pass shows: a trimmed line starting with three or more backticks whose info
/// string contains a backtick is an invalid attempted opening fence: it yields an
/// opening-fence question naming the backtick/info problem and consumes through the
/// matching closing fence or EOF so inner directives never leak. Short 1-2 backtick
/// fences and inline-code prose with a trailing backtick keep their old behavior.
/// Planted fault: treating a backtick-containing info string as "no fence" and
/// resuming the scan inside its body, or treating short/inline-code lines as a
/// backtick-info fence.
#[test]
fn fence_info_string_with_backtick_is_consumed_without_leaks() {
    let inner = "fact: a does not import b\nfault: src/a.rs: \"old\" => \"new\"\nexample: run cargo test with input null => prints 1";

    let valid_header = format!(
        "example add: call add with 1 => returns 2\nexample test add: \"src/add.rs\" \"adds\"\n```rust`bad\n{inner}\n```\n"
    );
    let reading = read(&valid_header);
    let q = one_question(&reading);
    assert_eq!(q.line, 2);
    assert!(
        q.missing.contains("opening fence")
            && q.missing.contains("backtick")
            && q.missing.contains("info"),
        "{:?}",
        q.missing
    );
    assert_eq!(reading.examples.len(), 1);
    assert!(reading.examples[0].test.is_none());
    assert!(reading.facts.is_empty());
    assert!(reading.faults.is_empty());
    assert!(reading.prose.is_empty());

    let unclosed = format!(
        "example add: call add with 1 => returns 2\nexample test add: \"src/add.rs\" \"adds\"\n```rust`bad\n{inner}\n"
    );
    let reading = read(&unclosed);
    let q = one_question(&reading);
    assert_eq!(q.line, 2);
    assert!(q.missing.contains("opening fence") && q.missing.contains("backtick"));
    assert_eq!(reading.examples.len(), 1);
    assert!(reading.examples[0].test.is_none());
    assert!(reading.facts.is_empty());
    assert!(reading.faults.is_empty());
    assert!(reading.prose.is_empty());

    let rejected_example_test =
        format!("example test add: \"src/add.rs\"\n```rust`bad\n{inner}\n```\n");
    let reading = read(&rejected_example_test);
    let q = one_question(&reading);
    assert_eq!(q.line, 1);
    assert!(q.missing.contains("example test header"), "{:?}", q.missing);
    assert!(reading.examples.is_empty());
    assert!(reading.facts.is_empty());
    assert!(reading.faults.is_empty());
    assert!(reading.prose.is_empty());

    let rejected_example =
        format!("example bad name: call add with 1 => returns 2\n```rust`bad\n{inner}\n```\n");
    let reading = read(&rejected_example);
    let q = one_question(&reading);
    assert_eq!(q.line, 1);
    assert!(q.missing.contains("example header"), "{:?}", q.missing);
    assert!(reading.examples.is_empty());
    assert!(reading.facts.is_empty());
    assert!(reading.faults.is_empty());
    assert!(reading.prose.is_empty());

    // A closing fence with the same leading run length closes the invalid attempt.
    let closed_by_long = format!(
        "example add: call add with 1 => returns 2\nexample test add: \"src/add.rs\" \"adds\"\n````rust`bad\n{inner}\n````\nafter prose\n"
    );
    let reading = read(&closed_by_long);
    let q = one_question(&reading);
    assert!(q.missing.contains("opening fence"));
    assert_eq!(reading.examples.len(), 1);
    assert_eq!(reading.prose.len(), 1);
    assert_eq!(reading.prose[0].text, "after prose");
    assert!(reading.facts.is_empty());
    assert!(reading.faults.is_empty());

    // Inline-code prose with a trailing backtick is not swallowed as a fence.
    let text = "`foo`\nfact: a does not import b\n";
    let reading = read(text);
    assert!(reading.questions.is_empty(), "{:?}", reading.questions);
    assert_eq!(reading.prose.len(), 1);
    assert_eq!(reading.prose[0].text, "`foo`");
    assert_eq!(reading.facts.len(), 1);

    let inline_after_header = "example test add: \"a.rs\"\n`foo`\nfact: a does not import b\n";
    let reading = read(inline_after_header);
    let q = one_question(&reading);
    assert_eq!(q.line, 1);
    assert!(q.missing.contains("example test header"));
    assert_eq!(reading.prose.len(), 1);
    assert_eq!(reading.prose[0].text, "`foo`");
    assert_eq!(reading.facts.len(), 1);

    // 1-2 backtick lines without another backtick remain short attempted fences.
    let short_one = format!(
        "example add: call add with 1 => returns 2\nexample test add: \"src/add.rs\" \"adds\"\n`\n{inner}\n`\n"
    );
    let reading = read(&short_one);
    let q = one_question(&reading);
    assert_eq!(q.line, 2);
    assert!(
        q.missing.contains("opening fence") && q.missing.contains("at least three backticks"),
        "{:?}",
        q.missing
    );
    assert_eq!(reading.examples.len(), 1);
    assert!(reading.examples[0].test.is_none());
    assert!(reading.facts.is_empty());
    assert!(reading.faults.is_empty());
    assert!(reading.prose.is_empty());
}

/// Pass shows: a duplicate named example header followed by blank lines and a fence
/// consumes the whole fence as data, leaving one duplicate-name question, the first
/// example without a tied test, and no leaked facts, faults, examples or prose.
/// Planted fault: skipping fence consumption on the duplicate-name path and letting
/// fence-directive lines leak into the reading.
#[test]
fn duplicate_named_example_header_consumes_following_fence() {
    let text = "\
example add: call add with 1 => returns 2
example add: call add with 3 => returns 4

   ```
fact: a does not import b
fault: src/a.rs: \"old\" => \"new\"
example: run cargo test with input null => prints 1
```
";
    let reading = read(text);
    let q = one_question(&reading);
    assert_eq!(q.line, 2);
    assert!(
        q.missing.contains("duplicate named example") && q.missing.contains("add"),
        "{:?}",
        q.missing
    );
    assert_eq!(reading.examples.len(), 1);
    assert_eq!(reading.examples[0].name.as_deref(), Some("add"));
    assert!(reading.examples[0].test.is_none());
    match &reading.examples[0].body {
        ExampleBody::Call { values, result, .. } => {
            assert_eq!(values, "1");
            assert_eq!(result, &CallResult::Returns("2".to_string()));
        }
        other => panic!("expected call, got {other:?}"),
    }
    assert!(reading.facts.is_empty());
    assert!(reading.faults.is_empty());
    assert!(reading.prose.is_empty());
}

/// Pass shows: non-object `limits:` values become one question that names limits and
/// a JSON object once, without repeating `JSON object of limits` or nesting
/// parentheticals, and leave limits unset.
/// Planted fault: wrapping the serde expectation in the limits phrase twice or
/// nesting parse_json_exact parentheses in the diagnostic.
#[test]
fn non_object_limits_name_limits_and_a_json_object_once() {
    for body in ["[]", "null", "42"] {
        let line = format!("limits: {body}");
        let reading = read(&line);
        let q = one_question(&reading);
        assert_eq!(q.line, 1);
        assert_eq!(q.text, line);
        assert!(reading.fields.limits.is_none(), "body: {body}");
        assert!(q.missing.contains("limits"), "{:?}", q.missing);
        assert_eq!(
            q.missing.matches("JSON object").count(),
            1,
            "body {body}: {:?}",
            q.missing
        );
        assert_eq!(
            q.missing.matches("JSON object of limits").count(),
            0,
            "body {body}: {:?}",
            q.missing
        );
        assert!(!q.missing.contains("(("), "body {body}: {:?}", q.missing);
        assert!(
            !q.missing.contains("valid JSON ("),
            "body {body}: {:?}",
            q.missing
        );
    }
}

/// Pass shows: a reserved example test name reuses the shared name check, so its
/// question carries the `example test header` prefix and reserved-word wording, and
/// an empty test name is rejected the same way.
/// Planted fault: duplicating name rules in the test-header parser or dropping the
/// example-test header context from reserved-name questions.
#[test]
fn example_test_header_reuses_name_checks_and_reports_reserved_names() {
    let reading = read("example test unchanged: \"a.rs\" \"t\"\n");
    let q = one_question(&reading);
    assert_eq!(q.line, 1);
    assert!(
        q.missing.contains("example test header") && q.missing.contains("reserved"),
        "{:?}",
        q.missing
    );
    assert!(reading.examples.is_empty());

    let reading = read("example test  : \"a.rs\" \"t\"\n");
    let q = one_question(&reading);
    assert_eq!(q.line, 1);
    assert!(
        q.missing.contains("example test header") && q.missing.contains("name"),
        "{:?}",
        q.missing
    );
    assert!(reading.examples.is_empty());
}

/// Pass shows: call and run candidate scanning share one precedence policy — when
/// no candidate parses, the last candidate's error is reported, so run's deeper
/// `prints or exits`/`JSON` diagnosis wins over an earlier candidate's arrow error
/// and call keeps its missing arrow/result/returns-or-raises wording.
/// Planted fault: returning an earlier candidate's generic error or dropping the
/// descriptive missing-part wording for call or run.
#[test]
fn candidate_scanning_precedence_is_pinned() {
    let reading = read("example: run a with input null with input null => yells 1");
    let q = one_question(&reading);
    assert!(q.missing.contains("prints or exits"), "{:?}", q.missing);
    assert!(!q.missing.contains("arrow"), "{:?}", q.missing);
    assert!(reading.examples.is_empty());

    let reading = read("example: run a with input null with input => prints 1");
    let q = one_question(&reading);
    assert!(q.missing.contains("JSON"), "{:?}", q.missing);
    assert!(!q.missing.contains("arrow"), "{:?}", q.missing);
    assert!(reading.examples.is_empty());

    for (line, needle) in [
        ("example f: call f with 1 returns 2", "arrow"),
        ("example f: call f with 1 => returns", "result"),
        ("example f: call f with 1 => raises", "result"),
        ("example f: call f with 1 => throws x", "returns or raises"),
    ] {
        let reading = read(line);
        let q = one_question(&reading);
        assert!(
            q.missing.contains(needle),
            "line {line:?}: missing {:?} should contain {needle:?}",
            q.missing
        );
        assert!(reading.examples.is_empty(), "line: {line}");
    }
}
