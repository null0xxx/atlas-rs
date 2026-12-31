//! Pure reader for the fixed request forms of milestone 1 (E1, E6, W2, L2, L7).
//!
//! It reads request text without a model and without I/O, returning what it found,
//! the prose it did not recognise, and one question for every line that cannot be
//! used as written. Running commands, addresses or tests is outside this module.

use serde::de::{DeserializeOwned, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::fmt;
use std::path::{Component, Path};

/// Whether an example states changed or unchanged behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Changed,
    Unchanged,
}

/// Everything one request text yields.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reading {
    pub examples: Vec<Example>,
    pub facts: Vec<Fact>,
    pub faults: Vec<Fault>,
    pub fields: Fields,
    pub prose: Vec<ProseLine>,
    pub questions: Vec<Question>,
}

/// One example in a fixed form, with its source line and optional tied test.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Example {
    pub line: usize,
    pub kind: Kind,
    pub name: Option<String>,
    pub body: ExampleBody,
    pub test: Option<ExampleTest>,
}

/// The fixed body forms of an example.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExampleBody {
    Call {
        entry: String,
        values: String,
        result: CallResult,
    },
    Run {
        command: String,
        input: Value,
        result: RunResult,
        then: Vec<Step>,
    },
    Request {
        method: String,
        path: String,
        values: Value,
        status: u16,
        result: Value,
        then: Vec<Step>,
    },
    ExistingTests {
        tests: Vec<TestIdentity>,
    },
}

/// Result clause of a call example; values stay raw project-language text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CallResult {
    Returns(String),
    Raises(String),
}

/// Result clause of a run example.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunResult {
    Prints(Value),
    Exits(i64),
}

/// One verified-hold step after a run or request example.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Step {
    Run {
        command: String,
        input: Value,
        result: RunResult,
    },
    Request {
        method: String,
        path: String,
        values: Value,
        status: u16,
        result: Value,
    },
    Restart,
    Read {
        path: String,
        contains: String,
    },
}

/// The text and identity of an example test tied to a call example by name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExampleTest {
    pub line: usize,
    pub file: String,
    pub test: String,
    pub text: String,
}

/// A structural fact; unverified until UNKNOWN X9 is answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fact {
    pub line: usize,
    pub module: String,
    pub imported: String,
    pub verified: bool,
}

/// A requested change of existing text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fault {
    pub line: usize,
    pub file: String,
    pub old: String,
    pub new: String,
}

/// Request-level fields recognised by the reader.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fields {
    pub verify_cmd: Option<Vec<String>>,
    pub success: Vec<Criterion>,
    pub scope: Option<Vec<String>>,
    pub limits: Option<Limits>,
}

/// A success sentence; it still needs an approved example.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Criterion {
    pub line: usize,
    pub text: String,
}

/// Limits stated by the request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    pub mem_limit_mb: Option<u32>,
    pub timeout_s: Option<u32>,
    pub max_calls: Option<u32>,
}

/// Smallest memory limit in MiB accepted for `limits: mem_limit_mb`.
pub const MIN_MEM_LIMIT_MB: u32 = 256;
/// Largest memory limit in MiB accepted for `limits: mem_limit_mb`.
pub const MAX_MEM_LIMIT_MB: u32 = 8192;
/// Smallest timeout in seconds accepted for `limits: timeout_s`.
pub const MIN_TIMEOUT_S: u32 = 60;
/// Largest timeout in seconds accepted for `limits: timeout_s`.
pub const MAX_TIMEOUT_S: u32 = 3600;
/// Smallest maximum call count accepted for `limits: max_calls`.
pub const MIN_MAX_CALLS: u32 = 4;

/// A non-empty line that is not a known directive, kept unchanged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProseLine {
    pub line: usize,
    pub text: String,
}

/// A line that starts with a known directive but cannot be used as written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub line: usize,
    pub text: String,
    pub missing: String,
}

/// Identity of an existing test, optionally with ordered parameter strings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestIdentity {
    pub file: String,
    pub name: String,
    pub parameters: Vec<String>,
}

