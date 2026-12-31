# Atlas RS 0.9 · Work Recovery

This memory stores the responses, request identities and costs associated with one specific task. The host is responsible for preserving the task, the policy and the initial project. Responses are not automatically carried over into the context of another task.

## What changed

We studied [atlas-resume](https://github.com/null0xxx/atlas-orchestrator/blob/d66321e6041818658060c9a20f03aeaf040b6032/skills/atlas-resume/SKILL.md) and [resume.py](https://github.com/null0xxx/atlas-orchestrator/blob/d66321e6041818658060c9a20f03aeaf040b6032/scripts/resume.py). We kept the explicit selection of a session. The date of the newest file cannot establish the owner. In the old DAG, abandoned RUNNING work became PENDING again. By that point the provider might already have produced a response and charged for it.

In two reviews with Claude, we examined the opposite case. If the record has already reached disk but the process died before sending, blindly blocking the request is too strict. However, we get the same record if the response was lost in transit. The new system therefore requires evidence from the host even in the first case. This sometimes delays recovery. We cannot guarantee exactly-once remote execution.

| State | Decision |
|---|---|
| open | Work that has been started can be continued |
| paused | A new limit sufficient for the next group is required |
| uncertain | The full reserve remains on an unconfirmed request. A receipt or quota-refusal is required |
| unusable | A reply arrived and reported its usage, but it cannot answer the call. Its real usage is recorded. This run cannot continue |
| refused | A call was refused at all four allowed attempts. status names the call and the reason under refused. This run cannot continue |
| finished | result shows the historical outcome. resume is blocked |
| reload_required | Persistence could not be confirmed. The process must be closed and the record reopened |

The limit on new calls applies to a single run. If the next group contains two new requests and permission remains for only one, both are stopped. Reading a stored response does not consume a new call. Total cost accounting does not start over. charged_tokens includes both cache tokens and the reserve for uncertain requests. This figure is not equivalent to a monetary bill.

## Usage on Linux

A trusted parent process drives stdin/stdout using the existing Weave NDJSON protocol. Use the same binary, project directory, policy and task JSON. STATE is a new directory outside the project, on a trusted local disk. Bind only one STATE to each run. Duplication across separate directories is not checked.

```sh
export ATLAS_RECOVERY_OWNER=local-operator
atlas-kernel start "$PROJECT" "$POLICY" "$TASK" "$STATE" 4
atlas-kernel status "$STATE"
atlas-kernel resume "$PROJECT" "$POLICY" "$TASK" "$STATE" 4
atlas-kernel result "$STATE"
```

A value of 0–12 new requests is allowed. The exit code for exhausting the local limit is 3. Read status after the current writer has finished. Optionally, set ATLAS_EXPECT_HEAD to the independently stored latest head, written as a 64-character lowercase hex value. The trusted host must update this value after every change. A stale value will block even the new state.

For an uncertain request, use only one of the following operations, whichever applies.

* `atlas-kernel receipt "$STATE" < original.ndjson` accepts the original response with the same request, host, model, session, usage and body fields.
* `atlas-kernel quota-refusal "$STATE" proof.json` accepts the request, host, model, executed=false, charged_tokens=0 and evidence fields. request and evidence are 32-byte JSON arrays. evidence must refer to unique proof that the host has verified. Rust checks that the values match, while the host itself is responsible for the truthfulness of its claim. An HTTP 429 or a timeout alone is not sufficient. Such a proof is accepted however many came before it, because it only settles the account. Only another attempt is limited. One call is sent at most four times. resume gives every new attempt a new ID. When the fourth attempt is refused as well, the run ends with the phase refused, and resume stops with the reason before anything is sent. If another call of the group is still open, the phase stays uncertain until its receipt or proof arrives. The phases unusable and overrun also go before refused. The refused call is listed under refused in every case.

If no evidence can be found, keep the old state and verify the cost with the host. Starting again in another directory is new work and creates additional cost. This release does not include automatic import of old Python sessions, recovery of a corrupted record from a backup copy or migration of other checkpoint formats. The single one-time rewrite from format version 1 to version 2 is described below.

## Trust and storage

[Store](../src/recovery.rs) locks a stable directory. Every update is completed by synchronizing a temporary file, replacing the old file atomically and synchronizing the directory. Opening checks the record and saves it once more in the same way, so that a power cut cannot take back what the new process reports. It therefore needs a writable disk with a little free space, also for `status`. [ADR 0005](adr/0005-narrow-file-layer.md) names the assumption about the disk. The session of `ask` and `draft`, with its request, is saved in the same way, and so is the patch of `review`. There is one current checkpoint, at most 2 MiB. Storing the previous hash does not create a full history. The owner name is not authorization. Responses are plaintext. Use a protected directory (0700), a protected file (0600) and, where necessary, an encrypted disk. Without a trusted external value, the hash will not detect a rollback to an old copy.

A receipt with an empty text or one above 16 KiB records its usage and answers nothing. So does a cut-off reply that a local CLI marks as such. status lists such calls under unusable, with the usage and the reason. If another call of the group is still open, the phase stays uncertain. Its receipt then only settles the account, because the run cannot continue anyway. Their text is not kept. A second receipt or a quota-refusal for them is refused. A program from before this change cannot open a record that holds such a call.

A response is stored before its quality is checked. During recovery, the task, source, tools and request correspondence are verified again. Changes are reassembled in a separate working copy and the tests are run again. Replaying an incorrect response may result in rejection again. Ready means ready for human review. Changes are not automatically applied to the project.

## Experiments

* Using a working build of 0.9, we ran real changes to Atlas's runcheck.green and runsignal._count_jest with Claude. In the [first process](recovery-paused.json), the local limit stopped work after four responses (20,120 tokens). The [second process](recovery-live.json) called only the four critics (28,111). The total was 48,231. The candidate passed 85 original and 16 additional tests. The security critic rated the cost of processing very long numeric values as low risk.
* The [final check](../tools/check_recovery.py) uses the same eight responses, real Rust processes and the original Python project at the specified commit. We supplied the two coder responses in reverse order. After the first received response was stored, we stopped the process with SIGKILL. Three responses were confirmed and one remained uncertain. After the original response was returned, the resulting tree matched the one from the live experiment. The check also covers concurrent access, a modified test, the owner, the hash, corruption and a simulated free refusal. [Results](recovery-results.json).
* We did not exhaust a real server limit. We have not tested a completely full disk or provider billing. [Tests](../src/recovery/power.rs) cut the power at every step of saving, on a simulated disk that remembers what was flushed. No real computer lost its power. [ADR 0005](adr/0005-narrow-file-layer.md) names the limits. The refusal handling and the immediate storage of responses on receipt, both added in the final code, were checked without new paid sessions.

```sh
cargo build --locked --offline --bins --examples
python3 -I tools/check_recovery.py "${CARGO_TARGET_DIR:-target}/debug/examples/agent_trial" "$PROJECT"
```

PROJECT must be a clean atlas-orchestrator checkout at d66321e6041818658060c9a20f03aeaf040b6032. The same Linux isolation environment as for the Weave tests is required.

## Downgrades after a fourth refusal (S8)

A build before PR #70 can retry a position with four proofs if it originally
created that run and a later build accepted the fourth proof. Pinning alone
does not stop that original executable.

The fourth proof and checkpoint version 2 are saved together. The old reader
refuses version 2 as a damaged checkpoint before dispatch. A new reader still
accepts version 1. On the first validated open of a version 1 record containing
an exhausted position it writes version 2, advancing the generation and head
once. Read status with the updated executable before resuming such a run.
Preserve the new head for subsequent checks. Earlier readers cannot settle
other pending calls in the upgraded record. Use the updated reader for them.

An old executable with an untouched old file or a restored backup cannot be
stopped by this change. Do not use older builds to resume those records.
If a fifth request already went out, reconcile its actual usage. Upgrading
cannot retract an earlier dispatch.

Measured offline with a counting worker and the reader at 2ef7b12. After the
fourth proof on the previous format the old worker ran once more. With the
new proof writer, and separately after upgrading an exhausted version 1
record, the same old reader refused before calling the worker. No provider
was contacted.
