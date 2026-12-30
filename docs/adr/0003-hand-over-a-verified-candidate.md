---
status: accepted for the old driver, superseded for the conductor by 0004
---
# Hand over a verified candidate as a patch

A `Ready` result is only a proposal, and copying it by hand left the last step unchecked. `review` now proves the candidate again and writes a standard patch. The person applies it with `git apply`, and `check` proves that the project holds exactly the verified code. Atlas itself still never writes to the project. The owner chose this on 2026-12-30 over a built-in writer.

## Considered options

- **Patch and check, chosen.** Git already applies, rejects and reverses changes. Atlas adds only what Git cannot know: whether the result is the code that passed the tests and the critics.
- **Built-in `apply` and `undo`.** One command instead of three. It would need its own locking, crash recovery, undo journal and a change to the law that Atlas never writes the target. That is a lot of risky code for a step nobody has used yet. Reconsider it if the three steps prove tiresome in real use.
- **A new Git branch.** It needs a repository, touches its index and references, and cannot represent uncommitted work, which the snapshot includes.

## First real use

On 2026-12-30 a `draft` session repaired `leaseclock.expired` in a separate clone of Atlas v5. [Record](../handover-live.json). Six live calls took 17 seconds and cost about 0.06 USD at the probe rates. The printed command applied the patch, `check` reported `Matches`, and the printed undo restored the original. The visible and withheld tests of the benchmark passed, and so did the existing tests of the module and of two that work with leases. This is one small change with one file.

## Consequences

- `check` takes an applied copy back to the original code and runs the same proof as `review`. Both therefore share one implementation, and a match means every file that a snapshot covers equals the verified code. Any other change is reported as `Differs`, so run `check` before continuing to edit. Snapshots skip `.git`, `.atlas`, `.lenrek`, `target`, `__pycache__`, `.venv` and `node_modules` at every depth.
- The patch uses the traditional format. With a `diff --git` header, `git apply` run below a repository root skips every file and reports success. For a traditional patch without `-p1`, Git guesses how much of the path to strip and can change a file outside a project directory named `scripts`. Settings such as `core.autocrlf` and `apply.whitespace` rewrite bytes. All of this was reproduced with Git 2.55.0. `review` therefore prints complete commands for applying and undoing.
- A refused `review` keeps an earlier patch, because it may still be needed to undo the change.
- The proof also needs the same Git, Python, sandbox and Atlas verifier as the run. After an upgrade both commands end with an error instead of a verdict.
- The regressions stay out of the project and are listed in the review.
- Only `ask` and `draft` sessions are covered. `local-start` runs keep no frozen request.
- A checkpoint with a repaired checksum does not pass the proof if its edits, history or test results changed. The request text and the text of critic findings are not bound to the history, and a process of the same user could forge a complete record. The proof is about the code, not about who produced it.
- Tree identities do not cover file modes. `git apply` keeps the executable bit and takes the other permissions from the umask.
