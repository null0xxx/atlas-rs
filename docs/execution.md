# Execution Engine • Atlas RS 0.3

**Decision.** In the first profile, the executor can only run Python unittest. The code-generating agent does not yet get access to the working tree. This boundary lets us measure isolation, resource cost and the reliability of evidence separately.

## The laws in practice

[LENREK's four laws](https://github.com/null0xxx/lenrek/blob/adaf338334c1912f9c761b3aca24f2c48c9a8f5a/LAW.md) and [its executor](https://github.com/null0xxx/lenrek/blob/adaf338334c1912f9c761b3aca24f2c48c9a8f5a/src/sandbox.rs) were evaluated as a design source. We did not include LENREK code in the binary.

| Law | Part implemented in Atlas | Remaining boundary |
|---|---|---|
| I. Separation of rules and working tree | Rules and the copy have separate identities. A test cannot modify the mounted source | An Atlas hash is not equal to a Git or LENREK hash. The trusted origin of the tests themselves must be established separately |
| II. Preserving successful checks across changes | A test result can only fulfill its own obligation. A protected change comparison rule exists from an earlier stage | A single run cannot compute the intersection of the initial and new test sets. Paired runs with stable test identities are required |
| III. Inviolability of the working environment | Separate copy, read-only access, private network, processes, temporary space and cgroup | This is a Bubblewrap profile. LENREK's Landlock, WAL and all exceptions have not been carried over here |
| IV. Recoverable writes | This version has no publication path at all. A result belongs to a specific lease | A trusted journal, write lock, freshness revalidation and recovery are needed in the future |

## What we critiqued with Claude

Claude Code received an abstract description of the architecture in two separate sessions. In the first it examined failure cases, and in the second the remaining gaps in the revised rules. Code execution and testing were carried out locally. Claude did not perform an independent code audit.

- **A requested limit may not be in effect.** The inner Rust process reads the memory.max, memory.swap.max, memory.oom.group, pids.max and cpu.max values. An incompatible environment does not run the test.
- **Stopping a single PID is not enough.** Each check has its own transient user service. RuntimeMaxSec, KillMode=control-group and a private PID namespace also constrain descendants. The group must disappear or become empty before the result is accepted.
- **The inner observer can die too.** During the critique we considered protecting the observer from OOM separately. We chose to stop the group as a whole. The outer Rust process reads the systemd Result and MemoryPeak. If that source is lost, the cause is unconfirmed. SIGKILL alone does not mean RAM was exhausted.
- **A copy may contain data from different points in time.** Files are opened relative to a descriptor with openat2, mount crossing is restricted, and metadata is checked before and after copying. The hash is built from the bytes read. This does not provide a simultaneous snapshot of a live multi-file tree.
- **A check may lie.** The worker process's JSON and the test's stdout/stderr are separate channels. The test still shares a Python environment with unittest and can forge a textual result. TestSignal only describes the signal that was recorded.

## AIWorkHub assessment

The commit studied is [f71bb61](https://github.com/shrec/AIWorkHub/tree/f71bb61052a8255624a424b92ddcc78264755588).

| Idea | Decision |
|---|---|
| [Shared resource queue](https://github.com/shrec/AIWorkHub/blob/f71bb61/src/aiworkhub/hub_resource_queue.py) | For now, only one heavy run is allowed in a single user's profile. Interprocess lock and a check for a surviving service. Immediate refusal when busy. We have not yet needed a priority FIFO or GPU queue |
| [Time exhausted during revalidation](https://github.com/shrec/AIWorkHub/blob/f71bb61/tests/test_gate_timeout_replay_nf03025.py) | A timeout is converted to Infrastructure. The same check can be repeated within the kernel's two remaining shared retries. No automatic paid rerouting takes place |
| [CPU and shared memory](https://github.com/shrec/AIWorkHub/blob/f71bb61/src/aiworkhub/sandbox_cpu_budget.py) | The equivalent of one CPU core and a private /dev/shm. Host shared memory is not passed through |
| [Token accounting](https://github.com/shrec/AIWorkHub/blob/f71bb61/src/aiworkhub/token_budget.py) | All nine test functions were checked. A future distinction between spend enforced in real time, spend received later and unknown spend is acceptable. We have not built this token accounting module into this version |
| [Edit evidence](https://github.com/shrec/AIWorkHub/blob/f71bb61/src/aiworkhub/semantic_edit_evidence.py) | A future editor will be able to revalidate that a specific fragment is current. A full tree identity is still necessary |

## Real measurements

One release run from the [machine-readable report](execution-results.json). The data applies to this environment. Timing starts after the copy has been prepared. The peak includes the service's inner observer, Bubblewrap, Python, descendants and the pages charged to them. It does not include the whole computer or the outer supervisor.

| Source | Active passes | Peak MiB | Time |
|---|---:|---:|---:|
| Atlas ContextGraph | 43 | 18.1 | 232 ms |
| Atlas RunLedger | 114 | 21.7 | 293 ms |
| Atlas PredCov | 102 | 44.6 | 1,276 ms |
| AIWorkHub token_budget | 9 | 12.5 | 67 ms |

The [unchanged Atlas commit](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032) contains an internal Antigravity symbolic link. When creating the copy, only a relative link pointing to a regular file verified within the copy itself is allowed. In the first PredCov run, five tests could not work without git. A read-only /usr/bin/git was added to the profile. In the end, 102 of 103 passed and one was skipped. The unchanged AIWorkHub token_budget.py and test file were taken from Git objects. The nine functions were run in a temporary unittest adapter. The full AIWorkHub was not installed.

| Control experiment | Result |
|---|---|
| Attempt to allocate 128 MiB in a 64 MiB group | Memory, peak recorded by systemd 67,108,864 bytes |
| Attempt to launch 40 descendants | Tasks, group maximum of 32 tasks, including threads |
| 2-second limit and a child launched in a separate session | Timeout, the group was emptied |
| Forced termination of the outer supervisor, 3-second service limit | The group was emptied in approximately 3.06 seconds. The test removed the temporary copy afterward |
| 2 MiB on each output channel | OutputLimit, both channels were drained. At most 64 KiB is retained per channel, and only the count and a hash of the bounded portion go into the report |
| Deliberate assertion, entirely skipped test, premature exit 0 | TestFailure, NoTests and Unconfirmed |
| Writing to a source file, an outside canary file, host environment, network | The file is unchanged, the canary and variable are invisible, only loopback is visible. /tmp and /dev/shm are writable |
| Outward-pointing symbolic link and concurrent run | Both rejected |
| lease_probe | A source change after the copy was taken could not alter the candidate. A repeated response was rejected. The kernel remained in the Checking stage |

## Profile and limitations

- Linux x86-64, systemd 261, Bubblewrap 0.12.0, Python 3.14. A user systemd session, a suitable app.slice, cgroup v2 and user namespaces are required. Other layouts may be rejected.
- 64–2048 MiB, 1–300 seconds, swap 0, CPUQuota 100%, TasksMax 32. Before launch, free memory is checked for the host and the service's ancestor cgroups, with an additional 512 MiB reserve. This is a momentary measurement. Other programs can still claim RAM.
- 64 MiB of source, 12,000 entries, depth 40. The copy root is in mode 0700. .git, .atlas, .lenrek, target, __pycache__, .venv and node_modules are omitted. An .env prefix, an external link, a hardlink or a non-regular file is rejected. Original file permissions and executable bits are not part of the identity. The copy requires a local disk. Use a project that has been cleared of secrets.
- A small fixed Python bootstrap checks namespaces, privileges and mounts before project code is loaded. The supervisor is written in Rust. /usr/lib and /usr/lib64 are available read-only. No network, user HOME, unnecessarily inherited environment or host Git history is used. /tmp is 16 MiB and /dev/shm is 4 MiB.
- This is not a virtual machine. We do not claim complete protection against compromise of the kernel or the same user, forged tests or malicious system libraries. The service launcher and the Rust binary must be trusted. The profile does not apply an additional Seccomp or Landlock policy. Automatic recovery of the temporary copy after a supervisor SIGKILL does not yet exist.
- The CLI's verify is an independent trial. Plan::begin and Pending::run are used to integrate with the kernel. The host must persist the start event before execution and the result upon receipt. A binary consuming this API must handle its own __atlas_worker mode, as in the example. There is no production journal or live tree writer yet.

## Reproduction

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --release
cargo build --locked --release
cargo run --locked --release --example lease_probe
python3 -I tools/check_execution.py "${CARGO_TARGET_DIR:-target}/release/atlas-kernel" "$ATLAS_V5" "$AIWORKHUB"
```

The last script requires clean copies of the two trusted commits referenced above. It creates temporary workspaces, including control experiments with preset limits on memory, time and processes. When terminating the outer supervisor, it stops only the process belonging to its own experiment.
