# Decisions behind the architecture, version 2

Not normative. The [architecture](2026-12-30-atlas-rs-architecture-v2.md) holds the rules. This file holds the confirmed essence, the reasons, the choices that the owner approved, the effects on LAW.md, and how the text was reviewed. Findings of the earlier rounds, one by one, exist only in the project files, `drafts/archive/changes-to-revision-4.md`.

## 1. Why the text was shortened

Four Codex rounds refuted the text with 41, 42, 24 and 18 findings. The author sorted the last 18 by their cause. This sorting is a judgment.

| Cause | Findings | Count |
| --- | --- | ---: |
| A real gap or contradiction in the design | B2, B3, B6, M1, M10 | 5 |
| A new fault made by an earlier repair, always a rule that stood in two places or got an exception | B1, B4, B5, M2, M3, M4, M5, M8 | 8 |
| Detail that belongs in a specification, or needs an experiment | M6, M7, N2 | 3 |
| Two documents that use different words | M9, N1 | 2 |

So the text itself had become a source of faults. It had grown to 78 KB, and each repair added sentences. The fifth revision takes the opposite way: seven promises, 26 rules, each in one place, 25 KB. Cases moved to the [notes](2026-12-30-atlas-rs-architecture-v2-notes.md), where the specification of a milestone decides and tests them. Three special ways were removed instead of repaired: the separate way for patches, protected projects in the comparison, and the separate end of a cut-off network command.

## 2. Findings of the last three Codex rounds

### The 18 findings on the fourth revision

| | Finding | Now |
| --- | --- | --- |
| B1 | The third comparison needs 86 Ready results but may not use the reserve list | Section 9, point 4: one number N for the attempt |
| B2 | A command proposed by a model runs before the approval | Rule 3 |
| B3 | Work "only on tests" can contain a change of the program | Rule 5: the measured change decides |
| B4 | LAW.md stops all work after a lost review | Rules 19 and 20, and the change to 0.12 below |
| B5 | A cut-off command ends as Unverified although a fault is known | Rule 12 is the only rule that gives a verdict |
| B6 | A command printed earlier goes around a later protection | Rule 14, choice 26 |
| M1 | Ready although a requested protected test is missing | Rule 26, choice 27: such a run ends before the coder |
| M2 | An approved removal of a test counts as lost | Rule 7 |
| M3 | An old failure hides a new one | Rule 9 |
| M4 | Custom probe without a person: allowed and forbidden | Rule 6 and choice 21 say the same |
| M5 | The admission rule cannot hold before the approval | Rule 17, two phases |
| M6 | A continuation that is killed again is never counted | Rule 21, an assumption in section 8, and the notes |
| M7 | What counts as success in v5 is ambiguous | Section 9, point 2, and the notes |
| M8 | The judged change can differ from the one handed over | Section 9, point 1, choice 28 |
| M9 | The glossary counts requests, the approval counts calls | Section 3 |
| M10 | Definitions were presented as laws that force something | Section 8 |
| N1 | "Six cases" does not say how often | Choice 17 |
| N2 | Memory for the coder and its tests: two rules | Notes |

### The 13 findings on the fifth revision

Codex refuted the short text too: 2 blocking and 1 major finding against the promises, 2 blocking, 6 major and 2 minor contradictions. All 13 were accepted. It called 17 of the 18 earlier findings closed and M6 partly closed.

| | Finding | Now |
| --- | --- | --- |
| A1 | An approved new text of a test may never run | Rule 7 |
| A2 | Protection that begins in the moment of the change | P4 says exactly what can be kept, choice 30 |
| A3 | The report need not name the faults of the last candidate | Rule 12 |
| B1 | What an acceptance is worth after a later Critical finding | Rules 12 and 22 |
| B2, B6 | Older sentences of LAW.md that nobody named stay in force and contradict the rules | Section 3: the architecture goes first |
| B3 | A change taken over may not be refined | Rule 16 |
| B4 | Two limits for refinement | Step 9 |
| B5 | A check on the original does not fit the definition | Check in section 3, rule 8 |
| B7, M6 | Finite numbers alone do not give an end | Rule 21, section 8 |
| B8 | Who freezes the contract without a person | Step 5, rule 2 |
| B9, B10 | Two sentences that claim more than is proved | Section 8, and section 5 here |

### The 6 findings on the sixth revision

