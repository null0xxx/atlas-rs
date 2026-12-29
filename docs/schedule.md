# Serial and parallel schedules, offline

[Check](../tools/check_schedule.py) · [Results](schedule-results.json) · [Driver](../tools/live_trial.py) · [Scorer](../tools/score_live.py)

## Scope

This is the offline part of v0.21. It prepares the harness for multi-file comparisons and tests scheduling, merging and recovery through the real kernel. A [local stand-in](../tools/replay_claude.py) replaces the Claude CLI. No provider was contacted. Delays are artificial, so the times describe scheduling only. The Rust kernel is unchanged.

## What runs in parallel

Only coders in the same dependency wave overlap. Scout, Planner and every critic run one after another. A job with `n` regions needs `n + 6` calls, or 6 calls when `n` is 1. A parallel wave can therefore save at most the coder time that overlaps.

The stand-in waits 1 second per coder and 0.1 seconds for every other role. One run per cell.

| Graph | Calls | Serial seconds | Parallel seconds | Peak coders |
| --- | ---: | ---: | ---: | ---: |
| Two independent files | 8 | 3.647 | 2.583 | 2 |
| Three independent files | 9 | 4.845 | 2.712 | 3 |
| Six independent files | 12 | 8.646 | 4.454 | 3 |
| Chain of two | 8 | 3.648 | 3.596 | 1 |
| Diamond of four | 10 | 6.132 | 5.120 | 2 |

Both schedules produced the same candidate tree for every graph. Dependent coders started only after their prerequisites had finished.

## What this implies for a live comparison

In the recorded [two-file trial](weave-live.json) the coders overlapped for about 6.0 seconds. That is the most parallel dispatch could have saved there. The two v0.20 pilot rounds repeated the same Rust tasks with differences of 8.1 and 4.3 seconds on slightly different kernel builds. A single pair of two-file runs cannot separate the saving from that variation. Use repeated pairs, or jobs with three or more independent files.

Cache reads for the same legacy task moved from 4,606 to 43,168 tokens between rounds. Rust read 3,894 both times. Report cache categories separately and do not infer cost from the total.

## Verified behavior

- **Conflict.** Two edits pass alone and break a shared invariant together. The joint suite blocks the candidate before any critic is called.
- **Partial repair.** On the recorded joint task, repairing only one of the two files fails. The files can be edited independently, but one `runcheck` regression needs the `runsignal` repair. Use this task as a coupled control. It does not represent fully independent work.
- **Interruption.** The coordinator was killed with one coder confirmed and its sibling running. The sibling worker survived and finished. The checkpoint kept 9 confirmed tokens and a 32,000 token reserve. Resume refused to dispatch until the original reply was supplied. The finished run made eight calls with no duplicates.
- **Failure.** A failed trial yields its confirmed usage and uncertain reserve. It never yields a passing row.

The interruption result has a practical limit. The stand-in keeps a log of its replies. The real CLI runs without session persistence, so a reply lost with the coordinator may be unrecoverable even though it was charged.

## Harness rules

- `rust-serial` sets a 1536 MiB wave budget, which admits one worker. `rust-parallel` sets 7168 MiB. The serial arm also gets lower worker ceilings, recorded in each row. Peak memory comparisons must account for this.
- Fixed schedules refuse an inherited `ATLAS_WORKER_MIB`. The operator cap is never replaced.
- Concurrency is measured from live worker groups every 25 ms. A serial row that overlapped is rejected.
- `pool_sampled_bytes` is the largest sampled use of the whole pool. Worker and verifier peaks are separate.
- The scorer checks role order, sessions, run identity, edit baselines, all mandatory reviews, verification receipts and per-call charges. It then tests the candidate independently with withheld cases.
- Rows carry registry and policy digests. Compare only rows where both match. The registry digest identifies the CLI, which separates replays from live calls.
- The legacy driver supports a single region and refuses more.

## Not covered

No live timing, provider cost, cache behavior or CLI memory was measured. Recorded usage replayed through the stand-in is historical. A coordinator killed with no pending request, provider timeouts and retry charges were not exercised here. A blocked or failed run reports total tokens without categories.

## Proposed live workload, awaiting approval

Repeat the joint task three times per schedule with `claude-sonnet-5-6`, alternating the order. That is 6 runs and 48 calls. The recorded run used 47,768 tokens, so expect roughly 290,000 tokens. The CLI cap of 0.75 USD per call bounds the total at 36 USD. Stop on the first uncertain request. Extend to a real job with at least three independent files only if the paired differences are consistent. That job still has to be selected and its withheld tests written.

## Reproduction

```bash
cargo build --release --locked --offline --bin atlas-kernel
python3 -IB tools/test_live.py
python3 -IB tools/check_schedule.py "$CARGO_TARGET_DIR/release/atlas-kernel" "$ATLAS_V5"
```

The check takes about a minute. Its runs share one worker pool and must stay serial. Append `graphs`, `conflict`, `interrupt`, `single` or `joint` to run selected parts.
