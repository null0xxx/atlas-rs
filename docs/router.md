# Atlas RS 0.7 · One Host, Multiple Agents

**One host and one model are sufficient** if the host's adapter can isolate requests, serve the required roles and return usage data. The `only` mode restricts selection to that host alone. The Router does not search for other programs, read their keys or probe their servers. The selected host itself may connect to its own server. The Router does not control its network behavior.

A host is the program to which Atlas passes a request. The model performs the reasoning. A role defines the task and permissions. A session is the context of a specific invocation. The same model can be the author in one session and the critic in another. Such reviews may share the same errors.

| Available host | Mode example | What we tested |
|---|---|---|
| Claude | [only claude](../fixtures/router/claude.json) | Live CLI, replay and local simulation |
| Codex | [only codex](../fixtures/router/codex.demo.json) | Local simulation |
| AGY / Antigravity | [only agy](../fixtures/router/agy.demo.json) | Local simulation |
| OpenCode | [only opencode](../fixtures/router/opencode.demo.json) | Local simulation |
| Joint operation | [shared](../fixtures/router/pool.demo.json) | Simulated allocation across Claude, Codex and AGY |

The models in the `demo` files are placeholders. To use them for real, the parent program must specify the exact identifier, family, permissions and resources of its model. Atlas RS is an independent Rust project. Installing the old Atlas plugin does not connect this new interface. At this stage, Claude has a ready-made live example. For the others, there is a shared bidirectional interface and a test parent program. Their own plugins have not been installed, and authorization with real accounts has not been performed.

## Weave and DAG

