# Atlas RS

Start with [MEMORY.md](MEMORY.md) for the current handoff and [LAW.md](LAW.md) for the kernel's decision rules. Check the working tree and recent commits before editing. Keep the handoff current when a milestone changes.

**At the start of every session**, read [CONTRIBUTING.md](CONTRIBUTING.md) and see who works on what. Claim a ticket there before you edit anything for it. It also says which comments and assignees need no separate yes from the owner.

**Goal.** Rebuild Atlas v5 in Rust as a system founded on proved laws. Nothing v5 can do may be lost. Results must be better, usage lower, and all top programming languages must work. Quality comes before usage. LENREK protects projects that adopt it. The [architecture](docs/superpowers/specs/2026-12-30-atlas-rs-architecture-v2.md) is approved and holds the promises and rules. Its [decisions](docs/superpowers/specs/2026-12-30-atlas-rs-architecture-v2-decisions.md) hold the reasons, its [notes](docs/superpowers/specs/2026-12-30-atlas-rs-architecture-v2-notes.md) the cases for each milestone.

**The owner.** Reply in Georgian, in plain words, and say first what matters. Ask before each of these, every time: paid model calls with model, number and spending limit, pushes, issues, tags and releases, changes to LAW.md or the approved design, and changes to other projects or installed programs.

**Where you are.** Run `test -d ~/Documents/Projects/atlas-rs-work/work && echo owner || echo cloud` before planning work.

| | Owner's computer | Cloud |
| --- | --- | --- |
| Design, documents, reviews, Rust code | Yes | Yes |
| `cargo test`, Clippy, `tools/test_live.py` | Yes | Yes |
| `tools/audit.sh`, `tools/check_*.py`, worker pool, sandbox experiments | Yes | No |
| LENREK, Atlas v5 checkout, provider programs, live calls | Yes | No |

In the cloud, `$ATLAS_WORK` does not exist. Never report owner-only work as done there. Write down exactly what must run, so that a session on the owner's computer can do it. Fetch before starting, and never let two sessions edit the same files at once.

- Keep the original Atlas v5 checkout separate. Use disposable copies for installation tests.
- Preserve independent single-host operation, mandatory critics, evidence checks and durable accounting. A model response alone cannot establish a test verdict.
- Write all documentation, issues, handoffs, CLI guidance and engineering reports in English. Preserve exact multilingual parser inputs and replay fixtures when behavior depends on them. The project owner prioritizes correctness and continuity over minimizing usage.
- Run `cargo fmt --check`, `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings` for Rust changes. GitHub runs these and `tools/test_live.py` on [every pushed branch and pull request](.github/workflows/checks.yml). See `tools/audit.sh` for the extended Linux audit. Distinguish recorded replays from live model calls.
- Keep credentials, account configuration, private host traces and working checkpoints outside Git. Record completed milestones as separate commits.

Every decision respects the [foundations](docs/superpowers/specs/2026-12-30-atlas-rs-architecture-v2.md#8-foundations) and follows the [working rules](docs/superpowers/specs/2026-12-30-atlas-rs-architecture-v2.md#working-rules) of the architecture: find the cause, establish facts by experiment, state the invariant, compare real alternatives and invite refutation. Work only on tickets that move a goal of the architecture or a row of the [capability table](docs/superpowers/specs/2026-12-30-atlas-rs-architecture-v2-notes.md#1-where-each-capability-of-v5-goes).

For a request to resume the project, read [CONTINUE.md](CONTINUE.md) before implementation. It records the proposed next milestone, first checks, evidence requirements and limits of the previous benchmark.

## Improving the instructions

Instructions are part of the product and are repaired like code. Do this when the owner corrects the way of working, when a mistake happens twice, when a rule turned out to be ambiguous, and at the end of every milestone.

1. Name what happened and which instruction caused, allowed or missed it.
2. Change the one place that owns the rule. Prefer sharpening or deleting a line to adding one.
3. Test the new wording against the case that failed: would it have prevented it?
4. Commit it separately with the reason, and tell the owner in one sentence.

An agent may make such corrections itself. Four kinds need the owner's yes first: anything that weakens an approval, a check or a safety rule, changes to [LAW.md](LAW.md), changes to [CONTRIBUTING.md](CONTRIBUTING.md), and changes to the approved design. The text for the Claude Project is [kept here](docs/agents/project-instructions.md). It only points to this file, so it rarely changes.

## Agent skills

For every Atlas engineering task, use the installed Matt Pocock plugin. Start with `ask-matt`, read the relevant SKILL.md files and apply their workflows. Record the chosen skills and verification in the issue or handoff. If a required skill is unavailable, as may happen in the cloud, follow the workflow described here and name the gap.

- Design changes use `grilling` via `grill-with-docs`, `domain-modeling` and `codebase-design`. Use `wayfinder` to map unresolved multi-session decisions.
- For scoped milestones use `to-spec` then `to-tickets`. Agree on public test seams and blockers before implementation.
- Build with `implement` and `tdd`. Reproduce failures with `diagnosing-bugs`. Use `code-review` against the agreed base and spec before release. Apply other task-specific skills as needed.

### Issue tracker

GitHub Issues in null0xxx/atlas-rs. See [tracker](docs/agents/issue-tracker.md) for specs, tickets, dependencies and Wayfinder maps.

### Triage labels

Use the [five default roles](docs/agents/triage-labels.md) for incoming issues.

### Domain docs

Read the [single-context rules](docs/agents/domain.md) before exploration.
