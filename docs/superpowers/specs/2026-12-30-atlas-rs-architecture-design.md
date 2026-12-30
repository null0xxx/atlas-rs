# Atlas RS architecture

Status: **replaced on 2026-12-30** by [version 2](2026-12-30-atlas-rs-architecture-v2.md). Nothing in it is valid any more. It is kept only because the plan for milestone 0 refers to its sections. Before that it was approved by the owner on 2026-12-30, together with four decisions: only proved laws are foundations, Atlas may merge after an explicit yes if other changes can be excluded, the coder is treated as fallible and not as malicious, and Atlas v5 is replaced only after 59 different tasks without a false green.

## Goal

The owner set this on 2026-12-29 and confirmed it on 2026-12-30: rebuild [Atlas v5](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032) in Rust as a system founded on laws. It must do everything Atlas does, do it better, and spend less of the provider limits. LENREK is part of it. It must work for all top programming languages.

A person gives a rough coding request in their own project and gets back verified code they can trust and apply.

| Requirement | Accepted when |
| --- | --- |
| R1 Nothing lost | Every row of the capability table below has a passing check |
| R2 Better results | On the same tasks and hidden tests: no more false greens than v5, and at least as many correct results |
| R3 Lower usage | Total tokens and estimated cost per correct task are lower than v5, failures included |
| R4 All top languages | Each language in the list has a real project that passes the language check |
| R5 No memory failures | Atlas limits all its processes, including its own, and starts nothing without measured headroom. Its state survives a kill at any point. Other programs can still exhaust the host |
| R6 Founded on laws | Every rule is labelled forced, policy or assumption. Forced rules and policies have executable checks. LENREK guards protected projects |

**Not goals:** guaranteeing correct software, replacing human approval, a graphical interface, supporting macOS or Windows as the machine that runs Atlas.

**This has failed if** it is only a faster checker for small functions, if it needs more steps from the person than v5, or if a claim of success rests on a model's word.

## Facts this rests on

| Fact | Source | Limit |
| --- | --- | --- |
| v5 used 1.88 million tokens and 0.88 USD per small task on average | v5 `references/b11-controlled-evaluation.md`, new profile | 4 tasks, one run each, on a commit before 5.1.1 |
| 93% of those tokens were cache reads | Same | Same |
| The root model caused 85% of raw and 68% of weighted usage | v5 runtime token design, 2026-07-24 | Measured on Kimi, not Claude |
| On Claude, root and scout used 95.5% of tokens and 79% of cost. Coder and critics used 4.5% of tokens | Usage per model in the v5 evaluation record | Four tasks. The scout is not separated from the root |
| The v5 `atlas` instruction is 126,925 bytes | File size | The root carries it through the run |
| v5 recognizes nine test formats: pytest, unittest, Go, Cargo, Jest, Vitest, Mocha, RSpec, PHPUnit | v5 `scripts/runsignal.py` | Any other command must write JUnit XML, which v5 accepts only in its weave suite runner |
| Review waves saved 35% of the time with equal tokens | [Study](../../schedule.md) | One job, three pairs |
| LENREK 0.5.0 runs a command in a shadow copy, protects files and records reversible history. Accepted steps have a full record | LENREK `LAW.md`, `src/kernel.rs` | A dry run prints only energy and a file count. It needs a `lenrek.toml` in the project |

Rust can replace the root model's coordination. That is the main expected saving. It is a hypothesis until milestone 1 measures it.

## Approaches

- **A. Rust conducts the whole run. Chosen by the owner.** Models are called only for judgment and code. Most work, and the only option that addresses every requirement.
- **B. Keep the v5 instructions and call Rust as a helper.** Keeps all capabilities at once, but also the root model and its usage.
- **C. Extend today's function replacement to more languages.** Cheapest, but the coder cannot explore a project, create files or run tests.

## How a run works