/// Read one request text. Pure and deterministic: no filesystem, process or model.
pub fn read(text: &str) -> Reading {
    let lines = split_lines(text);
    let mut reading = Reading {
        examples: Vec::new(),
        facts: Vec::new(),
        faults: Vec::new(),
        fields: Fields {
            verify_cmd: None,
            success: Vec::new(),
            scope: None,
            limits: None,
        },
        prose: Vec::new(),
        questions: Vec::new(),
    };
    let mut seen_fields = SeenFields::default();
    let mut pending_tests: Vec<PendingTest> = Vec::new();
    // Index into reading.examples of the run/request that may still take `then:` steps.
    let mut attach: Option<usize> = None;
    let mut i = 0;

    while i < lines.len() {
        let raw = lines[i];
        let line = i + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        if trimmed.starts_with("then:") {
            let content = trimmed.strip_prefix("then:").unwrap_or("").trim();
            let target = attach.and_then(|index| steps_target(&mut reading.examples[index]));
            match target {
                Some(then) => match parse_step(content) {
                    Ok(step) => then.push(step),
                    Err(missing) => push_question(&mut reading, line, raw, missing),
                },
                None => push_question(
                    &mut reading,
                    line,
                    raw,
                    "then: needs a preceding run or request example".to_string(),
                ),
            }
            i += 1;
            continue;
        }

        // Any other non-empty line ends `then:` attachment.
        attach = None;

        if is_example_test_line(trimmed) {
            match parse_test_header(trimmed) {
                Err(missing) => {
                    push_question(&mut reading, line, raw, missing);
                    i = skip_fence_after_rejected_header(&lines, i);
                }
                Ok(header) => match opening_fence_after(&lines, i) {
                    Some(opening) if opening.invalid_info => {
                        push_question(
                            &mut reading,
                            line,
                            raw,
                            format!(
                                "example test needs an opening fence of at least three backticks whose info string contains no backtick (found {} leading backticks followed by another backtick)",
                                opening.len
                            ),
                        );
                        i = scan_fence(&lines, opening.open, opening.len).next;
                    }
                    Some(opening) if opening.len >= 3 => {
                        let len = opening.len;
                        let scan = scan_fence(&lines, opening.open, len);
                        let error = if !scan.closed {
                            Some(format!(
                                "example test needs a closing fence of {len} backticks"
                            ))
                        } else if scan.too_long {
                            Some(
                                "example test fence text must not contain a backtick run as long as or longer than the opening fence"
                                    .to_string(),
                            )
                        } else if scan
                            .inner
                            .iter()
                            .all(|inner_line| inner_line.trim().is_empty())
                        {
                            Some(
                                "example test fence needs at least one non-empty line of test text"
                                    .to_string(),
                            )
                        } else {
                            None
                        };
                        match error {
                            Some(missing) => push_question(&mut reading, line, raw, missing),
                            None => pending_tests.push(PendingTest {
                                line,
                                text: raw.to_string(),
                                name: header.name,
                                file: header.file,
                                test: header.test,
                                body: scan.inner.join("\n"),
                            }),
                        }
                        i = scan.next;
                    }
                    Some(opening) => {
                        push_question(
                            &mut reading,
                            line,
                            raw,
                            format!(
                                "example test needs an opening fence of at least three backticks, found {}",
                                opening.len
                            ),
                        );
                        i = scan_fence(&lines, opening.open, opening.len).next;
                    }
                    None => {
                        push_question(
                            &mut reading,
                            line,
                            raw,
                            "example test needs an opening fence of at least three backticks after its header"
                                .to_string(),
                        );
                        i += 1;
                    }
                },
            }
            continue;
        }

        if is_example_line(trimmed) {
            let header = match parse_example_header(trimmed) {
                Ok(header) => header,
                Err(missing) => {
                    push_question(&mut reading, line, raw, missing);
                    i = skip_fence_after_rejected_header(&lines, i);
                    continue;
                }
            };
            if let Some(name) = &header.name {
                let earlier_line = reading
                    .examples
                    .iter()
                    .find(|example| example.name.as_deref() == Some(name.as_str()))
                    .map(|example| example.line);
                if let Some(earlier_line) = earlier_line {
                    push_question(
                        &mut reading,
                        line,
                        raw,
                        format!(
                            "duplicate named example; the unique name `{name}` was already used on line {earlier_line}"
                        ),
                    );
                    i = skip_fence_after_rejected_header(&lines, i);
                    continue;
                }
            }
            match parse_example_body(header.body, header.kind, &header.name) {
                Ok(body) => {
                    let attachable =
                        matches!(body, ExampleBody::Run { .. } | ExampleBody::Request { .. });
                    let index = reading.examples.len();
                    reading.examples.push(Example {
                        line,
                        kind: header.kind,
                        name: header.name,
                        body,
                        test: None,
                    });
                    if attachable {
                        attach = Some(index);
                    }
                    i += 1;
                }
                Err(missing) => {
                    push_question(&mut reading, line, raw, missing);
                    i = skip_fence_after_rejected_header(&lines, i);
                }
            }
            continue;
        }

        if let Some(content) = trimmed.strip_prefix("fact:") {
            match parse_fact(content) {
                Ok((module, imported)) => reading.facts.push(Fact {
                    line,
                    module,
                    imported,
                    verified: false,
                }),
                Err(missing) => push_question(&mut reading, line, raw, missing),
            }
            i += 1;
            continue;
        }

        if let Some(content) = trimmed.strip_prefix("fault:") {
            match parse_fault(content) {
                Ok((file, old, new)) => reading.faults.push(Fault {
                    line,
                    file,
                    old,
                    new,
                }),
                Err(missing) => push_question(&mut reading, line, raw, missing),
            }
            i += 1;
            continue;
        }

        if let Some(content) = trimmed.strip_prefix("verify_cmd:") {
            if seen_fields.verify_cmd {
                push_question(
                    &mut reading,
                    line,
                    raw,
                    "only one `verify_cmd:` field is allowed; this later one is ignored"
                        .to_string(),
                );
            } else {
                seen_fields.verify_cmd = true;
                match parse_string_array(content, "verify_cmd", false) {
                    Ok(values) => reading.fields.verify_cmd = Some(values),
                    Err(missing) => push_question(&mut reading, line, raw, missing),
                }
            }
            i += 1;
            continue;
        }

        if let Some(content) = trimmed.strip_prefix("success:") {
            let text = content.trim();
            if text.is_empty() {
                push_question(
                    &mut reading,
                    line,
                    raw,
                    "success: needs non-empty text after `success:`".to_string(),
                );
            } else {
                reading.fields.success.push(Criterion {
                    line,
                    text: text.to_string(),
                });
            }
            i += 1;
            continue;
        }

        if let Some(content) = trimmed.strip_prefix("scope:") {
            if seen_fields.scope {
                push_question(
                    &mut reading,
                    line,
                    raw,
                    "only one `scope:` field is allowed; this later one is ignored".to_string(),
                );
            } else {
                seen_fields.scope = true;
                match parse_string_array(content, "scope", true) {
                    Ok(values) => reading.fields.scope = Some(values),
                    Err(missing) => push_question(&mut reading, line, raw, missing),
                }
            }
            i += 1;
            continue;
        }

        if let Some(content) = trimmed.strip_prefix("limits:") {
            if seen_fields.limits {
                push_question(
                    &mut reading,
                    line,
                    raw,
                    "only one `limits:` field is allowed; this later one is ignored".to_string(),
                );
            } else {
                seen_fields.limits = true;
                match parse_limits(content) {
                    Ok(limits) => reading.fields.limits = Some(limits),
                    Err(missing) => push_question(&mut reading, line, raw, missing),
                }
            }
            i += 1;
            continue;
        }

        reading.prose.push(ProseLine {
            line,
            text: raw.to_string(),
        });
        i += 1;
    }

    resolve_example_tests(&mut reading, pending_tests);
    reading.questions.sort_by_key(|question| question.line);
    reading
}

