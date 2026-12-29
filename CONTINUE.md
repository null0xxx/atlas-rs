# Continue Atlas RS from v0.21.0

Prepared 2026-12-29 at 22:12 UTC. Recheck the working tree, branches, remote and issue state before acting. Use this file as the opening prompt for a new engineering session.

## Opening instruction for the next agent

Resume Atlas RS as the engineer responsible for preserving its behavior across versions. Read this file fully before editing. The last completed version is v0.21.0, pushed to GitHub `master` on 2026-12-30 without a tag or release. Its milestone was **Large-Scale Multi-Agent Engineering & Cost Optimization**. The open items below remain. Recognize a request to continue that milestone as authorization to begin offline work. If the user only asks for status or a handoff, leave implementation untouched.

Start by establishing three facts from the repository. Identify the latest committed work and any local edits, trace the first multi-file task through its actual execution path, and explain which assumption in the previous measurements needs testing. Distinguish observed facts, hypotheses and proposed changes. Give the owner a short progress update, then continue the authorized work.

The central question is whether parallel execution reduces elapsed time without losing evidence, duplicating charges or weakening reviews. The prior pilot used single-function tasks. Its lower total token count included a large difference in cache reads. Treat that as a reason to measure cache behavior directly. A result that disproves the proposed optimization is useful. Keep the simpler implementation if measurements show no benefit.

## Start here

The standalone Rust checkout is at `~/Documents/Projects/atlas-rs` on the owner's machine. Run the checks below from its root. Confirm that the repository is `null0xxx/atlas-rs` and that the v0.20 implementation commit `df90745` is in its history. If the commit is missing, locate the existing local checkout before making edits.

```bash
pwd -P
git rev-parse --show-toplevel
git status -sb
git log -5 --oneline
git remote get-url origin
git merge-base --is-ancestor df90745 HEAD
```

Read [AGENTS.md](AGENTS.md), [working memory](MEMORY.md), [kernel laws](LAW.md), [domain rules](docs/agents/domain.md), [vocabulary](CONTEXT.md) and [live study](docs/live.md). Respect later user decisions and existing uncommitted work. Keep all repository writing in English. Preserve multilingual parser inputs and recorded fixtures.

## Proposed v0.21 work

**Status 2026-12-30.** v0.21.0 is complete and pushed, see [schedules](docs/schedule.md). It covers the harness, three live pairs, a constant Claude worker directory and cleanup of abandoned snapshots. Still open are a live job with at least three independent files, the step 2 design consultation and concurrent critics. Each new live run needs its own approval. The steps below are kept as the original plan.

Once the owner asks to start v0.21, investigate large-scale multi-agent engineering and cost optimization. Establish whether parallel workers can improve delivery time on multi-file backend changes while preserving quality, accounting and recovery. Start with offline inspection. The two-task v0.20 authorization covered that experiment only. Agree on the new live workload, model, repetitions, maximum calls and spending limits before dispatch.

1. **Map the current implementation.** Trace one multi-region job from [joint task](fixtures/hosts/joint.task.json) through routing, [Weave](docs/weave.md), [resource limits](docs/flex.md), isolated verification and [recovery](docs/recovery.md). Inspect `src/router.rs`, `src/weave.rs`, `src/governor.rs`, `src/hosts.rs` and `src/execution/`. Identify the exact points that reserve tokens, grant parallel work, join edits and invalidate approval.
2. **Challenge the design with Claude.** Ask which failure can make individually green edits fail together, how to account for an interrupted call, and which timing or cache differences could reverse the conclusion. Record counterexamples and decisions. Keep credentials and private traces local. If Claude is unavailable, state the gap explicitly.
3. **Define the experiment.** Use the joint fixture as an offline control. Propose real tasks with independent files, a cross-file dependency and a conflicting change. Require a failing baseline, partial repair and fully verified candidate. Agree on public CLI test boundaries, review base and pass criteria. Check the [tracker](docs/agents/issue-tracker.md) for existing work before creating duplicates.
4. **Check the harness first.** Inspect [live driver](tools/live_trial.py) and [scorer](tools/score_live.py). They assume a single region and fixed role counts. Extend them with regression tests for multiple edits, role identity, missing integration review, stale evidence, failures and partial accounting before using them for multi-file comparisons. Never grant a pass solely from a model response.
5. **Measure matched runs.** Compare serial and parallel schedules on identical snapshots, models, permissions and acceptance tests. Alternate order and record cache state. Separate input, output, cache creation, cache reads and retry charges. Report cost only from reliable billing evidence. Capture elapsed time, concurrent pool memory, individual worker peaks and verifier memory separately. Include failures, timeouts and uncertain outcomes. Label tool-free legacy role trials and native plugin trials separately.
6. **Test recovery and refine.** Interrupt a disposable run after a confirmed reply and during an uncertain one. Check for duplicate charges, orphaned processes and stale merge evidence. Preserve confirmed work. Never repeat uncertain spending automatically. Reproduce defects before changing Rust, then rerun the smallest failing case and full relevant checks.

## Suggested skills

Start with Matt Pocock's `ask-matt`. Follow the skill selection rules in AGENTS.md. For design use `grill-with-docs`, `domain-modeling` and `codebase-design`. Use `wayfinder` for unresolved decisions spanning sessions. For the milestone use `to-spec` and `to-tickets`, then `implement`, `tdd`, `diagnosing-bugs` and `code-review`. Read the actual skill files. Record any missing plugin and fallback source. Use `writing-for-agents` and `handoff` when refreshing these notes.

## Offline checks and completion

Use the crate’s ignored target directory for fresh builds. For extended checks, use the external reference paths in [working memory](MEMORY.md). These checks do not initiate live provider calls.

```bash
export CARGO_TARGET_DIR="$PWD/target"
cargo fmt --check
cargo test --locked --offline
cargo clippy --locked --offline --all-targets -- -D warnings
python3 -IB tools/test_live.py
```

If dependencies are missing, resolve the locked dependency set before retrying offline. For extended Linux checks, inspect [audit.sh](tools/audit.sh) for arguments and prerequisites. Run supervisor clients serially. Exercise parallel work inside one controlled run. Keep outputs, live sessions and external reference checkouts outside Git.

Report measured quality, resource use, unresolved risks and exactly which tests ran. Save sanitized evidence, update MEMORY.md and the handoff, and commit completed milestones locally as `null3xxx`. Preserve repository visibility. Publication, changing access, applying generated candidates and replacing installed binaries require separate authorization.