```text
request ─▶ CLARIFY? ─▶ GROUND ─▶ PLAN? ─▶ APPROVE ─▶ CODE ─▶ VERIFY ─▶ REVIEW ─▶ READY ─▶ person applies
                          scout     planner    person     coder    tests    critics
                                               freezes      ▲        │         │
                                               contract     └─ REFINE, at most two ─┘
```

Rust decides every arrow. A model never chooses the next stage, a permission, a command or the verdict.

1. **Start.** The person types the request in a supported host or in a terminal. In a host, a short skill passes it to the Rust binary. It replaces the 127 KB instruction and holds no workflow logic.
2. **Clarify.** One model call turns the request into criteria and scope. Rust checks the form. Missing essentials become questions to the person.
3. **Ground.** The scout reads a private copy with read-only tools and returns facts with file references. For a bug it also records how to reproduce the failure.
4. **Plan.** For larger changes the planner proposes parts with separate files. Rust checks coverage, cycles and overlap. Otherwise the run has one part.
5. **Approve.** The person sees the criteria, scope, test command, approach, provider and call limit, and answers approve, adjust or cancel once. Any other answer cancels. Approval freezes the contract together with the project tree, rules and budgets. This is the v5 gate. Clarify, scout and planner calls run before it under a small fixed allowance that the person sets once.
6. **Code.** The coder works with real tools in its own private copy. It may read, create, change and delete files in the approved scope, and run the frozen test command.
7. **Verify.** Rust seals the copy, computes the change itself and runs the checks in a fresh sandbox. The coder's report is never evidence.
8. **Review.** Three critics, and a fourth for several parts, read the sealed candidate without seeing each other.
9. **Refine.** Blocking findings return to the coder at most twice. The whole verification repeats.
10. **Ready.** The person gets the change, the evidence, the assumptions and the open risks.

**The test command** comes from the person, or from Rust's fixed detection order for known project files. A model may not supply it.

**Without a person** a run needs a policy that the person approved earlier. It bounds projects, scope, provider, calls and spending, and lists which assumptions are allowed. Rust freezes a contract only inside these bounds and records every assumption. The test command must be explicit or detected. Without such a policy, or when scope or criteria are missing, the run stops and names what is missing. An unattended run ends with a branch or patch. It never merges.

### What Ready requires

| Kind of change | Evidence in addition to a green suite, the floor and all critics |
| --- | --- |
| Bug fix | A reproducer frozen before coding: the test, the assertion that fails and the observed value. It reports the observed value, and Rust compares it with the approved expectation. The original must give the wrong value and the candidate the expected one. No reported value is not a pass. A failure to load, build or set up is not a reproduction |
| Feature | For each criterion, a new test and the failure it is expected to show on the original, such as a missing interface or a wrong value. The original must show that failure. An unrelated load or setup failure is inconclusive |
| Refactoring | The same identified tests pass before and after |

For a bug fix the reproducer comes from the grounding stage and is part of what the person approves. The coder cannot change it. That the change removed the cause, and not only the symptom, is a judgment of the critics and is reported as one.

For other changes the coder writes the new tests in files that did not exist before, and the correctness critic judges whether they prove the criteria. A criterion without a test is Unverified. **Existing tests are frozen by content**, with their fixtures and configuration, because a test can keep its name and lose its assertion. Every test that ran on the original must still be identified and pass. An exception is one exact change that the person approved. Naming a file grants nothing. This is stricter than v5, where failing first was advisory.

**Assumption about tests.** Candidate code runs in the same process as its tests in most languages, so it could forge a passing report. By F6 no check of the output alone can exclude that. The sandbox contains the damage, the harness files stay outside the candidate's reach, and the critics look for tampering. The remaining risk is named in every report.

### Delivery after Ready

The verified change arrives as one commit on its own branch. The person decides whether it enters the main branch.