This was the last approved Codex call. It found **no run that breaks a promise**, and 6 statements that did not fit together: 2 blocking, 3 major, 1 minor. It called 12 of the 13 earlier findings closed and B8 partly closed. All 6 were accepted. By section 5 no further Codex round followed. The owner saw the open rules and approved the recommendations below. Codex has not seen these corrections.

| | Finding | Decided | Other way |
| --- | --- | --- | --- |
| B1 | A test gets an approved new text and still fails as before: fault or old failure? | A fault. A failure of a replacement test never counts as an old one, rule 9 | The approval states the expected result of each new text |
| B2 | Without a person: may a program run that a model wrote and nobody approved? | Never. It stays unverified and is not run, rules 2 and 3 | Stop the whole run |
| B3 | Ready is reported, but the result was never handed over | A verdict is reported only after the handing over, rule 13 | A fourth state between verdict and handing over |
| B4 | `docs/parity.md` still demands reading old v5 runs, choice 7 says no | Change the two entries with choice 7 | An importer |
| B5 | Without a person: an unclear sentence of the request | Stop before the coder, as v5 does and as the essence says: never guess. Only missing approval of evidence lets the run go on, rule 2 | Go on and report Unverified. The coder would have to guess |
| B6 | The notes said that a project with red tests always ends as Unverified | Corrected | |

## 3. LAW.md, ADRs and AGENTS.md

LAW.md keeps every section and gets one new one, "Conductor", that makes sections 3 to 7 of the architecture law for it. For a run of the conductor **sections 3 to 7 of the architecture go first**: an older sentence that forbids what they allow or require, or requires what they forbid, applies only to the old driver. Every other older sentence stays. The table names the differences that are known. The specification of a milestone goes through every sentence of LAW.md that it touches and says whether it stays or is only for the old driver, and a reviewer checks this list. The old driver keeps all its rules until it is removed. Two corrections concern today's program too: the text of Weave 0.8 item 2, which now says what the code does, and the clean-up in Snapshots 0.21, which the code does not meet yet.

| Section | What a rule changes for the conductor |
| --- | --- |
| Scope, I to VI | I: a state that was already judged ends the refinement, and its recorded result stands. The kernel still never writes to a project. Delivery is a separate owner, rules 14 and 22. III: an unknown result of a call does not suspend the run forever. The duty is replaced or given up, and the account stays open, rule 19. III: a failure that the original already had and that the request does not repair is unverified and not blocking, rule 9. IV: a reservation is an upper bound only where the host enforces one, rule 17. V: acceptance is recorded by Delivery and changes no verdict. A later worse verdict ends what the acceptance permits, rule 22. VI: a replacement inside the approved number is not a blind retry, rule 19 |
| Evidence 0.2 | Every criterion needs evidence of its own kind, rules 4 to 6. Without tests a probe or an example test can be the active pass |
| Execution 0.3 | The whole project is the projection. Commands proposed by a model run before the approval only as in rule 3, and after it only from the contract. Network as in rule 18. A check may have several attempts, rule 10. Tests write into a disposable layer, rule 8 |
| Agent Runtime | The coder edits a private copy and Rust measures the change. Probes and example tests replace added regressions, identities replace equal counts, rules 6 and 9 |
| Context 0.5, Skills 0.6 | Roles with tools read their own copy, rule 25. The kind of work is proposed by a model and confirmed by the measured change, rule 5 |
| Routing 0.7 | Calls before the approval have an allowance of their own. "Reserve every required role before dispatch" holds inside each phase, rule 17 |
| Weave 0.8 | A part has files and not a region. The combination is rebuilt and checked. Item 2 for everyone: the code keeps a quarter of the free memory, between 512 and 3,072 MiB, and the text now says that |
| Recovery 0.9 | Replacement as in rule 19. A recorded result is used again only as in rule 23 |
| Remediation 0.10, planning 0.11 | Their conditions for opening a diagnosis, such as exactly one red assertion, are only for the old driver. At most two refinements, section 4, also for High findings. Smaller findings on correctness or security use at most one of the two. The request to the coder contains the findings and bounded output, never the instructions of the critics or the text of a probe. Parts are frozen with the approval |
| Integration 0.12 | An unanswered call stops other work only until it is answered, replaced or **given up**, rules 19 and 20. Giving up ends its right to count as evidence and leaves its charge open. An overrun is counted against the limit, and rule 17 decides whether the next call starts. The run can still end as Ready, because the evidence decides the verdict and not the bill |
| Hosts 0.13, resources 0.14 | Replacements as in rule 19. The conductor gets a limit of its own, rule 24 |
| Extensions 0.15, intent 0.16 | `/atlas` starts a run only by the person. The approval shows criteria and examples instead of function regions |
| Structure 0.17, graph 0.18 | A missing import may prove an approved structural goal, never behavior, rule 5 |
| Unittest 0.19, live completion 0.20 | Unchanged, except that tool use in earlier turns is expected |
| Worker directory and snapshots 0.21 | Atlas deletes only copies that it recorded, rule 23. For everyone |
| Review waves 0.22 | One duty, one answer that counts. A given-up review is missing, and rule 12 decides |
| Handing over 0.23 | Rules 13 to 15 replace this section for a run of the conductor. The suite does not run a second time at the hand-over, because the candidate was already rebuilt from exactly this change. Git applies it, started by the person through `atlas accept` |

