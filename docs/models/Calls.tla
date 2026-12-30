------------------------------- MODULE Calls -------------------------------
(* Model of the account of calls after the approval (milestone 1, ticket M1-05).
   One conductor process, one record, duties that need one answer each.

   The record is saved as a whole: write a new file, flush it, rename it, flush
   the directory. A write is visible at once and durable only after the flush.
   Replies are saved in files of their own before the record names them.

   Wrong = "none" is the design. Every other value breaks one of its rules.
   Read README.md beside this file for what a pass shows and what it does not. *)
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
  Duties,        \* what must be answered once each, such as one critic
  Replacements,  \* largest number of replacements for all duties together
  Reserve,       \* what a call is charged until its usage is known
  Limit,         \* what the person approved
  Usages,        \* what a call may really use
  Refusals,      \* TRUE: the provider may refuse a call without cost
  Conflicts,     \* TRUE: a second, different and false receipt may exist
  MaxFaults,     \* kills, failed flushes and power cuts together
  ClosesSpent,   \* TRUE: rule 20 and L5 as approved, FALSE: their earlier text
  Wrong          \* "none" or the name of one planted fault

Calls == 1..(Cardinality(Duties) + Replacements + 1)  \* one more than allowed
NoDuty == "no duty"
Perms == Permutations(Duties)

VARIABLES
  vis,     \* the record as the next process would read it
  dur,     \* the record as it survives a loss of power
  lost,    \* TRUE: a flush of vis failed, a later flush of it may lie
  pc,      \* "idle", "flush" or "down"
  todo,    \* reserved calls that this process may still send
  again,   \* replacements since the start of this process (one planted fault)
  fvis,    \* saved reply files, visible
  fdur,    \* saved reply files, durable
  flost,   \* files whose flush failed once (one planted fault)
  sent,    \* history: how often each call was really sent
  truth,   \* the two possible receipts of a sent call, the first is true
  faults
vars == <<vis, dur, lost, pc, todo, again, fvis, fdur, flost, sent, truth, faults>>

----------------------------------------------------------------------------
(* The record and what follows from it. *)

Empty == [of     |-> [c \in Calls |-> NoDuty],  \* the duty a call was made for
          cur    |-> [d \in Duties |-> 0],      \* the only call that may fulfil it
          got    |-> [c \in Calls |-> {}],      \* receipts taken into the account
          counts |-> [d \in Duties |-> {}],     \* receipts <<call, n>> that count
          over   |-> {},                        \* calls whose end was recorded
          given  |-> {},                        \* duties given up
          ended  |-> FALSE]                     \* the run was closed