1. Atlas builds the commit from the verified tree with its own temporary index and creates the branch `atlas/<run>` on the frozen base commit. The person's files, index and current branch stay untouched. The commit message names the run and its evidence.
2. Atlas shows the change, evidence, findings and open risks, and asks once whether to merge.
3. On yes, Atlas merges the exact commit it showed, not the branch name. Before that it requires the same destination branch, still at the frozen base commit, clean working files, and no ignored or untracked file at a path that the change adds. Git performs a fast-forward merge with `--no-overwrite-ignore`. Atlas then confirms branch, commit and files. If anything differs beforehand, nothing is merged. A moved branch needs a new verification, because the combined code was never tested.
4. Otherwise the branch stays for review, a pull request or deletion. Atlas never pushes. After a merge, `git revert` takes the change back.

| Project | Delivery |
| --- | --- |
| Git project without uncommitted work | Branch and merge, as above |
| Uncommitted work in the project, or no Git | A patch with `review` and `check`, as in version 0.23 |
| Protected by LENREK | LENREK applies the change, see below |

This was tried in a throwaway repository with Git 2.55.0. Creating the branch changed no file, index entry or branch, and ran no hooks. An overlapping local edit and a branch that had moved on were both refused. A branch that had been moved back was **not** refused by Git and silently regained the removed commit, which is why step 3 compares the exact base. By default Git also overwrote an ignored local file without a warning. The option above refused.

Atlas merges only when it can exclude competing changes to the destination from the check to the end of the merge. Milestone 0 finds out whether that is possible with Git. If it is not, Atlas delivers the branch and the person merges it with the printed command.

**Why this and not a direct write.** A direct write mixes the machine's change with the person's work and leaves no history. A branch keeps one complete, attributable and reversible unit, and it is how reviewed work normally enters a main branch. Creating the branch is one atomic reference change. Updating the working files is not atomic: after a crash there, `git status` shows the difference and Atlas reports it and repairs nothing. Git owns both steps, so Atlas needs no writer of its own. ADR 0003 rejected a branch because it assumed that the index and working files would be touched and that uncommitted work would be lost. The first is now disproved, and the patch covers the second.

## Foundations

A principle is a foundation only if it passes three tests: it is a proved theorem or an experimentally confirmed law, its assumptions are literally met here, and what the implementation must do for it is stated together with the limits of checking it. A resemblance is an analogy. It may inspire a question and decides nothing.

Foundations constrain a design. They never select one. Every rule in Atlas is therefore labelled as **forced** by a foundation, as a **policy** we chose, or as an **assumption** we trust.

| | Exact statement | Forced here | Policy we add |
| --- | --- | --- | --- |
| F1 Rice | Every nontrivial property of the function a program computes is undecidable over arbitrary programs | No total algorithm decides the correctness of arbitrary programs. A sound but incomplete check remains possible | `Ready` means that the named evidence passed |
| F2 Refutation | One valid counterexample refutes a universal claim. Passing cases alone establish it only by covering the whole domain, unless a further argument shows that they suffice | A genuine failure cannot be outvoted | Any failure of a required check blocks that tree |
| F3 Induction | If every initial state satisfies an invariant and every transition preserves it, all reachable states satisfy it | A proof must cover every initial state and every transition that could violate the invariant | One reducer owns all transitions, so that covering them is possible |
| F4 Ranking | A transition relation with a strictly decreasing rank in a well-founded order has no infinite sequence | Termination also needs steps that end and no unbounded activity outside the ranked relation | A frozen transition budget, see below |
| F5 Interference | Two changes can each preserve a property and break it together | Separate verification does not cover a combination | The combined tree is verified |
| F6 Indistinguishability | If two histories give the same observations but need different verdicts, no decision based on those observations is always right | A decision must see the difference or decline to decide. Without a further signal, a lost request and a lost reply look the same | Unknown is a verdict of its own. Unknown cost stays reserved in full, and nothing is repeated without a receipt |
| F7 Data processing | For a Markov chain X → Y → Z, mutual information satisfies I(X;Z) ≤ I(X;Y) | Processing an artifact cannot increase the information about the run | Verdicts use the artifact. Evidence is the output that the runner wrote and Rust collected. A summary, or a claim by a model, is not |
| F8 Injectivity | A change can be undone exactly only if enough information to distinguish the previous states is kept | Undo needs retained information | The previous state is stored before a change |
| F9 Causal order | Happened-before is the transitive closure of process order and of sending before receiving. Concurrent events may be unordered (Lamport) | A history that puts an effect before its cause is invalid | Each event commits to the previous one |
| F10 Linearizability | A history is linearizable if its operations fit one legal sequential order that respects real time. The property composes across objects | An operation claimed to be linearizable must admit such an order | This is required for the run record, the reservations, the worker pool and the branch reference, each with a named point of effect. Updating working files is excluded and is described under delivery |
| F11 Noninterference | Executions that agree on the permitted inputs give equal outputs, whatever the prohibited inputs are | One controlled counterexample refutes it. Sampled pairs cannot establish it in general | Critics never receive peer findings. Paired runs of the packet builder try to refute this |
| F12 Pigeonhole | More inputs than representations force a collision | No fixed-size identifier guarantees uniqueness over a larger domain | SHA-256 is used, and its collision resistance is a named assumption |
| F13 Work and span | With total work W, longest dependent path D and p equal workers, time is at least max(W/p, D) | More workers cannot beat the longest path | Speed work starts from the measured path |

