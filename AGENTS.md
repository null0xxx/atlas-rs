# Atlas RS

Start with [MEMORY.md](MEMORY.md) for the current handoff and [LAW.md](LAW.md) for the kernel's decision rules. Check the working tree and recent commits before editing. Keep the handoff current when a milestone changes.

- Keep the original Atlas v5 checkout separate. Use disposable copies for installation tests.
- Preserve independent single-host operation, mandatory critics, evidence checks and durable accounting. A model response alone cannot establish a test verdict.
- Write all documentation, issues, handoffs, CLI guidance and engineering reports in English. Preserve exact multilingual parser inputs and replay fixtures when behavior depends on them. The project owner prioritizes correctness and continuity over minimizing usage.
- Run `cargo fmt --check`, `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings` for Rust changes. See `tools/audit.sh` for the extended Linux audit. Distinguish recorded replays from live model calls.
- Keep credentials, account configuration, private host traces and working checkpoints outside Git. Record completed milestones as separate commits.

Every decision respects the [foundations](docs/superpowers/specs/2026-12-30-atlas-rs-architecture-design.md#foundations) and follows the [working rules](docs/superpowers/specs/2026-12-30-atlas-rs-architecture-design.md#working-rules) of the architecture design: find the cause, establish facts by experiment, state the invariant, compare real alternatives and invite refutation. Work only on tickets that move a requirement or a row of the capability table in that design.

For a request to resume the project, read [CONTINUE.md](CONTINUE.md) before implementation. It records the proposed next milestone, first checks, evidence requirements and limits of the previous benchmark.

## Improving the instructions

Instructions are part of the product and are repaired like code. Do this when the owner corrects the way of working, when a mistake happens twice, when a rule turned out to be ambiguous, and at the end of every milestone.

1. Name what happened and which instruction caused, allowed or missed it.
2. Change the one place that owns the rule. Prefer sharpening or deleting a line to adding one.
3. Test the new wording against the case that failed: would it have prevented it?
4. Commit it separately with the reason, and tell the owner in one sentence.

An agent may make such corrections itself. Three kinds need the owner's yes first: anything that weakens an approval, a check or a safety rule, changes to [LAW.md](LAW.md), and changes to the approved design. The text for the Claude Project is [kept here](docs/agents/project-instructions.md) and changes together with this file.

## Agent skills

For every Atlas engineering task, use the installed Matt Pocock plugin. Start with `ask-matt`, read the relevant SKILL.md files and apply their workflows. Record the chosen skills and verification in the issue or handoff. If a required skill is unavailable, identify the gap explicitly.

- Design changes use `grilling` via `grill-with-docs`, `domain-modeling` and `codebase-design`. Use `wayfinder` to map unresolved multi-session decisions.
- For scoped milestones use `to-spec` then `to-tickets`. Agree on public test seams and blockers before implementation.
- Build with `implement` and `tdd`. Reproduce failures with `diagnosing-bugs`. Use `code-review` against the agreed base and spec before release. Apply other task-specific skills as needed.

### Issue tracker

GitHub Issues in null0xxx/atlas-rs. See [tracker](docs/agents/issue-tracker.md) for specs, tickets, dependencies and Wayfinder maps.

### Triage labels

Use the [five default roles](docs/agents/triage-labels.md) for incoming issues.

### Domain docs

Read the [single-context rules](docs/agents/domain.md) before exploration.