The [original scheduler](https://github.com/null0xxx/atlas-orchestrator/blob/d66321e6041818658060c9a20f03aeaf040b6032/scripts/scheduler.py) already separated plan computation from agent launch. The old Weave had logic for managing up to three concurrent jobs. The new Rust profile retains multi-agent roles, dependencies and verification of a single unified candidate. Its current executor is sequential.

For example, the task is to cancel an order and refund the payment.

```text
A  Define the cancellation rule
├── B  Process the payment refund
└── C  Restore the inventory
    B + C → D  Verify the outcome of the whole order
```

A DAG is a directed graph without cycles. B and C depend on A. D must wait for both. The core validates the plan and returns three groups [[A], [B,C], [D]]. Each segment has its own author invocation. On a single host, this may execute in the order A, B, C, D. B and C being in the same group means that, according to the graph, both are eligible to start. We do not currently run them concurrently. Restoring real parallelism still requires separate working copies, joint RAM reservation, cancellation and safe merging of changes.

The live trial had two segments. The Planner judged both to be independent. Each was processed in a separate session, then the tests ran on the merged version and the Integration Critic checked the connection between them.

## Model Selection and Budget

[Allocation code](../src/router.rs) · [Controller](../src/agents/mod.rs) · [Original Atlas budget](https://github.com/null0xxx/atlas-orchestrator/blob/d66321e6041818658060c9a20f03aeaf040b6032/scripts/budget.py)

- Roles are known in advance. A single segment requires 6 invocations. For 2–6 segments, the count is the number of segments plus 6. With two segments, seven roles use eight sessions because the Elite Coder works twice.
- The `grants` of each profile define the permitted roles. `calls` is that profile's limit. `weight` is a relative cost specified by the controller. A smaller value is preferred. The weight does not represent price or measured quality.
- The rules accept at most eight profiles. The complete allocation is found using dynamic programming. A cheap early choice cannot take the slot away from the only authorized critic. On equal scores, the order is fixed by host and model. Request text cannot change permissions.
- `only` treats a foreign profile as a configuration error. `shared` requires an explicit list of at least two hosts. If one host is unavailable, the current plan stops. Silent failover to another host, automatic retry and skipping of checks are disabled.
- `max_calls` and `max_tokens` apply to a single run. `windows` are the tokens allocated to each invocation of each role. Arithmetic overflow, insufficient budget or incomplete allocation stops the work before the model is invoked. `Job` additionally limits invocations and request bytes. The old Kernel's nominal units are accounted for separately.
- A slot is consumed when an invocation starts. A lost response, unknown usage or an identity mismatch consumes the entire allocated window. An unusable reply that reports its final usage is charged with that usage and closes the route. On overrun, the larger reported amount is recorded and the next invocation is prohibited. The accounted balance is not reallocated within the same run.
- The host itself must also enforce the appropriate limit. A CLI's after-the-fact report cannot recover tokens already spent. This version does not have complete advance prevention of overruns, reading of the account's actual remaining quota, pricing, shared reservation across parallel runs or accounting that is recoverable after a process crash. The Claude example uses 100 seconds and the CLI's 0.75 dollar parameter per invocation.
- Tool access and permissions are controlled by the host. `identity_attested=false` indicates that the model's identity has not been cryptographically attested. The Claude example requests sonnet and expects a pinned model in the report. If the alias has been pointed to a different version, the response will be rejected after the request has already been executed.

## Claude's Critique and Trial Results

In two reviews, Claude identified three risks. The number of sessions does not measure the number of independent assessments. The advance reserve may be excessively large. Interpreting a token total as a price is unreliable. For this reason, the model's declared family, used and unused capacity, cache reads and cache writes are recorded. Allocation of the same family across different hosts has also been checked. This version has no requirement for a mandatory independent provider.

[Live record](router-live.json) · [Results](router-results.json) · [Verification code](../tools/check_router.py)

On the pinned Atlas d66321e, live Claude was tasked with tightening the checks on Jest summaries and process results. Real Python tests were executed. The Jest logs are test text. The initial 85 tests passed. The two new groups failed on the old code. On the candidate, 101 tests passed, as did 11 and 5 separately. Eight sessions used one model. The final Ready awaits human review. The original project was not modified.

| Metric | Tokens |
|---|---:|
| Advance reservation | 112,000 |
| Of which for critics | 60,000 |
| CLI input | 16 |
| Cache read | 5,192 |
| Cache write | 38,006 |
| Responses | 4,622 |
| Total | 47,836 |
| Of which actual critic usage | 27,706 |
| Unused reserve | 64,164 |

The unused reserve cannot serve as a measure of savings. A comparison with other models at equal quality and price has not yet been conducted.

In local trials, we ran four individual modes and a joint three-host plan using recorded responses. Each one reran the tests from scratch. The test parent checked the full hash of the request, the role and the host. Observers installed in PATH recorded zero invocations of all four CLIs. This trial is not an audit of every network connection made by the operating system. The simulated usage repeats Claude's historical data.

## Local Interface

```sh
cargo build --locked --bins --examples
cargo test --locked
BIN="${CARGO_TARGET_DIR:-target}/debug"
"$BIN/atlas-kernel" route fixtures/router/claude.json 2
"$BIN/atlas-kernel" route fixtures/router/pool.demo.json 2
python3 -I tools/check_router.py "$BIN/examples/agent_trial" "$ATLAS"
```

The first two route commands work without accounts or a project. The last trial requires the [Linux test environment](execution.md) and a [clean copy of Atlas](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032). Paid mode is enabled only by the separate instruction `agent_trial --live-router "$ATLAS" "$NEW_RESPONSE_DIR"`.

The command for a parent program is `atlas-kernel host PROJECT POLICY.json TASK.json`. A trusted controller must prepare the files and store them outside the project. `agent_trial --export-job "$ATLAS" -` creates a public example with a new run identity. The project profile currently restricts the target to Python modules under scripts/. The selected unittest pattern must also cover the new test_runsignal_atlas_*.py regressions. Do not pass the whole of TASK.json to the model. It also contains hidden tests.

The [Bridge](../src/router/bridge.rs) writes one JSON message per line. From `atlas.dispatch.v1`, the parent must send only the corresponding prompt to the specified host, in a new session. The returned fields are host, model, request, session, usage and body. request is exactly the received 32-byte array. session is a hash of the real new session identifier. body is text. usage contains four mutually exclusive integers input, cache_read, cache_write, output. If the provider also includes cache in input, the adapter must prevent double counting. Inventing information is not allowed. The response limit is 128 KiB, and the model text limit is 16 KiB. The parent controls the time limit, cancellation and authorization. The final `atlas.result.v1` contains the report and the candidate. The exit codes are 0 Ready, 1 other completed state, 2 error. No automatic writing takes place.
