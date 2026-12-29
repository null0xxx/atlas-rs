# Continue Atlas RS from v0.21.0

Prepared 2026-12-30. Every claim here was true then. Check Git, issues and the working tree before acting on it.

## Opening instruction

You maintain Atlas RS across versions. Read this file, then [AGENTS.md](AGENTS.md), [MEMORY.md](MEMORY.md) and [LAW.md](LAW.md). Reply to the owner in their language. Keep everything in the repository in English.

A request to continue authorizes the offline work below, in order. A request for status or a handoff authorizes reading only. Three things always need the owner's explicit yes, each time:

- **Live calls.** Name the model, the number of calls and the spending ceiling first. Every earlier approval is used up.
- **Anything on GitHub.** Pushes, issues, tags and releases.
- **Replacing installed binaries or applying a generated candidate** to a real project.

## Where things stand

v0.21.0 is on GitHub `master`, with no tag or release. Issues #1 to #4 are closed and none are open. The complete offline audit passed. [The study](docs/schedule.md) holds the evidence. The findings that shape the next step are:

- Only coders in one dependency wave overlap. Scout, Planner and the critics run one at a time.
- In three live pairs on two files, parallel coders were 13% faster on average. The sample is small.
- A constant worker directory lets Claude calls share cached context. One live job had an estimated cost of 0.137 against 0.201 USD. That run was also slower than the others, for unknown reasons.
- After that live run, the directory check became stricter. The current kernel has been verified offline only.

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

Expect 104 Rust tests and 26 harness tests. Explain any difference before editing.

## Proposed v0.22 work

1. **Clean exit for intent runs.** `run_job` in `src/main.rs` calls `process::exit` while its caller still holds a project copy, so the copy stays in `/tmp` until a later admission removes it. Return the exit code to `main` instead. Done when a test shows that paused and blocked intent runs leave no `atlas-rs-snapshot*` directory and exit codes 1, 2 and 3 are unchanged.
2. **Graph measurements in the audit.** `tools/check_persistent.py` is missing from `tools/audit.sh`. It needs the pinned Graphify (`$ATLAS_WORK/semantic17/graphify`) and WOW (`$ATLAS_WORK/WOW`) checkouts. Done when the audit runs it, compares everything except timings with `docs/persistent-results.json`, and states clearly when a checkout is missing.
3. **A real job with at least three independent files.** Pick real defects in Atlas v5 at `d66321e`. Each file needs a failing regression and withheld tests, and each repair must pass alone. The existing joint task is coupled, so it does not qualify. Extend `CASES` in `tools/score_live.py`. Done when the original fails, every partial repair fails, a complete reference repair passes, and both schedules pass offline through `tools/check_schedule.py`.
4. **Live comparison of that job.** Ask for approval with a cost estimate based on the study. Alternate the order, use at least three pairs and stop at the first failed or uncertain call. Report time, cache categories and estimated cost separately. Also settle whether the constant directory affects elapsed time.
5. **Concurrent critics, design only.** Critics produced 59% of output tokens in the live pairs, so they are the largest serial part left. The kernel holds one review lease at a time. Work through lease handling, durable reservation of several reviews, and what happens when one critic blocks while others run. Every critic stays mandatory and independent. Done when an ADR records the options and the owner has chosen one.

Steps 1 and 2 are small and independent. Step 4 depends on step 3.

## Working method

Follow the skill rules in AGENTS.md. `tdd`, `diagnosing-bugs`, `code-review`, `codebase-design`, `domain-modeling` and `writing-for-agents` are in the installed Matt Pocock plugin. Read `ask-matt`, `implement`, `to-spec`, `to-tickets` and `handoff` from `$ATLAS_WORK/semantic18/upstream/skills`. Run `code-review` with separate standards and spec reviewers before raising the version.

Things that are easy to get wrong here:

- The worker pool is exclusive. Run kernel jobs, `check_*.py` scripts and `cargo test` one after another.
- Run the full audit with the project Python, which has tiktoken: `PYTHON="$ATLAS_WORK/venv/bin/python" bash tools/audit.sh "$ATLAS_WORK/atlas-orchestrator" "$ATLAS_WORK/AIWorkHub" NEW_REPORT_DIR`. It takes about six minutes.
- The Atlas v5 checkout contains ignored `__pycache__` files, so the scorer refuses it. Clone it to a disposable directory and leave the original as it is.
- `PrivateTmp` does not isolate user services on this host, and systemd reports no error.
- `tools/replay_claude.py` stands in for the CLI offline. Its timings describe scheduling, never a provider.
- If the kernel reports an altered worker directory, inspect `/run/user/UID/atlas-rs-workspace` before removing anything.
- Keep raw live traces in `$ATLAS_WORK`, outside Git. Commit sanitized results only.

## Finishing

Record what was measured, what was only projected and which checks did not run. Update MEMORY.md and this file, and commit each milestone locally as `null3xxx`. Then ask the owner before pushing.
