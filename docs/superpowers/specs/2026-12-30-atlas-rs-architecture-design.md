# Atlas RS architecture

Status: draft for the owner. Nothing here is implemented until the owner approves it.

## Goal

The owner set this on 2026-12-29 and confirmed it on 2026-12-30: rebuild [Atlas v5](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032) in Rust as a system founded on laws. It must do everything Atlas does, do it better, and spend less of the provider limits. LENREK is part of it. It must work for all top programming languages.

A person gives a rough coding request in their own project and gets back verified code they can trust and apply.

| Requirement | Accepted when |
| --- | --- |
| R1 Nothing lost | Every row of the capability table below has a passing check |
| R2 Better results | On the same tasks and hidden tests: no more false greens than v5, and at least as many correct results |
| R3 Lower usage | Total tokens and estimated cost per correct task are lower than v5, failures included |
| R4 All top languages | Each language in the list has a real project that passes the language check |
| R5 No memory failures | No run ends through host memory exhaustion. Low memory waits or stops with a resumable state |
| R6 Founded on laws | Every rule traces to a foundation below and has an executable check. LENREK guards protected projects |

**Not goals:** guaranteeing correct software, replacing human approval, a graphical interface, supporting macOS or Windows as the machine that runs Atlas.

**This has failed if** it is only a faster checker for small functions, if it needs more steps from the person than v5, or if a claim of success rests on a model's word.

## Facts this rests on

| Fact | Source | Limit |
| --- | --- | --- |
| v5 used 1.88 million tokens and 0.88 USD per small task on average | v5 `references/b11-controlled-evaluation.md`, new profile | 4 tasks, one run each, on a commit before 5.1.1 |
| 93% of those tokens were cache reads | Same | Same |
| The root model caused 85% of raw and 68% of weighted usage | v5 runtime token design, 2026-07-24 | Measured on Kimi, not Claude |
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

**Without a person** the run needs an explicit command or a detected one. It proceeds on the private copy only, records every assumption and lists them at the end. If the scope or criteria are missing, it stops and names them.

### What Ready requires

| Kind of change | Evidence in addition to a green suite, the floor and all critics |
| --- | --- |
| Bug fix | A test that failed on the original for the reported reason and passes now |
| Feature | New tests for each criterion that do not pass on the original |
| Refactoring | The same identified tests pass before and after |

The coder writes the new tests, and the correctness critic judges whether they prove the criteria. A criterion without a test is Unverified. Removing, skipping or changing an existing test blocks the candidate, unless the approved contract names that test. This is stricter than v5, where failing first was advisory.

### Delivery after Ready

The verified change arrives as one commit on its own branch. The person decides whether it enters the main branch.

1. Atlas builds the commit from the verified tree with its own temporary index and creates the branch `atlas/<run>` on the frozen base commit. The person's files, index and current branch stay untouched. The commit message names the run and its evidence.
2. Atlas shows the change, evidence, findings and open risks, and asks once whether to merge.
3. On yes, Git performs a fast-forward merge into the current branch, and Atlas confirms that the resulting tree is the verified one. If the branch has moved on, or local edits overlap, Git refuses and nothing changes. A moved branch needs a new verification, because the combined code was never tested.
4. Otherwise the branch stays for review, a pull request or deletion. Atlas never pushes. After a merge, `git revert` takes the change back.

| Project | Delivery |
| --- | --- |
| Git project without uncommitted work | Branch and merge, as above |
| Uncommitted work in the project, or no Git | A patch with `review` and `check`, as in version 0.23 |
| Protected by LENREK | LENREK applies the change, see below |

This was tried in a throwaway repository with Git 2.55.0. Creating the branch changed no file, index entry or branch, and ran no hooks. An overlapping local edit and a moved base were both refused. The merged tree equalled the candidate, and a revert restored the base tree. Because the project's commit hooks do not run, Atlas says so and lists the ones it found.

**Why this and not a direct write.** A direct write mixes the machine's change with the person's work and leaves no history. A branch keeps one complete, attributable and reversible unit, and it is how reviewed work normally enters a main branch. Git already guarantees each step, so Atlas needs no writer of its own. ADR 0003 rejected a branch because it assumed that the index and working files would be touched and that uncommitted work would be lost. The first is now disproved, and the patch covers the second.

## Foundations

A law here is a result that holds whatever we decide: a theorem or a physical limit. Rules that we chose are listed separately and must follow from these. Each foundation states what it forces on the design. If a design contradicts one, the design is wrong.

| | Result | What it forces |
| --- | --- | --- |
| F1 | **Undecidability** (Turing, Rice). No algorithm decides every nontrivial property of what programs do | `Ready` can only mean that named evidence passed. It never means correct |
| F2 | **Refutation is asymmetric** (logic). One counterexample disproves a general claim. No finite number of passes proves it | A real failure cannot be outvoted by passes, scores or critics |
| F3 | **Induction.** If the start satisfies an invariant and every step preserves it, every reachable state satisfies it | One small reducer owns all transitions, and each is checked against the invariants. No other path changes state |
| F4 | **Well-founded descent** (Floyd). A natural number cannot decrease forever | Every loop has a measure that strictly falls. A run ends because of arithmetic, not good behavior |
| F5 | **Correctness does not compose by itself.** Two changes can each satisfy a property and break it together | The combined tree is always verified. A moved base needs a new verification |
| F6 | **Two generals.** Over a channel that can lose messages, no protocol gives both sides certainty | A lost reply is unknown, not failed. Its cost stays reserved and it is never repeated blindly |
| F7 | **Data processing inequality** (Shannon). Processing a message cannot add information about its source | A summary is weaker evidence than its artifact. Verdicts use the measured artifact, never a model's report |
| F8 | **Only injective maps have an inverse.** Overwriting forgets | What must be undone is preserved before it is changed |
| F9 | **Matter is finite.** Memory in use cannot exceed memory present | Capacity is reserved before work starts, and the sum of reservations stays within it |
| F10 | **Joint probability.** The chance that all reviewers miss a fault is the product of their chances only if they are independent | Critics that share a model are correlated. Agreement is never turned into a confidence number |
| F11 | **Amdahl.** The serial part limits any speedup | Speed work starts from the measured serial part |