**Resource inequality.** If every running unit is confined to a hard limit and the limits add up to no more than the capacity set aside, the units together stay within it. This is arithmetic. The confinement is an assumption about the Linux kernel, and each unit checks it before it starts.

**Termination.** The approved contract contains one natural number, the transition budget, computed from the largest run it allows. Every accepted transition lowers it by one. When no unreserved transition is left, an unfinished run stops as Unverified. The final verdict and all settlements are reserved from the start, and a verdict already given is never replaced. Before a call is sent, the transitions that settle its cost are reserved, so a run that ends can still account for it. Late receipts settle accounts and never reopen a verdict. Every external step has a deadline and a limit on refused events. Waiting for a person or for memory suspends the run after a bounded number of attempts, and only a new command continues it. The stages before approval have their own small budget under the same rule.

**Independence and statistics.** Mutual independence would give the product of single failure rates. Critics that share a model may be dependent, and we have not measured how much. Atlas therefore never reports a confidence number from agreement.

**Analogies and rejected candidates.** Conservation laws, Noether symmetry, least action, quantum uncertainty, Landauer, finite signal speed, mass conservation, catalysis, Le Chatelier, Gödel, CAP and FLP either do not have their assumptions met here or force no decision. Finite signal speed is true of the hardware, but stale observations matter only when something can interfere and the specification needs the condition at the moment of effect. F10 already states that. Of the seven Hermetic principles two have an exact counterpart that qualifies by itself:

| Principle | Exact counterpart used here |
| --- | --- |
| Correspondence, "as above, so below" | Refinement: every step of the implementation maps to an allowed step of the specification |
| Cause and effect | Causal order, F9 |

The counterpart carries the authority, not the principle. The other five have none that applies.

**Refinement** is therefore required between this specification, the kernel and its records: replaying a recorded run through the specification must accept every step.

**Enforcement.** Each forced item and each policy has an executable check or appears in a public list of unproven items. A release may not claim R6 while that list is not empty. Exhaustive exploration of small state spaces proves only those spaces. Generated histories can refute and cannot prove.

## Kernel rules

The six founding rules in [LAW.md](../../../LAW.md) stay in force for the reducer, which still never writes to the project. Delivery is a separate step that a person starts, and this document replaces ADR 0003 for projects that qualify for a branch. These additions need the owner's approval with this document:

1. Coordination belongs to the kernel. A model supplies a proposal, a finding or a fact.
2. Only a coder may write, and only in its private copy. Every other role has read-only tools enforced by the sandbox, not by instructions.
3. The change is what Rust measures between two trees. A path outside the scope blocks the candidate.
4. A result names its evidence level. Unknown test output is never success.
5. In a protected project LENREK is the only writer, and a person starts it.
6. A verified change enters a branch only as the exact verified tree on its frozen base. Only a person can start the merge.

