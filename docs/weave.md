# Atlas Weave 0.8 · Parallel Coders on a Single Model

[Scheduler](../src/weave.rs) · [Controller](../src/agents/mod.rs) · [Budget](../src/router.rs) · [Claude Linux adapter](../examples/parallel/mod.rs) · [Interface for other hosts](../src/router/bridge.rs)

## What changed

The controller can now run up to three independent Elite Coders at once on a single model. Each coder receives its own instructions, context and the texts of its approved prerequisites. Each session returns only a proposed change. The controller runs the tests. Changes are kept only in a temporary copy.

Parallelism can be used when several independent parts exist. If the second part needs the first part's response, the Planner records this dependency in the plan. The controller rejects a cycle, a missing segment, a duplicate number and an unsatisfied prerequisite. One host and one model are enough when the host can run concurrent sessions.

| Stage | How it runs |
|---|---|
| Context Scout and Planner | Sequentially |
| Independent coders | Up to three in one group |
| Dependent coders | After the preceding group has been fully accepted |
| Tests | On the merged tree, then on the individual regressions |
| Critics | Since v0.22, up to three in one group, in separate sessions. See [review waves](schedule.md#review-waves) |

In the [old Atlas](https://github.com/null0xxx/atlas-orchestrator/blob/d66321e6041818658060c9a20f03aeaf040b6032/scripts/scheduler.py), the scheduler estimated RAM by work class and the parallelism limit was three. In the new version, only roles that work on text run in parallel. Full build processes, tests and working tree writers are separate. Each level must finish completely before the next level starts. This rule may delay a fast branch, but it unifies the verification boundary and the failure boundary.

## Why these rules

In the first review with Claude, the main risks were partial acquisition of resources, acceptance of a stale response and incompatibility between changes. In the second review, we singled out an unexpected controller stop and the difference between the completion of a local process and the completion of the provider's remote work.

1. The Router checks the budget for the whole plan in advance. It records every request in each physical group before launch. It also records the other responses of a failed group. An unconfirmed response is charged the full allocated window.
2. Weave and the Execution Engine share a local per-user lock. Current systemd services and cgroups populated with processes are checked. Another Atlas running at the same time may receive a resource-busy error. There is no automatic waiting in a queue.
3. Before each group starts, the system reads MemAvailable and the limits of the ancestors of the user's cgroup. An indeterminate reading stops the launch. The 3 GiB reserve is checked at launch time. Independent processes can still consume free RAM later.
4. In the live Claude example, each session is a separate systemd service. A 1 GiB MemoryMax, zero swap and a maximum of 96 tasks are verified separately. The main CLI timeout is 100 seconds, the service timeout is 120 seconds and the stop timeout is 4 seconds. After the group finishes, the system verifies that no processes remain in it. CLI tools and session persistence are disabled. A local temporary directory and a cgroup do not provide complete security isolation. The sessions use the same Linux user and account.
5. Coders in the same group do not see each other's intermediate responses. We bind responses to specific requests and check session uniqueness, format, the file hash and that the segment has exactly one match. Two changes to one file are forbidden from the outset in this profile.
6. The order in which same-level responses arrive does not change the result. After checking all responses, the controller writes the changes to the temporary copy in numerical order. An error discards the candidate. The merged tree is rebuilt on a second copy and the hashes must match. Writing several files to disk is not performed as a single atomic operation. The user's project remains unchanged.

### Admission by RAM

| Measured available memory | Maximum sessions when enough work is ready |
|---|---:|
| Less than 4 GiB | 0 |
| From 4 GiB up to 5 GiB | 1 |
| From 5 GiB up to 6 GiB | 2 |
| 6 GiB or more | 3 |

These are the thresholds chosen for the experimental Linux profile. These figures do not directly include the model server's VRAM, the provider's quota or RAM used by other programs. A model host that supports only one concurrent request must use sequential mode.

## Measured results

[Live run record](weave-live.json) · [Eight responses and service data](../fixtures/weave/transcript) · [Scenarios](weave-results.json) · [Crash check](weave-crash.json)

On a pinned [Atlas d66321e](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032), the task concerned processing a Jest summary and evaluating a process result. Real Python code and sample Jest text were used. No Node process was run. Eight Claude Sonnet 5.6 sessions served seven roles.

| Coder | Local session time | Peak cgroup RAM |
|---|---:|---:|
| runsignal.py | 8.747 s | 107.34 MiB |
| runcheck.py | 5.996 s | 101.53 MiB |

The sessions overlapped in time by **5.996344 seconds**. Times were recorded inside each service using the system clock, around the CLI invocation. The peaks may have been recorded at different moments. Their sum is not a measurement of simultaneous usage. The provider's internal parallelism and the percentage speedup of the whole task were not measured.

The initial 85 tests passed. Both additional groups failed on the old code. On the merged candidate, 101 tests passed. Separately, 11 and 5 passed. All four critic responses were empty. A total of 47,768 tokens was recorded, including cache. Ready means ready for human review. The recorded responses reproduced the same tree on replay. An identical new response from the model is not guaranteed.

### Controlled negative trials

A graph of four small Python test modules, 0 → [1, 2] → 3, exercises two branches and their join. The model responses in this trial are artificial. The tests actually run in an isolated working copy.

- With responses in normal and reversed order, we obtained the same SHA-256 and Ready. A discrepancy found during the trial between how the plan and the execution represented groups was fixed.
- An unknown field, a duplicate response and a channel disconnection each stopped after five calls. The author of the fourth segment was not launched.
- Formally valid but incorrect code was blocked by the merged tests after six calls.
- In a separate trial, the experimental Rust controller was forcibly terminated. The remaining service was a short-lived sleep process launched specifically for this purpose. The new verifier was forbidden to continue. After the service timeout expired, the 85 tests passed again.

## Reproduction and other hosts

You need the [Linux environment for the Execution Engine](execution.md), a clean Atlas at the specified Git version and at least 5 GiB of available memory for the two-agent scenario. Keep temporary files outside the trial project.

```sh
cargo build --locked --bins --examples
cargo test --locked
BIN="${CARGO_TARGET_DIR:-target}/debug"
python3 -I tools/check_weave.py "$BIN/examples/agent_trial" "$ATLAS"
python3 -I tools/check_weave_crash.py "$BIN/examples/agent_trial" "$ATLAS"
```

The recorded trials do not connect to Claude. A new paid run requires an authorized Claude CLI in the systemd user environment and a new response directory.

```sh
"$BIN/examples/agent_trial" --live-weave "$ATLAS" "$NEW_RESPONSE_DIR"
```

`atlas-kernel weave-host PROJECT POLICY TASK` was added to the [Router protocol](router.md). For a single task, atlas.dispatch.v1 is still sent. For a group, a single atlas.wave.v1 line arrives, with worker_mib and an items array. The parent reads the whole group, runs independent sessions and returns a separate JSON line for each response. Any order is allowed. The parent is responsible for actual process limits, session protection, channel timeouts and cancellation. The old `host` remains sequential. Codex, AGY and OpenCode were not invoked live in this trial.

The current limits are a maximum of six segments in different Python modules, group-wide waiting, one candidate and manual recovery. There is no automatic resolution of conflicts in the same file, no reliable recovery of successful branches after a crash and no automatic retry of an uncertain request. Stopping a local process does not guarantee that the remote work is terminated.
