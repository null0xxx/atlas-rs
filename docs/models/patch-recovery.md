# M1-06 — interruption during patch application, finish and undo

Part of [#18](https://github.com/null0xxx/atlas-rs/issues/18). This experiment covers a bounded part of [D4–D6 and section 5.4](../superpowers/specs/2026-12-30-milestone-1-one-real-change.md). It does not apply a real patch or implement the acceptance command. The [merge model](acceptance.md) and [Git measurements](../m0.md) are separate.

## Run

From the repository root, run `python3 -IB docs/models/test_patch_recovery.py`. To see counts and any first counterexample by rule, run this from `docs/models`:

```sh
python3 -B -c 'from patch_recovery import examine; print(examine())'
```

## Interpretation

The two positions name distinct files. Each position is original (`o`), candidate (`n`) or neither (`x`). Both original contents are assumed known from the task. Applying records the intended action and the original backup before checking the paths. Finish and undo must keep the backup through further interruptions. A missing backup refuses repair.

| Action | Required observations before writing | Paths selected |
| --- | --- | --- |
| Apply | All modeled D4 gates pass and both files are original | Both |
| Finish | The gates pass again and every path is original or candidate | Only original |
| Undo | Protection is absent, including ignored protection | Only candidate. Name the other files and their classifications |

**Specification.** Each action warns first. A crash with an outstanding intention leaves the operation recognizable. Recovery compares both paths afresh, reports each classification, warns about later writes, and offers finish and undo. Equality is reported as found without assigning credit. A new repair reads each path again. Reusing the interrupted run's classification could overwrite a subsequent edit. Refusing the whole undo whenever one path is foreign would leave another eligible path unrestored.

**Model choices.** The test supplies the gate seen at the new check, independently of earlier approval. It distinguishes a blocked, unnamed unverified or worsened verdict, a changed patch, other open work, ignored collisions, harmless ignored additions, ordinary protection and ignored protection. These stand for gate outcomes, not their implementation. A pure undo checks protection and backup integrity without requiring the original approval to still authorize a forward change. The comparison target for undo is the original. The report of skipped paths uses their values at the fresh check.

## Evidence and limits

The run exercised 12,100 scenarios, including 7,240 interruptions with an open intention. These count executions, including repeated prefixes, not distinct states or empirical probabilities. For all nine file pairs the oracle reconstructs which path values were present at their respective checks. A write outside that selection fails the test. The 15 planted variants must each produce a witness, including an intentionally stronger rule that forbids all late loss. The tests also chain an interrupted apply to another action and inject protection before repair.

An edit to the first file after its check but before the second check can disappear unseen. This is reachable on apply, finish and undo. The merge experiment measured this interval with Git. Its existence for a patch remains an assumption under D4. Neither a clean report nor the saved originals can recover an unobserved third value.

The matrix injects zero or one foreign edit at selected boundaries and a crash after each emitted step in separate runs. An edit after comparison may make the saved observation stale. Writes to the two ordinary files, the backup with intention, each observation and each terminal record are atomic in the model. It assumes one lock holder. It does not cover failures inside a write, power loss, real storage or index behavior, branch changes, multiple concurrent writers, arbitrary retry histories, equal original and candidate, additions, deletions, modes, links or binary encoding. No full-ticket or milestone verdict follows.
