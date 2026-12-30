---
status: proposed
---
# Apply a verified candidate on explicit approval

A `Ready` result is only a proposal, so a person copies the code by hand and nothing checks the copy. We propose a separate `apply` command that proves the candidate again, asks a person to approve that exact change, writes it under a lock and can undo it. No model, host or automatic step may start it. Nothing is implemented. Four choices below are open.

## What exists

- `LAW.md` forbids every write to the target today. Section "Execution protocol v1" already names the condition for a writer: revalidate the live baseline, candidate and policy under lock. "Agent Runtime" adds that approval of a historical card cannot authorize a new write.
- The reducer has `Action::Approve` for the human actor. It needs the active ticket, the current head and a fresh observation of baseline, policy and environment. No command uses it on a real run.
- `approve` in the CLI means something else. It allows an intent session to send calls to a provider.
- A finished checkpoint holds the edits, their preimage hashes, the event history and the test receipts. An intent session also holds the request, from which the regressions are generated again.

A trial on a recorded live result rebuilt the candidate in disposable copies. The baseline tree, candidate tree, both policies and the active test count all matched the record. A change to one unrelated file was detected. A changed file mode was not, because tree identities do not cover modes.

## Proposed flow

`review SESSION` writes nothing. It proves the candidate again and prints the diff, findings, test counts and one digest. `apply SESSION DIGEST` repeats the proof and writes. `undo SESSION` restores the files.

**Proof, repeated under the locks:**

1. Open the checkpoint as its owner. Require a terminal Ready result that has not been applied.
2. Replay the history from the contract. Require the recorded head and phase Ready.
3. Copy the live project privately. Add the regressions and require the frozen baseline tree and policy. A project, Python or sandbox that changed since the run is refused. The answer is a new run.
4. Add the edits and require the verified candidate tree. Run the suite again and require the same passing test identities. No provider call is made.
5. Submit `Approve` with this fresh observation. The digest covers the head, project identity, file list, exact new bytes and the kernel.

**Write:**

1. Save the original bytes and mode of each file in the private session directory, together with the intended result, and sync it. Only then touch the project.
2. Stage each new file beside its target with the same mode. Swap the two names atomically with `RENAME_EXCHANGE`.
3. Check the file that came out. If it is not the expected original, someone saved in between. Swap back, restore the files already written and stop.
4. Copy the project again and require the expected tree. Then record `applied`.

**After a crash** every file is either the original or the new version, decided by its hash. `apply` and `undo` both finish from that state. A file that is neither stops the command and is left alone for a person.

**Undo** restores a file only while it still holds exactly what `apply` wrote. A later edit is never overwritten.

## Limits

- The digest proves what was approved. It does not prove that a human typed it. A process running as the same user can call the command.
- The lock excludes other Atlas runs, not editors. The swap detects a save made before it. An editor that keeps the old file open and writes later writes into the replaced file, so that file is kept in the session until the owner removes it.
- Several files cannot change in one atomic step. Another program can briefly see a mix.
- The profile stays the same: existing modules in `scripts/`, one function each. Symbolic links, hard links and files of another owner are refused.
- Both names must be on one filesystem that supports the swap. It worked on ext4 and tmpfs here. There is no weaker fallback.

## Open choices

| Choice | Options | Recommendation |
| --- | --- | --- |
| Destination | Working files, a new Git branch, or a patch file | Working files. Git is not required, and the owner commits |
| Regressions | Leave out, or add as new test files | Leave out at first, and show them in `review` |
| Runs | Intent sessions only, or `local-start` as well | Intent sessions. They bind the request, project and regressions |
| Confirmation | Digest only, or digest and an answer on the terminal | Both, so that a coding agent cannot apply by copying the digest |

A patch file is the safest option, but it leaves the unchecked manual step in place. A Git branch gives easy undo. It also needs a repository, touches its index and references, and cannot represent uncommitted work, which the snapshot includes.

## Seams and proof before release

- One new module owns the write, recovery and undo. Its interface is the project root, the session directory and a list of verified replacements. It knows nothing about models or tests.
- **Writer tests on disposable projects:** a crash at every step ends in the old or the new state, a concurrent save survives, undo refuses a later edit, and mode and unrelated files stay the same.
- **Proof tests:** a changed project, kernel policy, checkpoint, edit or digest writes nothing.
- **Real kernel check:** a recorded intent run goes through `review`, `apply` and `undo`, and the tree ends identical to the start. A killed coordinator is included.
- `LAW.md` needs a new section and changed wording where it says that nothing is ever written. The owner approves that text with this ADR.