**ADRs.** 0001 stays. 0002 stays for the width and order of critics. Its groups of up to three calls are called batches in the architecture. 0003 stays for the old driver. For the conductor [0004](../../adr/0004-one-command-accepts.md) replaces it, choice 26.

**CONTEXT.md.** For the conductor, section 3 of the architecture goes before the entries for candidate, check, call approval and reservation, and rule 14 before the entry for review.

**docs/parity.md.** By choice 7 two entries changed: "migration of the old task packet" and "reading the old .atlas format" became "the kept v5 installation finishes its old packets and runs", with a check at the replacement.

**AGENTS.md.** Its goal now says that quality comes before usage.

## 4. Choices of the owner

The owner accepted 19 to 25 on 2026-12-30 by themselves. After that 21, 22 and 25 changed, and 15 and 17 became more exact. 26 to 30 are new. All were shown again, and the owner approved all recommendations on 2026-12-30. Choices 1, 21 and 22 changed later on the same day, after the owner had accepted them, because M1-01 showed that Rust cannot call a function directly. Section 9 holds the change.

| | Choice | Reason | Alternative |
| --- | --- | --- | --- |
| 1 | An example written in one of the fixed forms, rule 2, in the request counts, together with the criterion that it checks, as approved in a run without a person. For a function this approves the example only. What checks it counts as rule 6 says | The person wrote it | Only examples in a separate policy. Safer against misreading, more work |
| 2 | Red tests that the request does not repair rule out Ready. The approval says so, and the run can go on, with or without a person | v5 does the same: it continues and ends Unverified | Stop such a run before the coder. Cheaper, but a capability of v5 would be lost |
| 3 | A project without tests may get a Ready change, with a warning | Otherwise a young project could never use Atlas | Always Unverified |
| 4 | The security scan is required only where it is installed, and its absence is always said | v5 skips it silently | Refuse to run without it |
| 5 | The contract contains a small largest number of replacements for lost replies, and the limit says how many may be used now. The lost call stays charged in full | v5 also sends such work again without asking. Otherwise every lost reply would cost the person a step | Ask every time. Safer for cost, one more step |
| 6 | Three places where the system is tested | Power loss and kernel rules cannot be reached from the command line alone | Command line only |
| 7 | v5 finishes its own old runs and task packets, Atlas RS does not read them | Their evidence follows other rules | An importer |
| 8 | Totals without test names never give Ready. v5 accepts them | A total cannot show that a test vanished | Accept them with a warning. No rule could then tell the two apart |
| 9 | Network and ignored files for tests are allowed once for a project, by name. A new dependency is named in the approval | With a person present, v5 does not restrict them. Here they are visible, at the price of one question in the first run of such a project | Never, which would lose a capability |
| 10 | Only the scout may look things up on the web, not the planner or the coder | The person sees the sources before coding | All three, as in v5 |
| 11 | A project with uncommitted work, without Git, or with submodules, LFS or filters gets a patch instead of a branch, and a protected project gets a file to read. Size limits can be raised. **This narrows the confirmed sentence that a run without a person always ends on a branch** | A branch cannot carry uncommitted work, and with LFS or filters the verified files would not be the committed ones | Refuse such projects |
| 12 | The coder runs tests through a tool of Atlas | Its own worker is too small for a suite | A larger worker for every coder, so fewer at once |
| 13 | No exception for protected tests. They are added with `lenrek amend` first | A rule with an exception contradicted itself | The exception of version 1 |
| 14 | No third system in the comparison | The question is whether Atlas RS beats v5 | One plain agent beside them, 75 more runs |
| 15 | Work that only adds tests is proved by a fault that the person approved, and everything outside the tests must be equal to the original | Otherwise a test that checks nothing would pass | Always Unverified |
| 16 | If coding shows that an existing test must change, the run ends and a new one starts | The approved rules never change in the middle | Ask in the middle and go on. Faster, but the contract would no longer be frozen. The choice costs the person one more approval than v5, and choice 17 names it |
| 17 | The kinds of situation in which the person may be needed more often than in v5, each time only for that reason: an allowance given once for a project (network, ignored files, lookups), an original that behaves differently from what was approved, a Blocked result that the person wants to keep, a used-up limit, a project that moved on during the run, an existing test that must change, a wait that Atlas cannot end, a change inside a submodule, and in a protected project LENREK's question, its checks that are already red, or a change in a protected path | Each protects money, approved tests or a protected project | No exception. Then Atlas would have to spend, change tests or answer LENREK by itself |
| 18 | A run stops before the coder if LENREK checks are already red and the request repairs none of them | LENREK would refuse every result | Continue and deliver a patch that LENREK refuses |
| 19 | The number of calls is a hard maximum. Tokens and money are a hard maximum only where the host enforces it, and otherwise an estimate that running calls can exceed. The approval says which | Providers report usage after the call. Promising more would be untrue | Use only hosts that enforce a maximum. Which ones do is unknown (X8) |
| 20 | In a refactoring the unchanged behavior is proved by the tests, but the goal itself only if Rust can observe it, such as "A no longer imports B". A goal like "cleaner" ends as "check with your own eyes" | Unchanged tests also pass if nothing was improved | Ready as soon as behavior is unchanged. Simpler, but the goal would be unproved |
| 21 | A probe that Rust cannot build itself counts only if the person accepted its text, and then proves only "this program reports this value". Without a person it counts only if an earlier policy contains exactly this text, and otherwise it is not run. An example test counts only if the person accepted its exact text in one of the ways of rule 2, proves only "this text passes with this test command", and otherwise is not run | Its author could observe the wrong thing, and Atlas cannot check that | Never count it. Stricter, but complex cases would rarely be Ready |
| 22 | A command with network counts as not harmless to repeat, unless the person says otherwise. Before the first run Atlas says how often it is needed, and it runs only as often as the person allows. A cut-off run uses up one of the allowed runs | A lost private copy does not undo what happened on a server, and every new candidate needs a new run | Never allow network in tests, which would lose a capability |
| 23 | Atlas RS must get at least 45 of the first 75 tasks right | Otherwise it could win with 5 right results | Another number. It is a decision and not a calculation. 38 would be half, 60 four fifths |
| 24 | A second attempt at the comparison is judged at 2.5%, a third at 1.25%, with 72 and 86 Ready results | Otherwise repeated trying would win by chance at some point | Always 5%, and only report the number of attempts |
| 25 | For a branch that is checked out, the printed command is `atlas accept`. It checks branch, commit, open work and protection, and then lets Git merge. The owner confirmed earlier that they merge themselves where Atlas cannot prove that nothing changes. They still do, through this check. For patches see 26 | A plain `git merge` does not notice a branch that was moved back, and brings removed work back | Print the plain Git command. Less code, less protection |
| 26 | One command for everything: `atlas accept <run>` also applies a patch and starts LENREK. It checks first and then lets Git or LENREK do it. A result that is Unverified can be accepted by naming it so. **This changes the owner's earlier decision in ADR 0003**, where the person copies a `git apply` command | A copied command cannot notice that the project changed or became protected meanwhile. One way for all cases also removes most of the special rules | Keep the printed `git apply` for patches. Then promise P4 holds only up to the moment when the patch is handed over |
| 27 | If a request needs a change in a protected path, the run ends before the coder and offers the text for that part. The person adds it with `lenrek amend`, and a new run does the rest | Otherwise the coder would work against a protected test that it may not change, and the result would often be Blocked | Do the rest at once. Cheaper in steps, dearer in calls that lead to nothing |
| 28 | The 75 tasks come only from projects without LENREK. Protection is tested separately in milestone 4 | v5 knows no LENREK. Every way of judging both there needed a special rule that favored one side | Include protected projects with their own rules |
| 29 | `atlas accept` refuses a Blocked result. The branch or patch stays, and the person can still take it over with Git by themselves. v5 lets the person keep such a change in the same dialog, so this is a loss of convenience | A known fault should not enter a project through a command of Atlas | Accept it too, if the person names it as Blocked. That would also cover a critic that is mistaken |
| 30 | Protection holds from the moment at which Atlas sees it. Atlas looks directly before every change. If another program switches LENREK on in the moment between this look and the change, the change still goes through the ordinary way. **This makes the confirmed sentence "in a protected project a change enters only through LENREK" more exact** | We have not shown a mechanism that stops every other program in that moment. If milestone 0 finds one, the sentence becomes strict again | Atlas changes no project at all, and the person always applies the change without its check. The same moment then exists, only longer |

