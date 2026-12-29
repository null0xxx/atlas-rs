# Atlas RS

Start with [MEMORY.md](MEMORY.md) for the current handoff and [LAW.md](LAW.md) for the kernel's decision rules. Check the working tree and recent commits before editing. Keep the handoff current when a milestone changes.

- Keep the original Atlas v5 checkout separate. Use disposable copies for installation tests.
- Preserve independent single-host operation, mandatory critics, evidence checks and durable accounting. A model response alone cannot establish a test verdict.
- Prefer Georgian for user-facing explanations and documentation. The project owner prioritizes correctness and continuity over minimizing usage.
- Run `cargo fmt --check`, `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings` for Rust changes. See `tools/audit.sh` for the extended Linux audit. Distinguish recorded replays from live model calls.
- Keep credentials, account configuration, private host traces and working checkpoints outside Git. Record completed milestones as separate commits.
