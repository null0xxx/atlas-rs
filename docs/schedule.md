# Serial and parallel schedules

[Live results](schedule-live.json) · [Check](../tools/check_schedule.py) · [Results](schedule-results.json) · [Driver](../tools/live_trial.py) · [Scorer](../tools/score_live.py)

## Scope

The first part is offline. It prepares the harness for multi-file comparisons and tests scheduling, merging and recovery through the real kernel. A [local stand-in](../tools/replay_claude.py) replaces the Claude CLI. The offline check contacts no provider. Its delays are artificial, so the times describe scheduling only. The live comparison below used the v0.20 kernel. The offline results come from the v0.21.0 audit, except the independent job and the review waves, which were added later.

## What runs in parallel

Coders in the same dependency wave overlap. Since v0.22 critics also run in [review waves](#review-waves) of at most three. Scout and Planner run alone. Results outside that section were made with serial critics. A job with `n` regions needs `n + 6` calls, or 6 calls when `n` is 1. With serial critics a parallel schedule can save at most the coder time that overlaps.

The stand-in waits 1 second per coder and 0.1 seconds for every other role. One run per cell.

| Graph | Calls | Serial seconds | Parallel seconds | Peak coders |
| --- | ---: | ---: | ---: | ---: |
| Two independent files | 8 | 3.649 | 2.609 | 2 |
| Three independent files | 9 | 4.916 | 2.814 | 3 |
| Six independent files | 12 | 8.772 | 4.459 | 3 |
| Chain of two | 8 | 3.724 | 3.652 | 1 |
| Diamond of four | 10 | 6.112 | 5.076 | 2 |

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

Billed provider cost and broader tasks were not measured live. Recorded usage replayed through the stand-in is historical. A coordinator killed with no pending request, provider timeouts and retry charges were not exercised here. A blocked or failed run reports total tokens without categories.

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

**Remaining serial time.** The critics produced 59% of all output tokens and ran one at a time in this kernel. They were a larger target than the coders.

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

## Constant worker directory

The owner approved the change. Claude workers now start in `/run/user/UID/atlas-rs-workspace`, one empty directory with mode 0500. The [law](../LAW.md) records the rule.

- The kernel creates the directory if missing and never repairs or empties an existing one. Owner, mode, type and emptiness are checked under the admission lock before any call is reserved. A refusal leaves no charge.
- If a call changes or removes the directory, its paid reply is kept and the next dispatch of that run stops. A change during the last call is reported on stderr and the result stands.
- If the check refuses, inspect the directory. Remove it only after deciding that its content is not needed. The next run recreates it.
- Codex, AGY and OpenCode keep a temporary directory per call. Their cache behavior was not tested.
- The mode guards against accidental writes. It is not isolation from other processes of the same user, and neither was the random directory.

`PrivateTmp=yes` was rejected. On this host a user service accepted it without error and still saw the shared `/tmp`. `BindPaths` did not start in a user service here.

Offline, all eight stand-in workers saw the same empty directory, and an altered directory stopped a run with no calls and no reserve.

One approved live run of the joint task then used the new kernel with parallel coders. [Results](workspace-live.json). All eight calls finished, the candidate passed 109 tests and the directory was still empty afterwards.

| Joint task | Cache read | Cache write | Output | Estimated USD |
| --- | ---: | ---: | ---: | ---: |
| Six earlier runs, mean | 5,192 | 37,920 | 4,856 | 0.201 |
| Constant directory, one run | 22,664 | 20,558 | 5,290 | 0.137 |

The scout wrote the shared part once. Each of the other seven calls read 3,145 cached tokens. The estimated cost fell by 32%. The dollar figures apply the probe rates and are not a bill. The total token count barely changed, because cached tokens still count.

This run took 58.2 seconds, against 42.4 to 45.1 for the earlier parallel runs. One run cannot tell whether that is response variation or an effect of the change. Do not claim a time benefit from the directory.

The live run used the first version of this change (`2d5cb84`). Review then led to the stricter check after each call. That revision is verified offline only.

## Abandoned snapshots

A coordinator killed by SIGKILL used to leave private project copies in `/tmp`. Copies now carry a lock. The next admission removes unlocked ones older than 60 seconds. The interruption check kills the coordinator during each of two waves and checks removal of abandoned copies on resume.

The first version recognized a copy by its name alone, so it also deleted a folder of the user in `/tmp` whose name began with `atlas-rs-snapshot`, once it was unlocked and older than 60 seconds. Copies now lie in `/tmp/atlas-rs-copies-UID`, a folder with mode 0700. If something else has that name, or the mode differs, Atlas refuses to make a copy and changes nothing. On a computer with several users, another user can take the name first. Atlas then stays blocked until an administrator removes that folder.

- The empty, single-link regular file `NAME.record` is written before the copy `NAME` is created, and deleted after it. The folder is locked only while a copy is created and while the clean-up chooses copies, not while it deletes them.
- The clean-up deletes only a recorded copy that is unlocked and older than 60 seconds, at most 64 at a time. Clearing a record whose copy is missing also consumes a slot. Only names with the exact prefix and six alphanumeric characters qualify. The creator checks that the copy name is free under the folder lock before publishing its record. A process with the same user ID can still forge a matching pair. The lock coordinates Atlas processes only.
- Copies made by earlier versions have no record. They are not removed automatically. These are `/tmp/atlas-rs-` plus six characters from v0.20 or earlier, and `/tmp/atlas-rs-snapshot` plus six characters from v0.21 up to the release before this change.

The [owner run on a3cca91](https://github.com/null0xxx/atlas-rs/pull/91#issuecomment-8245891786) used the offline release kernel and replay workers. The extended interruption check removed two coder copies and one critic copy, preserved the foreign folder, and resumed both waves after the check supplied the missing receipts. The execution check completed twelve cases. The intent check printed its final report with zero copies left. Its process exit code was not saved separately. A later listing found no entries and mode 0700.

An earlier restricted session could not open the user runtime lock. A diagnostic start exited before any reply. The owner run had a working user service manager. These checks do not establish behavior across power loss or multiple users and do not replace the full audit.

## Independent job

The [task](../fixtures/hosts/independent.task.json) repairs three defects found in Atlas v5 at `d66321e`. Each function contradicts its own documentation. No repair imports or needs another.

| Function | Defect | Caller |
| --- | --- | --- |
| `leaseclock.expired` | A NaN or infinite deadline never expires, and an oversized integer raises | Lease reaping in the Weave skill |
| `pathcheck.cross_check` | A cited path outside the repository counts as verified | Grounding check in `atlasrun` |
| `reqcoverage._changed_paths` | An added line whose content starts with `++ ` is read as a changed file | Scope check in `coverage` |

The offline check establishes the following, using a [reference repair](../fixtures/hosts/independent.reference.json) through the stand-in:

- The original fails. All six partial combinations fail. Each repair passes alone.
- The complete repair passes 153 tests: 85 existing, 26 task and withheld, and the 42 existing tests of the three modules.
- For each file, a plausible shortcut that passes the visible regression and the module's own tests fails with the withheld tests. A separate manual run showed that each fails exactly one of them.
- Both schedules make nine calls. The parallel run had three coders at once. With 1 second per coder it took 3.3 seconds against 5.3.

The withheld tests and the reference are in this repository but not in any prompt. The workers have no tools. The defects were selected by the maintainer of this benchmark, so they are not a random sample of real work. Atlas v5 was not changed.

### Live comparison of the independent job, 2026-12-30

The owner approved 54 calls. The job ran three times per schedule with `claude-sonnet-5-6`, on one kernel, CLI, registry and policy, all with the constant worker directory. [Results](independent-live.json). Every run was Ready and passed all 153 tests. There were no failures, retries or uncertain requests. The planner found no dependencies in any run. This and the text of the findings come from the private traces, because the results file keeps only counts.

| Pair | Order | Serial seconds | Parallel seconds | Difference | Time with two or more coders |
| --- | --- | ---: | ---: | ---: | ---: |
| 1 | serial first | 84.869 | 72.258 | 12.611 | 6.438 |
| 2 | parallel first | 86.598 | 74.097 | 12.501 | 8.345 |
| 3 | serial first | 83.876 | 67.146 | 16.730 | 7.707 |

Parallel was faster in all three pairs, by 13.9 seconds or 16% on average. Serial runs stayed within 2.7 seconds of each other and parallel runs within 7.0, so the ranges do not touch. With three coders the saving can exceed the overlap column, because a second in which all three run saves two. Three pairs still do not support a precise estimate.

**Tokens and cost.** Totals were equal: 195,520 serial and 195,565 parallel. At the probe rates the 54 calls cost about 1.07 USD, an estimate and not a bill. The first run wrote 30,340 cache tokens and the other five about 19,100. That is a cold start, not a schedule effect.

**Memory.** Sampled pool memory peaked at 126 to 127 MiB for serial and 187 to 279 MiB for parallel.

**Findings.** There were no High or Critical findings. In every run critics reported that a hunk count of more than 4,300 digits makes `int()` raise in `_changed_paths`. This is correct, the original function did not raise there, and the reference repair has the same gap. The task criterion did not mention it and the withheld tests do not cover it. Resolve it before proposing this repair to Atlas v5. A second finding, that a truncated hunk hides later files when a diff has no `diff --git` lines, follows from the criterion.

**Constant directory.** Seconds per 1,000 output tokens were 9.2 to 9.7 in these serial runs, against 9.9 to 10.6 in the earlier serial runs with random directories. The slow single run was therefore probably response variation. The jobs differ, so this is not a controlled comparison and the question stays open.

**Critics.** They produced 67% of all output tokens. If time follows output tokens, running the four at once would save about 38 seconds. The pool admits three workers, and waves of three would save about 26 of the 71 seconds. These are projections. [ADR 0002](adr/0002-concurrent-critics.md) compares the options.

## Review waves

Critics run as three and then one, or as one wave of three for a single region. [ADR 0002](adr/0002-concurrent-critics.md) records the choice and the [law](../LAW.md) the rules. The [numbers](schedule-waves.json) come from the complete audit of the changed kernel. A critic in the stand-in waits 0.1 seconds, so they show the schedule and not a saving.

| Graph | Serial seconds | Parallel seconds | Peak coders | Peak critics |
| --- | ---: | ---: | ---: | ---: |
| Two independent files | 3.602 | 2.309 | 2 | 3 |
| Three independent files | 4.872 | 2.459 | 3 | 3 |
| Six independent files | 8.678 | 4.109 | 3 | 3 |
| Chain of two | 3.626 | 3.423 | 1 | 3 |
| Diamond of four | 6.160 | 4.794 | 2 | 3 |

- Both schedules gave the same candidate tree and findings.
- Batch width and arrival order leave no trace in the history when the memory samples are equal. A Rust test covers all six orders of a full wave.
- The coordinator was killed with one critic confirmed and two running. Both workers finished. Resume refused until each reply was supplied, then the run ended Ready after eight calls with no duplicates.
- With a 3,072 MiB budget the pool admits two workers and the critics run as two and two.

### Live comparison, 2026-12-30

The owner approved 54 calls. The independent job ran three times on the kernel with serial critics and three times on the kernel with review waves. Both used parallel coders, one CLI, registry and policy. [Results](waves-live.json). Every run was Ready and passed all 153 tests, with no failures, retries or uncertain requests.

| Pair | Order | Serial critics | Review waves | Difference |
| --- | --- | ---: | ---: | ---: |
| 1 | waves first | 66.217 | 48.884 | 17.333 |
| 2 | serial first | 66.643 | 40.092 | 26.551 |
| 3 | waves first | 76.190 | 46.564 | 29.626 |

Review waves were faster in all three pairs, by 24.5 seconds or 35% on average. The ranges do not touch. The projection was 26 seconds or 37%. Three pairs of one job do not support a precise estimate.

- **Tokens and cost.** Totals were equal: 194,881 serial and 194,649 with waves. The 54 calls cost about 1.05 USD at the probe rates, an estimate and not a bill. Run 1 paid the cold cache start again.
- **Memory.** Sampled pool memory peaked at 186 to 198 MiB with serial critics and 220 to 301 MiB with waves.
- **Findings.** No High or Critical finding in either arm. Five of six runs reported the unbounded hunk count described above, and the sixth reported only the truncated hunk. This sample cannot compare review quality.

The fully serial runs of the same job took 85.1 seconds on average in the earlier session. That comparison spans two sessions and was not controlled.

## Next steps

1. Consider the hunk count gap before proposing the repairs to Atlas v5.

## Reproduction

```bash
cargo build --release --locked --offline --bin atlas-kernel
python3 -IB tools/test_live.py
python3 -IB tools/check_schedule.py "$CARGO_TARGET_DIR/release/atlas-kernel" "$ATLAS_V5"
```

The check takes about a minute and a half. Its runs share one worker pool and must stay serial. Append `graphs`, `conflict`, `interrupt`, `single`, `workspace`, `joint` or `independent` to run selected parts.