fn split_lines(text: &str) -> Vec<&str> {
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect()
}

fn push_question(reading: &mut Reading, line: usize, raw: &str, missing: String) {
    reading.questions.push(Question {
        line,
        text: raw.to_string(),
        missing,
    });
}

#[derive(Default)]
struct SeenFields {
    verify_cmd: bool,
    scope: bool,
    limits: bool,
}

struct PendingTest {
    line: usize,
    text: String,
    name: String,
    file: String,
    test: String,
    body: String,
}

fn resolve_example_tests(reading: &mut Reading, pending_tests: Vec<PendingTest>) {
    for pending in pending_tests {
        let call = reading.examples.iter_mut().find(|example| {
            example.name.as_deref() == Some(pending.name.as_str())
                && matches!(example.body, ExampleBody::Call { .. })
        });
        match call {
            Some(example) if example.test.is_none() => {
                example.test = Some(ExampleTest {
                    line: pending.line,
                    file: pending.file,
                    test: pending.test,
                    text: pending.body,
                });
            }
            Some(_) => reading.questions.push(Question {
                line: pending.line,
                text: pending.text,
                missing: format!(
                    "only one example test is allowed for name `{}`; this name is already tied",
                    pending.name
                ),
            }),
            None => reading.questions.push(Question {
                line: pending.line,
                text: pending.text,
                missing: format!(
                    "example test `{}` needs a call example with that name to tie it to",
                    pending.name
                ),
            }),
        }
    }
}

fn steps_target(example: &mut Example) -> Option<&mut Vec<Step>> {
    match &mut example.body {
        ExampleBody::Run { then, .. } | ExampleBody::Request { then, .. } => Some(then),
        _ => None,
    }
}

fn strip_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(word)?;
    if rest.is_empty() {
        Some(rest)
    } else if rest.starts_with(char::is_whitespace) {
        Some(rest.trim_start())
    } else {
        None
    }
}

fn split_token(text: &str) -> (&str, &str) {
    match text.find(char::is_whitespace) {
        Some(index) => (&text[..index], &text[index..]),
        None => (text, ""),
    }
}

fn take_token(text: &str) -> Option<(&str, &str)> {
    if text.is_empty() {
        None
    } else {
        Some(split_token(text))
    }
}

fn json_prefix<T: DeserializeOwned>(text: &str) -> Result<(T, &str), String> {
    let end = json_value_end(text).ok_or_else(|| "valid JSON (no value found)".to_string())?;
    let value = parse_json_exact::<T>(&text[..end])?;
    Ok((value, &text[end..]))
}

fn string_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start + 1;
    let mut escaped = false;
    while i < bytes.len() {
        let byte = bytes[i];
        if escaped {
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == b'"' {
            return Some(i + 1);
        }
        i += 1;
    }
    None
}

