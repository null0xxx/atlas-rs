# Atlas RS 0.11 · Adaptive replanning

[The original Atlas plandag.py](https://github.com/null0xxx/atlas-orchestrator/blob/d66321e6041818658060c9a20f03aeaf040b6032/scripts/plandag.py) includes dependency closure, topological sorting, a dispatch limit and the splitting of work into child tasks. At this stage, the Rust version leaves the initial functions and criteria unchanged during replanning. Replanning has no permission to create new tasks or remove old edges.

## Decision making

The [0.10 remediation rule](remediation.md) applies to a single independent function. When there are several failures or a dependent function, we make an additional Planner call only if a test failure has been confirmed in the combined suite, the result has repeated twice in the individual suites and resources are sufficient. A Blocked status is not enough on its own. The repeated runs check the same tree, the number of passing tests and a hash of the FAIL/AssertionError lines. This method cannot establish that all tracebacks are identical or determine causality.

In the first review with Claude, we criticized the reuse of old responses. When a new edge is added, the consumer function may receive data that has already changed. We therefore rerun both the failed function and the function receiving the new edge, along with every function that depends on them directly or indirectly. Only changes outside this group are retained. Each agent receives its current direct prerequisites. Its own previous code is provided to it as a version to be verified. Test text and process logs are not passed into the replanning prompt.

In the second review, Claude presented a case in which a producer returns an amount in cents while the consumer expects dollars. If only the consumer's test fails, the graph cannot prove that the error is in the consumer. A second automatic replanning is forbidden when a conflict remains against an unchanged producer. The kernel keeps the Blocked state. The producer scenario tests exactly this case with an artificially incompatible requirement.

## Rules and limits

- Planner returns a complete, topologically sorted list. The after field contains the direct prerequisites. An identical plan is also acceptable when adding an edge is not justified.
- At least one end of a new edge must belong to an already affected branch. A cycle, an omitted obligation, a duplicate or the loss of an old edge blocks execution.
- The work required under the old graph is estimated first. If even this does not fit within the budget, Planner is not called. The kernel then checks the same limit against the new graph. The cost of a Planner call already made still counts. If resources are insufficient, no coder for the branch is called.
- One replanning or one isolated repair is allowed per task. An unchanged result stops the process. A new candidate goes through full testing again and, if successful, through review by the critics.
- In the output, result.remediation.replan shows the initial and accepted plans, the failed, retained and rerun functions, and the groups. A group indicates that work can run in parallel. Physical parallelism is determined by the host and the free RAM.

## Enabling

In the [sample policy](../fixtures/router/replanning.json), repair_once is true and replan_slots is 2. The default route does not make an additional Planner call. For N initial functions and K additional coders, where N is at least two, N + K + 7 slots are required. Because of the limit of 12, N + K must not exceed 5. K must not exceed N.

The two-function example provides for 11 calls and 154,000 tokens. Of this, 60,000 is for the critics, while the 42,000 for replanning consists of a 10,000 window for Planner and 16,000 windows for each of two coders. This is an upper planned reserve. Before replanning starts, the remaining prompt limit must be at least (K + 5) × 32,768 bytes. In the trial, job.max_calls was 11 and job.max_prompt_bytes was 300000.

With an existing trusted NDJSON host, use the same Linux binary, TASK and STATE. STATE is a new directory outside the project. When the grant for one process is exhausted, the [recovery mechanism](recovery.md) is used.

```sh
export ATLAS_RECOVERY_OWNER=local-operator
atlas-kernel start "$PROJECT" fixtures/router/replanning.json "$TASK" "$STATE" 4
atlas-kernel resume "$PROJECT" fixtures/router/replanning.json "$TASK" "$STATE" 7
```

## Experiments

The [mixed trial](replanning-trial.json) uses Atlas d66321e6041818658060c9a20f03aeaf040b6032. In four recorded responses from 0.9, we deliberately altered the output of two coders. We removed the duplicate value check in _count_jest and allowed a negative test_count in runcheck.green. These errors were not present in the original responses.

In seven new Claude Sonnet 5.6 sessions, Planner kept the branches independent. It used 4,664 tokens, the two coders used 12,249 and the four critics used 27,883. The total is 44,796 new tokens, or 64,916 including the 20,120 tokens accounted for the four old positions. The design reviews are not included in the accounting for this run. The host answered requests sequentially. No speed gain was measured. The four critics were from the same model family. They returned no findings. 101 tests passed. Ready means only ready for human review.

The [replay test](../tools/check_replanning.py) does not connect to a provider. It reconstructs the same tree from recorded responses in four processes. Additional scenarios run a real Python suite with responses prepared in advance. Adding an edge, retaining a producer, rejecting edge removal, and stopping excess spending and fruitless repetition were verified this way. [Results](replanning-results.json).

```sh
cargo test --locked --offline
cargo build --locked --offline --bins --examples
python3 -I tools/check_replanning.py "${CARGO_TARGET_DIR:-target}/debug/examples/agent_trial" "$PROJECT"
```

A clean checkout of the specified commit and Weave's Linux isolation environment are required. The trial does not publish any changes to the source project.
