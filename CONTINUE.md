# Continue Atlas RS from v0.23.0

Updated 2026-12-31. Published PRs are separate from merged work. Check Git, issues and the working tree before acting on it.

## Opening instruction

You maintain Atlas RS across versions. Read this file, then [AGENTS.md](AGENTS.md), [MEMORY.md](MEMORY.md) and [LAW.md](LAW.md). Reply to the owner in their language. Keep everything in the repository in English.

A request to continue authorizes offline work on the next step below. A request for status or a handoff authorizes reading only. Three things always need the owner's explicit yes, each time:

- **Live calls.** Name the model, the number of calls and the spending ceiling first. Every earlier approval is used up.
- **Anything on GitHub.** Pushes, issues, tags and releases.
- **Replacing installed binaries or applying a generated candidate** to a real project.

## Where things stand

v0.23.0 is complete and tagged on GitHub, without a release. Check the live issue tracker for blockers, including #12, #13, #14, #18, #56, #81 and #85. The complete offline audit passed on `73560b1`, which holds the final kernel code except for the version. [The study](docs/schedule.md) holds the evidence. The findings that shape the next step are:

- Coders in one dependency wave overlap, and critics run in waves of at most three. Scout and Planner run alone.
- Parallel coders were 13% faster in three pairs on two files and 16% faster in three pairs on three independent files. Tokens did not change. The samples are small.
- A constant worker directory lets Claude calls share cached context. One live job had an estimated cost of 0.137 against 0.201 USD. That run was slow, but six later runs showed no sign of a slowdown.
- The kernels before and after review waves completed 108 live calls on this job without a failure.
- Review waves run up to three critics at once. Three live pairs were 35% faster on average with equal tokens. See [ADR 0002](docs/adr/0002-concurrent-critics.md).

## Confirm the baseline

Lines that use `$ATLAS_WORK` apply to the owner's computer only. The Rust and harness tests also passed on a fresh clone without a systemd user session.

```bash
git fetch && git status -sb && git log -3 --oneline
gh issue list --state open
export ATLAS_WORK="$HOME/Documents/Projects/atlas-rs-work/work" CARGO_TARGET_DIR="$PWD/target"
cargo fmt --check
cargo test --locked --offline
cargo clippy --locked --offline --all-targets -- -D warnings
python3 -IB tools/test_live.py
```

At a5e84c2 the baseline was 157 Rust tests and 26 harness tests. Count each branch separately. The full audit on that commit stopped at execution with “no local user runtime”. No later stage is proved by that run.

## Next work

The [architecture, version 2](docs/superpowers/specs/2026-12-30-atlas-rs-architecture-v2.md) returns the project to the owner's original goal: Atlas v5 rebuilt in Rust, with nothing lost, better results, lower usage, all top languages and LENREK. The owner approved it on 2026-12-30 with all choices in its [decisions](docs/superpowers/specs/2026-12-30-atlas-rs-architecture-v2-decisions.md). It replaces the first architecture of the same day. The [plan for milestone 0](docs/superpowers/plans/2026-12-30-milestone-0-facts.md) was written for the first one and answers the open questions by experiment. The previous session ended. Read the merged evidence from #87 and #88 and the updated D4 through D6 from #94 before repeating any experiments. The Git measurement, recorded usage split and bounded kernel comparison have run. Confinement, offline suites and LENREK remain open. Its consequences now go into version 2 and not into the first architecture, delivery follows rule 14 there, and section 4 of the [notes](docs/superpowers/specs/2026-12-30-atlas-rs-architecture-v2-notes.md) holds requests to it. The [specification of milestone 1](docs/superpowers/specs/2026-12-30-milestone-1-one-real-change.md) was approved by the owner on 2026-12-30. Its section 7.6 lists what may start in the cloud before milestone 0 ends. Every part still needs an approved ticket before code.

Check issue comments and open pull requests before starting. With the owner's permission, keep one coordination comment per issue current with the branch, files, blockers and handoff. At f8ebf9b, #87, #88, #89 and #94 had merged. See [MEMORY.md](MEMORY.md) for remaining work. Read #86 for test programs, #87 and #88 for milestone 0 and acceptance, and #89 for v5 usage. For #12, #84 alone can delete a record-shaped directory. Review it with #91 before integration. #92 builds on #91. Compare the overlapping #95 before combining any cleanup or downgrade work. Refresh #90 last.

Earlier proposals wait on the list of ideas: repairing the three Atlas v5 defects, where `_changed_paths` still needs a bound for huge hunk counts, and refilling critic slots.

A branch or an approved issue alone is not evidence of completion. Inspect the current PRs and [working memory](MEMORY.md) first. Keep the probe prototype out of master. Read the owner-specific instructions before using shared projects, external services or the worker pool. A failed owner check is a stop for that check sequence.

## Working method

Follow the skill rules in AGENTS.md. `tdd`, `diagnosing-bugs`, `code-review`, `codebase-design`, `domain-modeling` and `writing-for-agents` are in the installed Matt Pocock plugin. Start with `ask-matt` from mattpocock/skills at 558baad. Read the skills named by each ticket. Run `code-review` with separate standards and spec reviewers before raising the version.

Things that are easy to get wrong here:

- The worker pool is exclusive. Run kernel jobs, `check_*.py` scripts and `cargo test` one after another.
- Run the full audit with the project Python, which has tiktoken: `PYTHON="$ATLAS_WORK/venv/bin/python" bash tools/audit.sh "$ATLAS_WORK/atlas-orchestrator" "$ATLAS_WORK/AIWorkHub" NEW_REPORT_DIR "$ATLAS_WORK/semantic17/graphify" "$ATLAS_WORK/WOW"`. It takes about six minutes.
- The Atlas v5 checkout contains ignored `__pycache__` files, so the scorer refuses it. Clone it to a disposable directory and leave the original as it is.
- `PrivateTmp` does not isolate user services on this host, and systemd reports no error.
- `tools/replay_claude.py` stands in for the CLI offline. Its timings describe scheduling, never a provider.
- If the kernel reports an altered worker directory, inspect `/run/user/UID/atlas-rs-workspace` before removing anything.
- Keep raw live traces in `$ATLAS_WORK`, outside Git. Commit sanitized results only.

## Finishing

Record what was measured, what was only projected and which checks did not run. Update MEMORY.md and this file, and commit each milestone locally as `null0xxx <13431572+null0xxx@users.noreply.github.com>`. Then ask the owner before pushing.
