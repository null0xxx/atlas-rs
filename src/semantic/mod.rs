//! Bounded source observations. No repository tools or configuration are loaded.
mod cache;
mod focus;
mod graph;
pub use focus::{Focus, focus};
mod syntax;
pub use graph::{affected, persistent};
use rustix::fs::{CWD, Dir, Mode, OFlags, ResolveFlags, openat2};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read},
    path::Path,
};
use syntax::{inspect, language, parse};
const MAX_FILE: u64 = 1024 * 1024;
const MAX_ROWS: usize = 100_000;
fn directory(root: &Path) -> io::Result<File> {
    Ok(openat2(
        CWD,
        root,
        OFlags::DIRECTORY | OFlags::RDONLY | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )?
    .into())
}
fn open(dir: &File, name: &str) -> io::Result<File> {
    Ok(openat2(
        dir,
        name,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOFOLLOW,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
    )?
    .into())
}
fn read(file: File, left: &mut u64) -> Result<String, &'static str> {
    let m = file.metadata().map_err(|_| "metadata")?;
    if !m.is_file() || m.len() > MAX_FILE || m.len() > *left {
        return Err("size_or_type");
    }
    *left -= m.len();
    let mut s = String::new();
    file.take(m.len() + 1)
        .read_to_string(&mut s)
        .map_err(|_| "read_or_encoding")?;
    if s.len() as u64 != m.len() || s.contains('\0') {
        return Err("changed_or_binary");
    }
    Ok(s)
}
pub fn python_function(root: &Path, module: &str, name: &str) -> Result<String, String> {
    let file = directory(root)
        .and_then(|dir| open(&dir, &format!("scripts/{module}.py")))
        .map_err(|e| e.to_string())?;
    let text = read(file, &mut { MAX_FILE })?;
    let tree = parse("python", &text)?;
    let root = tree.root_node();
    // Reject shadowing even in conditional suites. This conservative check
    // may also reject unrelated local bindings.
    let mut definitions = 0;
    if !syntax::walk(&tree, |n| {
        if matches!(n.kind(), "function_definition" | "class_definition")
            && n.child_by_field_name("name")
                .is_some_and(|id| &text[id.byte_range()] == name)
        {
            definitions += 1
        }
        let binding = match n.kind() {
            "assignment" | "augmented_assignment" | "for_statement" => {
                n.child_by_field_name("left")
            }
            "named_expression" => n.child_by_field_name("name"),
            "aliased_import" => n.child_by_field_name("alias"),
            _ => None,
        };
        definitions <= 1 && binding.is_none_or(|b| &text[b.byte_range()] != name)
    }) {
        return Err("Conflicting Python bindings.".into());
    }
    let mut cursor = root.walk();
    let mut found = None;
    for node in root.named_children(&mut cursor) {
        let def = node.child_by_field_name("definition").unwrap_or(node);
        if def
            .child_by_field_name("name")
            .is_none_or(|n| &text[n.byte_range()] != name)
        {
            continue;
        }
        let original = &text[node.byte_range()];
        if found.is_some()
            || node.kind() != "function_definition"
            || node.start_position().column != 0
            || !original.starts_with("def ")
            || text.contains('\r')
            || text.starts_with('\u{feff}')
            || original.len() > 8192
            || !original.contains('\n')
            || text.find(original) != text.rfind(original)
            || def
                .child_by_field_name("body")
                .is_none_or(|b| b.named_child_count() == 0)
        {
            return Err("Unsupported or ambiguous Python definition.".into());
        }
        found = Some(original.to_owned());
    }
    found.ok_or_else(|| format!("Expected exactly one top-level {module}.{name}."))
}
#[derive(Serialize)]
struct Unit {
    path: String,
    language: &'static str,
    sha256: String,
    test_candidate: bool,
    symbols: Vec<syntax::Symbol>,
    calls: Vec<syntax::Call>,
}
#[derive(Default, Serialize)]
struct Report {
    authority: &'static str,
    partial: bool,
    issue_count: usize,
    coverage: &'static str,
    excluded: usize,
    unrecognized: usize,
    manifests: Vec<String>,
    languages: BTreeMap<&'static str, usize>,
    issues: Vec<(String, &'static str)>,
    units: Vec<Unit>,
    #[serde(skip)]
    entries: usize,
    #[serde(skip)]
    remaining: u64,
    #[serde(skip)]
    rows: usize,
    #[serde(skip)]
    graph: Option<graph::Graph>,
    #[serde(skip)]
    cache: Option<cache::Cache>,
}
impl Report {
    fn issue(&mut self, path: String, reason: &'static str) {
        self.partial = true;
        self.issue_count += 1;
        if self.issues.len() < 100 {
            self.issues.push((path, reason))
        }
    }
    fn scan(
        &mut self,
        dir: File,
        prefix: &str,
        depth: usize,
        target: Option<(&str, &str)>,
    ) -> io::Result<()> {
        let mut names = vec![];
        for item in Dir::read_from(&dir)? {
            let item = item?;
            self.entries += 1;
            if self.entries > 50000 {
                return Err(io::Error::other("entry limit"));
            }
            let Ok(name) = item.file_name().to_str() else {
                self.issue(prefix.into(), "encoding");
                continue;
            };
            if name == "." || name == ".." {
                continue;
            }
            if name.starts_with('.')
                || matches!(
                    name,
                    "node_modules"
                        | "target"
                        | "__pycache__"
                        | "vendor"
                        | "build"
                        | "dist"
                        | "venv"
                )
            {
                self.excluded += 1;
                continue;
            }
            if name.chars().any(char::is_control) || prefix.len() + name.len() > 512 {
                self.issue(prefix.into(), "path");
                continue;
            }
            names.push(name.to_owned());
        }
        names.sort();
        for name in names {
            let path = format!("{prefix}{name}");
            let Ok(f) = open(&dir, &name) else {
                self.issue(path, "link_or_open");
                continue;
            };
            let meta = f.metadata()?;
            if meta.is_dir() {
                if depth == 32 {
                    self.issue(path, "depth")
                } else {
                    self.scan(f, &format!("{path}/"), depth + 1, target)?
                }
                continue;
            }
            if !meta.is_file() {
                self.issue(path, "special");
                continue;
            }
            if matches!(
                name.as_str(),
                "Cargo.toml"
                    | "pyproject.toml"
                    | "requirements.txt"
                    | "setup.py"
                    | "package.json"
                    | "tsconfig.json"
                    | "go.mod"
                    | "go.work"
                    | "composer.json"
                    | "pom.xml"
                    | "build.gradle"
                    | "build.gradle.kts"
                    | "CMakeLists.txt"
                    | "Makefile"
                    | "Gemfile"
                    | "mix.exs"
                    | "Package.swift"
                    | "build.zig"
                    | "pubspec.yaml"
            ) || name.ends_with(".csproj")
            {
                self.manifests.push(path.clone());
            }
            let Some(lang) = language(&path) else {
                self.unrecognized += 1;
                continue;
            };
            if self.graph.is_some() && !path.ends_with(".py") {
                self.excluded += 1;
                continue;
            }
            let text = match read(f, &mut self.remaining) {
                Ok(s) => s,
                Err(e) => {
                    self.issue(path, e);
                    continue;
                }
            };
            let test_candidate = path
                .split('/')
                .any(|p| matches!(p, "tests" | "test" | "__tests__" | "spec"))
                || name.starts_with("test_")
                || name.contains(".test.")
                || name.contains(".spec.")
                || name.ends_with("_test.go")
                || name.ends_with("Test.java");
            let mut unit = Unit {
                path,
                language: lang,
                sha256: format!("{:x}", Sha256::digest(text.as_bytes())),
                test_candidate,
                symbols: vec![],
                calls: vec![],
            };
            if let Some(cache) = self.cache.as_mut() {
                if let Some(local) = cache.lookup(&unit) {
                    cache.record(&unit, &local)?;
                    self.graph.as_mut().unwrap().merge(local)?;
                    *self.languages.entry(lang).or_default() += 1;
                    continue;
                }
                cache.stats.parsed += 1;
            }
            let tree = match parse(lang, &text) {
                Ok(t) => t,
                Err(e) => {
                    self.issue(unit.path, e);
                    continue;
                }
            };
            if let Some(g) = self.graph.as_mut() {
                let mut local = graph::Graph::default();
                local.collect(&tree, &text, &unit)?;
                if let Some(cache) = self.cache.as_mut() {
                    cache.record(&unit, &local)?
                }
                g.merge(local)?;
                *self.languages.entry(lang).or_default() += 1;
                continue;
            }
            if !inspect(&tree, &text, &mut unit, target, &mut self.rows) {
                if self.rows > MAX_ROWS {
                    return Err(io::Error::other(
                        "index exceeds 100000 rows, narrow project root",
                    ));
                }
                self.rows -= unit.symbols.len() + unit.calls.len();
                self.issue(unit.path, "symbol_or_alias_limit");
                continue;
            }
            *self.languages.entry(lang).or_default() += 1;
            if target.is_none() || !unit.symbols.is_empty() || !unit.calls.is_empty() {
                self.units.push(unit)
            }
        }
        Ok(())
    }
}
pub fn report(root: &Path, target: Option<(&str, &str)>) -> Result<String, String> {
    if target.is_some_and(|(path, name)| path.len() > 512 || name.is_empty() || name.len() > 256) {
        return Err("Invalid target length".into());
    }
    let mut r = Report {
        authority: "syntax_candidates_only",
        coverage: "supported_files_only",
        remaining: 96 * MAX_FILE,
        ..Default::default()
    };
    directory(root)
        .and_then(|d| r.scan(d, "", 0, target))
        .map_err(|e| e.to_string())?;
    if let Some((path, _)) = target
        && r.units
            .iter()
            .filter(|u| u.path == path)
            .map(|u| u.symbols.len())
            .sum::<usize>()
            != 1
    {
        return Err("Missing, unreadable or ambiguous target. Run discover first.".into());
    }
    serde_json::to_string(&r).map_err(|e| e.to_string())
}
