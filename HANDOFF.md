# Atlas RS engineering handoff

The local v0.22.0 source includes the [schedule and cache study](docs/schedule.md), the [live pilot](docs/live.md) and [paired validation and evidence hardening](docs/validation.md). The archive names, checksums and acceptance record below apply to the v0.18.0 transfer only.

## Archived v0.18.0 transfer

Prepared 2026-12-29 at 21:34 UTC for v0.18.0. Recheck branch, issue, release and access state before acting. The source snapshot stands alone without access to the upstream repository.

## What the receiving team gets

- The source archive contains Rust code, the lockfile, engineering guides, replay fixtures, tests and verification tools. Start with [README](README.md), [decision rules](LAW.md) and [current state](MEMORY.md).
- The Linux x86-64 package includes the executable and third-party notices. The optional offline package includes the same source and executable, vendored dependencies and a local Cargo configuration. Keep the project directory intact when building offline.
- The checksum file covers the three archives. Check it from the directory containing all three files with `sha256sum -c atlas-rs-0.18.0.sha256`. Obtain the expected checksums through a trusted channel.
- Archives exclude Git history, provider credentials, private checkpoints, personal host configuration and external reference checkouts. No account or repository ownership is transferred by these files.

## First acceptance check

Use a dedicated Linux x86-64 development environment. The reference build used Rust 1.100.1, Cargo, a system linker and C/C++ compilers. The offline archive includes Cargo dependencies. Install the toolchain separately. Run the following from the extracted offline project. Keep build output outside the source tree.

```bash
export CARGO_TARGET_DIR="$(mktemp -d)"
cargo build --locked --offline --release
cargo test --locked --offline
KERNEL="$CARGO_TARGET_DIR/release/atlas-kernel"
"$KERNEL" replay "$(cat fixtures/head.txt)" < fixtures/history.jsonl
"$KERNEL" discover .
```

The replay should report 25 events, phase Approved, 8,800 tokens left and applied false. This checks a simulated history. The bundled prebuilt executable can run the same replay as `./atlas-kernel`. For the source-only package, fetch locked dependencies before using offline mode. For installation and execution tests, check the [Linux prerequisites](docs/native.md) and [isolation boundaries](docs/execution.md).

## Acceptance record

| Check | Outcome |
| --- | --- |
| Rust tests | 101 passed, including a separate offline build with an empty Cargo home |
| Formatting and lint | cargo fmt and Clippy with warnings denied passed |
| Legacy Atlas verification | 273 active tests including 61 in the Bash profile |
| Host adapters | Offline Claude, Codex, OpenCode and AGY checks passed |
| Intent replays | Recorded replies produced candidates with 101, 89 and 88 active tests |
| Graph updates | [Three paired comparisons](docs/persistent-results.json) matched clean builds before and after an edit and restoration |
| Recovery | A killed writer left the previous generation readable. The next writer reclaimed the staging file. |

These counts cover overlapping suites. Avoid adding them together. External replay scripts require separate checkouts and some require Python packages. See the [measurement guide](docs/persistent.md). The release tests did not charge a model provider for new task runs. Claude participated in design review and documentation work.

## Transfer boundaries and next work

1. The repository was private at preparation time. [The milestone and child tickets](https://github.com/null0xxx/atlas-rs/issues/1) require access. The maintainer retains control of publishing, collaborator access and the repository license. No project-wide open-source license was added. Confirm distribution terms and review third-party notices before public release.
2. Configure accounts in the recipient's environment. Keep credentials outside project files. Use a disposable copy for installation tests. Never copy a live session or approve a candidate solely because a replay passed.
3. The persistent graph covers Python call candidates. The optional context policy must be selected explicitly. Review the [limitations](docs/semantic.md) before using it to guide a change.
4. Evaluate end-to-end task quality and total provider usage under matched workloads before claiming savings. Other open work includes parser isolation, configuration-aware language server integration and C++ macro handling.

## Suggested skills

Read [AGENTS.md](AGENTS.md) and the [domain rules](docs/agents/domain.md). Start with Matt Pocock's ask-matt. Use grill-with-docs and domain-modeling for design changes, wayfinder when the decision path spans sessions, to-spec and to-tickets for scoped milestones, implement and tdd for changes, diagnosing-bugs for reproductions and code-review against the agreed baseline. The skills guide engineering work and are independent of the compiled binary.