**What they already correct in this design.** By F2 and the binomial distribution, 18 runs without a false green only show, at 95% confidence, that the true rate is below about 15%. With 30 runs the limit is about 10%. A claim of below 1% needs 299 clean runs. Milestone 1 can therefore refute the design but cannot prove it safe, and reports must state this limit with every result.

By F4 the conductor needs one explicit measure. It is the ordered triple of remaining refinements, remaining stages and remaining calls. Every transition must lower it in dictionary order.

**Limits of this list.** SHA-256 identity rests on a well-tested assumption, not on a theorem, because a finite hash cannot be unique. No chemical law constrains this software, so none is claimed. Metaphysical or occult principles may inspire a question. They cannot decide anything here, because no experiment could show them wrong, and the owner requires that only confirmed facts are put into practice.

**How each is enforced.** Milestone 0 adds one executable check per foundation that applies to the kernel: exhaustive exploration of small states where possible, otherwise generated histories. A foundation without a check is marked as unproven in Atlas, even though the theorem itself holds.

## Kernel rules

The six founding rules in [LAW.md](../../../LAW.md) stay. These additions need the owner's approval with this document:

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
| Store | Durable calls, usage, recovery | Exists |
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

| Level | Meaning | Can be Ready |
| --- | --- | --- |
| Identified | Each test has a name and a result, from a machine-readable report | Yes |
| Counted | A known summary gives passed and failed counts | Yes, and the report says so |
| Exit only | Only the exit code is known | No. The result is Unverified |

The list: Python, JavaScript, TypeScript, Java, Kotlin, C#, C, C++, Go, Rust, PHP, Ruby, Swift and Dart. JUnit XML covers many tools at once and is the preferred format. A project in another language works if its command can produce JUnit XML or TAP.

**The language check** uses a real project for each language: the original fails, a correct change passes, a wrong change fails, a skipped or empty suite is Unverified, and an existing test that was removed or weakened is reported.

A repository may use several languages. Its frozen command may name several runners, and each must give evidence.

Tests run without network. Dependencies must be installed before the run, and the sandbox mounts them read-only. If they are missing, the run stops before any model call and says how to install them.

## LENREK

LENREK stays a separate program with its own repository and AGPL license. Atlas starts it and does not copy its code.

- **Unprotected project:** Atlas delivers a patch, as today.
- **Protected project**, one with a `lenrek.toml`: its rules and protected paths join the frozen contract. A candidate that touches them is blocked before review. After Ready, the person starts the delivery. LENREK applies exactly the approved patch in its shadow copy, runs its own checks, and admits or rejects it. LENREK's history provides undo.
- Atlas can propose a starting `lenrek.toml`. Only the person adopts it.
- **New tests in a protected path** go first. Atlas shows them as a separate change to the rules, and the person accepts it with `lenrek amend`. The code follows as an ordinary step. The new test fails before the code and passes after it, which is what LENREK accepts as an improvement.
- When all checks already pass, LENREK asks the person to confirm. Atlas passes this question on and never answers it.
- When checks are failing and the change fixes none of them, LENREK rejects it. Atlas reports this before coding, as soon as it is known, and delivers only a patch proposal.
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

One command can cover `atlas` and `atlas-weave`, because the planner decides. The old names keep working.

## Milestones

A milestone starts only when the gate before it has passed. Live calls need the owner's approval each time.

| | Delivers | Gate |
| --- | --- | --- |
| 0. Facts | Answers to the four questions below, in throwaway experiments | Each has a measured answer, or the design changes |
| 1. One real change | Request to Ready in one Python, one TypeScript and one Rust project, with one coder and three critics | The comparison below. **If it fails, stop and rethink** |
| 2. Whole workflow | Refine, parts, floor, skills, resume | Recorded v5 scenarios and crash tests pass. Milestone 1 results hold |
| 3. Languages | The full list | The language check passes for every entry |
| 4. LENREK | Receipt, protected delivery | Stale base, protected file, killed process and undo are tested |
| 5. Replacement | Four hosts, install, old command names | 30 real tasks in five groups, against v5 and one plain agent. R1 to R6 hold |

**Comparison for milestone 1.** Six tasks: the four from the v5 evaluation, one TypeScript and one Rust. Three runs each for v5.1.1 and Atlas RS, in alternating order, with the same model for each role and the same hidden tests. Atlas RS passes when it has no false green, at least as many correct results as v5, at least 50% fewer total tokens including cache reads, and no higher estimated cost. Failed runs count. Usage before approval counts. Three runs show large differences only, so a result near a limit is repeated and not argued.

**Questions for milestone 0:**

1. How much of a v5 run on Claude is the root model?
2. Can each host's coder use its tools while the sandbox confines writes to one private copy? Network must stay open for the provider only.
3. Can one sandbox run real Python, Node and Cargo test suites offline with their installed dependencies?
4. Does LENREK accept an Atlas patch in a disposable protected project, with a new protected test added first?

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

## Calls made by the author

The owner asked for these to be decided by engineering judgment and can change any of them: the evidence for each kind of change, the size limits, the list of languages, the comparison and its 50% limit, the order of milestones, and delivery as a commit on its own branch.
