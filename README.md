# Atlas RS

**Rust 2024 · Linux x86-64 · v0.23.0**

Atlas RS coordinates seven software engineering roles on a single host or across configured hosts. It records decisions, checks evidence and tracks resource limits. The kernel makes deterministic decisions from recorded inputs. Model responses can vary. A candidate marked `Ready` still requires human review.

## Start here

- [Live benchmark](docs/live.md) compares two real coding tasks and explains readiness limits.
- [Schedules](docs/schedule.md) compares serial and parallel schedules offline and in nine live pairs, including concurrent critics.
- [Paired validation](docs/validation.md) compares legacy and Rust verification on the same tasks and documents the limits of the evidence.
- [A missing function or a broken build](docs/missing-interface.md) holds the answers to X1 and X2 of the milestone 1 specification and their limits.
- [Engineering handoff](HANDOFF.md) covers the transfer contents, acceptance checks and open work.
- [Persistent graph and role context](docs/persistent.md) explains the new commands, cache boundaries and measured costs.
- [Decision rules](LAW.md) define what can authorize a transition.
- [Host integration](docs/native.md) covers Claude, Codex, AGY and OpenCode. One configured provider is sufficient.

## Build and inspect

Use a current stable Rust toolchain with Cargo and C/C++ build tools. These local commands require no model account.

```sh
cargo build --release --locked
KERNEL="${CARGO_TARGET_DIR:-target}/release/atlas-kernel"
"$KERNEL" replay "$(cat fixtures/head.txt)" < fixtures/history.jsonl
"$KERNEL" discover .
```

Source discovery supports eight language families. Persistent call graphs currently cover Python. The verified execution profile targets Python unittest projects on Linux. See the [execution requirements](docs/execution.md) before running project tests.

## Engineering guides

The reports below describe the versions in which each capability was introduced. Historical live trials and offline replays are identified separately.

[Code index and change impact](docs/semantic.md) · [Assessment of the Graphify architecture](docs/graphify.md)

[From request to multi-agent execution](docs/intent.md) · [Three live tasks](docs/intent-results.json)

[Installation and use in a host](docs/native.md) · [Four live trials](docs/native-results.json)

[Variable RAM limits and resuming work](docs/flex.md)

[Shared RAM and parallelism](docs/governor.md) · [Trial results](docs/governor-results.json) · [Check script](tools/check_governor.py)

[Using the four CLIs and their limitations](docs/hosts.md) · [Results of real runs](docs/hosts-results.json)

[System audit and compatibility boundaries](docs/audit.md) · [Results](docs/audit-results.json) · [Check script](tools/audit.sh)

[Replanning, DAG, and budget](docs/replanning.md) · [Trial results](docs/replanning-results.json)

[Error remediation and limits](docs/remediation.md) · [Trial results](docs/remediation-results.json)

[Recovery rules, CLI, and real trials](docs/recovery.md) · [Test results](docs/recovery-results.json)

The kernel answers one question. Given the evidence obtained so far about a specific change, which decision is permissible?

[Laws](LAW.md) · [Critique and questions](docs/review.md) · [Compatibility plan](docs/parity.md) · [Tests](tests/laws.rs)

## Atlas Weave

[Parallelism, memory, merging, and limitations](docs/weave.md) · [Live Claude trial](docs/weave-live.json) · [Results](docs/weave-results.json)

`atlas-kernel weave-host PROJECT POLICY TASK` delivers requests for independent coders and, since v0.22, for critics in batches to a compatible parent program. `host` keeps the old sequential protocol. `agent_trial --weave` replays recorded responses. `--live-weave` uses the real Claude CLI. Reports for earlier versions describe the state of those versions.

## Model Router & Budget Engine

[Single host, sharing, Weave, and limits](docs/router.md) · [Live card](docs/router-live.json) · [Checks](docs/router-results.json)

`atlas-kernel route POLICY SLOTS` computes the allocation locally. `atlas-kernel host PROJECT POLICY TASK` communicates with a parent program over standard streams. Only the specified hosts are allowed. This interface does not install a plugin. `--live-router` is an example of a real Claude invocation, and `--router` is a replay with recorded responses.

## Skill Selection Engine

[Assessment of all ten skills](docs/skills.md) · [Inventory and comparison](docs/skills-results.json) · [Second live trial](docs/skills-fixed.json)

The new profile is `agents::run_with_skills`. The controller passes typed facts, and Rust selects the skills. Earlier profiles are retained for old records. `--skills`, `--skills-challenge`, and `--skills-fixed` do not call a model. The new paid trial mode is `--live-skills`.

## Context & Memory Engine

[Selection, memory, and critical assessment](docs/context.md) · [Comparison](docs/context-results.json) · [Live Claude trial](docs/context-live.json)

`agents::run` uses the compact format. `agents::run_with_context` accepts additional sources admitted by the controller. `--simulate` replays the record from the previous version, and `--simulate-compact` replays the new one. `--challenge` checks the new candidate with an additional mandatory test. The new live run also includes this test.

## Agent Runtime

