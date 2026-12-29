# Atlas RS 0.4 · Seven Agents and One Decision Kernel

In this version, a single task covers 1–6 predefined text segments across different Python modules. The operator selects the goal, the mandatory segments, the unchanging regressions and the budget. The Kernel decides whether a candidate may be presented to a human. The [original Atlas roles](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032/agents) keep the same names. I reduced their permissions for this profile.

| Role | What question must it decide? | What it sees and what it can pass on |
|---|---|---|
| Context Scout | Which segment should we examine first? | Receives the goal, the catalog and excerpts. Returns all mandatory numbers in the preferred order. Free search and Bash are disabled. |
| Planner | Which change depends on which? | Receives the catalog and the Scout's order. Returns numbers and prerequisites. Cannot change the criteria. |
| Elite Coder | What will replace a specific segment? | Sees the old code, local conditions and required prerequisites. Returns text. Cannot choose a path, test or command. |
| Correctness Critic | Which example violates a condition? | Sees both changes, the conditions, the context and the test summary. Identifies the segment, severity and argument. |
| Code Quality Critic | Where will future changes become harder? | Sees the changes and conditions. Does not receive other assessments. A style finding is a recommendation. |
| Security Critic | Which input causes false success or resource exhaustion? | Reads the same changes. Has no permission to run processes or modify files. |
| Integration Critic | Does the result of one function preserve another's prerequisite? | When there is more than one segment, sees the plan, the changes and the test summary. Other critics' votes are hidden. |

Critics are not given the author's identity or reasoning. Regression files are not included in the model request. They are visible in the isolated working copy at run time. Malicious code can influence the result of its own process. This profile is intended for a controlled trial on a trusted project. Text boundaries are checked by bytes. The Python syntax tree and containment within a function are not checked.

## Discussion with Claude and Objections

In the first discussion, Claude identified excessive permissions, the application of an old result to a different tree and the leakage of hidden tests. In the second discussion, we examined whether separate sessions, file separation and a red-to-green transition are sufficient. All three conditions have limits.

- Different sessions do not rule out a shared error from the same model. All eight sessions had one provider. The card records this as `correlated=true`. A majority cannot override a single High or Critical finding. An incorrect veto can also block. A human checks whether the argument is correct.
- Two different files may break a shared agreement. The combined candidate therefore goes through the selected tests and integration review even when the Planner indicates no dependency.
- The success of one new test cannot prove that the requirement is fully met. Scope compares an independently reconstructed tree, and Adequacy checks that the new groups each pass separately after their initial failure. Coverage and Differential use the same quantitative condition in this profile. They should not be counted as independent evidence. Test name overlap and code coverage are not measured. `protected=false`.
- The Scout cannot omit mandatory sources. In this small example, it only proposes an order. I would measure its usefulness by running without it under an identical budget. The current trial cannot establish whether seven roles are economical.

## What We Took from AIWorkHub

| Primary source | Decision and cost |
|---|---|
| [Review receipt](https://github.com/shrec/AIWorkHub/blob/f71bb61052a8255624a424b92ddcc78264755588/src/aiworkhub/quality_review_receipt.py) | A strict response format, a specific request and rejection of repeated sessions. Their independent provider condition is stronger. Here, a trusted adapter itself binds the response to the request. We have no signature and no duplicate detection after process recovery. |
| [Segment replacement](https://github.com/shrec/AIWorkHub/blob/f71bb61052a8255624a424b92ddcc78264755588/src/aiworkhub/semantic_edit_applier.py) | The initial hash of the whole file and a unique match are required. We reassemble the final tree on a second copy. This requires additional disk space and also restricts safe parallel changes. |
| [Additional reviewer](https://github.com/shrec/AIWorkHub/blob/f71bb61052a8255624a424b92ddcc78264755588/src/aiworkhub/review_hedge.py) | Responding to delays using a progress signal is interesting. We have skipped expensive duplication for now. A long silence may be the result of a difficult review. |
| [Automatic rework](https://github.com/shrec/AIWorkHub/blob/f71bb61052a8255624a424b92ddcc78264755588/src/aiworkhub/validation_auto_rework.py) | Recognizing a recurring problem is useful. At this stage, each run has one candidate. A retry is started manually and needs a new check. |

## Real Trial

[Atlas d66321e](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032) · [Live card](agent-live.json) · [Responses](../fixtures/agents/transcript) · [Scenarios](agent-scenarios.json)

The eight Claude sessions included two calls to the code author. The models were sent a total of 35,994 bytes, and we received 5,222 bytes of response text. These figures do not include the CLI's system context or token consumption. The live card reflects the first trial. We later added a full-tree comparison against a second copy, exact count equality, actual RAM measurement instead of a static estimate and a limit on the CLI response stream. With the final version, we reran the tests on the same responses at no additional model cost.

1. The 85 tests of the initial `test_runsignal*.py` profile passed.
2. The test groups of 8 for `runsignal._count_unittest` and 4 for `runcheck.green` each failed separately on the initial tree. This does not mean that all twelve tests failed.
3. With both changes in a temporary copy, 97 tests passed. When rerun separately, 8 and 4 passed. Two Low findings concerned the same case. The final state is Ready. The change was not written.
4. One passing test plus a skipped setUpClass of another class produces the same summary as one skipped method. After time normalization, both read `Ran 1 test … OK (skipped=1)`. In the first case one test passed, in the second zero. The submitted code counts zero in both. Given the exact counting requirement, I would not approve this change yet. It needs individual test events or a separate status for ambiguity.
5. By altering the recorded responses, we tried a cyclic plan, a path specification and a repeated session. All three were rejected. A function that always returns True was blocked after four calls. An artificial High finding blocked the result even after eight calls and 97 passing tests.

## Reproduction

You need the [Execution Engine Linux environment](execution.md) and a clean Git clone of Atlas at exactly the specified revision. ATLAS points to this clone.

```sh
cargo test --locked
cargo build --locked --example agent_trial
python3 -I tools/check_agents.py "${CARGO_TARGET_DIR:-target}/debug/examples/agent_trial" "$ATLAS"
cargo run --locked --example agent_trial -- --simulate "$ATLAS" fixtures/agents/transcript
```

A new paid trial requires an authorized Claude CLI and a new directory. The request sends public excerpts and the proposed text. Keep the response folder outside the project.

```sh
cargo run --locked --example agent_trial -- --live-claude "$ATLAS" "$NEW_RESPONSE_DIR"
```

Calls are sequential. In this example, the maximum is 8 requests and 100,000 bytes in total. The limits are 32 KiB per request, 16 KiB per response and 128 KiB for the CLI envelope. The CLI is given a 100-second timeout and a budget parameter of 0.75 dollars. The Kernel's `tokens=1` is a nominal accounting unit. Each test group is subject to 256 MiB and 20 seconds. At least 768 MiB of availability is checked before a call. The Claude CLI is a separate process, and the test cgroup limit does not apply to it. We do not yet have a shared limit on model processes across different runs.

Determinism applies to the Kernel's decision on the same recorded events. The time, memory, identifiers and model responses of a new run vary. The simulation checks the role and the hash of the request text. Recorded responses are editable. On a malformed schema, the run ends with an error and does not write a complete card. Fully replacing the existing Atlas first requires other work profiles, automatic skill selection, trusted identity and a recoverable journal.
