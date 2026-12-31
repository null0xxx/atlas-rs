# M1-06 — interruption during patch application, finish and undo

Part of [#18](https://github.com/null0xxx/atlas-rs/issues/18). This experiment covers a bounded part of [D4–D6 and section 5.4](../superpowers/specs/2026-12-30-milestone-1-one-real-change.md). It does not apply a real patch or implement the acceptance command. The [merge model](acceptance.md) and [Git measurements](../m0.md) are separate.

## Run

From the repository root, run `python3 -IB docs/models/test_patch_recovery.py`. To see counts and any first counterexample by rule, run this from `docs/models`:

```sh
python3 -B -c 'from patch_recovery import examine; print(examine())'
```

## Interpretation

The two positions name distinct files. Each position is original (`o`), candidate (`n`) or neither (`x`). Both original contents are assumed known from the task. Applying records the intended action before checking the paths. The first application saves the checked originals only after validation succeeds, before the first write. A crash before that point interrupts preparation. It can report the files but offers no repair, because no patch was authorized. This is a model assumption about where application starts. Finish and undo must keep the backup through further interruptions. A missing or mismatched backup refuses repair. The matrix covers a missing backup and two mismatches for both repair actions.

| Action | Required observations before writing | Paths selected |
| --- | --- | --- |
| Apply | All modeled D4 gates pass and both files are original | Both |
| Finish | The gates pass again and every path is original or candidate | Only original |
| Undo | Protection is absent, including ignored protection | Only candidate. Name the other files and their classifications |

**Specification.** Each action warns first. A crash with an outstanding intention leaves the operation recognizable. Recovery uses the durable action and backup to compare both paths afresh. It reports each classification and warns about later writes. A valid backup permits the finish and undo offers. Equality is reported as found without assigning credit. A new repair reads each path again. Reusing the interrupted run's classification could overwrite a subsequent edit. Refusing the whole undo whenever one path is foreign would leave another eligible path unrestored.

**Model choices.** The gate starts clear. The test supplies its current value after both paths are checked, independently of earlier approval. It distinguishes a blocked, unnamed unverified or worsened verdict, a changed patch, other open work, ignored collisions, harmless ignored additions, ordinary protection and ignored protection. These stand for gate outcomes, not their implementation. A pure undo checks protection and backup integrity without requiring the original approval to still authorize a forward change. The comparison target for undo is the original. The report of skipped paths uses their values at the fresh check.

## Evidence and limits

The run exercised 34,780 scenarios, including 20,200 interruptions with an open intention. These count executions, including repeated prefixes, not distinct states or empirical probabilities. For all nine file pairs the oracle reconstructs which path values were present at their respective checks. A write outside that selection fails the test. At every interruption the oracle also reconstructs both file contents from the inputs, sequence of writes and injected edit, independently of the recovery report. A planted write to the other file must fail even when the report accurately describes the damaged pair. The 21 planted variants must each produce a witness, including an intentionally stronger rule that forbids all late loss. The tests also chain an interrupted apply to another action and inject protection before repair.

The first version incorrectly offered undo if the initial file pair was `no` and application stopped immediately after the intention. It could overwrite the pre-existing first file, even though no patch had run. The regression checks the same pair at four interruption points. It also checks that an interrupted repair retains the previously authorized backup. Recovery reconstructs the action from the durable intention. Separate faults omit validation, consult stale protection and save a false success.

An edit to the first file after its check but before the second check can disappear unseen. This is reachable on apply, finish and undo. The merge experiment measured this interval with Git. Its existence for a patch remains an assumption under D4. Neither a clean report nor the saved originals can recover an unobserved third value.

The matrix injects zero or one foreign edit at selected boundaries and a crash after each emitted step in separate runs. An edit after comparison may make the saved observation stale. Individual writes to ordinary files, the initial intention, saving the backup after validation, the final comparison and each terminal record are atomic in the model. It assumes one lock holder. It does not cover failures inside a write, power loss, real storage or index behavior, branch changes, multiple concurrent writers, arbitrary retry histories, equal original and candidate, additions, deletions, modes, links or binary encoding. No full-ticket or milestone verdict follows.
