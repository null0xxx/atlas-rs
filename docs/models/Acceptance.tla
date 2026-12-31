----------------------------- MODULE Acceptance -----------------------------
EXTENDS Naturals
\* M1-06 counterexample, not an implementation. One changed path, one writer.
\* Either an ordinary merge or a recovery observation sees the candidate.
CONSTANTS AllowEdit, LoseIntent
VARIABLES phase, intent, file, lost, result, observed
vars == <<phase, intent, file, lost, result, observed>>

Init == /\ phase = "start" /\ intent = FALSE /\ file = "base"
        /\ lost = FALSE /\ result = "none" /\ observed = "none"

Record == /\ phase = "start" /\ phase' = "check" /\ intent' = TRUE
          /\ UNCHANGED <<file, lost, result, observed>>
Check == /\ phase = "check" /\ file = "base" /\ phase' = "checkout"
         /\ UNCHANGED <<intent, file, lost, result, observed>>
Edit == /\ AllowEdit /\ phase = "checkout" /\ file = "base"
        /\ file' = "editor" /\ UNCHANGED <<phase, intent, lost, result, observed>>
Git == /\ phase = "checkout" /\ phase' = "compare"
       /\ lost' = (file = "editor") /\ file' = "candidate"
       /\ UNCHANGED <<intent, result, observed>>
Crash == /\ phase \in {"check", "checkout", "compare", "record"}
         /\ phase' = "recover" /\ intent' = ~LoseIntent
         /\ observed' = "none"
         /\ UNCHANGED <<file, lost, result>>
Observe == /\ phase \in {"compare", "recover"} /\ phase' = "record"
           /\ observed' = IF file = "candidate" THEN "found" ELSE "inspect"
           /\ UNCHANGED <<intent, file, lost, result>>
Save == /\ phase = "record" /\ result' = observed /\ phase' = "done"
        /\ UNCHANGED <<intent, file, lost, observed>>
Next == Record \/ Check \/ Edit \/ Git \/ Crash \/ Observe \/ Save
Spec == Init /\ [][Next]_vars
Recognizable == phase = "recover" => intent
NoUnseenLoss == ~(lost /\ result = "found")
=============================================================================