fn json_value_end(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let start = i;
    if start >= bytes.len() {
        return None;
    }
    match bytes[i] {
        b'{' | b'[' => {
            let mut depth = 0usize;
            while i < bytes.len() {
                match bytes[i] {
                    b'"' => {
                        i = string_end(bytes, i)?;
                        continue;
                    }
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(i + 1);
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            None
        }
        b'"' => string_end(bytes, i),
        _ => {
            while i < bytes.len() {
                let byte = bytes[i];
                if byte.is_ascii_whitespace() || byte == b'=' || byte == b';' {
                    break;
                }
                i += 1;
            }
            (i > start).then_some(i)
        }
    }
}

fn parse_json_exact<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    let trimmed = text.trim();
    let mut deserializer = serde_json::Deserializer::from_str(trimmed);
    let value =
        T::deserialize(&mut deserializer).map_err(|error| format!("valid JSON (found {error})"))?;
    deserializer
        .end()
        .map_err(|_| "valid JSON with no trailing text".to_string())?;
    Ok(value)
}

fn json_string_prefix(text: &str) -> Result<(String, &str), String> {
    let (value, rest) = json_prefix::<Value>(text)?;
    match value {
        Value::String(value) => Ok((value, rest)),
        _ => Err("a JSON string".to_string()),
    }
}

fn is_example_line(trimmed: &str) -> bool {
    trimmed.strip_prefix("example").is_some_and(|rest| {
        rest.is_empty() || rest.starts_with(':') || rest.starts_with(char::is_whitespace)
    })
}

fn is_example_test_line(trimmed: &str) -> bool {
    trimmed
        .strip_prefix("example test")
        .is_some_and(|rest| rest.starts_with(char::is_whitespace))
}

struct AttemptedFence {
    len: usize,
    invalid_info: bool,
}

fn attempted_opening_fence(line: &str) -> Option<AttemptedFence> {
    let trimmed = line.trim();
    let run = trimmed.bytes().take_while(|&byte| byte == b'`').count();
    if run == 0 {
        return None;
    }
    let rest = &trimmed[run..];
    if run >= 3 {
        return Some(AttemptedFence {
            len: run,
            invalid_info: rest.contains('`'),
        });
    }
    // One or two leading backticks belong to a fence only when no backtick follows,
    // so inline-code prose such as `` `foo` `` is left alone.
    if rest.contains('`') {
        return None;
    }
    Some(AttemptedFence {
        len: run,
        invalid_info: false,
    })
}

struct FenceOpening {
    open: usize,
    len: usize,
    invalid_info: bool,
}

fn opening_fence_after(lines: &[&str], index: usize) -> Option<FenceOpening> {
    let mut open = index + 1;
    while open < lines.len() && lines[open].trim().is_empty() {
        open += 1;
    }
    let attempted = attempted_opening_fence(lines.get(open)?)?;
    Some(FenceOpening {
        open,
        len: attempted.len,
        invalid_info: attempted.invalid_info,
    })
}

fn has_backtick_run(line: &str, len: usize) -> bool {
    let bytes = line.as_bytes();
    let mut run = 0;
    for &byte in bytes {
        if byte == b'`' {
            run += 1;
            if run >= len {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

struct FenceScan<'a> {
    inner: Vec<&'a str>,
    next: usize,
    closed: bool,
    too_long: bool,
}

fn scan_fence<'a>(lines: &[&'a str], open: usize, fence_len: usize) -> FenceScan<'a> {
    let fence = "`".repeat(fence_len);
    let mut j = open + 1;
    let mut inner = Vec::new();
    let mut closed = false;
    let mut too_long = false;
    while j < lines.len() {
        let inner_line = lines[j];
        if inner_line.trim() == fence {
            closed = true;
            j += 1;
            break;
        }
        if has_backtick_run(inner_line, fence_len) {
            too_long = true;
        }
        inner.push(inner_line);
        j += 1;
    }
    FenceScan {
        inner,
        next: j,
        closed,
        too_long,
    }
}

fn skip_fence_after_rejected_header(lines: &[&str], index: usize) -> usize {
    match opening_fence_after(lines, index) {
        Some(opening) => scan_fence(lines, opening.open, opening.len).next,
        None => index + 1,
    }
}

struct ExampleHeader<'a> {
    kind: Kind,
    name: Option<String>,
    body: &'a str,
}

fn check_name(name: &str) -> Result<String, String> {
    if name.is_empty() || name.chars().any(char::is_whitespace) {
        return Err("example needs a non-empty name without whitespace".to_string());
    }
    if name == "unchanged" || name == "test" {
        return Err(format!(
            "`{name}` is a reserved word and cannot be an example name"
        ));
    }
    Ok(name.to_string())
}

fn parse_example_header(trimmed: &str) -> Result<ExampleHeader<'_>, String> {
    let rest = trimmed
        .strip_prefix("example")
        .ok_or("example header expected")?;
    let (head, body) = rest
        .split_once(':')
        .ok_or("example header needs `:` after its name, then a body")?;
    let tokens: Vec<&str> = head.split_whitespace().collect();
    let (kind, name) = match tokens.as_slice() {
        [] => (Kind::Changed, None),
        ["unchanged"] => (Kind::Unchanged, None),
        ["unchanged", name] => (Kind::Unchanged, Some(check_name(name)?)),
        [name] => (Kind::Changed, Some(check_name(name)?)),
        _ => {
            return Err(
                "example header takes optional `unchanged` and one name without whitespace"
                    .to_string(),
            );
        }
    };
    Ok(ExampleHeader {
        kind,
        name,
        body: body.trim(),
    })
}

