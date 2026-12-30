----------------------------- MODULE Acceptance -----------------------------
EXTENDS Naturals
\* M1-06 counterexample, not an implementation. One changed path, one writer.
\* Either an ordinary merge or a recovery observation sees the candidate.
CONSTANT AllowEdit
VARIABLES phase, intent, file, lost, result
vars == <<phase, intent, file, lost, result>>

Init == /\ phase = "start" /\ intent = FALSE /\ file = "base"
        /\ lost = FALSE /\ result = "none"

Record == /\ phase = "start" /\ phase' = "check" /\ intent' = TRUE
          /\ UNCHANGED <<file, lost, result>>
Check == /\ phase = "check" /\ file = "base" /\ phase' = "checkout"
         /\ UNCHANGED <<intent, file, lost, result>>
Edit == /\ AllowEdit /\ phase = "checkout" /\ file = "base"
        /\ file' = "editor" /\ UNCHANGED <<phase, intent, lost, result>>
Git == /\ phase = "checkout" /\ phase' = "compare"
       /\ lost' = (file = "editor") /\ file' = "candidate"
       /\ UNCHANGED <<intent, result>>
Crash == /\ phase \in {"check", "checkout", "compare"} /\ phase' = "recover"
         /\ UNCHANGED <<intent, file, lost, result>>
Observe == /\ phase \in {"compare", "recover"} /\ phase' = "done"
           /\ result' = IF file = "candidate" THEN "found" ELSE "inspect"
           /\ UNCHANGED <<intent, file, lost>>
Next == Record \/ Check \/ Edit \/ Git \/ Crash \/ Observe
Spec == Init /\ [][Next]_vars
Recognizable == phase = "recover" => intent
NoUnseenLoss == ~(lost /\ result = "found")
=============================================================================
