//! Snapshot-local Python reverse call candidates. No global bare-name fallback.
use super::{Report, Unit, directory, syntax};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::{BTreeMap, VecDeque},
    io,
    path::Path,
};
use tree_sitter::Tree;

#[derive(Clone, Default)]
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
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Symbol {
    file: usize,
    pub name: String,
    pub line: usize,
    byte: usize,
    #[serde(skip)]
    scope: Scope,
}
#[derive(Default, Serialize, Deserialize)]
pub(super) struct Graph {
    files: Vec<(String, String, bool)>,
    symbols: Vec<Symbol>,
    exports: BTreeMap<String, Option<usize>>,
    pending: Vec<(usize, String, usize, usize, String)>,
    unresolved: usize,
    observations: usize,
}
impl Graph {
    pub(super) fn valid(&self, u: &Unit) -> bool {
        self.files.len() == 1
            && self.files[0].0 == u.path
            && self.files[0].1 == u.sha256
            && self.files[0].2 == u.test_candidate
            && self.observations <= 300000
            && self.unresolved <= self.observations
            && self
                .symbols
                .iter()
                .all(|s| s.file == 0 && s.name.len() <= 256)
            && self
                .exports
                .values()
                .flatten()
                .all(|&i| i < self.symbols.len())
            && self.pending.iter().all(|(i, _, _, _, basis)| {
                *i < self.symbols.len() && matches!(basis.as_str(), "same_file" | "import_spelling")
            })
    }
    pub(super) fn merge(&mut self, mut local: Graph) -> io::Result<()> {
        self.observations += local.observations;
        if self.observations > 300000 {
            return Err(io::Error::other("Python graph limit"));
        }
        self.unresolved += local.unresolved;
        let offset = self.symbols.len();
        for s in &mut local.symbols {
            s.file = self.files.len()
        }
        for (name, id) in local.exports {
            self.exports
                .entry(name)
                .and_modify(|v| *v = None)
                .or_insert(id.map(|i| i + offset));
        }
        for p in &mut local.pending {
            p.0 += offset
        }
        self.files.extend(local.files);
        self.symbols.extend(local.symbols);
        self.pending.extend(local.pending);
        Ok(())
    }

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
        let mut parents = Vec::new();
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
                        parents.push(stack.last().map(|(id, _)| *id));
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
            let calls = std::mem::take(&mut self.symbols[id].scope.calls);
            for (expr, line, byte) in calls {
                let (base, tail) = expr.split_once('.').unwrap_or((&expr, ""));
                if !expr
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
                {
                    self.unresolved += 1;
                    continue;
                }
                let binding = std::iter::successors(Some(id), |i| parents[*i - first])
                    .find_map(|scope| self.symbols[scope].scope.bindings.get(base))
                    .or_else(|| global.bindings.get(base));
                let (key, basis) = match binding {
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
                self.pending.push((id, key, line, byte, basis.into()));
            }
        }
        for symbol in &mut self.symbols[first..] {
            symbol.scope = Scope::default()
        }
        Ok(())
    }
}
#[derive(Serialize)]
pub(super) struct Impact {
    pub scan: Report,
    pub tree: crate::Id,
    pub seed: usize,
    max_depth: usize,
    pub depth_limited: bool,
    pub unresolved_calls_in_scan: usize,
    pub nodes: BTreeMap<usize, Node>,
    pub edges: Vec<Edge>,
}
#[derive(Serialize)]
pub(super) struct Node {
    pub path: String,
    pub sha256: String,
    pub test_candidate: bool,
    pub symbol: Symbol,
    pub distance: usize,
}
#[derive(Serialize)]
pub(super) struct Edge {
    pub caller: usize,
    pub callee: usize,
    pub line: usize,
    byte: usize,
    pub basis: String,
}
pub fn affected(root: &Path, path: &str, name: &str, depth: usize) -> Result<String, String> {
    Ok(json!(build(root, None, path, name, depth)?.0).to_string())
}
pub fn persistent(
    root: &Path,
    cache: &Path,
    path: &str,
    name: &str,
    depth: usize,
) -> Result<serde_json::Value, String> {
    let (graph, stats) = build(root, Some(cache), path, name, depth)?;
    Ok(json!({"graph":graph,"cache":stats}))
}
pub(super) fn build(
    root: &Path,
    cache: Option<&Path>,
    path: &str,
    name: &str,
    depth: usize,
) -> Result<(Impact, Option<super::cache::Stats>), String> {
    if !(1..=4).contains(&depth) {
        return Err("depth 1..4".into());
    }
    let cache = cache
        .map(|dir| super::cache::Cache::start(root, dir))
        .transpose()
        .map_err(|e| e.to_string())?;
    let (snapshot, hash) = crate::execution::frozen_project(root)?;
    let mut report = Report {
        authority: "syntax_candidates_only",
        coverage: "python_function_syntax",
        remaining: 64 * super::MAX_FILE,
        graph: Some(Graph::default()),
        cache,
        ..Default::default()
    };
    directory(snapshot.path())
        .and_then(|d| report.scan(d, "", 0, None))
        .map_err(|e| e.to_string())?;
    let stats = report
        .cache
        .take()
        .map(|c| c.publish())
        .transpose()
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
            Node {
                path: file.clone(),
                sha256: sha.clone(),
                test_candidate: *test,
                symbol: s.clone(),
                distance: d,
            },
        );
        for &(from, line, byte, ref basis) in incoming.get(&to).into_iter().flatten() {
            if d == depth {
                truncated = true;
                continue;
            }
            if edges.len() == 10000 {
                return Err("More than 10000 sites, narrow the query".into());
            }
            edges.push(Edge {
                caller: from,
                callee: to,
                line,
                byte,
                basis: basis.clone(),
            });
            queue.push_back((from, d + 1))
        }
    }
    Ok((
        Impact {
            scan: report,
            tree: hash,
            seed,
            max_depth: depth,
            depth_limited: truncated,
            unresolved_calls_in_scan: g.unresolved,
            nodes,
            edges,
        },
        stats,
    ))
}