Some later rules describe the function-replacement driver and would forbid the new run. They keep applying to that driver until it is removed. For the conductor they change as follows:

| Rule today | For the conductor |
| --- | --- |
| One repair per job. High findings go to a person | At most two refinements, then a person |
| A repair request contains no critic text or test output | It contains the blocking findings and bounded test output, marked as untrusted data |
| Only the host replaces text in a region | The coder edits its private copy. Rust measures the change |
| Claude workers start in one empty directory | Coder, scout and critics start in their copy of the project. Roles without a project keep the empty directory |
| A reply that stopped on a tool use is refused | Unchanged for the final reply. Tool use in earlier turns is expected and counted |

## Modules

Each module hides one decision. The first four exist and keep their interfaces.

| Module | Hides | State |
| --- | --- | --- |
| Kernel | Which transition is legal | Exists |
| Store | Durable calls, usage, recovery | Exists. Its limit of twelve calls must follow the approved contract, because one part with two refinements already needs thirteen |
| Pool | Memory, concurrency, admission | Exists. Limits become part of the contract |
| Review | Independent critics in waves | Exists |
| Conductor | The order of a run, from request to Ready | New, replaces the function-only driver |
| Workspace | Private copies, sealing, the measured change | Extends the snapshot. Must cover file modes, new and deleted files, and larger projects |
| Worker | Starting one role on one host with exact permissions | Extends the host adapters with tools |
| Runner | Running a command and turning output into evidence | Extends the executor beyond Python |
| Language profile | Markers, commands, output format, syntax check, caches | New. Data, not code, wherever possible |
| Floor | Deterministic checks: scope, syntax, cited paths, coverage, security scan | New in Rust, rules taken from v5 |
| Delivery | How a verified tree reaches the person: branch, patch or LENREK | Patch exists |

**Size limits.** A run may set 256 to 8,192 MiB and 60 to 3,600 seconds for its test command, as in v5. A project may have up to 1 GiB and 100,000 files without its dependencies. Today the limits are 64 MiB and 12,000 entries. Larger projects are refused before any call.

The function-replacement driver and its phrase compiler stay until the conductor passes the same recorded cases. Then they are removed.

## Languages

The kernel knows no language. It receives evidence at one of three levels:

| Level | Meaning | Supports |
| --- | --- | --- |
| Identified | Each test has a name and a result, from a machine-readable report | That the named tests ran with these results. Whether they are the right tests is a separate obligation, below |
| Counted | A summary gives passed and failed counts | Failure only. Tests A and B and tests A and C give the same count, so by F6 a count cannot show that no test disappeared |
| Exit only | Only the exit code is known | Failure only |

A run with counted or exit-only evidence ends as Unverified with its report. v5 accepted counts, so each profile must reach the identified level to keep the capability.

The list: Python, JavaScript, TypeScript, Java, Kotlin, C#, C, C++, Go, Rust, PHP, Ruby, Swift and Dart. JUnit XML covers many tools at once and is the preferred format. A project in another language works if its command can produce JUnit XML or TAP.

**The language check** uses a real project for each language: the original fails, a correct change passes, a wrong change fails, a skipped or empty suite is Unverified, and an existing test that was removed or weakened is reported.

A repository may use several languages. Its frozen command may name several runners, and each must give evidence.

Tests run without network. Dependencies must be installed before the run, and the sandbox mounts them read-only. If they are missing, the run stops before any model call and says how to install them.

## LENREK

LENREK stays a separate program with its own repository and AGPL license. Atlas starts it and does not copy its code.