## 5. When the review is finished

Reviewers can always find something in a text about a system that does not exist yet. So the end needs a rule.

1. **What counts.** Only two kinds of finding stop the approval: a run in which every rule is followed and one of the promises P1 to P7 is still false, or two statements that cannot both be true. Everything else becomes a case in the notes, with a test, and does not stop the approval.
2. **Finished** means that a fresh reviewer and Codex, a model of another family, both looked for these two kinds and found none that the author could confirm.
3. **After a repair** the next round looks at the changed rules and those that refer to them.
4. **A repair does not add an exception.** It corrects the one rule, or removes the capability that needs the exception and asks the owner.
5. **At most two more Codex calls.** If the second still finds such a fault, no further round follows. The owner then sees the rule in question with the possible decisions.

"Finished" does not mean proved. Every rule needs an executable check, and a proof has to say why it covers every case that it claims.

## 6. Reviews

| Text | Reviewer | Blocking | Major | Minor |
| --- | --- | ---: | ---: | ---: |
| Second revision | Six Claude reviewers, then Codex | 11 | 28 | 3 |
| Third revision | Claude, then Codex | 7 | 14 | 3 |
| Fourth revision | Claude, then Codex | 6 | 10 | 2 |
| Fifth revision | Claude, then Codex | 4 | 7 | 2 |
| Sixth revision | Claude, then Codex | 2 | 3 | 1 |

