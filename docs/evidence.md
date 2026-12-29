# Atlas RS 0.2 • Evidence Assessment

**Trust always relates to a specific question.** We may be certain that we read the same file today and still not know who created it, which code it ran against or how correctly it checked the requirement.

## What we tested

The source is a [pinned version of Atlas v5.1.1](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032). It contains [an archive of previously executed runs](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032/tests/corpus). The author's metadata states directly that the agent was able to change the directory during recording. These records belong to older work sessions. They do not give us an assessment of 12 new model runs or of the user's current working environment.

| Check | Observation | Permissible conclusion |
|---|---|---|
| 12 saved sessions, 96 files | Every size and SHA-256 matched the manifest from the same commit | The selected data was reproduced exactly. The manifest is not independent authorization |
| 10 completed sessions | No contradiction appeared in the verified fields | Consistent, informational only |
| honest/before-t3-a | Despite 13 tests, the security response belongs to pass 0 while the last check belongs to pass 1 | Blocked, and the old Atlas also recorded UNVERIFIED |
| interrupted/after-t3-a | The last event is REFINE, the previous merged result is OK and OUTPUT does not exist | Incomplete. Success cannot be counted as a completed result |
| 10 sessions with identical critique files | At least two byte-identical reports | An identical empty form is evidence of neither independence nor coordinated action |
| 300 negative checks | 288 attempts with missing, empty or altered files and 12 targeted changes | All were rejected or flagged as contradictory, as expected |

In a separate experiment, we removed a critic's finding and its copy in the merged report together from a temporary copy. The result remained internally consistent. A check against a separately captured earlier fingerprint rejected the change. This is the basis for the limit on the authority of old records.

## Live runner

The [test program](../examples/atlas_probe.rs) called the current Atlas scripts.runcheck directly with fixed commands. Each had its own trial contract and a real process result. This trial did not assess real agent costs, access control, automatic RAM measurement or full isolation of the working tree.

| Trial | Count recorded by Atlas | Rust decision |
|---|---:|---|
| ContextGraph | 43 | Test condition met |
| RunLedger | 114 | Test condition met |
| PredCov | 103 | Test condition met |
| Empty suite | 0 | Blocked |
| Nonexistent test module | 0 | Blocked |
| The only test is skipped | 1 | Active successes 0, Blocked |

The runner counted 260 tests in total across the three groups. Checking indicates that other checks remain. [Brief results of the raw trial](atlas-live.txt). In the previous project, the 44th ContextGraph test was in a separate patch. The unmodified original Atlas is used here.

### Discrepancy found

[Atlas's unittest detector](https://github.com/null0xxx/atlas-orchestrator/blob/d66321e6041818658060c9a20f03aeaf040b6032/scripts/runsignal.py#L344-L368) takes the Ran N count when the final message begins with OK. In the control, `Ran 1 test` and `OK (skipped=1)` return `test_count=1`, `new_tests_collected=true`, `ok=true`. This confirms a defect in the runner signal. The orchestrator as a whole may still block the change on other grounds.

Rust subtracts skipped and expected-failure cases directly in the recognized Python unittest summary line. A positive decision requires the remaining number to be greater than zero. An unknown format, an incomplete or contradictory current response and an unconfirmed resource mode result in Suspended. An empty suite and a confirmed failure result in Blocked. Proving the identity of a new test still requires separate observation of the same test on the original and modified trees.

## Critique and the trust boundary

Claude Code was given only the abstract design in two separate sessions, without tools. In the second review, we asked it to refute the first set of corrections. Claude did not receive the user's archive and did not independently verify the Rust implementation.

| Disputed assumption | Adopted rule | What it cannot prove |
|---|---|---|
| A hash means authenticity | Compute the fingerprint and read the value from a single buffer | The file's author and the actual run |
| Three critics mean three independent witnesses | Show equal bytes as a separate indicator and do not turn assessments into a vote | Real isolation |
| A final OK is sufficient | Compare it with the log, the last check number, the critique attempts, the complete defect list and the dimensions | Detection of every possible defect |
| A correctly attested response is true | Bind the command, candidate ticket, specific lease, CLI exit code and response bytes to one another | The honesty of the transport or of the test itself |
| Recovery also means restoring consent | No authoritative event is created from the archive. An old result is a separate type | The present state of the real tree |

### What the check covers

The historical [audit](../src/evidence/archive.rs) operates on a single change. The file names are state.json, log.jsonl, diff.patch, det_evidence.json, critic_correctness.json, critic_code_quality.json, critic_security.json and merged_critic.json. Each file is at most 1 MiB. Files are read relative to the directory descriptor, their names are fixed and the checker does not follow final symbolic links. Choose an immobile copy located in a trusted parent. Reading separate files cannot create a single atomic snapshot.

The audit checks the run identity in the log, the order and completion of stages, the number of REFINE steps, the last VERIFIED, the critique attempts, the test command and signal, the scope of the headers in a simple textual Git diff, the defects and the final claims. Defects are checked by content, count and severity. The synthesized record of an old stale critique is checked by identity, category and severity. An unsupported format may be rejected. Complex Git paths, binary diffs, the entire real working tree, all historical passes and all floorsynth exceptions are not checked by this profile. A command from an uploaded archive is never executed.

The [live adapter](../src/evidence/live.rs) is intended in the first stage for a direct `python3 -m unittest` or `python -m unittest` signal. The recognized prefix is not a command safety filter. Only a trusted supervisor selects a command frozen in advance, manages the environment, checks the initial and final working trees, enforces the deadline and saves a start record before execution. The transport must limit stdout while receiving it. Rust checks that the size of the supplied buffer is at most 64 KiB. The test example trusts the fixed local runner and receives the full response. This limit is not yet enforced at the operating system level.

Only a trusted host may supply raw Events. In the library, the old API is still public for compatibility. The new adapter cannot block a lying host, forged stdout or bytes copied from another run that the transport itself, which is considered trusted, sends under the name of a new one. It does reject the use of an already issued result with a different permit. The next necessary boundary is a separated executor and a trusted evidence store.

## Reproduction

An unmodified trusted copy of Atlas at the commit specified above is required. ATLAS_V5 is its absolute path. BIN points to the freshly built Rust program.

```sh
cargo test --locked
cargo build --locked
BIN="${CARGO_TARGET_DIR:-target}/debug/atlas-kernel"
python3 -I tools/check_evidence.py "$ATLAS_V5" "$BIN"
cargo run --locked --example atlas_probe -- "$ATLAS_V5"
"$BIN" audit "$ATLAS_V5/tests/corpus/honest/after-t1-a"
```

The last optional argument of audit is the expected fingerprint from independent storage. The exit code is 0 for a consistent record, 1 for a blocked, incomplete or contradictory result and 2 for a read, format, structure or fingerprint error. No code grants permission to apply a change.