[Seven roles, permissions, Claude's critique, and a real trial](docs/agents.md) · [Live run](docs/agent-live.json) · [Negative scenarios](docs/agent-scenarios.json)

On Linux, `agents::run` creates a candidate in a temporary copy. `agent_trial` checks two Python functions from Atlas. `--simulate` uses recorded responses and actually runs the tests. Live mode is enabled separately. `Ready` means only that the candidate is ready for human review.

## Execution Engine

[Laws, architecture critique, AIWorkHub assessment, and results](docs/execution.md) · [Real trials in JSON](docs/execution-results.json)

Running the fixed Python unittest profile on Linux requires cgroup v2, a systemd user session, busctl, memory PSI, bubblewrap, available user namespaces, /usr/bin/python3, and Git. First read about the isolation boundaries. Use only a permitted project that has been cleared of secrets.

```sh
cargo build --release --locked
cargo run --release --locked -- verify "$PROJECT" 'test*.py' 256 20
cargo run --release --locked --example lease_probe
```

The arguments are the project directory, the pattern for files to discover in the tests/ folder, memory in MiB, and time in seconds. The command being run is fixed. Exit code 0 means only a positive signal from this test, 1 means that no positive signal was obtained, and 2 means a launch or control error. `verify` does not modify the project and does not validate the change as a whole.

## Evidence Engine

[Evidence laws, critique, and real trials](docs/evidence.md) · [Results of 12 runs](docs/atlas-recordings.json) · [Results for the Atlas in service](docs/atlas-live.txt)

v0.2.0 adds checking of two different sources. `audit` only reads an old directory. `TestRequest`, together with a trusted host, checks the result of a current Python unittest. It has been tested on Linux. Opening files safely requires the Unix rustix.

```sh
cargo run --locked --quiet -- audit "$RUN_DIR"
```

The result of a historical audit is informational only. Detailed reproduction instructions are given in the report.

## Running

Rust and Cargo are required. Tested on Rust 1.100.1. Python is used only to regenerate test data from the old version.

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo run --locked --quiet -- replay "$(cat fixtures/head.txt)" < fixtures/history.jsonl
```

The demonstration history contains 25 events. In the synthetic example, all required checks were performed, human approval was recorded, and 8,800 notional tokens remained. The response will be

```json
{"applied":false,"events":25,"phase":"Approved","tokens_left":8800}
```

`Approved` describes the decision recorded in the history. It does not give the program permission to modify project files. All persons in the test journal are simulated. In a real history, the anchor hash must come from a trusted store independent of the journal. The two files placed in the same directory are only an example.

## Six laws

1. **Identity.** The task, rules, initial tree, environment, and limits must be defined in advance. Each attempt has its own identity.
2. **Evidence.** A claim must come from a source authorized for the specific check. A missing response cannot mean success.
3. **Contradiction.** A failed result cannot be overwritten with success on the same tree. An unknown result stops the process. An infrastructure disruption has a separate, limited retry.
4. **Resources.** Free memory is assessed before launch, and the planned upper bound is spent. The reserve set aside for verification cannot be sacrificed to start work.
5. **Approval.** A human makes the decision on the basis of specific evidence. A change can be revoked even after approval. An external writer must recheck that it is still current.
6. **Recovery.** The same ordered records yield the same decision. A history with omissions or truncation cannot satisfy the known final hash.

## State

```text
Frozen → Drafting → Checking → Ready → Approved
             ↑          ↓
             └────── Blocked

Any active phase → Suspended or Invalidated
```

Three candidates that differ from the initial tree are allowed, as are two additional infrastructure attempts for the entire run. This is the initial policy. The upper bound on technical failures prevents work from continuing indefinitely. An exhausted limit yields a Refusal. The control layer must stop further attempts. Reviewing one candidate requires 8 checks. A unified tree additionally requires a differential test and an integration review, and a protected project requires a protected-tree assessment.

## Usage contract

- `Kernel::freeze` creates the state. `apply` accepts only an event bound to the current head. A rejection does not change the state. `StartDraft` or `StartCheck` returns the identity required for the response to a specific piece of work.
- Parallel checks operate under different permits. If another event was recorded earlier, the trusted receiver rechecks the permit. It never automatically replaces the old head of a human approval.
- Every line ends with LF and is at most 8,192 bytes. The first line is the Contract. The rest are Events. The head is computed from the typed data and the previous head. Changing the field order in the source JSON does not change the value. The Rust serialization format is part of v1. Changing the format requires a new version.
- Memory holds at most three tree identities and the statuses of eleven checks. The full material must be stored externally. The kernel does not accept model dialogue, search text, or full log contents.
- `available_mib` is a figure supplied by a trusted supervisor that accounts for resources already reserved. The kernel neither measures RAM nor launches processes. `Actor` is a statement by a trusted adapter. Sending JSON does not prove a person's identity.
- `ProtectedTree` accepts attested aggregates from an unchanged set of checks. `still_passing` must be the size of the **intersection** of the initial and new passing tests. Comparing two total counts is not sufficient for this.

A trial Claude adapter is available in the example. A local journal is used for recovery. `review` hands over a finished session as a patch and `check` confirms what you applied. See [Apply the result](docs/intent.md#apply-the-result). Atlas does not write to the working tree. Signature verification is not yet implemented. The existing Atlas remains the working version.

## License

Copyright (C) 2026 null0xxx.

Atlas RS is licensed under the **GNU Affero General Public License v3.0 only** (`AGPL-3.0-only`). See [LICENSE](LICENSE) for the full text and [third-party notices](THIRD-PARTY-NOTICES.md) for material under other terms. Whoever distributes Atlas RS, or lets others use a modified version over a network, must offer them its source code under the same license.

Running Atlas RS on a project does not put that project under this license. The skill file that `native install` writes remains part of Atlas RS.
