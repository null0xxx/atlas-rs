# Atlas RS 0.14.1 • Variable RAM Limits

This version changes the fixed thresholds of 0.14. The roles, tests and evidence required for work quality are unchanged. The model policy and subscription limits still apply.

## Current rules

- The shared upper limit for the Linux app-atlasflex.slice group is 7 GiB. The 0.14 group remains untouched. Both versions use the same user lock. The limit does not reserve memory in advance.
- The scheduler takes into account MemAvailable and the remaining budget of parent groups. It reduces the smaller of these two values by 25%, with the deduction being at least 512 and at most 3,072 MiB. Other system processes may still use free memory later.
- Current usage and 256 MiB are subtracted from the group budget. ATLAS_WORKER_MIB can be 0–7168. This parameter controls the memory budget for an entire Weave wave. Zero prohibits new calls.
- Each CLI gets 1,024–3,072 MiB, with at most three running concurrently. Atlas divides the free budget equally among admitted agents and checks each process limit before launch. Parallelism is limited by readiness, the number of remaining calls and memory pressure.
- From 5% Linux full PSI, only one agent is admitted. From 20%, or when the temporary headroom is insufficient, Weave rechecks conditions once per second for up to 60 retries. The lock is free while waiting and no new call is reserved. Work resumes automatically as soon as conditions improve.
- If the budget is below 1,280 MiB from the start, waiting is skipped. A prolonged shortage, a lock held by another process or an unverified environment returns an error. Saved work can be resumed with the same binary using the local-resume command. Already submitted requests with an uncertain outcome are not blindly repeated.
- Separate time limits apply to the test service, the coordinator and the CLI. Memory exhaustion of the whole computer cannot be ruled out.

## Examples

With low pressure, an empty group, the default budget and three ready requests, the schedule is as follows.

| Available MiB | Workers | Upper limit per worker MiB |
|---:|---:|---:|
| 1,536 | 1 | 1,024 |
| 2,048 | 1 | 1,536 |
| 3,072 | 2 | 1,152 |
| 4,096 | 3 | 1,024 |
| 16,384 | 3 | 2,304 |

In this table, available memory means the current free headroom. These numbers do not guarantee operation on a computer with 2 GiB of physical RAM.

```bash
cargo build --locked --release --bin atlas-kernel
KERNEL="${CARGO_TARGET_DIR:-target}/release/atlas-kernel"
"$KERNEL" resources
ATLAS_WORKER_MIB=3072 "$KERNEL" resources
```

resources shows an estimate for three ready requests. During a real run, ATLAS_RESOURCE_TRACE=1 shows the decisions on stderr. The [host instructions](hosts.md) describe how the policy and registry are selected. The numbers from the previous release are historical.

## Live verification

Eight calls were made on two functions of the old Atlas using a single Claude Sonnet 5.6 profile. Two Elite Coders ran concurrently. Each had a limit of 3,072 MiB. All four critics finished with no findings. The merged candidate passed 101 tests. The final status is Ready, applied=false. A total of 47,572 tokens was recorded. The new group's memory.peak after the trial finished was 195,424,256 bytes. This is the result of one specific trial. The three-agent mode was verified with scheduler tests.