- **Unprotected project:** delivery by branch or patch, as described above.
- **Protected project**, one with a `lenrek.toml`: its rules and protected paths join the frozen contract. A candidate that touches them is blocked before review. The only exception is a protected test addition that the person approved exactly. After Ready, the person starts the delivery. LENREK applies exactly the approved patch in its shadow copy, runs its own checks, and admits or rejects it. LENREK's history provides undo.
- Atlas can propose a starting `lenrek.toml`. Only the person adopts it.
- **New tests in a protected path** are named in the contract that the person approves. The run verifies tests and code together. For delivery they become two steps in a fixed order: the person accepts the tests with `lenrek amend`, then the code follows as an ordinary step. The tree between the steps must equal the original plus the approved tests, and the final tree must equal the verified candidate.
- **Atlas tries both steps first** in a disposable copy. It offers delivery only if LENREK admits both there. This matters when one LENREK check covers a whole suite that is red for another reason: the new test then brings no improvement, and LENREK refuses. If the second step fails in the real project, Atlas offers to take back the first.
- When all checks already pass, LENREK asks the person to confirm. Atlas passes this question on and never answers it.
- When checks are failing and the change fixes none of them, LENREK rejects it. Atlas reports this and delivers only a patch proposal.
- Accepted steps already have a complete record. LENREK needs one addition: the same structured record for a dry run and for a rejection.

## Capabilities of v5

| v5 | Atlas RS today | Milestone |
| --- | --- | --- |
| Rough request, clarification, headless run with recorded assumptions | Fixed phrases and examples only | 1 |
| Plan preview with approve, adjust or cancel | Approval of a generated task | 1 |
| Reproducing a bug before coding | Generated examples must fail first | 1 |
| Memory and time limits per run | Fixed | 1 |
| Scout with reading tools | Reads supplied snippets | 1 |
| Coder with tools, new files, own tests | Replaces one function per file | 1 |
| `verify_cmd` and command discovery | Python unittest only | 1, then 3 |
| Three independent critics and a strict gate | Yes, in waves | Done |
| Change kept on an isolated branch | Patch only | 1 |
| Refine at most twice | One repair of one function | 2 |
| Weave: parts, dependencies, three at once, combined check | Up to six functions | 2 |
| Deterministic floor: syntax, scope, coverage, paths, security scan, evidence that tests failed first | Partly | 2 |
| Engineering skills by role | Selection table | 2 |
| Resume after a crash or a used-up limit | Yes, for today's runs | 2 |
| Nine test formats, and JUnit XML from any command | One | 3 |
| Advisory findings from the project's own linters | No | 3 |
| Several drafts for a high-risk part | No | 2 |
| External question answered by the scout | No | 2 |
| Run state given to the coder | Role context, without run history | 2 |
| Rollback inside the isolated copy | Not needed. Each attempt starts from a fresh copy | 2 |
| Four hosts, install, update, rollback | Calls all four. Installs a limited skill | 5 |
| Hooks: resume hint, run record, bounded stop, optional command guard | No. The conductor replaces the stop and the record | 5 |
| Three commands: `atlas`, `atlas-weave`, `atlas-resume` | Other commands | 5 |

One command can cover `atlas` and `atlas-weave`. The planner proposes parts, and Rust accepts one or several by fixed rules. The old names keep working.

## Milestones

A milestone starts only when the gate before it has passed. Live calls need the owner's approval each time.

| | Delivers | Gate |
| --- | --- | --- |
| 0. Facts | Answers to the five questions below, in throwaway experiments | Each has a measured answer, or the design changes |
| 1. One real change | Request to Ready in one Python, one TypeScript and one Rust project, with one coder and three critics, and every check that Ready requires for these three | The comparison below. **If it fails, stop and rethink** |
| 2. Whole workflow | Refine, parts, the rest of the floor, skills, resume | Recorded v5 scenarios and crash tests pass. Milestone 1 results hold |
| 3. Languages | The full list | The language check passes for every entry |
| 4. LENREK | Receipt, protected delivery | Stale base, protected file, killed process and undo are tested |
| 5. Replacement | Four hosts, install, old command names | 59 different real tasks in five groups without a false green, 30 of them also run with v5 and one plain agent. R1 to R6 hold |

