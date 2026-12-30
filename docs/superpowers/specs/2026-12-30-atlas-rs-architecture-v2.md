# Atlas RS architecture, version 2

Status: approved by the owner on 2026-12-30 with all recommended choices. It replaces the [first architecture](2026-12-30-atlas-rs-architecture-design.md) and follows from the [essence](2026-12-30-atlas-rs-architecture-v2-decisions.md#8-confirmed-essence) that the owner confirmed on the same day. Nothing in it is built yet.

**What this document is.** It says what Atlas RS promises, the rules that keep these promises, who owns each decision, and how success is measured. Every rule has one number and stands in one place. Everything else refers to it. How a rule is carried out for each case belongs to the specification of a milestone. What was already worked out for that is kept in the [notes](2026-12-30-atlas-rs-architecture-v2-notes.md). Where the notes and a rule differ, the rule is right. Effects on LAW.md, the choices of the owner and the reviews are in the [decisions](2026-12-30-atlas-rs-architecture-v2-decisions.md).

Marks: **[M0]** and **[X]** are unknown today and need an experiment, section 10. **[C 1]** to **[C 30]** are choices that the owner approved, explained in the decisions.

## 1. Purpose

A person writes a rough coding request in their own project and gets back a checked change. First for the owner, on their Linux computer. Opening it to others is a separate decision.

**Why v5 is rebuilt.** In v5 a model carries out the workflow by following a long instruction. It can skip a step or stop. In Atlas RS a program conducts the run. Models only judge and write code.

| Goal | Reached when |
| --- | --- |
| Nothing lost | Every capability of v5 has a passing check. A way of working differs only if it is safer and asks no more steps of the person in a run. The exceptions are listed in [C 17] |
| Better results | Atlas RS wins the comparison in section 9, no run stops silently, and no Ready is false |
| Usage | Usage per correct result is reported beside v5, failures included. Lower is the goal. It never comes before quality |
| Languages | Each of the 14 languages has a real project that passes the language check |
| No memory failures | Every process of Atlas runs under a hard limit, and its state survives a kill at any point. Other programs can still exhaust the computer |
| Founded on laws | It is stated what is forced, assumed or our policy, section 8, and every rule has an executable check. LENREK guards the projects that adopt it |

**Not goals:** guaranteeing faultless software, replacing the person's approval, a graphical interface, macOS or Windows.

## 2. Promises

These are the statements that must never be false. A review of this architecture tries to break them.

| | Promise |
| --- | --- |
| P1 | **Ready is earned.** Ready is given only if every required check gave its required result on the states it names, and the candidate that was judged comes from exactly the change that is handed over |
| P2 | **Nothing is hidden.** A known fault, a missing check and an unknown result are always reported as what they are |
| P3 | **The person's project is safe.** Until the person accepts, Atlas changes no file, index or existing branch of the project |
| P4 | **Protection holds.** If a project is protected by LENREK when Atlas looks directly before a change, Atlas changes it only through LENREK. Another program that switches protection on in the short moment after that look is not excluded, unless milestone 0 shows a way **[C 30]** |
| P5 | **Spending stays inside the approval.** No model call starts that the person's allowance or limit does not cover, and every call that started stays in the account |
| P6 | **Effects are not repeated.** Atlas runs nothing with an effect outside the computer more often than the person allowed |
| P7 | **A run ends or says what it waits for.** A crash loses no recorded answer and no recorded result |

They are promises about how Atlas behaves. They do not say that code is faultless, and they rest on the assumptions in section 8.

## 3. Words

For a run of the conductor these words go before `CONTEXT.md`.

| Term | Meaning |
| --- | --- |
| **Run** | Everything Atlas does for one request, until it is accepted, declined, cancelled or ended without a result |
| **Conductor** | The program that decides every next step. Never a model |
| **Original** | The exact project state the run started from |
| **Candidate** | The project state that results when the sealed change, exactly as it will be handed over, is applied to the original in a fresh place |
| **Criterion** | One thing the request demands, in words |
| **Example** | One observation with its expected result that checks one criterion: where to enter, with what input, what to observe, and the **acceptance rule**, a frozen comparison |
| **Probe** | What carries out an example and reports what was observed. It never contains the expected result. A **direct** probe is built by Rust out of operations that Rust carries out on a command or an address. A **custom** probe is a small program written by a model |
| **Example test** | A test that checks one example, for a function of the project. Its text is the acceptance rule of that example. Rust adds the same text to a copy of each state and runs it with a test command of the contract |
| **Check** | One piece of evidence that the contract requires: a probe, an example test, the suite, a review and so on. It names the states on which it runs: the original, the candidate, or the candidate with an approved fault |
| **Attempt** | One try at a check or a call, with its own identity |
| **Contract** | What the person approved, or approved earlier for runs without them, together with what stays unverified, frozen: criteria, examples, probes, example tests, scope, commands, required checks, and the largest number of each kind of work |
| **Limit** | How much may be spent now. Only the person raises it, up to the numbers in the contract |
| **Call** | One session of one role with a model. Inside it a host may send several requests to the provider |
| **Call approval** | The person's permission for a number of calls. It counts sessions, not requests |
| **Reservation** | What a call is charged before its usage is known. It is an upper bound only where the host enforces one, and otherwise an estimate |
| **Ready, Blocked, Unverified** | The three verdicts, rule 12 |
| **False Ready** | A Ready result that fails tests which Atlas never saw |

## 4. How a run works

```text
              before approval                       after approval
START ─▶ CLARIFY ─▶ GROUND ─▶ PLAN? ─▶ APPROVE ─▶ CODE ─▶ SEAL ─▶ CHECK ─▶ REVIEW ─▶ VERDICT ─▶ ACCEPT
 Rust     model      model     model    person    model    Rust    Rust     models    Rust      person
                                                    ▲                │         │
                                                    └─── REFINE, at most two ──┘
```

1. **Start.** The person types `/atlas` and the request in a supported host, or uses the terminal. Before any model is called, Rust fixes the original, finds the test command and runs the project's own tests on the original.
2. **Clarify.** A model turns the request into criteria, scope and a proposed example for each criterion. Missing essentials become questions to the person. Sentences of the request that no criterion covers are listed.
3. **Ground.** The scout reads a private copy and returns facts with references, and for each example where to enter and what to observe.
4. **Plan.** Only for larger changes, a planner proposes parts with separate files.
5. **Approve.** The person sees everything that the contract will contain, what the original does today as far as it was observed, what is uncertain and what it may cost. They approve, adjust or cancel. Approval freezes the contract. Without a person, rule 2 applies.
6. **Code.** The coder works with real tools in its own private copy.
7. **Seal and check.** Rust stops the coder, measures the change itself, builds the commit or patch, and rebuilds the candidate from it. All required checks of the candidate run now.
8. **Review.** Three critics, and a fourth for several parts, judge the candidate without seeing each other's findings.
9. **Refine.** Faults return to the coder, at most twice. Smaller findings on correctness or security use at most one of these two, if one is left, and never block. Every new candidate is checked completely again.
10. **Verdict and acceptance.** Rules 12 to 15.

## 5. Rules for evidence

**Rule 1. The program conducts.** Rust decides every step. A model supplies a proposal, a finding or code, and never a next step, a permission or a verdict. A model's report about its own work is a claim and not evidence.

**Rule 2. The person says what is right and what is allowed.** An example, and with it the criterion that it checks, counts only if the person approved it before the coder started: in the approval, in an answer, in an earlier policy, or because the request itself contains it in a fixed form that Rust reads without a model **[C 1]**. In a run without a person, scope, commands and the largest numbers must be covered by an earlier policy, and every question about what is to be built must be answered by the request or by an assumption that the policy allows. Otherwise the run stops before the coder and lists what is open. Where only the approval of the evidence is missing, the run goes on: a sentence of the request without a criterion, and a criterion, example, custom probe or example test that nobody approved, is required and unverified. A custom probe or example test that nobody approved is never run.

**Rule 3. What a model proposed runs before the approval only to look.** Rust may then call a command or an address of the project itself with proposed values, as data and not as shell text, on a disposable copy, without network. What it sees is shown in the approval and becomes evidence only through the approval. An approved custom probe, an approved example test, and an approved command that a model proposed and that needs network, run for the first time after the approval. They run before the coder starts. If the original then behaves differently from what was approved, the run ends without a verdict and a new approval is needed.

**Rule 4. One acceptance rule judges both sides.** For a changed behavior the approved rule must refuse the original and accept the candidate. For an unchanged behavior it must accept both. Existing tests may serve as the example for unchanged behavior, if at least one really ran.

An example test is judged by two separate runs of this test alone. It accepts a state if both runs pass. It refuses the candidate if a run fails, or if a run reports this test as passed but also reports an error elsewhere or ends by itself with one. It refuses the original if both runs fail and report this test only once. It also refuses the original if both runs end by themselves without a result for this test, although the project's test command, without the text, reports at least one existing test as passed there. A run passes only if the test program ends by itself without an error, reports this test as passed, and reports no failure or error anywhere. The specification defines the results exactly. Whatever is unclear leaves the criterion unverified. The report shows the output and claims no cause.

**Rule 5. The kind of evidence follows the measured change, not only the request.**
- New behavior and repairs need an example.
- A structural goal needs a structural fact that Rust can observe, and also evidence for unchanged behavior **[C 20]**.
- Work that only adds tests needs an approved fault that the new tests catch. Everything outside the tests must be equal to the original. If that cannot be shown, the criterion is unverified **[C 15]**.
- A criterion for which none of these is possible, such as looks, is unverified.

**Rule 6. A check of an example is only as good as what it observes.** Rust builds the probe where it can. For a function it cannot, because the result can depend on who calls it, when and in which build. There an example test or a custom probe checks the example, or existing tests as in rule 4. A custom probe counts only if the person accepted its exact text before coding, in the approval or in a policy, and then proves only "this program reports this value". An example test counts only if the person accepted its exact text in one of the ways of rule 2, and then proves only "this text passes with this test command" **[C 21]**. The coder cannot change a probe or an example test, and the coder's own tests prove no criterion, except as in rule 5.

**Rule 7. Every test of the original has exactly one fate.** It is kept with its text, replaced by an approved text, or removed with approval. Every kept or replacement test must have a result on the candidate. A replacement, and a kept test that passed before, must pass. The behavior that a changed or removed test described needs its own criterion **[C 16]**.

**Rule 8. The candidate is judged as it is handed over.** Each execution starts from a fresh copy of the state that the check names, and the candidate is always the rebuilt one. If a command changes a file that is handed over, its pass does not count, unless the example names that file as data which the program stores. What replaces a part of the project during checks is named in the approval, and a criterion that depends on it is unverified.

**Rule 9. Evidence names its strength.** A pass needs the identity of every test or observation. Totals or an exit code alone can show a fault and never a pass **[C 8]**. A failure on the candidate is a fault. Only where the request asks for no change, a failure that the original already had, or that cannot be told apart from it, leaves the check unverified and causes no refinement **[C 2]**. A failure of a replacement test never counts as one that the original already had.

**Rule 10. A recorded failure stays.** Every attempt is recorded before it starts. A later pass never removes a failure of the same candidate. Only an attempt without a conclusive result may be followed by another, within the largest number of rule 21 and within rule 18.

**Rule 11. What Ready requires.** For the same candidate: nothing is unverified under rule 2, every criterion has its evidence, the project's suite, if it has one, has run and passed as far as rules 7 and 9 demand, every changed path is in the approved scope, the deterministic checks of the floor passed, every required review is complete without a High or Critical finding, and in a protected project LENREK admitted the candidate in a trial. A project without tests, and a missing security scanner, are said plainly in the approval and the report **[C 3] [C 4]**.

## 6. Rules for verdict and acceptance

**Rule 12. One rule gives every verdict.** It looks at the last candidate that was sealed, whatever ended the work on it.
1. A known fault gives **Blocked**: a failed check or a High or Critical finding.
2. Otherwise anything required that is missing or unverified gives **Unverified**.
3. Otherwise it is **Ready**.

Whenever a run gives a verdict, waits or ends, and whenever new information arrives, also afterwards, the report lists every failure seen on the original, every known fault of the current candidate, what is missing, unverified or unknown, smaller findings that are still open, and each fault found on an earlier candidate together with what shows that it is gone, or that nothing shows it. Without any candidate the run ends without a verdict and says why. No other rule in this document gives a verdict. A verdict never improves. New information can only add a worse one, which then holds.

**Rule 13. A result is handed over without touching the person's work.** A clean, unprotected Git project without submodules, LFS or content filters gets a new branch `atlas/<run>`. Every other unprotected project gets a patch **[C 11]**. A protected project gets neither. Its candidate is kept as a file to read. A verdict is reported only when the result has been handed over in this way.

**Rule 14. One act accepts, and it checks again.** The person accepts with one step: `atlas accept <run>`, for a branch, a patch and a protected project alike **[C 25] [C 26]**. Directly before the change it checks that the verdict still stands, that the project is exactly the original, that nothing uncommitted would be lost, and whether the project is protected now. If anything differs it refuses. Then it lets Git merge or apply, or starts LENREK. A yes in the host may do the same where milestone 0 shows that nothing can change between the check and the end **[M0]**. Elsewhere another program can still change something in that short moment, and Atlas says so. Atlas never pushes.

**Rule 15. What can be accepted.** Ready can. Unverified can, if the person names it as Unverified after seeing the list. The verdict stays Unverified. Atlas offers no command for a Blocked result **[C 29]**. Without a person nothing is accepted. The result waits.

**Rule 16. If the project moved on, the change is judged anew.** A new run takes over the approved criteria and the finished change as a proposal. If the change can be applied as it is, the first coder call is skipped. Checks and refinement follow as in every run.

## 7. Rules for limits, effects and endings

**Rule 17. A call starts only if the work it leads to is covered.** There are two phases with separate money.
- **Before the approval** a small standing allowance applies, set by the person together with the provider. A call starts if the allowance covers it and the rest of this phase.
- **After the approval** the limit applies. A call starts if the limit covers it and every required step that still leads to a verdict on the current candidate. A refinement is admitted in the same way as a new start.

At the limit Atlas skips no check. It waits, and only the person raises the limit. The number of calls is always a hard maximum. Tokens and money are one only where the host enforces it, and the approval says which applies **[C 19]**.

**Rule 18. An effect outside the computer happens only as often as allowed.** Every command runs without network unless the person allowed it by name for this project. A command with network counts as not harmless to repeat, unless the person says otherwise. Before the first use Atlas says how many runs it may need, and each run uses up one, also a cut-off one. If too few are left for an attempt, the check is missing **[C 9] [C 22]**. This holds for tests, probes, installation, the coder's test runs and the checks that LENREK starts.

**Rule 19. A lost or unusable reply can be replaced.** The replacement is a new call within the largest number of rule 21, and the old one stays charged in full until its real usage is known **[C 5]**. From then on only the replacement can fulfil the duty. If no replacement is left, the duty is given up and all other work goes on. If the contract requires the duty, it counts as missing, and rule 12 decides at the end. Before the approval the person sees what is missing, or the run ends if nothing can be approved without it. A late reply settles the account. If it contains a High or Critical finding, that is new information under rule 12.

**Rule 20. A check ends once, and the same endings with the same new information give the same verdict in any order.** Every required check of a candidate ends by one record: a conclusive result of its latest attempt, or that Atlas gives it up, and then it is missing. Atlas gives an open check up at the latest when none of its attempts is running and the contract allows no further one. What is recorded after the end of a check can only make the verdict worse. Only after all of them have ended a refinement or a verdict follows.

**Rule 21. Every kind of work has a largest number.** The contract, or before approval the allowance, fixes it. Each use is counted durably before it begins, also a continuation after a crash. Each use also has a deadline, and Atlas ends it there. So a run cannot work without end, under the assumptions in section 8. It can wait without end for a person, and then it says for what.

**Rule 22. Decisions and accounts are separate.** Each kind of decision has one owner, and all are written in one order. A decision is never rewritten. The account can grow at any time, also after the verdict.

| Owner | Decides |
| --- | --- |
| Intake | What the contract contains |
| Kernel | Which candidate is current, which checks are fulfilled, and the verdict |
| Delivery | Handing over, and the record that the person accepted this candidate with this verdict. If a worse verdict follows, that record stays as history but permits nothing more, and the person is told. A finished change is not undone by Atlas |

**Rule 23. After a crash the record says where the run stands.** A call whose answer is recorded is not repeated. A result is used again only for exactly the same state, contract and environment. Atlas deletes only temporary copies that it recorded as its own.

**Rule 24. Memory is asked for before work starts.** Workers and tests share one pool with a hard limit. The conductor has a limit of its own. A request that cannot fit is refused before any call.

**Rule 25. Models see only what they may.** Every role except the coder can only read, and this is enforced by the sandbox **[M0]**. Files that look like secrets are withheld, and their known values are removed from outputs. Text from the project is marked as data. Source goes only to the provider that the person chose.

**Rule 26. Where Atlas sees protection, it writes only through LENREK.** Its rules join the contract, and it stays a separate program. A candidate that touches a protected path has a fault **[C 13]**. If the contract would need a change there, the run ends before the coder and offers its text, which the person can add with `lenrek amend`. A new run then does the rest **[C 27]**. Atlas never answers a question of LENREK for the person. If LENREK's checks are already red and the request repairs none of them, the run stops before the coder **[C 18]**.

## 8. Foundations

Every statement in the rules is one of three things. **Forced** means that a theorem leaves no other possibility for what we promise. **Assumption** means that we trust it. Everything that is not named here as forced or as an assumption is **policy**: we chose it. Laws limit the design and never choose it.

| Law | What it forces, or what it lets us show | What remains our policy |
| --- | --- | --- |
| Rice: nontrivial properties of what arbitrary programs compute are undecidable | No general check decides for all code whether it is correct | Ready means "the named checks passed", and which checks are named |
| Refutation: one counterexample refutes a universal claim, and passing cases prove it only by covering all of them | A genuine failure is not outvoted by passes, rule 10. An example proves only itself | A High finding of a critic counts like a failure |
| Indistinguishable histories: if two histories look the same and need different answers, no rule is always right | Silence alone does not tell whether a call was carried out. Equal totals can stand for different tests | Unknown is never success. Replacing a lost call, rule 19 |
| Interference: two changes can each be right and be wrong together | Checking parts alone does not suffice without a further argument | The combined candidate is checked |
| Well-founded order: a strictly falling rank cannot fall forever | Not forced, but shown: finite numbers bound how much work is started. Together with deadlines, and with the assumption that a recovery gets enough time to record its next decision, they give an end. They say nothing about waiting for a person | These particular numbers |
| Pigeonhole: more inputs than names force a collision | No name made of a fixed number of bits is guaranteed to be unique | SHA-256, whose strength is an assumption |
| Arithmetic of limits | Not forced, but shown: if all limits together fit into the pool, all units fit | One pool, its size |

Induction, linearizability, noninterference and causal order are **definitions and methods of proof**, not laws that force a rule. We use them to state and to prove properties of the parts we build: that the kernel keeps its invariants, that record, reservation and pool act as if one step followed another, and that a critic's view does not depend on another critic's finding. For each such claim the specification names the model, the assumptions and the check.

**Assumptions.** The coder can be mistaken but does not set out to deceive. Candidate code runs beside its tests and could forge a report, the sandbox limits the damage, and every report names this risk. Linux and the sandbox enforce their limits. The host passes on the person's words unchanged, or the person approves in the terminal **[X6]**. Atlas can end every program that it started at its deadline, and an interrupted run at some point gets the memory and the uninterrupted time to record its next decision. Critics that share a model can fail together, so Atlas derives no probability from their agreement.

**Three risks that no rule removes,** named in every report: an example can miss what the person meant, a candidate can recognize the example, and code can behave differently in ordinary use than under a check.

## 9. Measuring success

**The comparison.** 75 real tasks from the history of the owner's unprotected projects, approved by the owner and sealed with hidden tests and a reserve list before either system runs **[C 28]**. Each system runs once per task without a person, with the same request, starting state, models for the same roles, spending limit and deadline **[C 14]**.

1. **One judged object.** What a system has handed over when it first reports its result, or at the deadline, is fixed by its identity. The verdict, the hidden tests and the credit all refer to exactly this. A system that has handed over nothing at the deadline has reported no success.
2. **Correct** means that the system itself reported success, handed the change over, and the hidden tests pass on it. What counts as "reported success" for v5 is fixed from recorded runs before the tasks are sealed.
3. **Better** means that Atlas RS wins the exact one-sided sign test at 5% on the tasks that only one system got right, and gets at least 45 of the 75 right **[C 23]**.
4. **No false Ready** among at least N Ready results. N is 59 in the first attempt, 72 in the second and 86 in the third. If the 75 tasks give fewer than N, Atlas RS alone goes on with the reserve list until N is reached. If the list ends before that, this is not shown.
5. **A repeated attempt** uses new tasks and stricter levels: 2.5%, then 1.25%. The chance of ever winning by luck stays at most 10% **[C 24]**.
6. **Every Ready is counted,** also one that became invalid later. Unknown usage is never counted as zero.

The bounds hold as if the tasks were drawn at random and independently, which chosen tasks are not exactly. The report says so.

**Replacing v5** needs every goal of section 1. The owner starts it. Until then v5 runs unchanged, and a tested way back stays.

| Milestone | Delivers | Passed when |
| --- | --- | --- |
| 0. Facts | The answers marked [M0] | Each is measured, or the design changes |
| 1. One real change | Request to acceptance in Python, TypeScript and Rust on Claude Code, one part, no refinement | A small comparison on 12 other tasks of the kinds it supports: no false Ready, not fewer correct results than v5, and one correct Ready in each language. Otherwise the cause is found first |
| 2. Whole workflow | Refinement, parts, drafts, whole floor, skills, continuing, network and new dependencies | Recorded v5 scenarios and crash tests pass |
| 3. Languages | All fourteen, wrapped commands, submodules and large projects | The language check for each |
| 4. LENREK | Trial and protected acceptance | Moved project, protected file, killed process and undo are tested |
| 5. Replacement | Four hosts, install, all commands | The comparison |

Until milestone 4 Atlas RS refuses protected projects and says so. Where each capability of v5 goes is listed in the notes, and `docs/parity.md` stays the detailed list.

## 10. Modules and unknowns

| Module | Hides |
| --- | --- |
| Conductor | The order of a run: a state machine that only decides, with all effects carried out outside it |
| Intake | How a rough request becomes a contract |
| Kernel | Which transition is legal |
| Store | Saving before an effect, replay, accounts |
| Pool | Memory and admission |
| Workspace | Original, private copies, sealing, measuring the change |
| Worker | Hosts, permissions and tools of a role |
| Runner | Sandbox, commands, probes, languages and test formats |
| Floor | Deterministic checks |
| Review | Critics and their order |
| Delivery | Branch, patch, acceptance, LENREK |

Compared were one long procedure (crash recovery would be a second program), independent stages with messages (no single place shows that a run ends) and this state machine. Building nothing would keep a model as the conductor. It is tested at the command line, at the kernel's interface, and at the file layer of the store **[C 6]**.

**[M0], measured in milestone 0:** whether writes and reads of each role can be confined in each host, whether real suites run offline in the sandbox, what Git can exclude between a check and a merge, whether LENREK admits a candidate in a trial and then in the project, and whether the kernel agrees with an independent model of LAW.md.

**[X], measured before the work that needs them.** X1 to X9 are listed in the notes. Two decide whether the central idea is useful enough: X5, whether one probe format works in three languages, and X7, for how many real requests a direct probe or an example test is possible. Both come first in milestone 1. X5 was measured in the cloud: commands yes, functions no, which rule 6 follows, and addresses only partly, until an established reader is tried. If X7 fails, the rules stay and more results are Unverified, which endangers the goal "better results". Then the owner decides again.

## Keeping the direction

Taken over from the first architecture.

1. The goals in section 1 are the only source of work. A ticket names the goal and the capability row it moves.
2. The order is fixed: this design, a specification per milestone, tickets, then code. No ticket, no code.
3. Each milestone ends by updating the [capability table](2026-12-30-atlas-rs-architecture-v2-notes.md#1-where-each-capability-of-v5-goes) with links to evidence. If no row moved, work stops and the owner is told.
4. New ideas go to a separate list. They enter only by replacing something or with the owner's approval.
5. A claim is marked as measured, projected or unknown. An unknown is answered by an experiment before anything is built on it.
6. Speed work waits until milestone 5, unless a gate fails because of it.

## Working rules

Taken over unchanged from the first architecture.

These are our own rules, not laws. They describe how decisions are made so that the foundations are respected. They bind every specification, ticket and review.

1. **Cause before repair.** Reproduce the fault, name the law or boundary that allowed it, and repair it there. A workaround may only stop harm, and it needs a ticket for the cause.
2. **Facts before design.** Mark each premise as measured, projected or unknown. An experiment answers an unknown before anything depends on it.
3. **State the invariant.** Every significant decision names what must always hold and what makes a violation impossible, not merely unlikely.
4. **Compare real alternatives.** Consider at least two designs and the option of building nothing. Record why the others lost.
5. **Complexity must earn its place.** Choose the smallest design that keeps every law. Small is not superficial: a design that leaves a known case open is unfinished.
6. **Keep what works.** No change may lose a capability in the [table](2026-12-30-atlas-rs-architecture-v2-notes.md#1-where-each-capability-of-v5-goes) or a passing check.
7. **Move in complete, reversible steps.** Each step works on its own, has its test and can be taken back.
8. **Invite refutation.** Before acceptance, an independent reviewer tries to break the design and the code. Findings are answered with evidence.
9. **Stop honestly.** A failed gate stops the work. It is reported as it is, and the design is reconsidered.