Started(r) == {c \in Calls : r.of[c] # NoDuty}
Max(a, b) == IF a > b THEN a ELSE b
Min(a, b) == IF a < b THEN a ELSE b
Usable(c, n) == truth[c][n].kind = "answer"

Charge(r, c) ==
  LET two == {truth[c][n].use : n \in r.got[c]} IN
  CASE r.of[c] = NoDuty -> 0
    [] r.got[c] = {} ->
         IF Wrong = "replaced_is_free" /\ r.cur[r.of[c]] # c THEN 0 ELSE Reserve
    [] r.got[c] = {1, 2} ->
         IF Wrong = "conflict_takes_lower"
           THEN Min(truth[c][1].use, truth[c][2].use)
           ELSE Max(Reserve, Max(truth[c][1].use, truth[c][2].use))
    [] Wrong = "refusal_stays_charged" /\ two = {0} -> Reserve
    [] OTHER -> CHOOSE u \in two : TRUE

RECURSIVE Sum(_, _)
Sum(f, S) == IF S = {} THEN 0
             ELSE LET x == CHOOSE x \in S : TRUE IN f[x] + Sum(f, S \ {x})
Total(r) == Sum([c \in Calls |-> Charge(r, c)], Calls)

Needed(r, d) == r.counts[d] = {} /\ d \notin r.given
\* The current attempt runs until its answer or its end is recorded.
Pending(r, d) == r.cur[d] # 0 /\ r.got[r.cur[d]] = {} /\ r.cur[d] \notin r.over
Replaced(r) == Cardinality(Started(r)) - Cardinality({d \in Duties : r.cur[d] # 0})
\* Calls that must still be paid: a first call for each duty without one, and a
\* replacement for each duty with an unusable answer, as far as any are left.
Steps(r) ==
  LET first  == {d \in Duties : Needed(r, d) /\ r.cur[d] = 0}
      failed == {d \in Duties : Needed(r, d) /\ r.cur[d] # 0 /\ ~Pending(r, d)}
      left   == IF Replaced(r) < Replacements THEN Replacements - Replaced(r) ELSE 0
  IN Cardinality(first)
     + IF Wrong = "failed_not_covered" THEN 0 ELSE Min(Cardinality(failed), left)
\* Rule 17: the limit covers the account and every step that is still to be paid.
StillCovered(r) == Total(r) + Reserve * Steps(r) <= Limit
\* Open duties without a running attempt and without a further one allowed.
Spent(r) == {d \in Duties : /\ Needed(r, d) /\ r.cur[d] # 0 /\ ~Pending(r, d)
                            /\ Replaced(r) >= Replacements}
\* L5: the record that leaves a duty spent also gives it up.
Close(r, fault) == IF ClosesSpent /\ Wrong # fault
                     THEN [r EXCEPT !.given = @ \cup Spent(r)] ELSE r
\* A usable answer to an open duty lies in the store and is not in the record.
Waiting(r, d) == /\ Needed(r, d) /\ r.cur[d] # 0
                 /\ \E n \in {1, 2} : /\ <<r.cur[d], n>> \in fvis
                                      /\ n \notin r.got[r.cur[d]]
                                      /\ Usable(r.cur[d], n)

----------------------------------------------------------------------------
(* Decisions of the conductor. Each one writes the record. *)

Write(r) == vis' = r /\ lost' = FALSE /\ pc' = "flush"

Begun(d, c) == Close([vis EXCEPT !.of[c] = d, !.cur[d] = c,
                      !.over = IF Wrong = "end_is_forgotten" THEN {} ELSE @],
                     "sibling_stays_open")
Covered(d, c) == \/ StillCovered(Begun(d, c))
                 \/ Wrong = "rest_not_covered" /\ Total(Begun(d, c)) <= Limit
Begin(d, c) ==
  /\ c \in Calls /\ Covered(d, c) /\ Write(Begun(d, c))
  /\ todo' = todo \cup {c}
  /\ UNCHANGED <<dur, fvis, fdur, flost, sent, truth, faults>>

Next1 == Cardinality(Started(vis)) + 1  \* calls are numbered in their order

Start(d) == /\ pc = "idle" /\ ~vis.ended /\ Needed(vis, d) /\ vis.cur[d] = 0
            /\ Begin(d, Next1) /\ UNCHANGED again

Replace(d) ==
  /\ pc = "idle" /\ ~vis.ended /\ vis.cur[d] # 0
  /\ (vis.counts[d] = {} \/ Wrong = "answered_is_replaced")
  /\ (d \notin vis.given \/ Wrong = "given_up_is_replaced")
  /\ (~Waiting(vis, d) \/ Wrong = "saved_reply_overlooked")
  /\ IF Wrong = "count_in_memory" THEN again < Replacements
                                  ELSE Replaced(vis) < Replacements
  \* L5: this record may close other duties, so their answers go first.
  /\ \/ ~ClosesSpent \/ Wrong = "sibling_overlooked"
     \/ \A e \in Duties : ~Waiting(vis, e)
  /\ Begin(d, Next1)
  /\ again' = IF Wrong = "count_in_memory" THEN again + 1 ELSE again

GiveUp(d) ==
  /\ pc = "idle" /\ ~vis.ended /\ d \notin vis.given
  /\ (vis.counts[d] = {} \/ Wrong = "answered_is_given_up")
  /\ (~Waiting(vis, d) \/ Wrong = "saved_reply_overlooked")
  /\ Write([vis EXCEPT !.given = @ \cup
       IF Wrong = "give_up_closes_all" THEN {e \in Duties : Needed(vis, e)} ELSE {d}])
  /\ UNCHANGED <<dur, todo, again, fvis, fdur, flost, sent, truth, faults>>

\* L5: a lost or cut-off attempt ends by a record of its own.
Expire(d) ==
  /\ ClosesSpent /\ pc = "idle" /\ ~vis.ended /\ Needed(vis, d) /\ Pending(vis, d)
  /\ ~Waiting(vis, d)
  /\ Write(Close([vis EXCEPT !.over = @ \cup {vis.cur[d]}], "lost_stays_open"))
  /\ UNCHANGED <<dur, todo, again, fvis, fdur, flost, sent, truth, faults>>

\* Closing gives up every duty that is still open, in the same write.
End ==
  /\ pc = "idle" /\ ~vis.ended
  /\ ((\A d \in Duties : ~Waiting(vis, d)) \/ Wrong = "saved_reply_overlooked")
  /\ Write([vis EXCEPT !.ended = TRUE,
                       !.given = @ \cup {d \in Duties : Needed(vis, d)}])
  /\ UNCHANGED <<dur, todo, again, fvis, fdur, flost, sent, truth, faults>>

\* A saved receipt enters the account, also after replacement, giving up or the
\* end. A usable one fulfils the duty as long as the duty is open and this is its
\* current call, also if a damaged receipt of the same call came first (L5).
Settle(c, n) ==
  LET d == vis.of[c]
      new == [vis EXCEPT !.got[c] = @ \cup {n}]
      may == /\ (Usable(c, n) \/ Wrong = "damaged_reply_counts")
             /\ (vis.counts[d] = {} \/ Wrong = "second_answer_counts")
             /\ (d \notin vis.given \/ Wrong = "given_up_counts"
                                    \/ (vis.ended /\ Wrong = "counts_after_end"))
             /\ (vis.cur[d] = c \/ Wrong \in {"late_reply_counts", "late_reply_returns"})
             /\ Wrong # "answer_not_counted"
      counted == [new EXCEPT !.counts[d] = @ \cup {<<c, n>>},
                             !.cur[d] = IF Wrong = "late_reply_returns" THEN c ELSE @]
      \* An unusable answer to the current call, or a planted fault, closes the duty.
      closed == IF \/ Wrong = "late_reply_gives_up" /\ ~Usable(c, n)
                   \/ Wrong = "given_up_too_early" /\ ~Usable(c, n) /\ vis.cur[d] = c
                  THEN [new EXCEPT !.given =
                          IF vis.counts[d] = {} THEN @ \cup {d} ELSE @]
                  ELSE Close(new, "last_stays_open")
      closes == ~may /\ d \in closed.given \ vis.given IN
  /\ pc = "idle" /\ d # NoDuty /\ n \notin vis.got[c]
  /\ \/ <<c, n>> \in fdur
     \/ Wrong = "reply_not_flushed" /\ <<c, n>> \in fvis
     \/ Wrong = "reply_flushed_again" /\ <<c, n>> \in flost
  /\ (Wrong # "late_reply_refused" \/ vis.cur[d] = c)
  /\ (Wrong # "damaged_reply_waits" \/ Usable(c, n) \/ ~Waiting(vis, d))
  \* Giving up must not pass over a sound answer that was saved too.
  /\ (closes => (~Waiting(vis, d) \/ Wrong = "saved_reply_overlooked"))
  /\ Write(IF may THEN counted
           ELSE IF Wrong = "late_reply_dropped" /\ vis.cur[d] # c THEN vis ELSE closed)
  /\ UNCHANGED <<dur, todo, again, fvis, fdur, flost, sent, truth, faults>>

----------------------------------------------------------------------------
(* The disk. *)

FlushOk == /\ pc = "flush" /\ pc' = "idle"
           /\ dur' = IF lost THEN dur ELSE vis  \* a later flush may lie
           /\ UNCHANGED <<vis, lost, todo, again, fvis, fdur, flost, sent, truth, faults>>

\* The process stops. Some file systems show the old content again.
FlushFails == /\ pc = "flush" /\ faults < MaxFaults /\ faults' = faults + 1
              /\ pc' = "down" /\ todo' = {} /\ again' = 0
              /\ vis' \in {vis, dur} /\ lost' = (vis' # dur)
              /\ UNCHANGED <<dur, fvis, fdur, flost, sent, truth>>

Kill == /\ pc # "down" /\ faults < MaxFaults /\ faults' = faults + 1
        /\ pc' = "down" /\ todo' = {} /\ again' = 0
        /\ UNCHANGED <<vis, dur, lost, fvis, fdur, flost, sent, truth>>

PowerCut == /\ faults < MaxFaults /\ faults' = faults + 1
            /\ pc' = "down" /\ todo' = {} /\ again' = 0
            /\ vis' \in {vis, dur} /\ dur' = vis' /\ lost' = FALSE
            /\ \E s \in SUBSET (fvis \ fdur) : fvis' = fdur \cup s
            /\ fdur' = fvis' /\ flost' = {} /\ UNCHANGED <<sent, truth>>

\* The next command writes what it read into a new file before it acts on it.
Reopen == /\ pc = "down" /\ vis' = vis
          /\ pc' = IF Wrong = "open_without_flush" THEN "idle" ELSE "flush"
          /\ lost' = IF Wrong \in {"open_without_flush", "open_flushes_only"}
                       THEN lost ELSE FALSE
          /\ todo' = IF Wrong = "open_call_sent_again"
                       THEN {c \in Started(vis) : vis.got[c] = {}} ELSE {}
          /\ UNCHANGED <<dur, again, fvis, fdur, flost, sent, truth, faults>>

----------------------------------------------------------------------------
(* The provider and the arrival of replies. *)

Refused == [kind |-> "refused", use |-> 0]
Receipts == [kind : {"answer", "damaged"}, use : Usages]
            \cup (IF Refusals THEN {Refused} ELSE {})
Nothing == [kind |-> "none", use |-> 0]

MaySend(c) ==
  /\ c \in todo
  /\ (pc = "idle" \/ (Wrong = "sent_before_flush" /\ pc = "flush"))
  /\ ((~vis.ended /\ Needed(vis, vis.of[c])) \/ Wrong = "sent_for_closed_duty")
  /\ vis.cur[vis.of[c]] = c /\ c \notin vis.over
  \* A sibling may have used more than it reserved since this call was admitted.
  /\ \/ StillCovered(vis) \/ Wrong = "limit_not_checked_again"
     \/ Wrong = "rest_not_checked_again" /\ Total(vis) <= Limit

Send(c) ==
  /\ MaySend(c)
  /\ sent' = [sent EXCEPT ![c] = @ + 1] /\ todo' = todo \ {c}
  /\ IF sent[c] > 0 THEN truth' = truth ELSE
       \E a \in Receipts :
         \E b \in (IF Conflicts THEN Receipts \ {a} ELSE {Nothing}) :
           truth' = [truth EXCEPT ![c] = <<a, b>>]
  /\ UNCHANGED <<vis, dur, lost, pc, again, fvis, fdur, flost, faults>>

\* A reply may come at any time, twice, or never.
Save(c, n) == /\ sent[c] > 0 /\ truth[c][n] # Nothing /\ <<c, n>> \notin fvis
              /\ fvis' = fvis \cup {<<c, n>>}
              /\ UNCHANGED <<vis, dur, lost, pc, todo, again, fdur, flost, sent, truth, faults>>
FlushReply(c, n) ==
              /\ <<c, n>> \in fvis \ fdur /\ fdur' = fdur \cup {<<c, n>>}
              /\ UNCHANGED <<vis, dur, lost, pc, todo, again, fvis, flost, sent, truth, faults>>

\* The process stops. The next one must write the reply to a new file, because a
\* second flush of the old one may report success although nothing was saved.
ReplyFlushFails(c, n) ==
  /\ pc # "down" /\ <<c, n>> \in fvis \ fdur
  /\ faults < MaxFaults /\ faults' = faults + 1
  /\ pc' = "down" /\ todo' = {} /\ again' = 0
  /\ fvis' \in {fvis, fvis \ {<<c, n>>}}
  /\ flost' = IF Wrong = "reply_flushed_again" THEN flost \cup {<<c, n>>} ELSE {}
  /\ UNCHANGED <<vis, dur, lost, fdur, sent, truth>>

----------------------------------------------------------------------------
Init == /\ vis = Empty /\ dur = Empty /\ lost = FALSE /\ pc = "idle"
        /\ todo = {} /\ again = 0 /\ fvis = {} /\ fdur = {} /\ flost = {} /\ faults = 0
        /\ sent = [c \in Calls |-> 0]
        /\ truth = [c \in Calls |-> <<Nothing, Nothing>>]

Next == \/ \E d \in Duties : Start(d) \/ Replace(d) \/ GiveUp(d) \/ Expire(d)
        \/ End \/ FlushOk \/ FlushFails \/ Kill \/ PowerCut \/ Reopen
        \/ \E c \in Calls : \/ Send(c)
                            \/ \E n \in {1, 2} :
                                 Save(c, n) \/ FlushReply(c, n) \/ Settle(c, n)
                                 \/ ReplyFlushFails(c, n)
Spec == Init /\ [][Next]_vars

----------------------------------------------------------------------------
(* What must hold. *)

\* P5: every call that was sent is in the record that survives a loss of power.
Remembered == \A c \in Calls : sent[c] > 0 => dur.of[c] # NoDuty
\* P6: no call is sent twice.
SentOnce == \A c \in Calls : sent[c] <= 1
\* P5: the number of calls is a hard maximum.
CallsBounded ==
  Cardinality({c \in Calls : sent[c] > 0}) <= Cardinality(Duties) + Replacements
\* Rule 19: no duty has two answers that count.
OneAnswer == \A d \in Duties : Cardinality(vis.counts[d]) <= 1
\* Rule 19: only the current call can fulfil a duty, and nothing one given up.
OnlyCurrent == \A d \in Duties : /\ \A x \in vis.counts[d] : x[1] = vis.cur[d]
                                 /\ (d \in vis.given => vis.counts[d] = {})
\* P1, L5: what counts is a usable, recorded answer to this duty, and a usable
\* recorded answer of the current call counts while the duty is open.
CountsAreRight == \A d \in Duties :
  /\ \A x \in vis.counts[d] : /\ Usable(x[1], x[2]) /\ x[2] \in vis.got[x[1]]
                               /\ vis.of[x[1]] = d
  /\ (Needed(vis, d) /\ vis.cur[d] # 0) =>
       \A n \in vis.got[vis.cur[d]] : ~Usable(vis.cur[d], n)
\* The program acts only on a record that would survive.
ActsOnDurable == pc = "idle" => vis = dur
\* P7: a reply that the record names is in the store.
ReplyKept == \A c \in Calls : \A n \in vis.got[c] : <<c, n>> \in fvis
\* Rule 19: a saved receipt can always be settled, however late.
CanSettle == \A c \in Calls, n \in {1, 2} :
  (pc = "idle" /\ <<c, n>> \in fdur /\ n \notin vis.got[c]) =>
    \/ ENABLED Settle(c, n)
    \* L5: a sound answer to the same call goes first.
    \/ /\ ClosesSpent /\ ~Usable(c, n) /\ Waiting(vis, vis.of[c])
       /\ vis.cur[vis.of[c]] = c /\ Replaced(vis) >= Replacements
\* L5: two different receipts for one call keep the full charge.
ConflictCovers == \A c \in Calls :
  dur.got[c] = {1, 2} =>
    Charge(dur, c) >= Max(Reserve, truth[c][1].use)
\* The account is never below the real usage.
AccountCovers == \A c \in Calls : sent[c] > 0 => Charge(dur, c) >= truth[c][1].use
\* Rule 19: once one receipt gives the usage, exactly that is charged.
SettledExact == \A c \in Calls, n \in {1, 2} :
  dur.got[c] = {n} => Charge(dur, c) = truth[c][n].use
\* What was really used stays inside the limit.
MoneyBounded == Sum([c \in Calls |-> IF sent[c] > 0 THEN truth[c][1].use ELSE 0],
                    Calls) <= Limit
\* Rule 17: a replacement never takes what the first call of another duty needs.
FirstCallsCovered ==
  (~vis.ended /\ Started(vis) # {}) =>
    Total(vis) + Reserve * Cardinality({d \in Duties : Needed(vis, d) /\ vis.cur[d] = 0})
      <= Limit

\* Steps written out a second time, so that a fault in Steps is noticed.
StepsLeft(r) ==
  LET open  == {d \in Duties : r.counts[d] = {} /\ d \notin r.given}
      never == {d \in open : r.cur[d] = 0}
      retry == {d \in open \ never : r.got[r.cur[d]] # {} \/ r.cur[d] \in r.over}
      made  == Cardinality({c \in Calls : r.of[c] # NoDuty})
      left  == Replacements + Cardinality({d \in Duties : r.cur[d] # 0}) - made IN
  Cardinality(never)
  + IF Cardinality(retry) < left THEN Cardinality(retry) ELSE left

\* Rule 17: a call starts only while the run is open, for an open duty, and
\* while the limit covers it and every step that is still to be paid.
StartsCovered == [][\A c \in Calls : sent'[c] > sent[c] =>
  /\ ~vis.ended /\ Needed(vis, vis.of[c]) /\ vis.cur[vis.of[c]] = c
  /\ c \notin vis.over
  /\ Total(vis) + Reserve * StepsLeft(vis) <= Limit]_vars
\* Rule 22: a decision that survives is never rewritten. The account only grows.
DecisionsStay == [][
  /\ \A c \in Calls : /\ (dur.of[c] # NoDuty => dur'.of[c] = dur.of[c])
                      /\ dur.got[c] \subseteq dur'.got[c]
  /\ \A d \in Duties :
       /\ dur.counts[d] \subseteq dur'.counts[d]
       /\ dur'.cur[d] >= dur.cur[d]  \* a replaced call never becomes current again
       /\ (~Needed(dur, d) => dur'.cur[d] = dur.cur[d])
  /\ dur.given \subseteq dur'.given
  /\ dur.over \subseteq dur'.over
  /\ (dur.ended => /\ dur'.ended /\ dur'.counts = dur.counts
                   /\ dur'.given = dur.given /\ dur'.cur = dur.cur)]_vars
\* P7: no duty is replaced, given up or closed over an answer that was saved.
NothingOverlooked == [][\A d \in Duties :
  (pc = "idle" /\ Waiting(vis, d)) =>
    (vis'.cur[d] = vis.cur[d] /\ (d \in vis'.given <=> d \in vis.given)
     /\ (vis'.ended <=> vis.ended))]_vars

\* Rule 19: a receipt that is settled really enters the account.
SettleRecords == [][\A c \in Calls, n \in {1, 2} :
  Settle(c, n) => n \in vis'.got[c]]_vars
\* Giving up closes one duty. Any other record closes a duty only as demanded by
\* L5: no attempt of it is running and no further one is allowed.
GivesUpOnlyThat == [][
  /\ \A d \in Duties : GiveUp(d) => vis'.given = vis.given \cup {d}
  /\ (pc = "idle" /\ ~(vis'.ended /\ ~vis.ended) /\ ~\E d \in Duties : GiveUp(d)) =>
       \A d \in vis'.given \ vis.given :
         /\ ClosesSpent /\ vis'.counts[d] = {} /\ Replaced(vis') = Replacements
         /\ LET c == vis'.cur[d] IN c # 0 /\ (vis'.got[c] # {} \/ c \in vis'.over)]_vars
\* Rule 20 and L5: no duty stays open with nothing left.
NoneSpentOpen == ClosesSpent => \A d \in Duties :
  \/ vis.counts[d] # {} \/ d \in vis.given \/ vis.cur[d] = 0
  \/ vis.got[vis.cur[d]] = {} /\ vis.cur[d] \notin vis.over
  \/ Cardinality({c \in Calls : vis.of[c] # NoDuty})
       < Replacements + Cardinality({e \in Duties : vis.cur[e] # 0})

----------------------------------------------------------------------------
(* Must be violated: each shows that an interesting history is reachable. *)
Fulfilled(d) == vis.counts[d] = {} /\ vis'.counts[d] # {}
NeverReplacementCounts == [][~\E d \in Duties : Fulfilled(d) /\ faults > 0
  /\ \E o \in Calls : vis.of[o] = d /\ o # vis.cur[d]]_vars
NeverLateSettled == [][~\E c \in Calls, n \in {1, 2} :
  vis.ended /\ Settle(c, n) /\ vis.cur[vis.of[c]] # c]_vars
NeverAllCalls == ~(Cardinality({c \in Calls : sent[c] > 0})
                     = Cardinality(Duties) + Replacements)
NeverDamagedThenSound ==
  [][~\E d \in Duties : Fulfilled(d) /\ vis.got[vis.cur[d]] # {}]_vars
NeverRefusedReplaced == ~\E c \in Calls : /\ vis.got[c] = {1}
  /\ truth[c][1] = Refused /\ vis.cur[vis.of[c]] # c
  /\ vis.counts[vis.of[c]] # {}
\* Earlier text of L5: another duty has taken the only replacement and the first
\* call has an unusable answer, but a sound answer to that call still counts.
NeverRevived == [][~(\E d \in Duties : Fulfilled(d)
  /\ Replaced(vis) = Replacements /\ vis.got[vis.cur[d]] # {}
  /\ \A c \in Calls : vis.of[c] = d => c = vis.cur[d])]_vars
NeverComplete == ~(vis.ended /\ faults = MaxFaults
                     /\ \A d \in Duties : vis.counts[d] # {})
=============================================================================