struct TestHeader {
    name: String,
    file: String,
    test: String,
}

fn parse_test_header(trimmed: &str) -> Result<TestHeader, String> {
    let rest = trimmed
        .strip_prefix("example test")
        .ok_or("example test header expected")?
        .trim_start();
    let (name_part, after_colon) = rest
        .split_once(':')
        .ok_or("example test header needs `<name>: <file JSON string> <test JSON string>`")?;
    let name =
        check_name(name_part.trim()).map_err(|error| format!("example test header: {error}"))?;
    let (file, rest) = json_string_prefix(after_colon.trim())
        .map_err(|error| format!("example test header needs a file JSON string: {error}"))?;
    if file.is_empty() {
        return Err("example test header needs a non-empty file JSON string".to_string());
    }
    if !valid_repo_path(&file) {
        return Err(format!(
            "example test header file `{file}` needs a repo-relative path without `..` components or NUL bytes"
        ));
    }
    let (test, rest) = json_string_prefix(rest.trim_start())
        .map_err(|error| format!("example test header needs a test name JSON string: {error}"))?;
    if test.is_empty() {
        return Err("example test header needs a non-empty test name JSON string".to_string());
    }
    if !rest.trim().is_empty() {
        return Err("example test header has trailing text after its two JSON strings".to_string());
    }
    Ok(TestHeader { name, file, test })
}

/// Yields every `(before, after)` split of `text` at each `delimiter` occurrence.
fn split_candidates<'a>(
    text: &'a str,
    delimiter: &'a str,
) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
    text.match_indices(delimiter)
        .map(move |(index, _)| (&text[..index], &text[index + delimiter.len()..]))
}

/// Shared candidate-selection policy for call and run bodies: every candidate is
/// evaluated, exactly one distinct valid parse succeeds, and when no candidate parses
/// the error from the last candidate is reported (or `missing` with no candidates).
fn unique_candidate<T: PartialEq>(
    candidates: impl IntoIterator<Item = Result<T, String>>,
    missing: &str,
    ambiguous: &str,
) -> Result<T, String> {
    let mut found: Option<T> = None;
    let mut last_error: Option<String> = None;
    for candidate in candidates {
        match candidate {
            Ok(value) => match &found {
                Some(existing) if existing != &value => return Err(ambiguous.to_string()),
                Some(_) => {}
                None => found = Some(value),
            },
            Err(error) => last_error = Some(error),
        }
    }
    if let Some(value) = found {
        return Ok(value);
    }
    Err(last_error.unwrap_or_else(|| missing.to_string()))
}

struct ParsedCall {
    entry: String,
    values: String,
    result: CallResult,
}

fn parse_call_body(content: &str) -> Result<ParsedCall, String> {
    let content = content.trim();
    let (entry, tail) = content
        .split_once(" with ")
        .ok_or("call needs `with <values>` after its entry point")?;
    let entry = entry.trim();
    if entry.is_empty() {
        return Err("call needs a non-empty entry point before `with`".to_string());
    }
    let tail = tail.trim();
    if tail.is_empty() || tail.starts_with("=>") {
        return Err("call needs non-empty values between `with` and `=>`".to_string());
    }
    let (values, result) = unique_candidate(
        split_candidates(tail, " => ")
            .map(|(values, after_arrow)| parse_call_candidate(values, after_arrow)),
        "call needs arrow `=>` and a result after its values",
        "call has an ambiguous result clause: more than one `=>` split parses as a returns or raises result",
    )?;
    Ok(ParsedCall {
        entry: entry.to_string(),
        values,
        result,
    })
}

fn parse_call_candidate(values: &str, after_arrow: &str) -> Result<(String, CallResult), String> {
    let values = values.trim();
    if values.is_empty() {
        return Err("call needs non-empty values between `with` and `=>`".to_string());
    }
    let after_arrow = after_arrow.trim_start();
    if let Some(value) = strip_word(after_arrow, "returns") {
        let value = value.trim();
        if value.is_empty() {
            return Err("call needs a non-empty result value after `returns`".to_string());
        }
        return Ok((values.to_string(), CallResult::Returns(value.to_string())));
    }
    if let Some(error) = strip_word(after_arrow, "raises") {
        let error = error.trim();
        if error.is_empty() {
            return Err("call needs a non-empty result error after `raises`".to_string());
        }
        return Ok((values.to_string(), CallResult::Raises(error.to_string())));
    }
    Err(
        "call needs a returns or raises result after `=>` (returns <value> or raises <error>)"
            .to_string(),
    )
}

struct ParsedRun {
    command: String,
    input: Value,
    result: RunResult,
}

impl ParsedRun {
    fn into_parts(self) -> (String, Value, RunResult) {
        (self.command, self.input, self.result)
    }

    fn into_step(self) -> Step {
        let (command, input, result) = self.into_parts();
        Step::Run {
            command,
            input,
            result,
        }
    }

    fn into_body(self) -> ExampleBody {
        let (command, input, result) = self.into_parts();
        ExampleBody::Run {
            command,
            input,
            result,
            then: Vec::new(),
        }
    }
}

