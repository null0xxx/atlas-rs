# v0.17 • Project Discovery and Change Impact

[Seven Graphify architecture decisions](graphify.md) · [Rust code](../src/semantic/mod.rs) · [Graph construction](../src/semantic/graph.rs)

## Usage

Three queries run on a copy of the old Atlas without a host, API or network.

```sh
./atlas-kernel discover /path/to/atlas-orchestrator
./atlas-kernel impact /path/to/atlas-orchestrator scripts/runcheck.py green
./atlas-kernel affected /path/to/atlas-orchestrator scripts/runcheck.py green 3
```

- **discover** returns manifest paths, languages, file SHA-256 hashes, known definitions, their kinds, lines and byte ranges. Line numbering starts at 1. Byte offsets start at 0, and the end of a range is exclusive. Test candidates are selected by file name and path. We do not execute manifest contents. Supported languages are Python, Rust, Go, JavaScript/JSX, TypeScript/TSX, Java, PHP and selected C++ extensions.
- **impact** requires a name that is unique within the file. It searches for direct call candidates in the same grammar. name_only is a name match, same_file is a simple call within the same file, and import_spelling is an entry that corresponds to a Python absolute import. Imports are read at file scope here. Shadowing can produce a false match. Callback passing, macro calls and dynamic calls often do not appear.
- **affected** uses a private snapshot and an unambiguous top-level Python function. It shows the reverse graph to a depth of 1–4 steps, with each call site and distance. The nodes keys and edges numbers are valid within a single response. The direction of edges is from caller to callee. depth_limited indicates incoming edges at the boundary. unresolved_calls_in_scan is the number of unlinked calls in the entire scan. This includes calls into other libraries. The number does not measure missed callers of a particular function.

## Where the Trust Boundary Lies

[Tree-sitter](https://tree-sitter.github.io/tree-sitter/using-parsers/2-basic-parsing.html) gives us syntax nodes and text boundaries. When a tree is damaged, we skip the file and flag it in the report. Even a clean tree cannot confirm compilation or function behavior. Instead of the old text search, ask and draft check the top-level Python function node on a verified copy. A multiline signature is allowed. Decorators, async, duplicates, some forms of shadowing, BOM, CRLF and regions larger than 8192 bytes are rejected. The conservative check may also reject an independent inner name. No authorization for changes in other languages has been added.

[LSP](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/) is a protocol. A language server's response depends on open documents, configuration and the index. A server response and the result of an executable test are different kinds of evidence. We checked the [CPython AST](https://docs.python.org/3/library/ast.html) and compile separately. compile checks the syntax and compilation rules of the selected interpreter. It cannot check every import, type and result. Checking Rust may run a [Cargo build script](https://doc.rust-lang.org/cargo/reference/build-scripts.html). For this reason, discover, impact and affected do not invoke a compiler, a language server or a project script. The Pyright experiment is a separate tool for a trusted copy.

## Measurements on Linux

| Project and commit | Indexed files | Symbols | Unprocessed syntax | Matches with CPython |
|---|---:|---:|---:|---:|
| atlas-orchestrator d66321e | 255 | 8,246 | 0 | 8,246 |
| LENREK adaf338 | 12 | 617 | 0 | 33 |
| WOW 7012fbf | 200 | 7,317 | 4 | 7,316 |
| AIWorkHub f71bb61 | 2,637 | 67,771 | 26 | 64,536 |
| Graphify e235b99 | 968 | 17,175 | 1 | 17,029 |

On all five projects, the JSON from two consecutive discover runs was byte-for-byte identical. CPython 3.14.8 compiled the 3,893 successfully indexed Python files without executing them. For each file, we compared the sets of functions and classes as (name, start line) pairs. There were 97,160 pairs in common. This experiment does not measure call accuracy or missed files. The grammar reported errors on 31 files. These include a C++ example with doctest macros in Graphify and four C++ files in WOW. This is not evidence that the projects fail to compile.

- For Atlas green, Pyright 1.1.414 returned 1 reference with one file open. In a separate session with 16 files open, it returned 30. The additional files were preselected from the scripts and tests directories by the text `green(`. This is therefore a test of session sensitivity. The 30 (file, line) pairs from the second session matched the 29 import candidates and 1 local candidate from impact. This accuracy must not be generalized to all projects.
- For the same function, affected found 30, 22 and 7 distinct nodes at distances 1, 2 and 3. Including the starting function, there are 60 nodes and 65 call sites. The search stopped at the depth limit. For affected_nodes in Graphify's graphify/affected.py file, the corresponding result is 34, 25, 7 and 73 sites. More distant links may exist in both cases.
- For scan_workspace in LENREK's src/store.rs file, impact found 32 possible calls in 4 files. LENREK passed cargo check --locked --offline. The attribution of all 32 calls was not separately confirmed by type.
- In one /usr/bin/time measurement each, discover on the old Atlas took 0.89 s with a peak RSS of 10,612 KiB. affected took 1.25 s and 12,488 KiB. discover on AIWorkHub took 14.16 s and 50,652 KiB. affected on Graphify took 2.32 s and 35,768 KiB. These are indicative results. We have not ruled out the influence of hardware or background load.

## Limitations

discover and impact read the current tree. Files may change during a scan. Linux openat2 blocks symbolic links and crossing into child mounts. .gitignore is not processed. Hidden names, node_modules, target, __pycache__, vendor, build, dist and venv are skipped. excluded counts skipped entries, including whole directories. unrecognized also covers unknown extensions. partial=false means that no processing error was recorded in the selected scope. Coverage is always limited. issue_count is the full count, and issues holds the first 100 examples.

The limits are 1 MiB per file, 96 MiB of source text, 32 levels, 50,000 entries when counting directories and 100,000 lines in the index. affected is additionally subject to the snapshot rules of 64 MiB and 12,000 entries, and has limits of 300,000 observations and 10,000 returned edges. These numbers do not amount to a hard memory limit. The Tree-sitter work limit is checked through a callback. The parser runs in the same process. No separate sandbox or strict wall-clock limit has been added. Isolation in a separate process for untrusted, very large material is future work.

## Reproduction

```sh
cargo build --release --locked
K=target/release/atlas-kernel
python3 -I tools/check_semantic.py "$K" "$ATLAS" "$GRAPHIFY" "$LENREK" "$WOW" "$AIWORKHUB"
timeout 60 python3 -I tools/compare_pyright.py "$K" "$ATLAS" "$PYRIGHT_LANGSERVER"
python3 -I tools/check_intent.py "$K" "$ATLAS"
python3 -I tools/check_native.py "$K" "$ATLAS"
python3 -I tools/check_release.py "$K" "$ATLAS"
```

The variables point to trusted checkouts corresponding to the table and to a separately installed pyright-langserver. The Python comparison scripts are development tools. They do not replace the isolated verifier.
