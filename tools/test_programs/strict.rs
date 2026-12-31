//! PROTOTYPE for ticket M1-53 (X10): can Rust recognize a strict comparison in the text of an example test?
//! It does not search for a word. It reads four fields from fixed lines, writes the whole text again and compares every byte.
//! usage: strict write <pytest|unittest|vitest|node|jest|cargo> <test> <module> <function> <arguments> <wanted> [type]
//!        strict read < text
use std::io::Read;
const SAME: &str = include_str!("same.py.txt");
const SAME_JS: &str = include_str!("same.js.txt");
type Parts<'a> = [&'a str; 6]; // test, module, function, arguments, wanted value, type
fn write(program: &str, [test, module, function, args, want, ty]: Parts) -> Option<String> {
    Some(match program {
        "pytest" => format!("{SAME}\n\ndef {test}():\n    from {module} import {function}\n    assert same({function}({args}), {want})\n"),
        "unittest" => format!("import unittest\n\n\n{SAME}\n\nclass Example(unittest.TestCase):\n    def {test}(self):\n        from {module} import {function}\n        self.assertTrue(same({function}({args}), {want}))\n"),
        "vitest" => format!("import {{ test }} from 'vitest';\nimport assert from 'node:assert/strict';\nimport {{ {function} }} from '{module}';\n\n{SAME_JS}\ntest('{test}', () => {{\n  assert.ok(same({function}({args}), {want}));\n}});\n"),
        "node" => format!("import {{ test }} from 'node:test';\nimport assert from 'node:assert/strict';\nimport {{ {function} }} from '{module}';\n\n{SAME_JS}\ntest('{test}', () => {{\n  assert.ok(same({function}({args}), {want}));\n}});\n"),
        "jest" => format!("const assert = require('node:assert/strict');\nconst {{ {function} }} = require('{module}');\n\n{SAME_JS}\ntest('{test}', () => {{\n  assert.ok(same({function}({args}), {want}));\n}});\n"),
        "cargo" => format!("use {module}::{function};\n\n#[test]\nfn {test}() {{\n    let want: {ty} = {want};\n    let got: {ty} = {function}({args});\n    assert_eq!(format!(\"{{got:?}}\"), format!(\"{{want:?}}\"));\n}}\n"),
        _ => return None,
    })
}
fn word(s: &str) -> bool { s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') }
fn between<'a>(text: &'a str, a: &str, b: &str) -> Option<&'a str> { text.lines().find_map(|l| l.strip_prefix(a)?.strip_suffix(b)) }
/// Reads literals only: no call, no name, no operator but a minus directly before a number. It also refuses a literal whose
/// written value is not the value that the language compares, such as 9007199254740993 in JavaScript, or one key twice.
struct Reader<'a> { c: Vec<char>, i: usize, program: &'a str, digits: usize }
impl Reader<'_> {
    fn js(&self) -> bool { matches!(self.program, "vitest" | "node" | "jest") }
    fn py(&self) -> bool { matches!(self.program, "pytest" | "unittest") }
    fn peek(&self) -> char { self.c.get(self.i).copied().unwrap_or('\0') }
    fn space(&mut self) { while self.peek() == ' ' { self.i += 1 } }
    fn eat(&mut self, w: &str) -> bool {
        let w: Vec<char> = w.chars().collect();
        let yes = self.c[self.i..].starts_with(&w);
        if yes { self.i += w.len() }
        yes
    }
    fn text(&mut self) -> Option<String> {
        let q = self.peek();
        if q != '"' && (q != '\'' || self.program == "cargo") { return None; }
        self.i += 1;
        let start = self.i;
        while self.peek() != q {
            // JavaScript drops the backslash of an unknown escape without a word, so '\\d' would be d
            if self.js() && self.peek() == '\\' && !self.c.get(self.i + 1).is_some_and(|c| "nrtbfv'\"\\xu".contains(*c)) { return None; }
            self.i += if self.peek() == '\\' { 2 } else { 1 }; if self.i >= self.c.len() { return None; } }
        self.i += 1;
        (!matches!(self.peek(), '"' | '\'')).then(|| self.c[start..self.i - 1].iter().collect())
    }
    fn number(&mut self) -> Option<String> {
        self.eat("-");
        let start = self.i;
        while self.peek().is_ascii_alphanumeric() || matches!(self.peek(), '_' | '.') || (matches!(self.peek(), '-' | '+') && matches!(self.c[self.i - 1], 'e' | 'E')) { self.i += 1 }
        let mut n: String = self.c[start..self.i].iter().filter(|c| **c != '_').collect();
        let mut whole = !self.js();
        if self.js() && n.ends_with('n') { n.pop(); whole = true; if !n.bytes().all(|b| b.is_ascii_digit()) { return None; } }
        if self.program == "cargo" && let Some(t) = ["i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize"].iter().find(|t| n.ends_with(**t)) { n.truncate(n.len() - t.len()); if !n.bytes().all(|b| b.is_ascii_digit()) { return None; } }
        if !n.starts_with(|c: char| c.is_ascii_digit()) || !n.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'-' | b'+')) || (n.len() > 1 && n.starts_with('0') && n.as_bytes()[1].is_ascii_digit()) { return None; }
        let value: f64 = n.parse().ok()?;
        if whole && n.bytes().all(|b| b.is_ascii_digit()) { return Some(n); } // whole numbers of any size
        // a floating point number: so few digits always survive, and the size stays inside the type
        let digits = n.split(['e', 'E']).next()?.replace('.', "");
        let digits = digits.trim_start_matches('0').trim_end_matches('0');
        let (low, high) = if self.digits == 6 { (1e-30, 1e30) } else { (1e-300, 1e300) };
        (digits.len() <= self.digits && (digits.is_empty() || (low..high).contains(&value))).then_some(n)
    }
    fn items(&mut self, end: char, one: &mut dyn FnMut(&mut Self) -> bool) -> Option<(usize, bool)> {
        let (mut n, mut comma) = (0, false);
        loop {
            self.space();
            if self.peek() == end { self.i += 1; return Some((n, comma)); }
            if n > 0 && !comma || !one(self) { return None; }
            n += 1; self.space(); comma = self.eat(",");
        }
    }
    fn value(&mut self) -> bool {
        self.space();
        let c = self.peek();
        if c.is_ascii_digit() || c == '-' { return self.number().is_some(); }
        if c == '"' || c == '\'' { return self.text().is_some_and(|_| self.program != "cargo"); }
        if self.eat("[") { return self.program != "cargo" && self.items(']', &mut |r| r.value()).is_some(); }
        if self.eat("(") { return self.items(')', &mut |r| r.value()).is_some_and(|(n, comma)| if self.js() { n == 1 && !comma } else { n != 1 || comma }); }
        if c == '{' && self.program != "cargo" {
            self.i += 1;
            let mut keys: Vec<(bool, String)> = Vec::new();
            return self.items('}', &mut |r| {
                let word_at = r.i;
                let key = if matches!(r.peek(), '"' | '\'') { r.text().filter(|t| !t.contains('\\')).map(|t| (true, t)) }
                    else if r.js() { while r.peek().is_ascii_alphanumeric() || r.peek() == '_' { r.i += 1 } Some((true, r.c[word_at..r.i].iter().collect())).filter(|(_, w): &(bool, String)| word(w)) }
                    else { r.number().filter(|n| n.bytes().all(|b| b.is_ascii_digit())).map(|_| (false, r.c[word_at..r.i].iter().collect())) };
                let Some(key) = key else { return false };
                if key.1 == "__proto__" || key.1.contains('_') && !key.0 || key.1 == "-0" || keys.iter().any(|k| k.0 != key.0 || k.1 == key.1) { return false; }
                keys.push(key); r.space();
                r.eat(":") && r.value()
            }).is_some();
        }
        if self.py() && self.eat("b") { return self.text().is_some(); } // bytes
        if self.program == "cargo" {
            if self.eat("vec![") { return self.items(']', &mut |r| r.value()).is_some(); }
            if self.eat("String::from(") { return self.text().is_some() && self.eat(")"); }
            for w in ["Some(", "Ok(", "Err("] { if self.eat(w) { return self.items(')', &mut |r| r.value()).is_some_and(|(n, _)| n == 1); } }
        }
        let names: &[&str] = if self.py() { &["None", "True", "False"] } else if self.js() { &["null", "undefined", "true", "false", "NaN", "Infinity"] } else { &["true", "false", "None"] };
        names.iter().any(|w| self.eat(w)) && !(self.peek().is_ascii_alphanumeric() || matches!(self.peek(), '_' | '"' | '\'' | '(' | '['))
    }
}
/// The wanted value, or with `args` several values, in Python also with names, in Rust also borrowed.
fn literals(program: &str, s: &str, args: bool, digits: usize) -> bool {
    if s.contains(['\n', '\r']) { return false; }
    let mut r = Reader { c: s.chars().collect(), i: 0, program, digits };
    if !args { return r.value() && r.i == r.c.len(); }
    r.c.push('\n'); // stands for the closing bracket
    r.items('\n', &mut |r| {
        let start = r.i;
        if r.py() { while r.peek().is_ascii_alphanumeric() || r.peek() == '_' { r.i += 1 } if r.i == start || r.c[start].is_ascii_digit() || !r.eat("=") { r.i = start } }
        if r.program == "cargo" && r.eat("&") && r.eat("[") { return r.items(']', &mut |r| r.value()).is_some(); }
        if r.program == "cargo" && r.peek() == '"' { return r.text().is_some(); }
        r.value()
    }).is_some_and(|_| r.i == r.c.len())
}
fn known_type(s: &str) -> bool {
    let names = ["i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "f32", "f64", "bool", "char", "String", "Vec", "Option", "Result"];
    !s.is_empty() && s.split(|c| "<>()[],; ".contains(c)).filter(|w| !w.is_empty()).all(|w| names.contains(&w) || w.bytes().all(|b| b.is_ascii_digit()))
}
/// The program whose fixed shape this text has, letter by letter.
fn read(text: &str) -> Option<&'static str> {
    ["pytest", "unittest", "vitest", "node", "jest", "cargo"].into_iter().find(|p| fields(p, text).is_some_and(|f| write(p, f).as_deref() == Some(text)))
}
fn fields<'a>(program: &str, text: &'a str) -> Option<Parts<'a>> {
    let (test, (module, function), call, end, mut ty) = match program {
        "pytest" => (between(text, "def test", "():")?, between(text, "    from ", "")?.split_once(" import ")?, "    assert same(", ")", ""),
        "unittest" => (between(text, "    def test", "(self):")?, between(text, "        from ", "")?.split_once(" import ")?, "        self.assertTrue(same(", "))", ""),
        "vitest" | "node" => (between(text, "test('test", "', () => {")?, text.lines().find_map(|l| { let (f, m) = l.strip_prefix("import { ")?.strip_suffix("';")?.split_once(" } from '")?; (f != "test").then_some((m, f)) })?, "  assert.ok(same(", "));", ""),
        "jest" => (between(text, "test('test", "', () => {")?, { let (f, m) = between(text, "const { ", "');")?.split_once(" } = require('")?; (m, f) }, "  assert.ok(same(", "));", ""),
        _ => (between(text, "fn test", "() {")?, between(text, "use ", ";")?.rsplit_once("::")?, "", "", ""),
    };
    // `test` lost its first four letters above, take the whole word from the text again
    let at = test.as_ptr() as usize - text.as_ptr() as usize; let test = &text[at - 4..at + test.len()];
    let digits = if program == "cargo" && text.contains("f32") { 6 } else { 15 };
    let (args, want) = if program == "cargo" {
        let (t, want) = between(text, "    let want: ", ";")?.split_once(" = ")?; ty = t;
        (between(text, "    let got: ", ");")?.strip_prefix(t)?.strip_prefix(" = ")?.strip_prefix(function)?.strip_prefix('(')?, want)
    } else {
        // the place between the arguments and the wanted value is the only one where both sides are made of literals
        let inner = between(text, call, end)?.strip_prefix(function)?.strip_prefix('(')?;
        inner.match_indices("), ").map(|(i, _)| (&inner[..i], &inner[i + 3..])).find(|(a, w)| literals(program, a, true, digits) && literals(program, w, false, digits))?
    };
    let taken = ["same", "self", "unittest", "test", "assert", "assert_eq", "Object", "Array", "Function", "globalThis", "Reflect", "String", "TypeError", "require", "format", "vec", "std", "want", "got", "core", "b"];
    let path_ok = match program {
        "pytest" | "unittest" => module.split('.').all(word) && module != "unittest",
        "cargo" => module.split("::").all(word) && module.split("::").next() != Some("std") && known_type(ty),
        _ => (module.starts_with("./") || module.starts_with("../")) && module.chars().all(|c| c.is_ascii_alphanumeric() || "_-./".contains(c)),
    };
    let shadow = matches!(program, "node" | "vitest" | "jest") && matches!(function, "undefined" | "Infinity" | "NaN");
    // A use declaration can bring a function and a type alias into scope together.
    let lower = program != "cargo" || (!known_type(function) && function.chars().all(|c| !c.is_ascii_uppercase()));
    (word(test) && word(function) && lower && !shadow && !taken.contains(&function) && function != test && path_ok && literals(program, args, true, digits) && literals(program, want, false, digits)).then_some([test, module, function, args, want, ty])
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().is_some_and(|x| x == "write") {
        let f = |i: usize| a.get(i).map_or("", |s| s.as_str());
        print!("{}", write(f(1), [f(2), f(3), f(4), f(5), f(6), f(7)]).expect("unknown program"));
        return;
    }
    let mut text = String::new();
    if std::io::stdin().read_to_string(&mut text).is_err() { println!("not recognized"); return; }
    let loose = ["assertEqual", " == ", "approx", "assertAlmostEqual", "assertCountEqual", "toEqual", "toStrictEqual", "toMatchObject", "toBeCloseTo", ".equal(", ".deepEqual(", "JSON.stringify", "assert_eq!"];
    match read(&text) {
        Some(p) => println!("strict: fixed shape for {p}"),
        None => println!("not recognized, the sentence of E3 stands. Seen: {}", loose.iter().filter(|w| text.contains(**w)).copied().collect::<Vec<_>>().join(", ")),
    }
}