fn parse_run_body(content: &str) -> Result<ParsedRun, String> {
    let (command, input, result) = unique_candidate(
        split_candidates(content, " with input ")
            .map(|(command, tail)| parse_run_candidate(command, tail)),
        "run needs `with input <JSON value>` after its command",
        "run has an ambiguous input split: more than one `with input` candidate parses",
    )?;
    Ok(ParsedRun {
        command,
        input,
        result,
    })
}

fn parse_run_candidate(command: &str, tail: &str) -> Result<(String, Value, RunResult), String> {
    let command = command.trim();
    if command.is_empty() {
        return Err("run needs a non-empty command before `with input`".to_string());
    }
    let (input, result) = parse_run_tail(tail)?;
    Ok((command.to_string(), input, result))
}

fn parse_run_tail(tail: &str) -> Result<(Value, RunResult), String> {
    let (input, rest) = json_prefix::<Value>(tail)
        .map_err(|error| format!("run needs a JSON input value after `with input`: {error}"))?;
    let rest = rest
        .trim_start()
        .strip_prefix("=>")
        .ok_or("run needs arrow `=>` and `prints` or `exits` after its input")?
        .trim_start();
    if let Some(after) = strip_word(rest, "prints") {
        let value = parse_json_exact::<Value>(after)
            .map_err(|error| format!("run needs a JSON value after `prints`: {error}"))?;
        return Ok((input, RunResult::Prints(value)));
    }
    if let Some(after) = strip_word(rest, "exits") {
        let code = parse_json_exact::<i64>(after)
            .map_err(|error| format!("run needs a JSON integer after `exits`: {error}"))?;
        return Ok((input, RunResult::Exits(code)));
    }
    Err(
        "run needs a prints or exits result after `=>` (prints <JSON value> or exits <integer>)"
            .to_string(),
    )
}

struct ParsedRequest {
    method: String,
    path: String,
    values: Value,
    status: u16,
    result: Value,
}

impl ParsedRequest {
    fn into_parts(self) -> (String, String, Value, u16, Value) {
        (
            self.method,
            self.path,
            self.values,
            self.status,
            self.result,
        )
    }

    fn into_step(self) -> Step {
        let (method, path, values, status, result) = self.into_parts();
        Step::Request {
            method,
            path,
            values,
            status,
            result,
        }
    }

    fn into_body(self) -> ExampleBody {
        let (method, path, values, status, result) = self.into_parts();
        ExampleBody::Request {
            method,
            path,
            values,
            status,
            result,
            then: Vec::new(),
        }
    }
}

fn parse_status(token: &str) -> Option<u16> {
    if token.is_empty() || !token.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    token.parse().ok()
}

fn parse_request_body(content: &str) -> Result<ParsedRequest, String> {
    let content = content.trim();
    let (method, rest) =
        take_token(content).ok_or("request needs a non-empty method and path before `with`")?;
    if method == "with" {
        return Err("request needs a non-empty method and path before `with`".to_string());
    }
    let after_method = rest.trim_start();
    if after_method.is_empty() || strip_word(after_method, "with").is_some() {
        return Err("request needs a non-empty path between method and `with`".to_string());
    }
    let (path, rest) = split_token(after_method);
    let after_path = rest.trim_start();
    let after_with = strip_word(after_path, "with")
        .ok_or("request needs `with` and JSON values after its path")?;
    let (values, rest) = json_prefix::<Value>(after_with)
        .map_err(|error| format!("request needs a JSON value after `with`: {error}"))?;
    let rest = rest
        .trim_start()
        .strip_prefix("=>")
        .ok_or("request needs `=> answers <integer status> <JSON value>`")?
        .trim_start();
    let rest = strip_word(rest, "answers").ok_or("request needs `answers` after `=>`")?;
    let (status_token, rest) =
        take_token(rest).ok_or("request needs an integer status after `answers`")?;
    let status =
        parse_status(status_token).ok_or("request needs an integer status after `answers`")?;
    let result = parse_json_exact::<Value>(rest)
        .map_err(|error| format!("request needs a JSON value after its status: {error}"))?;
    Ok(ParsedRequest {
        method: method.to_string(),
        path: path.to_string(),
        values,
        status,
        result,
    })
}

fn parse_test_identity(identity: &str) -> Result<TestIdentity, String> {
    const PARAMETERS_ERROR: &str =
        "test identity parameters must be a JSON array of non-empty strings";
    if identity.is_empty() {
        return Err(
            "test identity must be `<file>::<name>` or `<file>::<name>::<JSON array of non-empty parameter strings>`"
                .to_string(),
        );
    }
    let mut parts = identity.splitn(3, "::");
    let file = parts.next().unwrap_or("");
    let name = parts
        .next()
        .ok_or("test identity must be `<file>::<name>` or `<file>::<name>::<JSON array>`")?;
    if file.is_empty() || name.is_empty() {
        return Err(
            "test identity needs non-empty `<file>::<name>` or `<file>::<name>::<JSON array>`"
                .to_string(),
        );
    }
    if !valid_repo_path(file) {
        return Err(format!(
            "test identity file `{file}` needs a repo-relative path without `..` components or NUL bytes"
        ));
    }
    let parameters = match parts.next() {
        None => Vec::new(),
        Some(raw) => {
            if raw.is_empty() {
                return Err(PARAMETERS_ERROR.to_string());
            }
            let value = parse_json_exact::<Value>(raw)
                .map_err(|error| format!("{PARAMETERS_ERROR}: {error}"))?;
            let array = value
                .as_array()
                .ok_or_else(|| PARAMETERS_ERROR.to_string())?;
            let mut params = Vec::new();
            for item in array {
                let param = item.as_str().ok_or_else(|| PARAMETERS_ERROR.to_string())?;
                if param.is_empty() {
                    return Err(PARAMETERS_ERROR.to_string());
                }
                params.push(param.to_string());
            }
            params
        }
    };
    Ok(TestIdentity {
        file: file.to_string(),
        name: name.to_string(),
        parameters,
    })
}

