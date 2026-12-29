# Atlas RS 0.14 • Shared RAM Budget and Adaptive Scheduling

## Why the old approach changed

Version 0.13 already read MemAvailable and the free memory of parent cgroups. The limit for each client was 1 GiB. The sum of the individual limits had no shared system-wide ceiling. In two reviews with Claude, we identified three risks. A full reservation for all three workers would fill the shared limit. Acceptance of a process launch request does not prove that the limit has taken effect. A child service may remain alive if the coordinator crashes.

## Boundaries

Linux requires a systemd user session, busctl, cgroup v2, memory and PSI. On the first check, Atlas creates a transient app-atlasrs.slice group under app.slice. It may remain empty until the user session ends. Atlas does not modify an existing incompatible group.

| Parameter | Value |
|---|---|
| Shared memory.max | 3,072 MiB |
| Shared memory.swap.max | 0 |
| Each local CLI | 1,024 MiB |
| Additional headroom left for workers | 256 MiB |
| Minimum free space on the host and parent groups after Weave admission | 3,072 MiB |
| Separate test service | 64–2,048 MiB and a 512 MiB free-space check |
| Maximum concurrent local CLIs | 2 |

The budget covers local CLIs, child processes remaining in their groups and test services. The supervising Rust process, other programs on the system and externally connected NDJSON clients are outside this group. Resource accounting also includes the cgroup cache. These figures do not guarantee anything about the RAM of the computer as a whole.

## Decision

For every new group, Atlas acquires a per-user lock and checks for old services, the shared group's limits and whether that group is empty. The worker checks its own group before launch. Tests and local model groups do not run concurrently.

When calculating free slots, current usage and 256 MiB are subtracted from the budget. We reserve the full 1,024 MiB for each new worker. DAG readiness, the headroom of the host and parent groups and the number of remaining calls also apply. Linux full PSI reflects the time during which all active tasks in a group were stalled on memory. We take the maximum of the 10-second and 60-second values for the system and app.slice. From 5%, we admit one. From 20%, we admit no new groups. These are conservative initial thresholds. A request that has already started is not repeated because of pressure. OOM is still possible at the shared ceiling.

If two independent coders are ready and only one call remains, the first one completes. The checkpoint saves its response. The second is left for the next run. Exhausting the limit produces exit code 3. Insufficient RAM produces code 2, and work can resume under updated conditions. An uncertain request still requires confirmation. There is no automatic retry loop. Because the binary has changed, an old unfinished v0.13 checkpoint must be completed with the same v0.13 binary.

## Usage

```bash
cargo build --locked --release --bin atlas-kernel
KERNEL="${CARGO_TARGET_DIR:-target}/release/atlas-kernel"
"$KERNEL" resources
ATLAS_WORKER_MIB=1536 "$KERNEL" resources
python3 -I tools/check_governor.py "$KERNEL" "$ATLAS_V5"
```

resources reads the current state and does not reserve a slot. ATLAS_WORKER_MIB is an additional group admission budget from 0 to 3072. It does not change the system memory.max or the separate test ceiling. Zero blocks new Weave calls. ATLAS_RESOURCE_TRACE=1 prints the JSON for each decision to stderr. full_psi_hundredths is expressed in hundredths of a percent. Use these variables with the [host commands](hosts.md). Use the default settings for audits.

The [results](governor-results.json) show the live experiment and the re-verification of records separately. The script uses a clean d66321e checkout of the old Atlas and does not call a paid model.

## Reading the results

The live trial was run with all four CLIs. The first stage stopped with a 1,536 MiB admission budget and two calls. The responses totaled 19,189 tokens. On resumption, the remaining six requests were sent within 3,072 MiB. Among them, Codex and AGY ran in the same wave. In memory.current, read once every 50 milliseconds, the maximum recorded while two CLI groups existed was 352,468,992 bytes. This is a sampled figure. The kernel's memory.peak from the initial check to the end of the live trial was 356,261,888 bytes. No process was OOM-killed during this interval. A separate negative test deliberately exhausted the memory of a one-off 64 MiB service.

All four critics accepted the result. The candidate passed 101 tests. The 114,631 recorded tokens exceed the 97,437 of the previous trial. Both trials had eight new requests. OpenCode's quality critique stage recorded 29,586 tokens compared with the previous 11,351. This experiment does not establish that token consumption per task decreased. The substantiated part of the savings is the reuse of confirmed responses during recovery. The code of the live runs differs. When replaying each one, we compare it with the tree of the corresponding run.

fixtures/governor stores the 0.14 task and responses. The policy is fixtures/hosts/joint.policy.json. On the 0.13 records, the script checks operation with zero admission, then with limits of 3, 0 and 5 calls, and separately in sequential mode. On the 0.14 records, two parallel requests are checked sequentially. The high PSI thresholds were checked with unit tests. We did not deliberately exhaust the computer's total memory.