**Comparison for milestone 1.** Twelve different tasks, fixed in advance: the four from the v5 evaluation and eight new ones in Python, TypeScript and Rust. One run each for v5.1.1 and Atlas RS, in random order, with the same model for each role and the same hidden tests. Nothing is repeated or dropped after seeing a result. A result is correct when it is Ready, delivered, and passes the hidden tests. Refusals, crashes and timeouts are not correct. A false green is a Ready result that fails the hidden tests. Atlas RS passes when it has no false green, at least nine correct results with at least two in each language, no fewer than v5, at least 50% fewer total tokens including cache reads, and a lower estimated cost. All usage counts, also from failed runs and before approval.

This is a benchmark result. It says nothing about tasks in general. If tasks were drawn independently from real use, twelve clean results would bound the rate of false greens per task at about 22% at 95% confidence, 30 at about 10%, 59 at 5% and 299 at 1%. Repeating the same task does not lower the bound. Every report states the number of different tasks.

**Questions for milestone 0:**

1. How much of a v5 run on Claude is the root model?
2. Can each host's coder use its tools while the sandbox confines writes to one private copy? Network must stay open for the provider only.
3. Can one sandbox run real Python, Node and Cargo test suites offline with their installed dependencies?
4. Can Atlas exclude other Git commands on the destination while it merges?
5. Does LENREK accept an Atlas patch in a disposable protected project, with a new protected test added first?

## Keeping the direction

1. The table of requirements is the only source of work. A ticket names the requirement and the capability row it moves.
2. The order is fixed: this design, a specification per milestone, tickets, then code. No ticket, no code.
3. Each milestone ends by updating the capability table with links to evidence. If no row moved, work stops and the owner is told.
4. New ideas go to a separate list. They enter only by replacing something or with the owner's approval.
5. A claim is marked as measured, projected or unknown. An unknown is answered by an experiment before anything is built on it.
6. Speed work waits until milestone 5, unless a gate fails because of it.

Existing measurements and tests stay as regression evidence.

## Left to the builder

File layout, type names, the exact format of role packets, parser choice for each report format, and sandbox flags. They must respect the laws and the module table.

## Working rules

These are our own rules, not laws. They describe how decisions are made so that the foundations are respected. They bind every specification, ticket and review.

1. **Cause before repair.** Reproduce the fault, name the law or boundary that allowed it, and repair it there. A workaround may only stop harm, and it needs a ticket for the cause.
2. **Facts before design.** Mark each premise as measured, projected or unknown. An experiment answers an unknown before anything depends on it.
3. **State the invariant.** Every significant decision names what must always hold and what makes a violation impossible, not merely unlikely.
4. **Compare real alternatives.** Consider at least two designs and the option of building nothing. Record why the others lost.
5. **Complexity must earn its place.** Choose the smallest design that keeps every law. Small is not superficial: a design that leaves a known case open is unfinished.
6. **Keep what works.** No change may lose a capability in the table or a passing check.
7. **Move in complete, reversible steps.** Each step works on its own, has its test and can be taken back.
8. **Invite refutation.** Before acceptance, an independent reviewer tries to break the design and the code. Findings are answered with evidence.
9. **Stop honestly.** A failed gate stops the work. It is reported as it is, and the design is reconsidered.

## Independent critique

Codex 0.179.0 (gpt-6.3-astra) attacked this design in three read-only rounds on 2026-12-30: reject, reject, then accept with repairs. The repairs are included above. Confirmed by experiment in throwaway repositories: Git restored a removed commit when the branch had been moved back, and overwrote an ignored local file by default. Confirmed by reading or arithmetic: the store's limit of twelve calls, the blindness of test counts, the faulty termination argument and the misuse of repeated runs as statistics. The author claimed that finite signal speed forces revalidation and lost that argument to a counterexample. The final repairs have not been reviewed again.

## Calls made by the author

The owner asked for these to be decided by engineering judgment and can change any of them: the evidence for each kind of change, the size limits, the list of languages, the comparison and its 50% limit, the order of milestones, and delivery as a commit on its own branch.
