---
status: accepted
---
# Hand over a verified candidate as a patch

A `Ready` result is only a proposal, and copying it by hand left the last step unchecked. `review` now proves the candidate again and writes a standard patch. The person applies it with `git apply`, and `check` proves that the project holds exactly the verified code. Atlas itself still never writes to the project. The owner chose this on 2026-12-30 over a built-in writer.

## Considered options

- **Patch and check, chosen.** Git already applies, rejects and reverses changes. Atlas adds only what Git cannot know: whether the result is the code that passed the tests and the critics.
- **Built-in `apply` and `undo`.** One command instead of three. It would need its own locking, crash recovery, undo journal and a change to the law that Atlas never writes the target. That is a lot of risky code for a step nobody has used yet. Reconsider it if the three steps prove tiresome in real use.
- **A new Git branch.** It needs a repository, touches its index and references, and cannot represent uncommitted work, which the snapshot includes.

## Consequences

- `check` takes an applied copy back to the original code and runs the same proof as `review`. Both therefore share one implementation, and a match means the whole project equals the verified state. Any other change is reported as `Differs`, so run `check` before continuing to edit.
- The patch uses the traditional format. With a `diff --git` header, `git apply` run below a repository root skips every file and reports success. This was reproduced with Git 2.55.0.
- The regressions stay out of the project and are listed in the review.
- Only `ask` and `draft` sessions are covered. `local-start` runs keep no frozen request.
- A checkpoint with a repaired checksum does not pass the proof if its edits, history or test results changed. The text of critic findings is not bound to the history, and a process of the same user could forge a complete record. The proof is about the code, not about who produced it.
- Tree identities do not cover file modes. `git apply` keeps the executable bit and takes the other permissions from the umask.