fn parse_tests_body(content: &str) -> Result<Vec<TestIdentity>, String> {
    let value = parse_json_exact::<Value>(content)
        .map_err(|error| format!("tests needs a JSON array of test identity strings: {error}"))?;
    let array = value
        .as_array()
        .ok_or("tests needs a JSON array of test identity strings")?;
    if array.is_empty() {
        return Err("tests needs at least one test identity string".to_string());
    }
    let mut tests = Vec::new();
    for item in array {
        let identity = item
            .as_str()
            .ok_or("tests needs a JSON array of test identity strings")?;
        tests.push(parse_test_identity(identity)?);
    }
    Ok(tests)
}

fn parse_example_body(
    body: &str,
    kind: Kind,
    name: &Option<String>,
) -> Result<ExampleBody, String> {
    let body = body.trim();
    if body.is_empty() {
        return Err("example needs a body form: call, run, request or tests".to_string());
    }
    if let Some(rest) = strip_word(body, "call") {
        if name.is_none() {
            return Err("call examples require a non-empty name on their header".to_string());
        }
        let call = parse_call_body(rest)?;
        return Ok(ExampleBody::Call {
            entry: call.entry,
            values: call.values,
            result: call.result,
        });
    }
    if let Some(rest) = strip_word(body, "run") {
        let run = parse_run_body(rest)?;
        return Ok(run.into_body());
    }
    if let Some(rest) = strip_word(body, "request") {
        let request = parse_request_body(rest)?;
        return Ok(request.into_body());
    }
    if let Some(rest) = strip_word(body, "tests") {
        if kind != Kind::Unchanged {
            return Err(
                "`tests` examples must be unchanged; use `example unchanged: tests [...]`"
                    .to_string(),
            );
        }
        let tests = parse_tests_body(rest)?;
        return Ok(ExampleBody::ExistingTests { tests });
    }
    Err("example needs a body form: call, run, request or tests".to_string())
}

fn parse_step(content: &str) -> Result<Step, String> {
    let content = content.trim();
    if content == "restart" {
        return Ok(Step::Restart);
    }
    if let Some(rest) = strip_word(content, "run") {
        let run = parse_run_body(rest).map_err(|error| format!("then: {error}"))?;
        return Ok(run.into_step());
    }
    if let Some(rest) = strip_word(content, "request") {
        let request = parse_request_body(rest).map_err(|error| format!("then: {error}"))?;
        return Ok(request.into_step());
    }
    if let Some(rest) = strip_word(content, "read") {
        let (path, after) = rest
            .split_once(" => ")
            .ok_or("then: read needs `<path> => contains <JSON string>`")?;
        let path = path.trim();
        if path.is_empty() {
            return Err("then: read needs a non-empty path".to_string());
        }
        if !valid_repo_path(path) {
            return Err(format!(
                "then: read path `{path}` must be repo-relative without `..` components or NUL bytes"
            ));
        }
        let after = strip_word(after.trim_start(), "contains")
            .ok_or("then: read needs `contains <JSON string>` after `=>`")?;
        let contains = parse_json_exact::<String>(after)
            .map_err(|error| format!("then: read `contains` needs a JSON string: {error}"))?;
        return Ok(Step::Read {
            path: path.to_string(),
            contains,
        });
    }
    Err("then step must be run, request, restart or read".to_string())
}

fn parse_fact(content: &str) -> Result<(String, String), String> {
    let content = content.trim();
    let (module, imported) = content
        .split_once(" does not import ")
        .ok_or("fact needs `<module> does not import <module>`")?;
    let module = module.trim();
    let imported = imported.trim();
    if module.is_empty()
        || imported.is_empty()
        || module.chars().any(char::is_whitespace)
        || imported.chars().any(char::is_whitespace)
    {
        return Err(
            "fact needs two non-empty whitespace-free modules around ` does not import `"
                .to_string(),
        );
    }
    Ok((module.to_string(), imported.to_string()))
}

