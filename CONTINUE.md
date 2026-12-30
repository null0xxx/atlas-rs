# Continue Atlas RS from v0.23.0

Prepared 2026-12-30. Every claim here was true then. Check Git, issues and the working tree before acting on it.

## Opening instruction

You maintain Atlas RS across versions. Read this file, then [AGENTS.md](AGENTS.md), [MEMORY.md](MEMORY.md) and [LAW.md](LAW.md). Reply to the owner in their language. Keep everything in the repository in English.

A request to continue authorizes offline work on the next step below. A request for status or a handoff authorizes reading only. Three things always need the owner's explicit yes, each time:

- **Live calls.** Name the model, the number of calls and the spending ceiling first. Every earlier approval is used up.
- **Anything on GitHub.** Pushes, issues, tags and releases.
- **Replacing installed binaries or applying a generated candidate** to a real project.

## Where things stand

v0.23.0 is complete, with no tag or release. Its push to GitHub `master` was approved on 2026-12-30, on condition that the complete audit passes on the version commit. Confirm the push with Git. Issues #1 to #4 are closed and none are open. The complete offline audit passed on `73560b1`, which holds the final kernel code except for the version. [The study](docs/schedule.md) holds the evidence. The findings that shape the next step are:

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

Expect 113 Rust tests and 26 harness tests. Explain any difference before editing.

## Next work

The [architecture, version 2](docs/superpowers/specs/2026-12-30-atlas-rs-architecture-v2.md) returns the project to the owner's original goal: Atlas v5 rebuilt in Rust, with nothing lost, better results, lower usage, all top languages and LENREK. The owner approved it on 2026-12-30 with all choices in its [decisions](docs/superpowers/specs/2026-12-30-atlas-rs-architecture-v2-decisions.md). It replaces the first architecture of the same day. The [plan for milestone 0](docs/superpowers/plans/2026-12-30-milestone-0-facts.md) was written for the first one and answers the open questions by experiment. Another session was running it on the owner's computer on 2026-12-30, so ask before starting it a second time. Only the usage split and the kernel model do not need that computer. Its consequences now go into version 2 and not into the first architecture, delivery follows rule 14 there, and section 4 of the [notes](docs/superpowers/specs/2026-12-30-atlas-rs-architecture-v2-notes.md) holds requests to it. The [specification of milestone 1](docs/superpowers/specs/2026-12-30-milestone-1-one-real-change.md) was approved by the owner on 2026-12-30. Its section 7.6 lists what may start in the cloud before milestone 0 ends. Every part still needs an approved ticket before code.

Earlier proposals wait on the list of ideas: repairing the three Atlas v5 defects, where `_changed_paths` still needs a bound for huge hunk counts, and refilling critic slots.

## Working method

Follow the skill rules in AGENTS.md. `tdd`, `diagnosing-bugs`, `code-review`, `codebase-design`, `domain-modeling` and `writing-for-agents` are in the installed Matt Pocock plugin. Read `ask-matt`, `implement`, `to-spec`, `to-tickets` and `handoff` from `$ATLAS_WORK/semantic18/upstream/skills`. Run `code-review` with separate standards and spec reviewers before raising the version.

Things that are easy to get wrong here:

- The worker pool is exclusive. Run kernel jobs, `check_*.py` scripts and `cargo test` one after another.
- Run the full audit with the project Python, which has tiktoken: `PYTHON="$ATLAS_WORK/venv/bin/python" bash tools/audit.sh "$ATLAS_WORK/atlas-orchestrator" "$ATLAS_WORK/AIWorkHub" NEW_REPORT_DIR "$ATLAS_WORK/semantic17/graphify" "$ATLAS_WORK/WOW"`. It takes about six minutes.
- The Atlas v5 checkout contains ignored `__pycache__` files, so the scorer refuses it. Clone it to a disposable directory and leave the original as it is.
- `PrivateTmp` does not isolate user services on this host, and systemd reports no error.
- `tools/replay_claude.py` stands in for the CLI offline. Its timings describe scheduling, never a provider.
- If the kernel reports an altered worker directory, inspect `/run/user/UID/atlas-rs-workspace` before removing anything.
- Keep raw live traces in `$ATLAS_WORK`, outside Git. Commit sanitized results only.

## Finishing

Record what was measured, what was only projected and which checks did not run. Update MEMORY.md and this file, and commit each milestone locally as `null3xxx`. Then ask the owner before pushing.
