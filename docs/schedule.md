# Serial and parallel schedules

[Live results](schedule-live.json) · [Check](../tools/check_schedule.py) · [Results](schedule-results.json) · [Driver](../tools/live_trial.py) · [Scorer](../tools/score_live.py)

## Scope

The first part is offline. It prepares the harness for multi-file comparisons and tests scheduling, merging and recovery through the real kernel. A [local stand-in](../tools/replay_claude.py) replaces the Claude CLI. The offline check contacts no provider. Its delays are artificial, so the times describe scheduling only. The Rust kernel is unchanged.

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

## Expectations before the live comparison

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

Provider cost, broader tasks and jobs with three or more independent files were not measured live. Recorded usage replayed through the stand-in is historical. A coordinator killed with no pending request, provider timeouts and retry charges were not exercised here. A blocked or failed run reports total tokens without categories.

## Live comparison, 2026-12-30

The owner approved 48 calls. The joint task ran three times per schedule with `claude-sonnet-5-6`, in alternating order, on one kernel, CLI, registry and policy. Every run was Ready and passed 109 tests, including the withheld ones. There were no failures, retries or uncertain requests.

| Pair | Order | Serial seconds | Parallel seconds | Difference | Coder overlap |
| --- | --- | ---: | ---: | ---: | ---: |
| 1 | parallel first | 46.820 | 45.129 | 1.691 | 5.186 |
| 2 | serial first | 52.935 | 42.366 | 10.569 | 3.862 |
| 3 | parallel first | 52.113 | 44.380 | 7.733 | 5.328 |

Parallel was faster in all three pairs, by 6.7 seconds or 13% on average. Mean overlap was 4.8 seconds, which is the part that parallel dispatch can explain. The rest is variation between model responses. Three pairs do not support a precise estimate.

Token use was equal in practice: 144,207 serial and 143,696 parallel. Parallel dispatch saved time only. Sampled pool memory peaked at 108 to 124 MiB for serial and 212 to 224 MiB for parallel. One parallel worker reached 220 MiB. The others stayed near 110 MiB.

Two serial candidates each drew one Low finding. No finding was High or Critical. This sample cannot compare quality between schedules.

**Cache.** Every call read exactly 649 cached tokens and wrote the rest again, even though the scout prompt was identical in all six runs, minutes apart. Cache writes were 227,520 of 287,903 tokens. The cause is the random working directory that the kernel creates for each worker, as the probe below shows.

**Remaining serial time.** The critics produced 59% of all output tokens and run one at a time. They are a larger target than the coders, but the kernel currently holds one review lease at a time. Changing that is a design decision.

The kernel discards the cost field of the CLI. The first four probe calls below reported costs that match fixed rates per token exactly. Applying those rates gives about 1.20 USD for the 48 calls, of which 0.91 USD is cache writes. This is an estimate, not a bill.

## Cache probe

The first four approved calls used the same CLI options as the kernel. Each pair repeated one prompt. [Results](cache-probe.json).

| Working directory | Call | Cache read | Cache write | Reported USD |
| --- | --- | ---: | ---: | ---: |
| Same | first | 649 | 3,874 | 0.01569 |
| Same | repeat | 4,523 | 0 | 0.00092 |
| New each time | first | 649 | 3,873 | 0.01569 |
| New each time | repeat | 649 | 3,871 | 0.01568 |

An identical prompt is reused only when the directory stays the same. This was one repeat per condition, with a clear difference.

Two further approved calls sent a scout prompt and then a planner prompt from one new directory. The planner read 3,143 cached tokens and wrote 1,105, so 2,494 tokens beyond the usual 649 are shared between roles.

If seven of eight calls reuse that part, a two-file job would cost about 34% less at the rates above. This is a projection. It has not been measured on a full job, and it changes cost only.

## Proposed worker directory, awaiting a decision

The path must be the same for every call. Isolation between workers must not get weaker.

- `PrivateTmp=yes` is unsuitable. On this host a user service accepted it without error and still saw the shared `/tmp`, including a file from a concurrent service.
- `BindPaths` did not start in a user service here.
- A directory per worker slot keeps workers apart, but only calls in the same slot share a cached prefix.
- **Recommended:** one empty, owner-only, read-only directory (mode 0500) under the user's runtime directory, shared by all workers. Check owner, mode and emptiness before and after each call, and refuse to continue on any difference. Workers run without tools and have no reason to write there. The mode guards against accidental writes. It does not stop a hostile process of the same user, and neither does the current random directory.

## Next steps

1. Agree on the directory design, then implement it test-first in the kernel.
2. Confirm that the CLI runs in a read-only directory and measure one full job. This needs approval for live calls.
3. Consider concurrent critics through a design review, keeping every review mandatory and independent.

## Reproduction

```bash
cargo build --release --locked --offline --bin atlas-kernel
python3 -IB tools/test_live.py
python3 -IB tools/check_schedule.py "$CARGO_TARGET_DIR/release/atlas-kernel" "$ATLAS_V5"
```

The check takes about a minute. Its runs share one worker pool and must stay serial. Append `graphs`, `conflict`, `interrupt`, `single` or `joint` to run selected parts.