fn parse_fault(content: &str) -> Result<(String, String, String), String> {
    let content = content.trim();
    let (file, rest) = content
        .split_once(": ")
        .ok_or("fault needs `<file>: <old text> => <new text>` with JSON strings")?;
    let file = file.trim();
    if file.is_empty() {
        return Err("fault needs a non-empty repo-relative file path before `: `".to_string());
    }
    if !valid_repo_path(file) {
        return Err(format!(
            "fault file path `{file}` must be repo-relative without `..` components or NUL bytes"
        ));
    }
    let (old, rest) = json_string_prefix(rest)
        .map_err(|error| format!("fault old text must be a JSON string before `=>`: {error}"))?;
    let rest = rest
        .trim_start()
        .strip_prefix("=>")
        .ok_or("fault needs `=>` between its old and new JSON strings")?
        .trim_start();
    let (new, rest) = json_string_prefix(rest)
        .map_err(|error| format!("fault new text must be a JSON string after `=>`: {error}"))?;
    if !rest.trim().is_empty() {
        return Err("fault has trailing text after its new JSON string".to_string());
    }
    Ok((file.to_string(), old, new))
}

fn valid_repo_path(path: &str) -> bool {
    if path.is_empty() || path.contains('\0') {
        return false;
    }
    let parsed = Path::new(path);
    !parsed.is_absolute()
        && !parsed.components().any(|component| {
            matches!(
                component,
                Component::RootDir | Component::Prefix(_) | Component::ParentDir
            )
        })
}

fn parse_string_array(
    content: &str,
    field: &str,
    repo_relative: bool,
) -> Result<Vec<String>, String> {
    let value = parse_json_exact::<Value>(content).map_err(|error| {
        format!("{field}: expected a JSON array of non-empty strings ({error})")
    })?;
    let array = value
        .as_array()
        .ok_or_else(|| format!("{field}: expected a JSON array of non-empty strings"))?;
    if array.is_empty() {
        return Err(format!(
            "{field}: expected a non-empty JSON array of non-empty strings"
        ));
    }
    let mut values = Vec::new();
    for item in array {
        let text = item
            .as_str()
            .ok_or_else(|| format!("{field}: expected a JSON array of non-empty strings"))?;
        if text.is_empty() {
            return Err(format!(
                "{field}: expected non-empty strings in the JSON array"
            ));
        }
        if repo_relative && !valid_repo_path(text) {
            return Err(format!(
                "{field}: path `{text}` must be repo-relative without `..` components or NUL bytes"
            ));
        }
        values.push(text.to_string());
    }
    Ok(values)
}

fn limit_integer(value: &Value, key: &str, min: u32, max: Option<u32>) -> Result<u32, String> {
    let number = value.as_u64().ok_or_else(|| {
        format!("limits: `{key}` must be an integer JSON number without a fraction or sign")
    })?;
    if number < u64::from(min) {
        return Err(format!("limits: `{key}` must be at least {min}"));
    }
    if let Some(max) = max
        && number > u64::from(max)
    {
        return Err(format!("limits: `{key}` must be at most {max}"));
    }
    u32::try_from(number).map_err(|_| format!("limits: `{key}` is out of range"))
}

/// Keeps duplicate JSON object keys in source order because `serde_json::Value`/`Map` would collapse them before the duplicate-key check.
struct ObjectEntries(Vec<(String, Value)>);

impl<'de> Deserialize<'de> for ObjectEntries {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct ObjectEntriesVisitor;

        impl<'de> Visitor<'de> for ObjectEntriesVisitor {
            type Value = ObjectEntries;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a JSON object")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut entries = Vec::new();
                while let Some((key, value)) = map.next_entry::<String, Value>()? {
                    entries.push((key, value));
                }
                Ok(ObjectEntries(entries))
            }
        }

        deserializer.deserialize_map(ObjectEntriesVisitor)
    }
}

fn parse_limits(content: &str) -> Result<Limits, String> {
    let ObjectEntries(entries) = serde_json::from_str::<ObjectEntries>(content.trim())
        .map_err(|error| format!("limits: {error}"))?;
    if entries.is_empty() {
        return Err(
            "limits: expected a JSON object with at least one of mem_limit_mb, timeout_s, max_calls"
                .to_string(),
        );
    }
    let mut seen: Vec<&str> = Vec::new();
    for (key, _) in &entries {
        if seen.contains(&key.as_str()) {
            return Err(format!("limits: duplicate key `{key}` is not allowed"));
        }
        seen.push(key.as_str());
    }
    let mut limits = Limits {
        mem_limit_mb: None,
        timeout_s: None,
        max_calls: None,
    };
    for (key, value) in &entries {
        match key.as_str() {
            "mem_limit_mb" => {
                limits.mem_limit_mb = Some(limit_integer(
                    value,
                    key.as_str(),
                    MIN_MEM_LIMIT_MB,
                    Some(MAX_MEM_LIMIT_MB),
                )?);
            }
            "timeout_s" => {
                limits.timeout_s = Some(limit_integer(
                    value,
                    key.as_str(),
                    MIN_TIMEOUT_S,
                    Some(MAX_TIMEOUT_S),
                )?);
            }
            "max_calls" => {
                limits.max_calls = Some(limit_integer(value, key.as_str(), MIN_MAX_CALLS, None)?);
            }
            other => {
                return Err(format!(
                    "limits: unknown key `{other}`; only mem_limit_mb, timeout_s and max_calls are known"
                ));
            }
        }
    }
    Ok(limits)
}
