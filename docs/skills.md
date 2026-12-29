# Atlas RS 0.6 · Which Skill Should Become Law

**Decision.** Rust controls selection, permissions, ordering and verifiable conditions. Agents reason about the meaning of the request, the cause and the design. Selecting a skill does not prove that the model used its method.

[Selection code](../src/skills.rs) · [Legacy rule comparison](../src/skills/legacy.rs) · [Controller](../src/agents/mod.rs) · [Inventory and results](skills-results.json)

## Inventory and primary sources

[Atlas d66321e](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032) contains 29 recorded SKILL.md files. The three main commands appear in five places, and the seven engineering skills appear in two. There are 10 distinct names in total. The report stores the path, length and SHA-256 of each file. Loading of all seven packages was verified, as were the size, hash and distributed-copy match of the 15 files in provenance.json. The hashes rely on a pinned Git version. Full behavioral equivalence of the commands across platforms has not been verified.

- [Three commands](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032/skills) and [platform versions](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032/runtimes)
- [Seven engineering skills](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032/references/upstream-skills) and [the legacy selection function](https://github.com/null0xxx/atlas-orchestrator/blob/d66321e6041818658060c9a20f03aeaf040b6032/scripts/activation_contract.py)

## Assessment of each skill

| Skill | What moves into deterministic control | What remains judgment, and where the boundary lies |
|---|---|---|
| atlas | Single-slice profile, immutable task, allowed file, resource limit, checks | Understanding the goal and weighing trade-offs. Presenting work to a human does not trigger an automatic write. Not all dialogs from the old platforms have been ported. |
| atlas-resume | A resume request is a separate state. In this profile it stops with ResumeNeedsLedger | Automatic continuation is unreliable without a durable ledger, a session owner and cancellation of old assignments. A human may need to clarify whether existing answers are still current. |
| atlas-weave | 2–6 slices, dependency ordering, prohibition of duplicates and cycles, combined tests, integration review | Decomposition and discovery of relationships remain with the Planner. Execution is sequential at this stage. We do not yet have the old parallel queue or reassignment. |
| tdd | A new regression group must fail before the change, then combined and individual checks must pass | The controller defines a good example and the expected result. A group failure does not prove that each test failed individually, that it failed for the right reason or that a full TDD cycle took place. |
| diagnosing-bugs | A bugfix requires an initial reproduction and re-verification after the change | The code author receives a short instruction to assess the cause, the counter-case and compatibility. A single red test cannot establish the cause. |
| codebase-design | When an interface changes, the instruction is given to the Planner and the Elite Coder | The right module boundary, locality of change and excessive abstraction are matters of judgment. A pure refactoring needs a comparison of successful initial and final behavior. The current profile stops it separately. |
| code-review | Two independently assigned roles for correctness and quality, a strict response format and a High/Critical veto | The critics assess the specification and maintainability. They do not receive the author's instructions. They have no permission to create their own subagents. Sessions from a single provider may miss the same things. |
| domain-modeling | Nested GLOSSARY.md, CONTEXT.md, GLOSSARY-MAP.md, docs/adr and terminology changes under approved paths activate the rule. An excerpt supplied by the controller is required | The Scout uses the terms to set priorities. Updating the glossary, writing ADRs and independently resolving terminology conflicts are not part of this profile. |
| grilling | An unclear task stops with the reason AskUser or HeadlessAmbiguity | Choosing the right question and recommendation remains part of the dialog. There is no automated interview or storage of one yet. |
| research | An unresolved external fact stops the run with the reason ResearchNeedsEvidence | A human or an authorized researcher selects the primary source and draws the conclusion. This profile grants no internet access. The selector does not check the authenticity of a source. |

## Claude's critique and our decision

In the first review, I gave Claude the text of all seven public engineering skills, the selection function and the structure of the three commands. The main objection was that requiring a red test for a pure refactoring would encourage artificial failure. For this reason, `refactor` and `test` explicitly stop in this profile. The historical rules for selecting them remain available in legacy mode.

The second review identified three risks. Reproducing the old rules exactly also reproduces their errors. The classification supplied by the controller may be wrong. A hash of the sent text cannot confirm the quality of execution. Because of this, the compatibility comparison, the new decision and the testing of the candidate are recorded separately.

## Which rules changed

- The old Python function already uses the stage, role, type and platform. Its readable Rust copy matches all **1,480** comparisons by name, status and order. The comparison covers four known platforms, an unknown platform, four types, six stage values, nine role values and additional conditions. Not all text fields and not the full protocol of the old ledger were compared.
- The old function selects domain-modeling when targets are unknown, but may miss a nested path. In the new mode, an omitted mandatory field is an error. An empty known list does not activate the domain. Paths are controller data only. The skill does not open files.
- The new profile `agents::run_with_skills` requires `Facts`. For a change, every file must be explicitly allowed. The package combines the role instruction with the required context. Truncating them is not permitted. The instruction is compiled into Rust. No third-party package is loaded at run time.
- The decision record shows the role, the rules, the supplied instructions and the hashes of the request and response. `compliance=not_assessed` means that the model's internal method is unconfirmed. This does not change the results of the checks. The previous APIs remain for the old experiments and do not invoke the new selection.
- The new profile relies on a trusted caller. We do not yet have signed authorization, a durable ledger of all refusals or systemic protection against arbitrary changes to the classification after a response.

## Two live runs

[First card](skills-live.json) · [Extended run](skills-fixed.json) · [Direct checks](../fixtures/skills) · [Replay code](../tools/check_skills.py)

Seven Claude roles took part in both runs. The controller called the Elite Coder twice, once for each file. In total there were 16 distinct sessions from a single provider. The changes affected two functions, `runsignal._count_jest` and `runcheck.green`. The original Atlas is unchanged.

| Run | Result |
|---|---|
| Original 85 tests and 13 new checks | Both new groups failed initially. The candidate passed 98 tests. The lists of all four critics were empty. |
| Replay of the first responses with an additional test | In the string `Tests: 1 failed, 0 failed, 2 passed, 3 total`, the last 0 masked the first failure. Blocked was recorded after four invocations. |
| Second live run | I clarified the rule for duplicated counts and for more than nine digits. Both new groups failed initially. The new candidate passed 101 tests, then 11 and 5 separately. The verdict is Ready, for human review. |

This is a check of a specific Python profile. The Jest results are supplied as test text. No real Node or Jest process was run. A syntactically convincing fake log may still resemble a valid summary. Compared with the first run, both the request and the code changed. The quality improvement cannot be attributed to skill selection alone.

Separately, the 61 Python tests in `test_activation_contract*.py` passed in a normal environment. The isolated verifier returned Unconfirmed on this set. This result was not included in the positive evidence. The script for the 1,480 comparisons calls the Python function of the pinned Atlas directly.

## Cost

With `render_skill_injection` from the pinned Atlas, the two full packages for a single Claude coder were 8,047 and 9,347 bytes. In the corresponding Rust invocation, the additional JSON for the new instruction was 182 bytes. We ported only part of the old broad process. These figures describe the size of different content. No percentage reduction in tokens or price for the whole task was measured. The user text of the first live run was 28,525 bytes, and that of the second was 33,337.

## Replay

You need the [Linux isolation environment](execution.md) and a clean Git copy of the pinned Atlas. The script imports Python from this copy. Use only a trusted copy. Replaying the public records does not require calling Claude.

```sh
cargo build --locked --bins --examples
cargo test --locked
BIN="${CARGO_TARGET_DIR:-target}/debug/examples"
python3 -I tools/check_skills.py "$BIN" "$ATLAS"
"$BIN/agent_trial" --skills "$ATLAS" fixtures/skills/transcript
"$BIN/agent_trial" --skills-challenge "$ATLAS" fixtures/skills/transcript
"$BIN/agent_trial" --skills-fixed "$ATLAS" fixtures/skills/fixed
```

For a new paid run, `--live-skills` takes the same project and a new, not yet existing directory outside it. The model receives public excerpts and the candidate text. The trial records are not signed. A rerun executes the tests again.
