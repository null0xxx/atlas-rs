# Atlas RS • Working Memory

## Resume from here

Open [CONTINUE.md](CONTINUE.md) for the next-session prompt. The last completed implementation is **v0.23.0**, completed on 2026-12-30. It is on the GitHub `master` with the tag `v0.23.0` and without a release. See [schedules](docs/schedule.md). All approved live calls have been used. No live calls are pending or authorized. Versions 0.19 to 0.23 improved measurement and speed while the original goal stood still. The [architecture, version 2](docs/superpowers/specs/2026-12-30-atlas-rs-architecture-v2.md) corrects this.

GitHub `master` and the local checkout matched after the 2026-12-30 push of v0.19 through v0.21. Recheck Git before acting. The [transfer archives](HANDOFF.md) still describe v0.18. No newer archive, publication or deployment is implied.

### Merged evidence and outstanding work (2026-12-31)

GitHub checks passed on master at db17e6e. Recheck open PRs, assignments and claim comments under [CONTRIBUTING.md](CONTRIBUTING.md) before editing. PR #97 introduced those rules. PR #99 extended checks to pull requests, including forks. PR #106 clarified which code must be written in Rust. The earlier combined trial used a5e84c2 as its baseline. The separate #13 prototype diverged at fb52c45.

- #13 at fbbbed7 exited 3 twice. Loopback binding and namespace creation were denied. Keep #14 blocked until both runs pass and the owner selects the projects.
- #12 and #85 reached master together via #84, #91, #92 and #98 at d51c817. Earlier trials covered #84 at a3ac872 (166 Rust tests) and #91 at a3cca91 (172). The original #84 alone could delete a populated NAME.record directory next to NAME.record.record. #91 protects the contents and checks creation order. The earlier restricted session could not open the user runtime lock. The [owner run at a3cca91](https://github.com/null0xxx/atlas-rs/pull/91#issuecomment-8245891786) removed two coder copies and one critic copy. Both waves resumed after the replay harness supplied the receipts. Execution completed twelve cases. Intent printed its final report with zero copies left. The original exit code was not logged separately. An [intent repeat on a3cca91](https://github.com/null0xxx/atlas-rs/pull/91#issuecomment-8246288696) exited 0 with identical JSON. Only documentation changed between a3cca91 and d63e8fc. A later directory check found mode 0700 and no entries. The owner decision about recognizing copies by name in LAW.md remains pending.
- The [audit on db17e6e](https://github.com/null0xxx/atlas-rs/issues/12#issuecomment-8250601619) stopped with 36 orphan records still present. A concurrent child can inherit the first sweep’s folder lock until exec. PR #107 isolates both sweeps in one child without changing production code. The [full offline audit](https://github.com/null0xxx/atlas-rs/issues/12#issuecomment-8253811652) passed on 45f572f based on a63d0a1, with 184 Rust tests, 26 harness tests and 22 audit cases. The delayed reproduction passed 20 times. A planted batch size of 65 left 35 records and failed the expected count of 36.
- For #85, the earlier #92 trial at 9e90e29 on top of #91 passed 175 Rust tests. PRs #84, #91 and #92 each passed formatting, Clippy and 26 harness tests. The old-reader experiment used a counting worker only. PR #95 closed. rooteon moved the fifth-attempt follow-up to #98 on #92.
- #81 has partial evidence from merged PR #86. The [cloud review of e00859a](https://github.com/null0xxx/atlas-rs/pull/86#issuecomment-8245795996) reports all 11 reports holding on Node 22.24.0 and the Node, JavaScript comparison and recognizer reports holding on Node 24.19.0. All nine boundary tests passed on both. The external Rust clones, sandbox and approval of rule 7.2 item 6 remain open. Private examples cover only the Rust test build.
- PR #87 at 1ceeb1e recorded the usage split, Git races and bounded kernel comparison. Its 163 Rust and 26 harness tests passed. Git cannot exclude all writers. PR #93 merged at 89eac89. Its generated controls require Node 24 for the TypeScript JUnit case. They ran outside the sandbox. Q1, Q2 and LENREK remain open.
- For #18, merged PR #88 reproduced a lost write in three filter-free trials on Git 2.55.0. Independent review repeated the loss on Git 2.43.0 and reported TLC v1.7.4 counterexamples for unseen loss and a planted lost intention. PR #94 amended section 5.4 to protect work present when each file is checked and to require a warning about later loss. PR #96 merged at 13490b4 with a two-file merge model. Its [review](https://github.com/null0xxx/atlas-rs/pull/96#issuecomment-8245796385) found that omitting the entire validation step escaped all thirteen checks. Merged PR #101 at 59d257e detects the skipped step as the fourteenth variant. Merged PR #104 at 7f1cf97 separately models D6 patch interruption, finish and undo on two paths. It checked 34,780 scenarios including 20,200 interruptions with an open intention and detected all 21 planted faults. These are bounded model results. Real filesystem recovery remains untested by these models. Keep #18 open.
- #56 has evidence from merged PR #89 at 2de9f53. It measures one recorded B11 subtract task from a development build. The owner still needs to decide whether that evidence suffices. Keep it outside the sealed tasks.
- PR #90 updates this handoff. Check the other PRs again before merging it. The independent review reported 181 Rust tests on the combined tree of the original eight PR heads including #84. This was a trial, not a master result.
- Skills used across this work include ask-matt, implement, tdd, code-review, prototype and research. Independent reviewers read the local changes. Always review the repaired version afresh.

### Local workspace map

The standalone Git checkout is at `~/Documents/Projects/atlas-rs`. Open this directory directly. Cargo uses its ignored `target/` directory. A fresh build and the core tests use the repository and installed toolchain with cached dependencies.

Private supporting material lives next to it, under `~/Documents/Projects/atlas-rs-work`. It was copied there on 2026-12-30 from `~/.local/share/atlas-rs`, which stays unchanged until the owner approves deleting it. It is kept outside the repository, because `git clean` could delete it there. These external files are excluded from Git. Define the following paths in a shell when running the extended checks.

```bash
export ATLAS_WORK="$HOME/Documents/Projects/atlas-rs-work/work"
export ATLAS_V5="$ATLAS_WORK/atlas-orchestrator"
export AIWORKHUB="$ATLAS_WORK/AIWorkHub"
export GRAPHIFY="$ATLAS_WORK/semantic17/graphify"
export WOW="$ATLAS_WORK/WOW"
export CARGO_TARGET_DIR="$PWD/target"
```

| Location | Purpose |
| --- | --- |
| `$ATLAS_V5` | Original Atlas v5 reference at `d66321e`. Use disposable copies for experiments |
| `$AIWORKHUB` | External execution-test reference |
| `$ATLAS_WORK/trial` | Legacy linked worktree with pre-existing local edits. Preserve them |
| `$ATLAS_WORK/semantic18/upstream/skills` | Matt Pocock fallback at `558baad`. See engineering and productivity |
| `$ATLAS_WORK/venv` and `$ATLAS_WORK/semantic18/measure` | Python environments for experiments |
| `$ATLAS_WORK/v19`, `$ATLAS_WORK/v20`, `$ATLAS_WORK/v21` and `$ATLAS_WORK/v22` | Private experiment artifacts. Use sanitized reports in docs for handoff |
| `$ATLAS_WORK/atlas-build` | Historical Cargo output. Use a fresh build for current work |
| `~/Documents/Projects/atlas-rs-work/outputs` | Historical archives, binaries and checksums |

Archived logs and path-bound checkpoints describe the original runs. Preserve them as recorded. Verify path and digest bindings before any reuse.

### Decision to carry forward

The [final v0.20 results](docs/live-results.json) cover two single-function repairs. Both workflows passed 93 and 92 checks respectively, sharing 85 tests. Rust used 55,622 total reported tokens versus 127,775 for the restricted legacy driver. Excluding cache reads gives 47,834 versus 41,305. Investigate cache reuse before claiming savings. Combined measured time was 46.794 versus 72.300 seconds. Maximum observed worker memory was 114.9 versus 138.9 MiB. These observations do not establish concurrent peak memory, live provider cost or broad production readiness.

The six-call Rust route used three specialist critics. Multi-region work requires the integration critic as well. The next experiment must exercise that boundary, dependency ordering and interruption recovery. A live Claude consultation is distinct from the task calls. Preserve single-provider operation and the owner's preference for quality over smaller budgets.

This documentation update used Matt Pocock’s ask-matt, handoff and writing-for-agents guidance from the local upstream checkout. It changed no runtime behavior.

## Current State

- [null0xxx/atlas-rs](https://github.com/null0xxx/atlas-rs) is an independent Rust project. The main branch is `master`. The Git author name is `null0xxx`.
- The latest version is **v0.23.0**. The previous milestones were v0.22.0 (`0657491`), v0.21.0 (`c53ca6b`), v0.20.0 (`df90745`) and v0.19.0 (`3d52763`). The initial history begins with v0.13.0 (`e99f626`). Resource management was added in v0.14.0 (`bd95e5a`) and extended in v0.14.1 (`dfeca44`).
- The [old Atlas](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032) is used to check compatibility and real-world tasks. The architectural sources are [LENREK](https://github.com/null0xxx/lenrek), [WOW](https://github.com/GGNatroshvili/WOW) and [AIWorkHub](https://github.com/shrec/AIWorkHub).

## Decisions Made

The Rust core determines permissions, dependencies, cost accounting, evidence evaluation and recovery. The seven roles are Context Scout, Planner, Elite Coder, Correctness Critic, Code Quality Critic, Security Critic and Integration Critic. A single host can also perform them. Atlas does not switch to another provider on its own.

Quality and continuity of work take priority. Mandatory checks must not be skipped to save resources. The [resource policy](docs/flex.md) allows at most three local CLIs, with 1–3 GiB each and a combined limit of 7 GiB. Confirmed responses are reused during recovery. Uncertain spending is not automatically repeated.

## What Was Verified

- On v0.15.0, 83 Rust tests and the formatting and Clippy checks passed.
- [Four independent live trials](docs/native-results.json) were run with project Skills. Claude passed 37 tests, Codex 38, AGY 52 and OpenCode 85. Each result was verified a second time by the core.
- The [installation](docs/native.md) includes the project Skill, additional plugin formats for three hosts and a local Skill for OpenCode. Claude, Codex and OpenCode use a restricted MCP for verification, while AGY uses the CLI directly. The binary was not visible on AGY's first attempt. The Codex exec session required permission for a specific MCP tool.
- [Multi-agent trials](docs/hosts.md) use a structured task and local-start/local-resume. A Ready result does not mean the project is changed automatically. The main test profile is Linux and Python unittest.

## v0.16 • Task Compiler

[Instructions](docs/intent.md) and [real results](docs/intent-results.json). ask processes known Georgian and English phrases or user examples. draft accepts the entire free-form request and separately proposed examples. approve and continue check the hash and use a private copy and the existing recovery journal. The model has no authority to approve.

88 Rust tests. In three live trials with Claude, the candidates passed 101, 89 and 88 tests. The profile is limited to simple Python functions in scripts/ modules. Plan creation with the new CLI was checked offline on all four hosts. At this stage, live multi-agent execution was verified with Claude.

## v0.17 • Code Index and Change Impact

[Usage and measurements](docs/semantic.md) · [Graphify analysis](docs/graphify.md). discover and impact process files in eight languages. affected builds a Python reverse graph on an isolated copy. ask and draft use Tree-sitter to select a region. Building the parser and grammars requires C/C++ tools. The new binary did not automatically replace the existing copy in the host.

93 Rust tests, fmt and Clippy completed successfully. We compared indexes on five projects. On the old Atlas, 273 active tests were rerun, 61 of them with the Bash profile. The integration of four hosts was checked offline. On three tasks, we reused recorded model responses and ran 101, 89 and 88 tests on the candidates. The live consultation with Claude concerned design and counterexamples.

Open work includes parser process isolation, a language server adapter bound to configuration, support for C++ macros and updating cross-file links without fully rebuilding the index.

## v0.18 • Persistent graph and role context

Read [the handoff](HANDOFF.md), [operating guide](docs/persistent.md), [measurements](docs/persistent-results.json) and [decision record](docs/adr/0001-semantic-cache.md). GitHub Issues holds the [specification](https://github.com/null0xxx/atlas-rs/issues/1) and three implementation tickets, all rechecked on v0.21.0 and closed on 2026-12-30. Recheck repository state before publishing anything.

The review baseline was v0.17. Independent standards and specification reviews identified staging-file cleanup, stale or incomplete role packets, an untyped graph projection, and missing controlled-edit comparisons. Regression tests and the typed projection cover these findings. A forced termination during a cache write preserved the last complete generation. The next run reclaimed the partial file.

The release check passed 101 Rust tests and 273 Atlas v5 tests. Native host integrations and three intent cases used offline replays. Claude reviewed the design and challenged the token baseline. No new live provider trial measured the effect of the policy on task quality.

The repository uses the Matt Pocock workflow in [AGENTS.md](AGENTS.md). This milestone used setup-matt-pocock-skills, ask-matt, wayfinder for scope assessment, grill-with-docs, grilling, domain-modeling, codebase-design, to-spec, to-tickets, implement, tdd, diagnosing-bugs, code-review, writing-for-agents and handoff. The agreed scope fit one implementation cycle. No separate Wayfinder map was needed.

All project documentation and issue text are in English. The parser still supports Georgian. In the intent results, translated requests are for readers. The original inputs remain available for replay.

## v0.19 • End-to-end validation and production hardening

The [study](docs/validation.md) covers the paired CLI comparison, separate recorded orchestration and review against 797b7ff. Review the [raw results](docs/validation-results.json) before making performance claims. Keep the Linux verifier checks serial. The v0.18 transfer packages remain historical. No live agent comparison or provider cost measurement was made.

Applied Matt Pocock's ask-matt, implement, tdd, diagnosing-bugs and code-review workflows from upstream checkout 558baad362af1352fb24c7998d758ba15ed8d581 because the installed plugin was unavailable. The owner approved the public CLI boundaries and the separation of recorded orchestration from paired verification. Claude challenged the comparison design and the early-stop case.

Verification passed 101 Rust tests, formatting, Clippy with warnings denied, ten focused CLI checks, the paired study and the intent, execution, native, release and hardening scripts. The full historical audit was not run. An overlapping validation invocation caused one incomplete comparison. Its data was discarded and the paired verifier was rerun separately from the other supervisor clients.

## v0.20 • Live agent benchmark and production readiness

See the [study](docs/live.md) and [observations](docs/live-results.json). The owner approved two real repairs with Claude Sonnet, the seven legacy role bodies under a restricted driver, Rust local-start and independent verify. The interactive plugin and broad production readiness remain untested. Review base 3d52763. Claude advised separating cache, quality and worker measurements. The live pilot was repeated after tightening host completion and benchmark validation. No generated patch was applied to Atlas v5.

Applied Matt Pocock's ask-matt, implement, tdd, diagnosing-bugs and code-review from the upstream checkout recorded under v0.19 because the plugin was absent from the host skill catalog. A synthetic truncated Claude envelope reproduced an incorrect acceptance. The fix passed the focused regression, 101 Rust tests, formatting and Clippy with warnings denied. Three offline benchmark tests exercise response completeness, role identity and accounting. Keep live calls out of automatic audits.

Both final trials per workflow passed the independent suites. Offline host and intent checks passed. The paired pilot and repeat used 52 live task calls total. The complete historical audit was not run. Read the cache breakdown before estimating costs. The original checkout, GitHub repository and v0.18 transfer archives were left unchanged.

## v0.21 • Schedules, cache reuse and cleanup

[Study](docs/schedule.md) and [results](docs/schedule-results.json). The live driver and scorer now support several regions with fixed serial and parallel schedules. Review base ae48787.

Only coders overlap, so the recorded two-file trial could have saved at most about 6 seconds. That is within the variation seen between the v0.20 rounds. The joint task is a coupled control, not independent work.

Used ask-matt, implement and to-spec guidance from the upstream checkout at 558baad, plus tdd and code-review from the installed plugin. Independent standards and specification reviews led to fixes for a replaced operator memory cap, undercounted short overlaps, a looser baseline check, unbound registry and policy, and an interruption check that could pass early. No tracker issues were published. The Claude design consultation from step 2 has not been held.

Passed 26 harness tests, the full schedule check, 101 Rust tests, formatting and Clippy with warnings denied. The complete historical audit was not run.

The [live comparison](docs/schedule-live.json) ran three alternating pairs of the joint task on 2026-12-30, 48 calls and 287,903 tokens. Parallel coders were faster in each pair, 6.7 seconds or 13% on average with 4.8 seconds of overlap. Tokens did not change. All six candidates passed 109 tests. Cache reads stayed at 649 tokens per call even for identical prompts. A six-call [probe](docs/cache-probe.json) confirmed that the random worker directory prevents reuse of identical prompts. From one directory, different roles share 2,494 more tokens. The projected saving is about 34% of a two-file job. Claude workers now share one constant, empty, read-only directory. One [live job](docs/workspace-live.json) confirmed it, with an estimated cost of 0.137 against 0.201 USD. That run was slower than the earlier ones, cause unknown. `PrivateTmp` does not isolate user services on this host. Private traces are in `$ATLAS_WORK/v21`.

Two independent reviews of 6e15497..2d5cb84 found no serious defect. Both noted that a directory removed during a call went unnoticed. The kernel now records such a change and stops the run. It also removes project copies left in `/tmp` by a killed coordinator. The complete offline audit passed on v0.21.0. It needs tiktoken, so run it with `PYTHON="$ATLAS_WORK/venv/bin/python"`.

## v0.22 • Clean exits, an independent job and review waves

The milestone had five steps. Steps 1 and 2 were reviewed against 8cc3ae2 and steps 3 to 5 against a36e713. Whether the constant worker directory affects elapsed time stays open.

- `run` in `src/main.rs` returns its exit code to `main`, so a paused or blocked intent run removes its project copy. The new check failed on the old kernel first.
- `tools/audit.sh` takes the pinned Graphify and WOW checkouts as optional arguments 4 and 5. Everything except timings must equal `docs/persistent-results.json`. An altered record was rejected in a trial.
- The [independent job](docs/schedule.md#independent-job) repairs `leaseclock.expired`, `pathcheck.cross_check` and `reqcoverage._changed_paths`. In three live pairs (54 calls, about 1.07 USD estimated) parallel saved 13.9 seconds or 16% on average. Critics found a gap that the reference repair shares: an oversized hunk count raises. The scorer also runs the existing tests of those modules, because the benchmark suite does not cover them. While reading `reqcoverage`, a related defect was seen and left out: `_added_tokens` ignores added lines whose content starts with `++`.
- Critics run in review waves of at most three. The owner chose this in [ADR 0002](docs/adr/0002-concurrent-critics.md), which used domain-modeling and codebase-design. `src/agents/review.rs` holds the stage. Tests were written first and failed on serial critics. Review then found that a sequential host needed more free memory than before, which was fixed. On effe35f the complete audit passed, with 112 Rust tests, 26 harness tests, formatting and Clippy. No tracker issue was published. Three [live pairs](docs/waves-live.json) of old against new kernel, 54 calls and about 1.05 USD estimated, saved 24.5 seconds or 35% on average with equal tokens. Private traces are in `$ATLAS_WORK/v22/waves`.

For steps 1 and 2, used implement guidance from the upstream checkout, plus tdd and code-review from the installed plugin. The standards and specification reviews found nothing serious. Their small findings were fixed after the audit: a proof that the running copy is visible, the cause of the blocked case, fixed project labels and earlier argument checks. The complete audit passed in six minutes before those fixes. Afterwards the intent and persistent checks, the audit argument checks, the harness tests and Clippy were rerun and passed. The complete audit was not repeated. Private traces of the live runs are in `$ATLAS_WORK/v22/live`.

## v0.23 • Hand over a verified candidate

`review` and `check` hand over a finished session as a patch and confirm what was applied. The first design was a built-in writer with undo. The owner questioned its complexity, and Git already covers applying and reversing. `src/agents/proof.rs` holds the shared proof. `src/intent/review.rs` holds the two commands.

Used domain-modeling, codebase-design, implement and tdd guidance, then code-review against 0657491. The specification review found that a plain `git apply` can change a file outside the project, which was reproduced and fixed: `review` prints complete commands. Its advice to delete an older patch on refusal was rejected, because that patch may be needed for undo. The complete audit passed on 73560b1 with 22 stages, 113 Rust tests and 26 harness tests. The first [real use](docs/handover-live.json) repaired `leaseclock.expired` in a clone of Atlas v5 with six approved live calls, about 0.06 USD estimated. The clone is in `$ATLAS_WORK/v23/real/atlas` with the change applied. The original checkout is unchanged.
