# Atlas RS 0.10 · Error Remediation

The mechanism is opt-in. One additional programmatic fix is allowed per task. The old route applies by default.

## Why we limited automatic intervention

The [old Atlas](https://github.com/null0xxx/atlas-orchestrator/blob/d66321e6041818658060c9a20f03aeaf040b6032/scripts/atlasrun.py#L798) distinguishes coder problems from orchestrator problems. The critics' severity rating can trigger two rounds of rework. In some cases, a correctness or security finding leads to rework even at low severity.

We gave Claude the design description in two reviews. The first critique addressed cause identification, budget and crashes. The second review raised a counterexample. A test for function A may fail on its own while the problem in the combined check originates in function B. Repeating the tests cannot rule out this possibility. Automatic remediation is therefore an experiment that requires a new full verification. Even the fact of a single failure gives the model information. From that point on, the regression suite can no longer be considered a fully independent final evaluation.

## Decision

| Evidence | Action |
|---|---|
| Combined tests pass | No additional coder is called |
| The test suite for one specific function failed | Dependencies are checked, and the failure is repeated on the combined copy and on the original copy with only this change |
| Other suites pass and the same suite failed in all three attempts | One new EliteCoder session receives the function task and the previous attempt |
| Multiple failures, no local failure or a dependency | planner_review requests a plan revision |
| Unclear or interaction-dependent result | supervisor_investigation or safe stop |
| Unchanged response, revert to the original or a second failure | Work stops |
| High or Critical | The candidate is blocked and the issue is handed to a human |
| Ready | A human can review the result. The source is unchanged |

Only the coder call is executed automatically. planner_review and human_triage are recommendations for the next step. Critic text does not authorize additional spending. No permission to remediate is granted in case of a timeout, a RAM shortage, an incomplete response or an unknown transport outcome. The [recovery rules](recovery.md) may apply in these cases.

The kernel checks the status of the test suite. It does not establish that the same specific assertion failed. Here, isolation means the original project with only one candidate change. Hidden interdependencies between functions may remain. The verification record of the previous candidate is kept in remediation.previous, and the diagnostics are kept in remediation.diagnostics. The combined test, each regression and the critics for the new candidate run again from the start, provided the preceding mandatory stages pass.

## Enabling and cost

Use the [example policy](../fixtures/router/remediation.json), where repair_once is enabled. For two functions, job.max_calls must be at least 9. In the trial, job.max_prompt_bytes was 200000. The whole route must be funded in advance.

| Part | Calls | Planned tokens |
|---|---:|---:|
| Scout and Planner | 2 | 20,000 |
| Two coders | 2 | 32,000 |
| Additional coder | 1 | 16,000 |
| Four critics | 4 | 60,000 |
| Total | 9 | 128,000 |

Prompt bytes are limited separately. Before remediation, 32,768 bytes must remain for each outstanding request, including the additional coder. With six functions, the additional request would exceed the limit of 12, so the plan is rejected. With up to five functions, diagnostics use at most N+2 additional test processes per pass. Local checks are repeated during recovery. This calculation does not imply an exact guarantee of provider billing.

The following commands can be used from the existing NDJSON host. TASK refers to the host's unchanged job and facts file. STATE is a new directory outside the project. The second run requires the same binary.

```sh
export ATLAS_RECOVERY_OWNER=local-operator
atlas-kernel start "$PROJECT" fixtures/router/remediation.json "$TASK" "$STATE" 4
atlas-kernel resume "$PROJECT" fixtures/router/remediation.json "$TASK" "$STATE" 5
```

## Live trial and reproduction

The starting project is atlas-orchestrator, commit d66321e6041818658060c9a20f03aeaf040b6032. In the [mixed trial record](remediation-trial.json), the first four responses are taken from the 0.9 trial. We deliberately removed `label in counts or` from the third response. As a result, _count_jest received a repeated value. We introduced the error for the test, and it should not be considered an error made spontaneously by a new model.

We stopped at the limit after the first four positions. In the next process, five new Claude Sonnet 5.6 sessions ran. The coder restored the omitted check. Its session consumed 6,757 tokens, and the four critics consumed 27,745 in total. New spending is 34,502, or 54,622 including the 20,120 accounted tokens of the earlier responses. This comparison does not measure the cost of different models or a percentage of savings.

In the combined test, 101 active tests passed. None of the critics returned a finding. All four belong to the same family. The possible slowdown in processing long numeric strings, noted in 0.9, is a separate issue. This fix does not demonstrate that it has been resolved.

The [final test](../tools/check_remediation.py) does not connect to the provider. It splits the same job into three processes (4, 1, 4), compares the final tree, and checks the unchanged second function and the spending. In the second scenario, the returncode type check in runcheck.green is deliberately disabled. The response is prepared in advance. Other scenarios check two failures, dependencies, a failure that occurs only in combination, an unchanged response, an insufficient budget, a remaining problem and a High rating. See the [results](remediation-results.json).

```sh
cargo test --locked --offline
cargo build --locked --offline --bins --examples
python3 -I tools/check_remediation.py "${CARGO_TARGET_DIR:-target}/debug/examples/agent_trial" "$PROJECT"
```

A clean checkout, Linux and the Weave isolation environment are required. No code is published to the project's working copy.
