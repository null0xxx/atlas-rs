# Atlas RS 0.12 · Integration Audit

**Decision** — This version is suitable for preparing and verifying changes to preselected Python functions on Linux. We do not yet recommend fully replacing Atlas 5.1.1. The original repository is unchanged. The commands do not publish changes automatically.

The comparison baseline is [Atlas 5.1.1](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032). The inventory of 757 Git entries was recalculated. We gave Claude Sonnet the Rust source for an independent static review. In a second review, we assessed test identity, context approval and the limitations of the evidence. Automated checks ran locally. Agent responses come from previous sessions and controlled scenarios. [Measurements](audit-results.json).

## Critical Defects

| Problem reproduced in 0.11 | Behavior in 0.12 |
|---|---|
| A test timed out, but the record became finished and a negative assessment of the code was saved | Re-verification stops without a conclusion. The record stays open. 4 responses and the accounting of 20,120 tokens were preserved |
| 102 tests passed on the candidate, but one method had been replaced by another. With the same count, the old kernel issued Ready | A test identity mismatch stops the process after four calls. The four critic sessions are no longer spent |
| Because of one failed response, other received responses were also counted as transport errors | The cost of each response is accounted for separately. The full reserve remains on an uncertain request |
| Because of incomplete usage, the next valid response was no longer saved | After rejecting a fully read response, the remaining responses continue to be accepted. An I/O error in private storage still stops writing |
| A recorded cost above the limit caused the same error again during recovery | overrun preserves the actual cost and forbids further dispatch. Uncertain responses can be reconciled |
| The agent host name agy returned an empty result in the old skills matrix | agy and antigravity return the same rows |

In addition, replacing or deleting the binary during a run can prevent a worker process from starting. During the audit, one attempt returned Suspended at the same moment Cargo replaced the file. In a separate test, a disposable copy was deliberately deleted. The file used to start a process must now match the device and inode of the current executable. On a mismatch, all four received responses are saved. This preliminary check does not rule out a change between the check and the launch. Use an unchanging binary for active work.

## Bash Availability

GNU Bash 5.3.9 was checked on the host. Both /usr/bin/bash and /bin/bash exist. The minimal Bubblewrap profile exposes only individual programs. The old test_activation_contract.py runs bash -c directly. In the minimal environment, two methods ended with FileNotFoundError. The 61 tests in the same file passed both in a clean separate copy and in the isolated environment with Bash enabled.

```sh
atlas-kernel verify "$ATLAS_V5" test_plandag.py 256 30
atlas-kernel verify-bash "$ATLAS_V5" test_activation_contract.py 256 85
```

verify-bash is available directly to the host. The Bash file is attached to the process in read-only mode. Its hash is included in the policy and checked before launch. The host's entire /usr/bin, user files and network are not exposed. The integrated agent path remains on the minimal profile. This command does not allow an arbitrary shell command to be passed as an argument.

## Assessment of All Engines

| Component | Verified boundary and remaining limitation |
|---|---|
| Kernel and protected changes | 2,048 normalized cases taken from the old verdict.gate matched. Human approval is bound to a specific result. Protected tree comparison is in the kernel, while the agent path operates in protected=false mode |
| Evidence | 12 historical records and 300 negative checks. The archive remains supporting material. It cannot replace a current test result |
| Execution | Time, memory, process count, output data limit, isolation and forced process termination were checked. Requires Linux, a systemd user session, cgroup v2 and Bubblewrap |
| Agent Runtime | Sequence of all seven roles, schema, investigation, critic veto and initial file state. Controlling a text segment of a file cannot prove that function semantics are fully preserved |
| Context & Memory | The CLI previously always used an empty policy. The optional context field of TASK now accepts host-approved, hash-pinned role-specific segments. In a trial with 2+6 calls, only Planner received the additional 152 bytes. A changed request and source hash are rejected |
| Skill Selection | 0 mismatches across 1,480 legacy cases and a check of 15 files. Selecting a rule does not prove that it was followed. refactor and test-only jobs will stop in this profile |
| Model Router and Budget | Claude, Codex, AGY, OpenCode and a mixed route were checked by simulation. This is not a live authorization check of the four providers. The host confirms the real account |
| Weave | Normal and reverse order, channel disconnection, duplicate response, process loss. Critics from the same family do not guarantee independence |
| Recovery | An unconfirmed request is not repeated automatically. The 2 MiB local record contains plaintext. Recovery requires the same executable. Finish work started in 0.11 with its original binary |
| Remediation | One bounded attempt, mandatory repeat testing and a reserve for critics. An unconfirmed cause does not grant permission for automatic modification |
| Replanning | The graph, cycles, retained branches and recovery with four processes were re-verified. A limit of 12 calls applies. Creating new functions and deleting approved links are restricted |

## How Success Is Measured

Test method success is recorded using a fixed Python unittest adapter. For each module, a hash of the sorted identities, including repetitions, is stored. Rust compares the baseline and the individual regression groups against a single combined candidate. An exact match is deliberately required because the agent does not change tests in this profile. Results exceeding 512 groups, 65,536 successes or a 64 KiB stream are not confirmed within these boundaries. An identical ID cannot prove that an assertion is unchanged. The test and the candidate run in the same interpreter. A hash is not an independent attestation.

273 active tests from five suites passed on the release binary. Other runs executed 43 Atlas context tests, 114 journal tests, 102 predcov tests and 9 AIWorkHub budget tests. The results are separate because different scenarios repeat some tests. 101 tests passed on the Atlas agent candidate. As estimated with o200k_base, used as the token measure, the compact package was 9,115, the initial one 9,651, the one with relevant additions 9,962, and supplying full information to everyone 12,369. Selection does not always reduce the cost.

## Reproduction

```sh
export CARGO_TARGET_DIR="$PWD/target-audit"
export PYTHON=/absolute/path/to/venv/bin/python
bash tools/audit.sh "$ATLAS_V5" "$AIWORKHUB" "$PWD/../new-audit-results" "$GRAPHIFY" "$WOW"
```

A local cache of the Rust dependencies, Python tiktoken 0.14.0 and the o200k_base data are required. The AIWorkHub commit is f71bb61052a8255624a424b92ddcc78264755588. The last two arguments are the checkouts pinned in [persistent results](persistent-results.json). They add the graph measurements, where everything except timings must equal the record. Without them the audit ends by naming that check as not run. A named checkout that is missing stops the audit. Use a new report directory. Do not rebuild the binary in the same target directory while a run is in progress. The audit actually stops its own disposable processes. It does not create new paid sessions.
