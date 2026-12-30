# Plan for Preserving Existing Capabilities

The baseline version is [Atlas 5.1.1](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032). The [inventory](../fixtures/atlas-v5.tsv) stores the path, Git object identity and mode for 757 entries. These include 88 Python files in scripts and 151 test modules. This is an accounting record. Functional parity must be confirmed separately for each capability.

**Cutover condition** — The new version must not replace the existing Atlas until the required evidence has been collected for the areas listed below. First compare the results of both computations on the same observations. Only the active system may perform the actual change.

| Area | Rust v1 | Required follow-up verification |
|---|---|---|
| Task intake, clarification, headless stop, initial approval | Starts with an already frozen contract | An ambiguous request must not proceed to writing. The kept v5 installation finishes its old task packets, checked at the replacement |
| 7 agents and root | The three critics and the integration role are distinct sources | Actual permissions of the seven roles, context separation, handling of late responses |
| atlas, atlas-weave, atlas-resume | No working host yet | Discovery, launch, interruption and recovery on each host |
| 7 internal skills | Not connected | tdd, codebase-design, diagnosing-bugs, domain-modeling, research, grilling, code-review. Separately for each one, selected, loaded, claimed, observed |
| 6 lenses and quality conditions | Accepts normalized results | Real runcheck, lint, pathcheck, reqcoverage, schema, AST, SAST, syntax, predcov, redgreen and floorsynth. Rejection of incomplete evidence |
| VERIFY / REFINE | At most 3 distinct trees | Comparison with the old should_refine and the mandatory repetition exceptions, separate handling of orchestrator faults |
| Weave | Differential and Integration are mandatory on the combined path | plan DAG, scope disjointness, criteria partition, node base, gas, deadlines, lease fencing, requeue, shared tree |
| Context and memory | Evidence by identity only | SAFE-2, ContextGraph, hooks, selection and source version. Search must not become a filter on mandatory checks |
| Processes and quotas | Per-run cost and launch veto | Shared atomic reservation, cgroup, stdout/stderr, timeout, isolation, actual consumption |
| Recovery and versions | Replay of an already existing journal | Atomic writing, crash testing, checkpoint, resume and rollback. The kept v5 installation finishes its old `.atlas` runs, checked at the replacement |
| Four hosts | Not connected | Claude Code, Codex, OpenCode, Antigravity. Real verification of packages, installation, updating and removal |
| Protected change | Evaluates immutable law and progress preconditions | Independent LENREK preview, identical file manifest, external lock, single-use consumption of approval, a single writer |

## What we actually compared

The old Python verdict.gate is called on every combination of nine binary factors, with four severity levels. Each line is compared with the actual Rust transitions, with the checks run individually. We recorded 2,048 matches, 18 OK and 2,030 UNVERIFIED. The old OK corresponds to Ready. Approval is a separate subsequent step.

The factors are critic defect, runner success, positive test count, collected, lint, coverage, path, documentation and schema. This does not cover raw log interpretation, omitted fields, mixed severities, all possible numbers or the final OUTPUT. The expected values stored in Rust are obtained directly from the old code. There is no manually rewritten parallel decision function.

## Reproduction

Set the ATLAS_V5 variable to the path of a trusted, clean Atlas working copy. A normal test run does not require Python or network access to obtain the source.

```sh
python3 -I tools/inventory.py "$ATLAS_V5" | diff fixtures/atlas-v5.tsv -
python3 -I tools/legacy_oracle.py "$ATLAS_V5" | diff fixtures/legacy.txt -
cargo test --locked --release
```

Independent control checkpoints are required to verify the integrity of a real journal. The sample history generator examples/history.rs only demonstrates the format.

## Next experiment

An adapter without write permission should read the real artifacts of one completed Atlas run. It should first confirm the candidate identity, sources and all required fields. It should treat missing data as unverified. From the same history, it should remove one result at a time, replace it with an old version or change the order. Investigate every case in which the new core reports readiness while the old system blocks the change.