The numbers are those of Codex. All Claude reviewers together had missed these findings. Codex has not seen the seventh revision, which differs from the sixth only in the corrections of its 6 findings.

The first Claude reviewer of the fifth revision found 2 blocking, 5 major and 5 minor faults. Some were sentences in this file that still followed the fourth revision, others were in the rules. All 12 were corrected, and 15 open cases went into the notes.
Its second look found 1 blocking and 2 minor faults, all corrected.
A second reviewer with fresh context built a table of all events and states from the rules. It found no blocking, 2 major and 4 minor faults, all corrected, and 10 more open cases for the notes.
Its second look found 3 minor faults of wording, all corrected. Those last three corrections were not checked again.

Then Codex refuted it, section 2. The sixth revision contains the repairs.
A Claude reviewer then read the sixth revision literally, sentence by sentence, and found 1 blocking, 4 major and 6 minor faults, three of them made by the last repairs. All were corrected.
A fourth reviewer with fresh context read it the same way and found 2 blocking, 4 major and 6 minor faults, among them two moments in which a known fault was not reported. All were corrected.
Its second look found 1 major and 2 minor faults, corrected and not checked again.

Then Codex read the sixth revision, section 2.
The fourth Claude reviewer then read only what the corrections of these 6 findings changed. It called all 6 closed and found 1 major and 1 minor new fault: old failures without a test name had become faults, and a check that may never run had no end. Both are corrected in rules 9 and 20.
It then read rules 9 and 20, choice 21 and the new cases once more and found nothing of the two kinds. The whole seventh revision was not read again.

## 7. Skills

Used, from github.com/mattpocock/skills at `558baad`: `ask-matt`, `grill-with-docs`, `grilling`, `domain-modeling`, `codebase-design`. The last one recommends three parallel designs by separate agents. The author compared three designs alone, which is weaker. `prototype`, `research`, `to-spec` and `to-tickets` were not used. They come after the approval.

