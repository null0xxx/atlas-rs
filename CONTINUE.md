# Continue Atlas RS after v0.22 step 5

Prepared 2026-12-30. Every claim here was true then. Check Git, issues and the working tree before acting on it.

## Opening instruction

You maintain Atlas RS across versions. Read this file, then [AGENTS.md](AGENTS.md), [MEMORY.md](MEMORY.md) and [LAW.md](LAW.md). Reply to the owner in their language. Keep everything in the repository in English.

A request to continue authorizes the offline work below, in order. A request for status or a handoff authorizes reading only. Three things always need the owner's explicit yes, each time:

- **Live calls.** Name the model, the number of calls and the spending ceiling first. Every earlier approval is used up.
- **Anything on GitHub.** Pushes, issues, tags and releases.
- **Replacing installed binaries or applying a generated candidate** to a real project.

## Where things stand

v0.21.0 is on GitHub `master`, with no tag or release. Steps 1 to 5 of v0.22 are committed after it. Check with Git whether they are pushed. The version stays 0.21.0 until the milestone is complete. Issues #1 to #4 are closed and none are open. The complete offline audit passed with steps 1 and 2. After step 3 the harness tests and the full schedule check were rerun. The audit was not. [The study](docs/schedule.md) holds the evidence. The findings that shape the next step are:

- Coders in one dependency wave overlap, and critics run in waves of at most three. Scout and Planner run alone.
- Parallel coders were 13% faster in three pairs on two files and 16% faster in three pairs on three independent files. Tokens did not change. The samples are small.
- A constant worker directory lets Claude calls share cached context. One live job had an estimated cost of 0.137 against 0.201 USD. That run was slow, but six later runs showed no sign of a slowdown.
- The kernel before review waves completed 54 live calls without a failure.

## Confirm the baseline

```bash
git fetch && git status -sb && git log -3 --oneline
gh issue list --state open
export ATLAS_WORK="$HOME/.local/share/atlas-rs/work" CARGO_TARGET_DIR="$PWD/target"
cargo fmt --check
cargo test --locked --offline
cargo clippy --locked --offline --all-targets -- -D warnings
python3 -IB tools/test_live.py
```

Expect 112 Rust tests and 26 harness tests. Explain any difference before editing.

## Proposed v0.22 work

1. **Done.** Intent runs that pause or are not Ready remove their project copy. `tools/check_intent.py` covers exit codes 0, 1, 2 and 3.
2. **Done.** The audit runs `tools/check_persistent.py` when given the Graphify and WOW checkouts, and says so when it does not.
3. **Done.** `fixtures/hosts/independent.task.json` holds three independent Atlas v5 defects. `tools/check_schedule.py KERNEL ATLAS_V5 independent` proves the criteria in about 13 seconds. See [the study](docs/schedule.md#independent-job).
4. **Done, one question open.** 54 approved calls, six Ready runs, all 153 tests each. Whether the constant directory affects elapsed time was not tested under control. See [the results](docs/schedule.md#live-comparison-of-the-independent-job-2026-12-30).
5. **Implemented, not measured live.** Critics run in review waves of at most three. See [ADR 0002](docs/adr/0002-concurrent-critics.md) and [the study](docs/schedule.md#review-waves). The live comparison needs approval: three pairs of the independent job are 54 calls, with `$ATLAS_WORK/v22/live/kernel` as the serial-critic arm.

Before raising the version, check MEMORY.md for the state of the two-axis review and the full audit.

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
