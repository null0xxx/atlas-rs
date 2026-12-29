use super::{MAX_ROWS, Unit};
use serde::Serialize;
use std::{collections::BTreeSet, ops::ControlFlow, path::Path};
use tree_sitter::{Node, ParseOptions, Parser, Tree};

pub(super) fn language(path: &str) -> Option<&'static str> {
    Some(match Path::new(path).extension()?.to_str()? {
        "py" | "pyi" => "python",
        "rs" => "rust",
        "go" => "go",
        "js" | "jsx" | "mjs" | "cjs" => "javascript",
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "tsx",
        "java" => "java",
        "php" => "php",
        "cpp" | "cc" | "cxx" | "hpp" | "hh" => "cpp",
        _ => return None,
    })
}
pub(super) fn parse(lang: &str, text: &str) -> Result<Tree, &'static str> {
    let grammar = match lang {
        "python" => tree_sitter_python::LANGUAGE,
        "rust" => tree_sitter_rust::LANGUAGE,
        "go" => tree_sitter_go::LANGUAGE,
        "javascript" => tree_sitter_javascript::LANGUAGE,
        "typescript" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
        "tsx" => tree_sitter_typescript::LANGUAGE_TSX,
        "java" => tree_sitter_java::LANGUAGE,
        "php" => tree_sitter_php::LANGUAGE_PHP,
        "cpp" => tree_sitter_cpp::LANGUAGE,
        _ => return Err("unknown"),
    };
    let mut parser = Parser::new();
    parser
        .set_language(&grammar.into())
        .map_err(|_| "grammar")?;
    let mut steps = 0;
    let mut limit = |_: &tree_sitter::ParseState| {
        steps += 1;
        if steps > 50000 {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    };
    let bytes = text.as_bytes();
    let tree = parser
        .parse_with_options(
            &mut |i, _| bytes.get(i..).unwrap_or_default(),
            None,
            Some(ParseOptions::new().progress_callback(&mut limit)),
        )
        .ok_or("parser_limit")?;
    if tree.root_node().has_error() {
        Err("syntax")
    } else {
        Ok(tree)
    }
}
#[derive(Serialize)]
pub(super) struct Symbol {
    name: String,
    kind: String,
    line: usize,
    end_line: usize,
    bytes: std::ops::Range<usize>,
}
#[derive(Serialize)]
pub(super) struct Call {
    line: usize,
    byte: usize,
    basis: &'static str,
}

fn definition(n: Node) -> Option<Node> {
    match n.kind() {
        "variable_declarator"
            if matches!(
                n.child_by_field_name("value")?.kind(),
                "arrow_function" | "function_expression"
            ) => {}
        "function_definition" if n.child_by_field_name("declarator").is_some() => {
            let mut d = n.child_by_field_name("declarator")?;
            for _ in 0..12 {
                if let Some(inner) = d.child_by_field_name("declarator") {
                    d = inner
                } else {
                    return Some(d.child_by_field_name("name").unwrap_or(d));
                }
            }
            return None;
        }
        "function_definition"
        | "function_item"
        | "function_declaration"
        | "method_declaration"
        | "method_definition"
        | "constructor_declaration"
        | "class_definition"
        | "class_declaration"
        | "interface_declaration"
        | "class_specifier"
        | "struct_specifier"
        | "struct_item"
        | "enum_item"
        | "trait_item"
        | "type_spec"
        | "type_alias_declaration" => {}
        _ => return None,
    }
    n.child_by_field_name("name")
}
// Import spellings are file-wide hints only. Scope and rebinding remain unresolved.
pub(super) fn visit_imports(n: Node, text: &str, mut visit: impl FnMut(&str, &str)) {
    let get = |x: Node| &text[x.byte_range()];
    let base = n.child_by_field_name("module_name").map(get);
    if base.is_some_and(|b| b.len() > 512) {
        return;
    }
    let mut c = n.walk();
    for child in n.children_by_field_name("name", &mut c) {
        let original = child.child_by_field_name("name").unwrap_or(child);
        let imported = get(original);
        let alias = child
            .child_by_field_name("alias")
            .map(get)
            .unwrap_or(imported);
        let full = match base {
            Some(b) => format!("{b}.{imported}"),
            None => imported.to_owned(),
        };
        visit(alias, &full);
    }
}
fn imports(n: Node, text: &str, module: &str, name: &str, out: &mut BTreeSet<String>) {
    visit_imports(n, text, |alias, full| {
        if full == module {
            out.insert(format!("{alias}.{name}"));
        }
        if full == format!("{module}.{name}") {
            out.insert(alias.to_owned());
        }
    });
}
pub(super) fn walk(tree: &Tree, mut visit: impl FnMut(Node) -> bool) -> bool {
    let mut c = tree.walk();
    loop {
        if !visit(c.node()) {
            return false;
        }
        if c.goto_first_child() {
            continue;
        }
        while !c.goto_next_sibling() {
            if !c.goto_parent() {
                return true;
            }
        }
    }
}
pub(super) fn inspect(
    tree: &Tree,
    text: &str,
    u: &mut Unit,
    target: Option<(&str, &str)>,
    rows: &mut usize,
) -> bool {
    let mut aliases = BTreeSet::new();
    if let Some((path, name)) = target
        && u.language == "python"
        && let Some(module) = path.strip_suffix(".py")
    {
        let module = module.trim_end_matches("/__init__").replace('/', ".");
        if !walk(tree, |n| {
            if matches!(n.kind(), "import_statement" | "import_from_statement") {
                imports(n, text, &module, name, &mut aliases)
            }
            aliases.len() <= 4096
        }) {
            return false;
        }
    }
    walk(tree, |n| {
        if let Some(id) = definition(n) {
            let label = &text[id.byte_range()];
            if label.len() > 256 {
                return false;
            }
            if target.is_none_or(|(p, s)| p == u.path && s == label) {
                u.symbols.push(Symbol {
                    name: label.into(),
                    kind: n.kind().into(),
                    line: n.start_position().row + 1,
                    end_line: n.end_position().row + 1,
                    bytes: n.byte_range(),
                });
                *rows += 1;
            }
        }
        if let Some((path, name)) = target
            && language(path) == Some(u.language)
            && matches!(
                n.kind(),
                "call"
                    | "call_expression"
                    | "method_invocation"
                    | "function_call_expression"
                    | "member_call_expression"
                    | "scoped_call_expression"
            )
            && let Some(f) = n
                .child_by_field_name("function")
                .or_else(|| n.child_by_field_name("name"))
        {
            if f.byte_range().len() > 1024 {
                return true;
            }
            let expr = &text[f.byte_range()];
            let basis = if aliases.contains(expr) {
                "import_spelling"
            } else if expr == name && path == u.path {
                "same_file"
            } else if expr.rsplit(['.', ':', '>']).next() == Some(name) {
                "name_only"
            } else {
                return true;
            };
            u.calls.push(Call {
                line: f.start_position().row + 1,
                byte: f.start_byte(),
                basis,
            });
            *rows += 1;
        }
        *rows <= MAX_ROWS
    })
}