## 8. Confirmed essence

The owner answered these questions in a `grill-with-docs` interview and confirmed the result on 2026-12-30.

| | Question | Answer |
| --- | --- | --- |
| 1 | Why v5 is rebuilt | Keeping its rules depends on a model that can skip a step or stop. A program must conduct the run |
| 2 | For whom | First the owner, on their Linux computer. Others are a separate, later decision |
| 3 | Better results | Zero false Ready in the evaluation, no silent stop, and more correct results than v5 on real, larger tasks. Equal is not better. Ready means that the named checks passed, not that the code is faultless |
| 4 | Laws | They guarantee how Atlas behaves, never that code has no faults. Everything else is labelled as our choice |
| 5 | Quality or usage | Quality is required, and cost is paid where quality needs it. Every run has an approved limit. At the limit Atlas skips no check, stops and asks |
| 6 | Nothing lost | Every capability of v5 stays. A way of working changes only if it is safer and asks no more steps |
| 7 | The person | Approves the plan before code and accepts the change at the end. An unclear correct answer is never guessed. After the yes Atlas merges by itself only if it can prove that nothing changed, and otherwise the owner merges. Choice 25 later made this more exact: the owner merges through `atlas accept`. Choice 11 later narrowed the sentence that a run without a person always ends on a branch |
| 8 | LENREK | A separate program. In a protected project a change enters only through it. Choice 30 later made the moment exact |
| 9 | Languages | All fourteen in the end. Python, TypeScript and Rust first, then in the order of the owner's projects |
| 10 | Daily use | The same commands inside the host, also usable from a terminal. Claude Code first, the other three before v5 is replaced |
| 11 | Ready for a feature | Every criterion has an example approved by the owner that fails before and passes after. The coder cannot change it. Without one the criterion is unverified. Section 9 later made this more exact: an example test does not pass before and passes after |
| 12 | Comparison | Real changes from the owner's projects, fixed in advance. Projects are opened only after the owner approves a list |
| 13, 14 | Numbers | 75 shared tasks, exact one-sided sign test at 5%, at least 59 Ready results without a false one |

The owner confirmed it on condition that no contradiction remains in the architecture. After the last review none is known. That is not a proof, section 6 says what was checked.

## 9. Changes after the approval

| Date | Change | Reason | Alternative |
| --- | --- | --- | --- |
| 2026-12-30 | Rule 20, together with decision L5 of the milestone 1 specification. The owner approved the exact wording | The old rule said that arrival order never matters. Building M1-07 showed that it does: a damaged and then a sound answer to the last allowed attempt gives Unverified, the other order Ready. Giving up before or after a sound answer is the same case. The rule now says that a check ends once, by one record | The first answer closes the attempt. Shorter, but a sound answer that was already paid for would sometimes be lost, and the rule would still have to say that the first one decides |
| 2026-12-30 | A function can be checked by an example test whose exact text the person accepted: words Probe, Example test, Check and Contract, rules 2, 3, 4, 6 and 18, section 10, choices 1, 21 and 22. The owner chose at 18:14 UTC that the accepted test did not pass before and passes after, and that Atlas names no cause. The whole wording was approved with the merge of pull request 75 | M1-01 built five versions of a direct function probe, and reviewers refuted each. There is no single way in which "the caller" calls a function. A test text fixes the way of calling. M1-03 showed that no safe rule tells why a test did not pass on the original: reviewers refuted nine. An example test needs two runs for one attempt, so rule 18 and choice 22 now count runs and not attempts. Otherwise a test with network could run more often than allowed | Only custom probes, or existing tests. Then every new function would need a program written by a model. For the last paragraph of rule 4: leave every such criterion Unverified, or let the person state that the function is new |

What the second change gives up: with an example test, Ready no longer says that a function returns a value, only that the accepted text passes with this test command. The person sees that text, and not what the original answers today. Beside the risks that section 8 of the architecture names for every check, such a Ready can be wrong in three known ways: the text is too weak, it does not pass on the original for an unrelated reason that hides this, or the answer of the function changes with chance or time.

A first wording of rule 20 was withdrawn before the approval, because a check could still be fulfilled after another one had taken the last shared replacement. The approved wording was checked on small cases with the model of calls from M1-05, which has no verdict, and by one Claude reviewer. Codex has not seen it.
