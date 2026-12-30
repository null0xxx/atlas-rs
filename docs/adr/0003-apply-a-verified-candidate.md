---
status: proposed
---
# Apply a verified candidate on explicit approval

A `Ready` result is only a proposal, so a person copies the code by hand and nothing checks the copy. We propose a separate `apply` command that proves the candidate again, asks a person to approve that exact change, writes it under a lock and can undo it. No model, host or automatic step may start it. The owner settled the four choices below on 2026-12-30. The law text at the end still needs approval, and nothing is implemented.

## What exists

- `LAW.md` forbids every write to the target today. Section "Execution protocol v1" already names the condition for a writer: revalidate the live baseline, candidate and policy under lock. "Agent Runtime" adds that approval of a historical card cannot authorize a new write.
- The reducer has `Action::Approve` for the human actor. It needs the active ticket, the current head and a fresh observation of baseline, policy and environment. No command uses it on a real run.
- `approve` in the CLI means something else. It allows an intent session to send calls to a provider.
- A finished checkpoint holds the edits, their preimage hashes, the event history and the test receipts. An intent session also holds the request, from which the regressions are generated again.

A trial on a recorded live result rebuilt the candidate in disposable copies. The baseline tree, candidate tree, both policies and the active test count all matched the record. A change to one unrelated file was detected. A changed file mode was not, because tree identities do not cover modes.

## Proposed flow

`review SESSION` writes nothing. It proves the candidate again and prints the diff, findings, test counts and one digest. `apply SESSION DIGEST` repeats the proof, asks for an answer on the terminal and writes. `undo SESSION` asks the same way and restores the files. Without a terminal both refuse.

**Proof, repeated under the locks:**

1. Open the checkpoint as its owner. Require a terminal Ready result that has not been applied.
2. Replay the history from the contract. Require the recorded head and phase Ready.
3. Copy the live project privately. Add the regressions and require the frozen baseline tree and policy. A project, Python or sandbox that changed since the run is refused. The answer is a new run.
4. Add the edits and require the verified candidate tree. Run the suite again and require the same passing test identities. No provider call is made.
5. Submit `Approve` with this fresh observation. The digest covers the head, project identity, file list, exact new bytes and the kernel.

**Write:**

1. Save the original bytes and mode of each file in the private session directory, together with the intended result, and sync it. Only then touch the project.
2. Stage the new files with the original modes in `.atlas/apply` inside the project. Snapshots already skip `.atlas`, so staging cannot change a tree identity. Swap each staged file with its target atomically, using `RENAME_EXCHANGE`.
3. Check the file that came out. If it is not the expected original, someone saved in between. Swap back, restore the files already written and stop.
4. Copy the project again and require the expected tree. Otherwise restore the files and stop. Then record `applied` and remove `.atlas/apply`.

**After a crash** every file is either the original or the new version, decided by its hash. `apply` and `undo` both finish from that state. A file that is neither stops the command and is left alone for a person. While `.atlas/apply` exists, every new run on that project is refused, because it would freeze a half-written state.

**Undo** first checks every file and restores them only if all still hold exactly what `apply` wrote. A later edit is never overwritten. A session is applied at most once, also after an undo.

## Limits

- The digest proves what was approved. It does not prove that a human typed it. A process running as the same user can call the command.
- The lock excludes other Atlas runs, not editors. The swap detects a save made before it. An editor that keeps the old file open and writes later writes into the replaced file, so that file is kept in the session until the owner removes it.
- Several files cannot change in one atomic step. Another program can briefly see a mix.
- The profile stays the same: existing modules in `scripts/`, one function each. Symbolic links, hard links and files of another owner are refused.
- Both names must be on one filesystem that supports the swap. It worked on ext4 and tmpfs here. There is no weaker fallback.

## Decided

| Choice | Decision | Alternatives |
| --- | --- | --- |
| Destination | The working files. The owner commits | A new Git branch, a patch file |
| Regressions | Left out of the project and shown in `review` | Added as new test files |
| Runs | Intent sessions only | `local-start` runs as well |
| Confirmation | The digest and an answer on the terminal | The digest only |

A patch file is the safest option, but it leaves the unchecked manual step in place. A Git branch gives easy undo. It also needs a repository, touches its index and references, and cannot represent uncommitted work, which the snapshot includes.

## Seams and proof before release

- One new module owns the write, recovery and undo. Its interface is the project root, the session directory and a list of verified replacements. It knows nothing about models or tests.
- **Writer tests on disposable projects:** a crash at every step ends in the old or the new state, a concurrent save survives, undo refuses a later edit, and mode and unrelated files stay the same.
- **Proof tests:** a changed project, kernel policy, checkpoint, edit or digest writes nothing.
- **Real kernel check:** a recorded intent run goes through `review`, `apply` and `undo`, and the tree ends identical to the start. A killed coordinator is included.

## Proposed law text

`LAW.md` is unchanged until the owner approves this wording. The new section would read:

> **Applying a candidate 0.23**
>
> 1. Only a person starts a write. No model, host, skill, resume or replay may start one. Require the digest of the reviewed change and an answer on the controlling terminal. Neither authenticates a human against other processes of the same user.
> 2. Call approval and apply approval are separate. A right to send requests never permits a write.
> 3. A historical Ready result is not proof. Under the locks, rebuild the baseline and the candidate from the live project, require the recorded trees and policy, and pass the full suite again with the same test identities. Any difference refuses the write.
> 4. Write only the verified replacements, only to the files of the approved regions. Keep each file's mode. Do not add the regressions or commit to version control.
> 5. Persist the original and intended bytes before the first change. Replace each file atomically and check what was replaced. Unexpected content stops the write and restores the files already written.
> 6. After an interruption, decide each file by its content. Finish or restore only files that hold the original or the intended bytes. Leave any other content to a person. Refuse new runs on a project with an unfinished write.
> 7. Undo only while every file still holds the applied bytes. Never overwrite a later edit. Apply a session at most once.

Three existing sentences would change, because they say that nothing is ever written:

| Place | Now | Proposed |
| --- | --- | --- |
| Opening paragraph | It never writes the target. | The reducer never writes the target. Only the apply command may, under its own section. |
| Execution protocol, rule 6 | A future writer must independently revalidate the live baseline, candidate and policy under lock. | The writer independently revalidates the live baseline, candidate and policy under lock. |
| Intent and approval | Ready is a proposal. No source write is authorized. | Ready is a proposal. It authorizes no source write. |

All other rules stay as they are. In particular, "Approval of a historical card cannot authorize a new write" still holds, because rule 3 demands a fresh proof.
