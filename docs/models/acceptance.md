# M1-06 — an intervening write is invisible after a successful merge

**Blocked by a counterexample.** The check after Git in milestone 1 D5 (line 353 at a5e84c2) cannot establish the no-unseen-loss invariant of section 5.4 (line 446). D4 already warns about this interval (line 351). A warning does not detect which write was lost.

## Reproduce

Run `python3 -IB experiments/m0/accept_window.py`. A successful experiment reproduces a **failure of the proposed guarantee**. The script uses two disposable copies of the same history, and never merges in the caller's checkout.

1. Both copies start clean at the same base. Both fast forwards run with hooks disabled, fast-forward only and no overwrite of ignored files. The parent waits for the first added file to appear, stops its own Git child with SIGSTOP and confirms the stop with waitpid. Another 128 ordinary text files widen this window. There are no content filters.
2. In the control the tracked path `data` still has its original contents. In the other run the parent writes different contents to the tracked path `data`, flushes them, calls fsync, closes the file and reads the change back before letting Git proceed.
3. Both commands return zero. The second file now contains the candidate in both. The checked-out branch, HEAD, index tree, clean status, working file bytes and modes, stdout and stderr agree.

Measured three times on Git 2.55.0 without filters. A previous trial used a content filter, excluded by the milestone 1 scope, and is superseded. The earlier Q3 editor trial paused on the edited path itself. It preserved the edit and failed the merge. Moving the pause to the preceding path exposes a different ordering. This is a witness, not a frequency estimate.

## Model boundary

[Acceptance.tla](Acceptance.tla) isolates that trace. The variable lost is an observer's fact unavailable to the command. Set AllowEdit to TRUE and LoseIntent to FALSE and check Recognizable and NoUnseenLoss with terminal deadlock checking disabled. The predicted violating sequence is Record, Check, Edit, Git, Observe, Save. Inserting Crash before Observe gives the same observation. With AllowEdit FALSE the predicted counterexample disappears. Setting LoseIntent to TRUE plants a lost intention on a crash, predicted to violate Recognizable. A crash between Observe and Save discards the volatile comparison and forces another observation. This fragment cannot establish all crash, undo, protection or patch properties.

### Independent cloud review of ad969e6

The review dated 2026-12-30 reports three further reproductions in three trials on Git 2.43.0. The reviewer also ran TLC v1.7.4 on the fragment. The following are reported results from that review. TLC was not rerun locally.

| Configuration | Reported result |
| --- | --- |
| AllowEdit TRUE, LoseIntent FALSE | NoUnseenLoss violated by Record, Check, Edit, Git, Observe, Save |
| AllowEdit FALSE, LoseIntent FALSE | Passed, 10 states |
| LoseIntent TRUE | Recognizable violated by the planted loss of the intention |

The cloud review also tried two ways to preserve the prior bytes for one file. A hard link preserved three in-place edits out of three and zero of three replacement saves. Atomic exchange retained all twelve injected edits, but a late edit could still go unreported. The experiment did not cover additions, deletions, links, modes, the index, crashes or other file systems. It does not establish section 5.4. The trial script was unavailable here for independent review.

The unguarded observation and a merge guarded only by the Git index lock both leave room for a writer outside Git. Manual handoff avoids Atlas initiating a write, but offers no such guarantee for the person's merge either. No revised protocol or weaker rule is adopted here. Keep the acceptance implementation blocked pending the owner's decision.
