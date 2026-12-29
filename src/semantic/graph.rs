//! Snapshot-local Python reverse call candidates. No global bare-name fallback.
use super::{Report, Unit, directory, syntax};
use serde::Serialize;
use serde_json::json;
use std::{
    collections::{BTreeMap, VecDeque},
    io,
    path::Path,
};
use tree_sitter::Tree;

#[derive(Default)]
struct Scope {
    bindings: BTreeMap<String, Option<String>>,
    calls: Vec<(String, usize, usize)>,
}
impl Scope {
    fn bind(&mut self, name: &str, to: Option<String>) {
        self.bindings
            .entry(name.to_owned())
            .and_modify(|prev| {
                if prev != &to {
                    *prev = None
                }
            })
            .or_insert(to);
    }
}
#[derive(Serialize)]
struct Symbol {
    file: usize,
    name: String,
    line: usize,
    byte: usize,
    #[serde(skip)]
    scope: Scope,
}
#[derive(Default)]
pub(super) struct Graph {
    files: Vec<(String, String, bool)>,
    symbols: Vec<Symbol>,
    exports: BTreeMap<String, Option<usize>>,
    pending: Vec<(usize, String, usize, usize, &'static str)>,
    unresolved: usize,
    observations: usize,
}
impl Graph {
    pub(super) fn collect(&mut self, tree: &Tree, text: &str, u: &Unit) -> io::Result<()> {
        let stem = u.path.strip_suffix(".py").unwrap();
        let module = stem
            .strip_suffix("/__init__")
            .unwrap_or(stem)
            .replace('/', ".");
        let file = self.files.len();
        self.files
            .push((u.path.clone(), u.sha256.clone(), u.test_candidate));
        let first = self.symbols.len();
        let mut stack: Vec<(usize, usize)> = vec![];
        let mut global = Scope::default();
        let get = |n: tree_sitter::Node| &text[n.byte_range()];
        let ok = syntax::walk(tree, |n| {
            while stack.last().is_some_and(|(_, end)| n.start_byte() >= *end) {
                stack.pop();
            }
            let index = self.symbols.len();
            let scope = match stack.last() {
                Some((id, _)) => &mut self.symbols[*id].scope,
                None => &mut global,
            };
            match n.kind() {
                "function_definition" => {
                    let Some(id) = n.child_by_field_name("name") else {
                        return false;
                    };
                    let name = get(id);
                    if name.len() > 256 {
                        return false;
                    }
                    if n.parent().is_some_and(|p| p.kind() == "module") {
                        let key = format!("{module}.{name}");
                        self.exports
                            .entry(key)
                            .and_modify(|x| *x = None)
                            .or_insert(Some(index));
                    } else {
                        scope.bind(name, None)
                    }
                    if let Some(params) = n.child_by_field_name("parameters") {
                        if params.byte_range().len() > 8192 {
                            return false;
                        }
                        let mut inner = Scope::default();
                        for token in get(params)
                            .split(|c: char| !c.is_alphanumeric() && c != '_')
                            .filter(|s| !s.is_empty())
                        {
                            inner.bind(token, None)
                        }
                        self.symbols.push(Symbol {
                            file,
                            name: name.into(),
                            line: n.start_position().row + 1,
                            byte: n.start_byte(),
                            scope: inner,
                        });
                        stack.push((index, n.end_byte()));
                    }
                }
                "import_from_statement" | "import_statement" => {
                    syntax::visit_imports(n, text, |alias, full| {
                        scope.bind(alias, Some(full.to_owned()))
                    })
                }
                "assignment"
                | "augmented_assignment"
                | "for_statement"
                | "named_expression"
                | "class_definition" => {
                    if let Some(id) = n
                        .child_by_field_name("left")
                        .or_else(|| n.child_by_field_name("name"))
                    {
                        if id.byte_range().len() > 1024 {
                            return false;
                        }
                        scope.bind(get(id), None)
                    }
                }
                "call" => {
                    if let Some(f) = n.child_by_field_name("function")
                        && f.byte_range().len() <= 256
                        && !stack.is_empty()
                    {
                        scope.calls.push((
                            get(f).into(),
                            f.start_position().row + 1,
                            f.start_byte(),
                        ));
                    } else {
                        self.unresolved += 1
                    }
                }
                _ => return true,
            }
            self.observations += 1;
            self.observations <= 300_000
        });
        if !ok {
            return Err(io::Error::other(format!(
                "Python graph limit at {} after {} observations",
                u.path, self.observations
            )));
        }
        for name in global.bindings.keys() {
            if name.len() <= 256
                && let Some(entry) = self.exports.get_mut(&format!("{module}.{name}"))
            {
                *entry = None;
            }
        }
        for id in first..self.symbols.len() {
            let local = std::mem::take(&mut self.symbols[id].scope);
            for (expr, line, byte) in local.calls {
                let (base, tail) = expr.split_once('.').unwrap_or((&expr, ""));
                if !expr
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
                {
                    self.unresolved += 1;
                    continue;
                }
                let (key, basis) = match local
                    .bindings
                    .get(base)
                    .or_else(|| global.bindings.get(base))
                {
                    Some(Some(import)) if import.len() <= 512 && !import.starts_with('.') => (
                        if tail.is_empty() {
                            import.clone()
                        } else {
                            format!("{import}.{tail}")
                        },
                        "import_spelling",
                    ),
                    None if tail.is_empty() => (format!("{module}.{expr}"), "same_file"),
                    _ => {
                        self.unresolved += 1;
                        continue;
                    }
                };
                self.pending.push((id, key, line, byte, basis));
            }
        }
        Ok(())
    }
}
pub fn affected(root: &Path, path: &str, name: &str, depth: usize) -> Result<String, String> {
    if !(1..=4).contains(&depth) {
        return Err("depth 1..4".into());
    }
    let (snapshot, hash) = crate::execution::frozen_project(root)?;
    let mut report = Report {
        authority: "syntax_candidates_only",
        coverage: "python_function_syntax",
        remaining: 64 * super::MAX_FILE,
        graph: Some(Graph::default()),
        ..Default::default()
    };
    directory(snapshot.path())
        .and_then(|d| report.scan(d, "", 0, None))
        .map_err(|e| e.to_string())?;
    let mut g = report.graph.take().unwrap();
    let seeds: Vec<_> = g
        .symbols
        .iter()
        .enumerate()
        .filter_map(|(i, s)| (g.files[s.file].0 == path && s.name == name).then_some(i))
        .collect();
    let &[seed] = seeds.as_slice() else {
        return Err("Expected one Python function in this file".into());
    };
    if !g.exports.values().any(|x| *x == Some(seed)) {
        return Err("Expected an unambiguous top-level Python function".into());
    }
    let mut incoming = BTreeMap::new();
    for (caller, key, line, byte, basis) in g.pending {
        if let Some(Some(to)) = g.exports.get(&key) {
            incoming
                .entry(*to)
                .or_insert_with(Vec::new)
                .push((caller, line, byte, basis))
        } else {
            g.unresolved += 1
        }
    }
    let mut queue = VecDeque::from([(seed, 0)]);
    let mut nodes = BTreeMap::new();
    let mut edges = vec![];
    let mut truncated = false;
    while let Some((to, d)) = queue.pop_front() {
        if nodes.contains_key(&to) {
            continue;
        }
        let s = &g.symbols[to];
        let (file, sha, test) = &g.files[s.file];
        nodes.insert(
            to,
            json!({"path":file,"sha256":sha,"test_candidate":test,"symbol":s,"distance":d}),
        );
        for &(from, line, byte, basis) in incoming.get(&to).into_iter().flatten() {
            if d == depth {
                truncated = true;
                continue;
            }
            if edges.len() == 10000 {
                return Err("More than 10000 sites, narrow the query".into());
            }
            edges.push(json!({"caller":from,"callee":to,"line":line,"byte":byte,"basis":basis}));
            queue.push_back((from, d + 1))
        }
    }
    Ok(json!({"scan":report,"tree":hash,"seed":seed,"max_depth":depth,"depth_limited":truncated,"unresolved_calls_in_scan":g.unresolved,"nodes":nodes,"edges":edges}).to_string())
}
