# PROTOTYPE, throwaway: one probe format (M1-01, question X5)

**Question.** Can one format report values from a function, a command and a web address in Python, TypeScript and Rust to a Rust program, so that different values stay different and equal values stay equal?

This code is not merged and not reused as it is. The answer is in `docs/probe-format.md` on the working branch.

```sh
cargo run --release --locked               # plain processes, about 35 seconds
cargo run --release --locked -- --sandbox  # every project process in Bubblewrap without network
cargo run --release --locked -- --sandbox ts   # one language: py, ts or rs
```

It needs Python 3.9 or later, Node 22.18 or later, Cargo and, for `--sandbox`, `bwrap` in `PATH`. It downloads nothing, writes only to a new folder in the temporary directory and to `target/` here, and exits with 0 only if every check gave the expected result.

| Path | What it is |
| --- | --- |
| `src/main.rs` | List of values, the format, the comparison, the helper that runs inside the sandbox, planted faults |
| `adapters/` | One reporter for each language |
| `fixtures/` | One small project for each language, with a function, a command and a server |
