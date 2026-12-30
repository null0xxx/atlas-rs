# Model of the account of calls

Ticket M1-05 (issue #17), 2026-12-30. [Calls.tla](Calls.tla) is a TLA+ model of how one run reserves, sends, settles, replaces and gives up calls after the approval. It was written before the code it describes. It belongs to section 5.4 of the [milestone 1 specification](../superpowers/specs/2026-12-30-milestone-1-one-real-change.md) and covers promises P5 to P7 and rules 17, 19, 20, 22 and 23 only as far as the table below says.

**Result.** Measured in the cloud. Within the bounds below no history loses a sent call, sends a call twice, exceeds the number of calls, or lets two answers count for one duty. Each of the 37 planted faults is noticed.

**A pass is not a proof about Atlas RS.** It covers this model within these bounds. No Rust code exists for it yet, and nothing here shows that later code follows the model.

## Run it

TLC is a separate tool and not part of Atlas. The script accepts only `tla2tools.jar` v1.7.4 from [its release page](https://github.com/tlaplus/tlaplus/releases/tag/v1.7.4) and checks its SHA-256. It needs Java.

`python3 -IB tools/calls_model.py path/to/tla2tools.jar`

The whole run takes about 15 minutes on four cores. `--only _` runs the planted faults, `--only design` the design. Expected last line: `59 of 59 as expected`.

## What is checked

| Property | A pass shows | Planted faults that make it fail |
| --- | --- | --- |
| `Remembered` | Every sent call is in the record that survives a loss of power | `sent_before_flush` |
| `SentOnce` | No call is sent twice | `open_call_sent_again` |
| `CallsBounded` | Not more calls are sent than duties plus replacements | `count_in_memory` |
| `OneAnswer` | No duty has two answers that count | `second_answer_counts` |
| `OnlyCurrent` | Only the current call fulfils a duty, and nothing fulfils one given up | `late_reply_counts`, `answered_is_replaced`, `answered_is_given_up`, `given_up_counts` |
| `CountsAreRight` | What counts is usable and recorded, and a usable recorded answer of the current call does count | `damaged_reply_counts`, `answer_not_counted` |
| `ActsOnDurable` | The program acts only on a record that would survive a loss of power | `open_without_flush`, `open_flushes_only` |
| `ReplyKept` | A reply named by the record is in the store | `reply_not_flushed`, `reply_flushed_again` |
| `CanSettle` | A saved receipt can enter the account at any time, also after replacement, giving up and the end. A sound answer to the same call goes first if the receipt would close the duty | `late_reply_refused`, `damaged_reply_waits` |
| `SettleRecords` | A receipt that is settled really enters the account | `late_reply_dropped` |
| `GivesUpOnlyThat` | Giving up closes one duty. No other record closes a duty, except the end of the run and the record that leaves a duty without a running or allowed attempt | `late_reply_gives_up`, `given_up_too_early`, `give_up_closes_all` |
| `ConflictCovers` | Two different receipts for one call keep at least the full charge | `conflict_takes_lower` |
| `SettledExact` | One receipt sets the charge to exactly its usage, and a refusal to zero | `refusal_stays_charged` |
| `AccountCovers` | The account is never below the real usage | `replaced_is_free` |
| `FirstCallsCovered` | A replacement never takes what the first call of another duty needs | `rest_not_covered` |
| `StartsCovered` | A call is sent only for an open duty of an open run, and only if the limit covers it and every step still to be paid | `limit_not_checked_again`, `rest_not_checked_again`, `failed_not_covered`, `sent_for_closed_duty` |
| `DecisionsStay` | A saved decision is never rewritten, and a replaced call never becomes current again | `late_reply_returns`, `given_up_is_replaced`, `counts_after_end`, `end_is_forgotten` |
| `NothingOverlooked` | No duty is replaced, given up or closed over a usable answer that already lies in the store | `saved_reply_overlooked`, `sibling_overlooked` |
| `NoneSpentOpen` | No duty stays open when no attempt of it runs and no further one is allowed | `last_stays_open`, `lost_stays_open`, `sibling_stays_open` |
| `MoneyBounded` | Real usage stays inside the limit, under the two assumptions below | None planted. It fails when either assumption is dropped |

Each fault is run against the one property that must notice it. `StartsCovered` and `NothingOverlooked` largely repeat guards of the model. They notice a missing guard, not a wrong idea of what the guard should say.

Seven more runs must fail on purpose. They show that these histories are reachable: an answer of a replacement counts after a fault, a late receipt is settled after the end, every allowed call is used, a complete run after two faults, a sound answer counts after a damaged one, a refused call is replaced, and the gap in the earlier text of L5 described below.

## Bounds

| Run | Duties | Replacements | Faults | Usage of a call | Limit | Distinct states |
| --- | --- | --- | --- | --- | --- | --- |
| Design | 2 | 1 | 2 | 1 or 2 | 5 | 1,222,648 |
| Two replacements, one fault | 2 | 2 | 1 | 1 | 6 | 3,788,548 |
| Two replacements, two usages | 2 | 2 | 0 | 1 or 2 | 6 | 4,393,413 |
| Usage above the reservation * | 2 | 1 | 2 | 1 or 3 | 5 | 1,216,862 |
| Refused calls | 2 | 1 | 1 | 1 or 2, or refused | 5 | 1,579,979 |
| Three faults | 2 | 1 | 3 | 1 | 5 | 495,296 |
| Three duties | 3 | 1 | 0 | 1 | 7 | 3,893,630 |
| Ample limit | 2 | 1 | 1 | 1 | 7 | 795,746 |
| No replacement | 2 | 0 | 1 | 1 or 2 | 4 | 44,555 |
| False second receipts * | 2 | 1 | 0 | 1 | 5 | 4,775,714 |
| One duty, refusals and false receipts * | 1 | 1 | 1 | 1, or refused | 4 | 1,036,642 |
| One duty, false receipts, usage above the reservation * | 1 | 1 | 1 | 1 or 3 | 4 | 4,197,646 |
| Earlier text of L5 | 2 | 1 | 2 | 1 or 2 | 5 | 266,352 |

A reservation is 2 in every run. Faults are kills, failed flushes and losses of power, together. Runs marked * leave out `AccountCovers`, `MoneyBounded` and `FirstCallsCovered`, which need the assumptions below. Larger numbers and most combinations were not checked, for example two duties with false receipts and a fault. Milestone 1 itself has four duties and two replacements.

## What the code must do because of this

These follow from the planted faults or from the review. They are easy to miss when reading the specification.

1. **What was read after a crash may not be durable.** The model writes it to a new file with the whole flush sequence before anything else. A plain second flush may report success although nothing was saved. Sending does not depend on this, because every call has its own reservation written first: with either opening fault all other properties still hold (measured with 2 duties, 1 replacement and 2 faults). What depends on it is telling the person or handing over straight after opening. The same holds for a saved reply whose flush failed: only a new file makes it safe to settle.
2. **Check the limit again directly before sending.** Between admission and sending, another call can settle above its reservation. The check covers this call and all steps still to be paid.
3. **Settle before closing.** Before a duty is replaced, given up or closed, usable answers already in the store enter the record. L5 asks for more, see the limits.
4. **Give up in the same write.** Closing the run gives up every open duty. A record after which a duty has no running and no allowed attempt gives that duty up, also when the last shared replacement goes to another duty.
5. **Count replacements from the record,** never in memory.

## Limits

**Assumptions**
- A flush that is reported as done, with no earlier failure on the same content, is done. After a loss of power the record is the old or the new one, never a mixture or nothing. For rename this is customary and not guaranteed by POSIX, see the [sources](flush.md). A missing record is outside this model. The power-loss test of M1-04 covers it.
- After a failed flush of the record that shows the old content again, the old content is the durable one.
- One conductor at a time. The lock is not modelled.
- After a kill no leftover program still sends a request. L6 ends such programs first.
- Money is a hard limit only if the host enforces the reservation as a ceiling and no receipt lies about its usage. Without either one, the correct design exceeds the limit. This agrees with rule 17.

**Readings where the specification leaves room**
- A replacement ends the attempt that it replaces, also one that was still running.
- A refused call costs nothing but uses up a call and, for a second try, a replacement.
- The limit sets nothing aside for a running attempt that may still fail, which agrees with L2.
- A call that was reserved and never sent because of a crash stays charged.

**Rule 20 and decision L5**

The model has no verdict. It can neither confirm nor refute that the same endings give the same verdict. It covers only which answer counts and when a duty is closed. It follows the text that the owner approved on 2026-12-30 after this work had begun (PR 74): the record after which no attempt of an open duty runs and no further one is allowed also gives that duty up.

The earlier text of the same day can still be run with `ClosesSpent = FALSE`. No answer counts twice in it either, but it had a gap, which the run `NeverRevived` shows: a duty has a damaged answer, another duty has taken the last shared replacement, and a late sound answer to the first call still counts although no attempt was left.

**Not modelled**
- The full demand of L5 that every stored answer is recorded before anything is replaced or given up. The model demands it only for a usable answer to the current call of an open duty: before a replacement for every duty, before giving up for the duty concerned. No answer that could count is lost by that, but the usage of any other stored reply may be missing when a call is admitted.
- Calls before the approval and the allowance shared by several runs (L3).
- The rule of milestone 1 that no call starts after a crash. The model allows it, which adds histories and hides none. So it does not check that rule.
- The counter for closing after a crash (L6), deadlines, and raising the limit.
- The order of duties, such as the coder before its critics.
- Findings, verdicts and reports. A High finding in a late or damaged reply is not covered.
- Whether a run ends. Only safety is checked, no progress. Giving up is allowed at any time, so the model does not show that the program gives up only when it has to.
- The same receipt arriving twice. Receipts are a set here, so it is counted once by construction and that rule is not tested.

## How it was made

Starting point was a throwaway trial of the present store, without replacing or giving up. The skills `domain-modeling` and `research` from github.com/mattpocock/skills at `558baad` were followed. The words are those of the architecture, plus **duty** from rule 19 for what must be answered once. No glossary entry and no ADR was added, because no term changed and nothing here is hard to reverse. The research is in [flush.md](flush.md).

Independent reviewers, also Claude models, tried to refute it one after the other. The first had 4 blocking, 4 major and 6 minor findings, among them three missing properties, and showed that a call could be sent although the limit no longer covered the rest. The second saw the repaired version. It found no history that loses a call, sends one twice or lets two answers count. It found the gap in the earlier text of L5, two properties that were too weak, false sentences in this file and a reservation that hid some histories. All of this was repaired and got planted faults where a fault can show it, or is listed as a limit. The third checked the version that follows the corrected L5. The main result stood. It found that the recorded end of an attempt could be erased unnoticed, that three checks were weaker than this file said, and one run that did not show what was claimed. These were repaired too. A fourth reviewer checked only these last repairs, on small bounds, and found no blocking or major fault.
