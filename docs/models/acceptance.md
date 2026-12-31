# M1-06 — an intervening write is invisible after a successful merge

**Partial evidence for [#18](https://github.com/null0xxx/atlas-rs/issues/18).** [PR #94](https://github.com/null0xxx/atlas-rs/pull/94) corrected the stronger guarantee previously stated in section 5.4. A concurrent edit already present when its file is checked must survive. A later edit can be lost unseen. The earlier TLA+ fragment below demonstrates why the stronger guarantee failed.

## Executable merge model after #94

Run `python3 -IB docs/models/test_acceptance.py`. [The model](acceptance.py) explores the order in [D4, D5 and section 5.4](../superpowers/specs/2026-12-30-milestone-1-one-real-change.md). It changes no project. The recorded intention contains the branch name read before the checks. Immediately before Git, the check requires the same name and the original commit. A different name stops the attempt, even if both names point to the same commit. Recording only after checking would leave the checks outside the durable intention. Recording a name without rechecking it could let Git start on a different branch.

The warning precedes the intention. The two file checks are separate. A failed check leads to a pending refusal. Saving the refusal closes the durable intention atomically. A crash before that save leaves the intention open for recovery. The observer remembers each file at its check, but the merge cannot use the observer's memory to detect later writes. Git may write either prefix of the two files before advancing the commit. An interruption after the intention and before the durable result forces a fresh comparison of both files, checked-out branch and commit. Equality means found without attribution. A difference means inspect. The result carries the warning even after recovery.

**Bounds and assumptions.** One serialized terminal attempt, one optional external action (file edit, branch switch or commit move), at most one crash, atomic durable intention and result, and one atomic observation. The observation can go stale before saving. Git writes are abstract effects, not a simulation of the index. Two ordinary files begin at their original contents. There is no crash before the intention because no acceptance effect needs recovery then. The experiment below supplies the measured late-write ordering. The model permits additional orderings, including branch changes. Other D4 gates are assumed satisfied. Patch, protected project, finish and undo cases, repeated crashes and torn storage remain outside this model. No acceptance command is authorized by these results.

A pass requires both kinds of recovery, a refusal and an unseen late loss to be reachable. Each of fourteen deliberately wrong variants must violate its named property. The variants omit warnings, lose the intention, leave a refusal open, bypass a path, branch or base check, omit validation entirely, ignore a comparison component, claim attribution, reuse a stale observation or forbid all late loss. Failure traces are available from `explore(fault).violations`.

The [review of #96](https://github.com/null0xxx/atlas-rs/pull/96#issuecomment-8245796385) found that checking only the validation transition missed a jump from the second path check directly to the first write. The observer now remembers successful validation and requires it at each write. The flag records a past check. It does not require the branch to stay unchanged after that check.

Measured with this observer, the valid model explores 223 states, up from 206 because histories with and without prior validation remain distinct. The new planted fault produced no violation before the repair. It now fails on `warn → record → check0 → check1 → write0`. The permitted late-loss trace remains reachable.

## Reproduce

Run `python3 -IB experiments/m0/accept_window.py`. A successful experiment reproduces a **failure of the proposed guarantee**. The script uses two disposable copies of the same history, and never merges in the caller's checkout.

1. Both copies start clean at the same base. Both fast forwards run with hooks disabled, fast-forward only and no overwrite of ignored files. The parent waits for the first added file to appear, stops its own Git child with SIGSTOP and confirms the stop with waitpid. Another 128 ordinary text files widen this window. There are no content filters.
2. In the control the tracked path `data` still has its original contents. In the other run the parent writes different contents to the tracked path `data`, flushes them, calls fsync, closes the file and reads the change back before letting Git proceed.
3. Both commands return zero. The second file now contains the candidate in both. The checked-out branch, HEAD, index tree, clean status, working file bytes and modes, stdout and stderr agree.

Measured three times on Git 2.55.0 without filters. A previous trial used a content filter, excluded by the milestone 1 scope, and is superseded. The earlier Q3 editor trial paused on the edited path itself. It preserved the edit and failed the merge. Moving the pause to the preceding path exposes a different ordering. This is a witness, not a frequency estimate.

## Historical TLA+ fragment

[Acceptance.tla](Acceptance.tla) isolates that trace. The variable lost is an observer's fact unavailable to the command. Set AllowEdit to TRUE and LoseIntent to FALSE and check Recognizable and NoUnseenLoss with terminal deadlock checking disabled. The predicted violating sequence is Record, Check, Edit, Git, Observe, Save. Inserting Crash before Observe gives the same observation. With AllowEdit FALSE the predicted counterexample disappears. Setting LoseIntent to TRUE plants a lost intention on a crash, predicted to violate Recognizable. A crash between Observe and Save discards the volatile comparison and forces another observation. This fragment cannot establish all crash, undo, protection or patch properties.

### Independent cloud review of ad969e6

The review dated 2026-12-30 reports three further reproductions in three trials on Git 2.43.0. The reviewer also ran TLC v1.7.4 on the fragment. The following are reported results from that review. TLC was not rerun locally.

| Configuration | Reported result |
| --- | --- |
| AllowEdit TRUE, LoseIntent FALSE | NoUnseenLoss violated by Record, Check, Edit, Git, Observe, Save |
| AllowEdit FALSE, LoseIntent FALSE | Passed, 10 states |
| LoseIntent TRUE | Recognizable violated by the planted loss of the intention |

The cloud review also tried two ways to preserve the prior bytes for one file. A hard link preserved three in-place edits out of three and zero of three replacement saves. Atomic exchange retained all twelve injected edits, but a late edit could still go unreported. The experiment did not cover additions, deletions, links, modes, the index, crashes or other file systems. It does not establish section 5.4. The trial script was unavailable here for independent review.

The unguarded observation and a merge guarded only by the Git index lock both leave room for a writer outside Git. Manual handoff avoids Atlas initiating a write, but offers no such guarantee for the person's merge either. No revised protocol or weaker rule is adopted here. The acceptance implementation still waits on the rest of the model.
