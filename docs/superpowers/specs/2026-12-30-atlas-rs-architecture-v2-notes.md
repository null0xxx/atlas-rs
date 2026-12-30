# Notes for the milestone specifications

These notes are **not normative**. The [architecture](2026-12-30-atlas-rs-architecture-v2.md) holds the rules. This file keeps what was already worked out about carrying them out, so that no finding is lost. Whoever writes the specification of a milestone takes over the items marked with it, and gives each one a test. A longer discussion of each case, with known errors, exists only in the project files, `drafts/archive/revision-4-full.md`.

## 1. Where each capability of v5 goes

The last column says in which milestone the row is completed. `docs/parity.md` stays the detailed list.

| v5 | Atlas RS | Milestone |
| --- | --- | --- |
| Rough request, clarification, interrupted interview continues | Section 4 | 1, continuing in 2 |
| Run without a person: allowed assumptions, stop with questions, continue after answers | Rules 2, 6, 15 | 1 |
| Plan preview with approve, adjust or cancel | Step 5 | 1 |
| Question at the end: apply or discard | Rules 13 to 15 | 1 |
| Reproducing a bug before coding | Probe or example test on the original | 1 |
| Evidence that new tests failed first | Probe or example test, stricter than v5, where it is advisory | 1 |
| Memory and time limits per run, up to 8,192 MiB where the computer has it | Rule 24 | 1 |
| Scout with reading tools | Ground | 1 |
| Scout, planner and coder look things up on the web | Only the scout, before approval, so that the person sees what the plan rests on | 2 |
| Usable run when the scout fails | One repetition. Then the approval says that nothing was grounded, and which criteria have no probe or example test because of it | 2 |
| Coder with tools, new files, own tests | Step 6 | 1 |
| `verify_cmd` and command discovery | Section 4 | 1, all languages in 3 |
| Three independent critics and a strict gate | Exists for today's driver. Replacements, late findings and critics with tools are new | 1 |
| Isolated branch without a person | Rules 13 to 15 | 1 |
| Projects without Git or with uncommitted work | Patch | 1 |
| Work in a project whose tests are already red | Possible. A kept, unrelated test that stays red is unverified, rule 9. Rule 12 gives the verdict | 1 |
| Refine at most twice, once also for smaller correctness and security findings | Step 9 | 2 |
| Test commands that need the network, new dependencies | Rule 18 | 2 |
| Wrapped commands that print only totals | Unverified until the names are shown, rule 9 | 3 |
| Submodules, LFS, filters, very large projects | Rule 13, limits below | 3 |
| Weave: up to twelve parts, dependencies, three at once, combined check | Step 4, parts verified together | 2 |
| Several drafts for a high-risk part | The floor chooses, critics judge the chosen one | 2 |
| Floor: syntax, scope, coverage, cited paths, security scan | Rule 11 | 2, what Ready needs already in 1 |
| The single checks and six lenses of the floor (`runcheck`, `lint`, `pathcheck`, `reqcoverage`, schema, AST, SAST, syntax, `predcov`, `redgreen`, `floorsynth`) | Each has its own successor and a planted fault that it must find | 2 |
| Findings of the project's own linters, advisory | Shown, never blocking | 3 |
| Seven engineering skills by role | Chosen by Rust. For each: chosen, really delivered to the role, and its effect observed | 2 |
| Choosing context, SAFE-2, ContextGraph | Roles read their own copy. What these two guarantee is listed and shown for the new way, or kept | 2 |
| Weave: starting point of a part, refusing late workers, giving work out again | Step 4 | 2 |
| Old task packets | v5 finishes them, as with old runs | 5 |
| State of the run given to the coder, also in each refinement | Facts, findings and earlier attempts from the store, marked as data | 2 |
| Unusable reply of a critic requested once more | Rules 19 to 23 | 1 |
| Different models for different roles, chosen by ability where a host has many | Route per role, frozen in the contract | 2, all hosts in 5 |
| Continue after a crash or a used-up limit | Rules 19 to 23 | 2 |
| Checkpoints and rollback in the isolated copy | Every attempt starts from a sealed state | 2 |
| Record of who did what on which model, with usage | Store | 1 |
| Untrusted text is marked as data | Rule 25 | 1 |
| Nine test formats, JUnit XML from any command | Rule 9 | 3 |
| Four hosts, install, update, rollback, clean removal | Claude Code first | 5 |
| Hooks: resume hint, run record, stop guard, optional command guard | Conductor replaces the stop guard and the record. Hint and command guard stay | 5 |
| Three commands `atlas`, `atlas-weave`, `atlas-resume` | Same names | `atlas` for Claude Code in 1, the rest in 5 |
| Reading old v5 run folders | Proposal: v5 finishes its own runs | 5 |
| New, not in v5: protected projects | Rule 26 | 4 |

### Rows added by the census

The owner accepted these rows and details on 2026-12-30, from the [census of v5](../../census-v5.md). They continue the rows above, which are V1 to V42 in their order. **Asked** means that v5 only asks it of the model in a skill text. Paths are paths of v5, and `SKILL.md` is `skills/atlas/SKILL.md`. **M** was measured, **R** read.

| | v5 | Atlas RS | Milestone | Evidence |
| --- | --- | --- | --- | --- |
| V43 | If this session owns exactly one unfinished run, that one continues. Otherwise the person chooses. Without a person nothing continues unless the caller names the run. Asking and listing are asked. A run of another session only after a yes. A new request leaves the others alone | Same, chosen by the name of the run, and other open runs are always named | 2 | `resume.py:75`, `atlasrun.py:893` (M) |
| V44 | Weave: a plan that is too large, overlaps, has a cycle or gives a criterion to no part becomes one ordinary run | Same, and the approval says why the split was given up | 2 | `planstage.py:63`, `:103` (M) |
| V45 | Weave: a lost worker gets one second attempt. When a part fails, independent parts continue, its dependents do not start, and every unfinished part is named. A part that waits for an answer ends as failed | Same, but a part continues after the answer, and the whole is never Ready while one is open | 2 | `scheduler.py:374` (R) |
| V46 | `ping` or an empty request answers that Atlas is loaded and starts nothing (asked) | Answered by the program: version, host, place | 1, all hosts in 5 | `skills/atlas/SKILL.md:22` (R) |
| V47 | OpenCode: a version that is too old or cannot be read is refused. Codex: a role whose sandbox did not start is refused even if the host reports success, recognized by phrases never tested on a real failure | Both on every host, before the first call and after each one | 1, all hosts in 5 | `opencode_version.py:94`, `codex_roles.py:180` (R) |
| V48 | Codex: roles run without the person's own MCP servers, plugins, hooks, nested agents, `OPENAI_API_KEY` and `CODEX_API_KEY`. Every other secret in the environment still reaches the role | On every host, with a list of what may pass instead of what may not | 1, all hosts in 5 | `codex_roles.py:264` (R) |
| V49 | Codex, OpenCode and Antigravity: a project that contains the running Atlas installation, or lies in it, is refused, so that it cannot change its own judge. Claude Code has no such check | On every host, for the program and its data folder | 1 | `pluginroot.py:104` (R) |
| V50 | A hint (asked) when a critic's review took under 20 seconds or read less than half of its material. Silent when the host states neither time nor tokens | Same hint, never blocking | 2 | `dispatchlog.py:614` (R) |

### Details that a row must keep

A row above is not complete while its detail is missing.

| | Row | Detail to add | Milestone | Evidence |
| --- | --- | --- | --- | --- |
| W1 | V13 | The quality critic gets the project's own standards files (`CONTRIBUTING.md`, `AGENTS.md`, `CLAUDE.md`, `CODING_STANDARDS.md`, `STYLEGUIDE.md`, `docs/standards/` and others) and 12 general smells, and does not see the request. All of it is asked. That the project's standards win is written in v5 only in a text the critic never receives. No code of v5 calls the function that collects these files and the skill text does not name it, so it depends on the model. Atlas RS collects them itself and tells the critic | 1 | `review_axis.py:131` (R) |
| W2 | V35, V1 | Plan, change, findings and record can be opened as files and never appear in Git. In v5 `.atlas/` does appear when it starts in a linked worktree or a subfolder and never ran at the main folder (M). `verify_cmd:`, `success:`, `scope:` and the limits in a request are understood | 1 | `atlasrun.py:178` (M), `SKILL.md:357` (R) |
| W3 | V31 | A finding must name a file of the change, or a criterion, else it goes back once with the reason | 1 | `quality.py:209` (M) |
| W4 | V3, V4 | A closed, empty or unclear answer is never a yes. In v5 only asked, in Atlas RS enforced | 1 | `SKILL.md:656`, `:1419` (R) |
| W5 | V1 | All questions that are ready come together, each with a recommendation. Facts are looked up and not asked. Dependent questions come later. After the last answer v5 sums up what was agreed and waits for a yes. In Atlas RS the approval before the code must show that summary | 1 | `grilling_state.py:13` (R) |
| W6 | V8, V9 | Terms written as `**Term**:` in `GLOSSARY.md`, `GLOSSARY-MAP.md` and `CONTEXT.md` enter the digest of the scout. The first question marked `external-fact question:` is recorded as without evidence. Atlas RS adds unmarked questions and shows them to the person | 2 | `grounding.py:75`, `:181`, `atlasrun.py:252` (M for terms) |
| W7 | V26 | Skills are chosen also by kind of work: repair and refactoring change the choice, everything else gets `tdd` | 2 | `activation_contract.py:86` (R) |
| W8 | V7 | v5 still runs tests on a Linux computer without cgroup or bubblewrap and names the weaker limit. **Atlas RS refuses there on purpose** and names what is missing before any call | 1 | `proccap.py:143` (M) |
| W9 | V2 | Every assumption made without the person stands in the final report (recorded by the program, the report is asked) | 1 | `SKILL.md:1326` (R) |
| W10 | V33 | After the coder ran out of time, the same large task is not given out again. It is made smaller, or the run ends and says why | 2 | `SKILL.md:1445` (R, only asked of the model) |
| W11 | V38 | Preview without change. Choice of hosts, version and place. Nothing that is not proven to belong to Atlas is overwritten or removed. A repeated installation changes nothing. A killed one can be repaired. What was left in place is named | 5 | `atlasctl.py:187`, `:1100`, `:1267`, `:1288`, `:1402` (R) |
| W12 | V38, V40 | Taking over from an older version moves only its own entries into a backup (nothing is moved on Claude Code), and each command is listed once (v5 checks this by hand or in its acceptance test, not during installation). Atlas RS uses the same three names, so a v5 kept for old runs needs another name | 5 | `atlasctl.py:506`, `runtime_discovery.py:177` (R) |
| W13 | V32 | Codex: model and effort per role, with defaults. OpenCode: a script that the person runs tries ranked models with a real call until one answers, once for strong and once for fast roles. Claude Code and Antigravity: fixed. Atlas RS: choice per role everywhere, never a silent replacement | 2, all hosts in 5 | `codex_roles.py:485`, `opencode_tiers.py:163` (R) |
| W14 | V21 | The combined check names tests that pass alone and fail together (only with JUnit XML, else the suite as a whole), files that two parts changed and a part whose change does not apply. A fourth critic reads the seams | 2 | `differential.py:13`, `integrate.py:15` (R) |
| W15 | V13 | A review that says no without a High or Critical finding, also to a single question, is not a pass. In v5 it goes back once, and if it stays so it blocks. In Atlas RS it goes back once. If it stays so, the review is missing: the result is never Ready, and the report shows the no | 1 | `floorsynth.py:475` (R) |
| W16 | V7 | A stopped test run says why: memory limit (certain or probable, only with cgroup), time limit, no passing test counted, or ordinary failure, and names the limit. Without it the person sees a red run with empty output | 1 | `floorsynth.py:166` (R) |
| W17 | V3 | After the freeze the program refuses any change of request, criteria, scope, test command, starting point, kind of work and limits, so that a run cannot weaken its own test. v5 forgets one field: whether a person is there. The contract of Atlas RS must hold that one too | 1 | `run_ledger.py:51`, `:1083` (M) |
| W18 | V15 | A starting point that Git can no longer find ends the run as not verified, before any critic judges a partial change | 1 | `atlasrun.py:368` (R) |
| W19 | V7 | A limit outside 256 to 8,192 MiB or 60 to 3,600 seconds is refused and not adjusted. The coder is told the limits of the run and can test under the same ones (asked) | 1 | `runlimits.py` (R) |
| W20 | V4, V35 | The final report says why a change is not verified, which blocking findings remain and where the change and the complete patch lie (asked) | 1 | `atlasrun.py:379` (R) |
| W21 | V11, V13 | Roles start only with enough free memory: 3 GB before the coder, and below that the critics one after another (asked) | 1 | `SKILL.md:706`, `:965` (R) |

## 2. Cases that a specification must decide and test

| Milestone | Rule | Case |
| --- | --- | --- |
| 1 | 2 | The exact fixed forms of an example in a request, with values as JSON. An example that a model completed is only a proposal |
| 1 | 3 | Which entry points count as belonging to the project. A proposed maintenance command, shell text in a value, a command that needs network |
| 1 | 4, 6 | Values compared without loss: whole numbers of any size, floating point, text, bytes, lists, maps, named errors, types at every depth. An adapter counts only after different values were shown to stay different |
| 1 | 4 | A missing interface told apart from a broken build (X1) |
| 1 | 5, 7 | Tests in the same file as the code, as in Rust. If tests and code cannot be separated, a change of both is not "only tests" |
| 1 | 6 | Sequences of operations: data that survives a restart, a stored file. What one value cannot show: two changes at once, exactly once, limits on time |
| 1 | 8 | A preparation or `npm start` that rebuilds a tracked bundle which the coder forgot to update. Generated documentation. Preparation that creates a configuration with a fake service. Caches and build products of each language |
| 1 | 9 | A suite that exceeds its time or memory, on the original and on the candidate. Wrapped commands with totals: the same number of failures, one more failure |
| 1 | 12, 19, 20 | Every combination of a failed check, a High finding, a given-up review and a cut-off network command, in every order. One table, generated from rule 12 |
| 1 | 13, 14 | Executable bit, links, binary files. A branch that moved back. Ignored files that would be overwritten. A project that adopted LENREK after the result was handed over. `git apply` interrupted halfway, and undo |
| 1 | 14 | `git merge --ff-only --no-overwrite-ignore` as the step that Git carries out |
| 1 | 17 | Two worker configurations: coder with a test tool, both reserved together, and coder without it, said in the approval |
| 1 | 17, 19 | Hosts that send several requests in one call, and what can be limited (X8) |
| 1 | 21, 23 | A small record that can be read and counted up before the whole state is loaded, so that a continuation that is killed again still counts |
| 1 | 23 | Temporary copies in a folder of Atlas with a record of each one. Today `sweep` in `src/execution/snapshot.rs` goes by name |
| 1 | 24 | Size of the pool as a setting, so that a test of 8,192 MiB fits where the computer has it. Requests from 256 to 8,192 MiB and 60 to 3,600 seconds |
| 1 | 13, 24 | Up to 1 GiB and 100,000 files without dependencies, can be raised for a project (X4) |
| 1 | 25 | Known secret values in test output. Templates such as `.env.example` are ordinary files |
| 2 | 18 | The number of runs of a network command: the runs of the checks that use it, times the original and the candidates, and one more for each planted fault |
| 2 | 18 | A new dependency: source, version, full resolved list with checksums, own install scripts. A package manager that must run scripts to resolve. A second dependency that the coder adds without asking |
| 2 | 17 | A change with several parts: the limit covers all parts still open, and one full check and review |
| 2 | 9 | Refinement that returns the unchanged original (a state that was already judged ends the refinement and keeps its result) |
| 2 | 18 | Lookups of the scout go through a tool of Atlas, are recorded, and need a yes for the project |
| 4 | 26 | Questions of LENREK in the trial and in the real step. Whole suites against single tests. Checks of LENREK with an effect outside |
| 5 | Section 9 | Protocol of the comparison: what v5 reports as success, taken from recorded runs, including a run whose stage is VERIFIED and whose verdict is UNVERIFIED. When the accounts close. Late receipts. A trial with ten tasks to choose the size of the tasks. Results by project, kind of work and language |
| 1 | 7 | Shared fixtures, test configuration and stored snapshots that change while the text of the tests stays. A test that passed before and is skipped now. A test moved to another file |
| 1 | 5 | A refactoring whose measured change contains new behavior that no criterion names |
| 1 | 13, P3 | The first run of the suite on the original also uses a disposable copy |
| 1 | 14 | A crash after Git finished and before Atlas recorded it. A host's model that starts `atlas accept` by itself |
| 1 | 16 | An example that the person changes in the new run, although the finished change already exists |
| 1 | 17 | Two runs that share one standing allowance. An unknown number of rounds of questions |
| 1 | 18, 23 | What milestone 1 does with a used-up limit, a crash and tests that need network, before milestone 2 brings them |
| 1 | 19 | A late reply about an earlier candidate, or with only smaller findings: where it is reported |
| 1 | 11 | A scanner that is installed but fetches its rules from the network |
| 2 | 18 | The coder's test runs may not use up the runs that the final check needs. Installation and LENREK's checks count too |
| 4 | 26 | A project that adopts LENREK during the run. Checks of LENREK of which the request repairs only some |
| 5 | Section 9 | Size of the tasks: at least three changed files, and hidden tests that fail before and pass after the original change. What follows after a third lost attempt |
| 1 | 12, 20 | The person cancels, or declines a higher limit, while checks of a sealed candidate are still open |
| 1 | 18, 25 | An ignored file that a test needs: how it reaches the test and stays withheld from models |
| 4 | 26 | A coder that touches a protected path although the request did not need it |
| 1 | 9, 10 | A test that fails only sometimes: whether the suite runs more than once on the original |
| 1 | 9, 11 | A red test that nobody asked to repair and that turns green |
| 1 | 4, 9 | An original whose suite cannot be built, and exactly this is to be repaired |
| 1 | 3 | A custom probe or example test that is cut off on the original and has no attempt left |
| 1 | 19 | An unusable reply that still visibly contains a High finding |
| 1 | 7 | What ends a run early when an existing test must change, other than the coder's word |
| 1 | 13, 14 | What counts as a difference from the original: new ignored files, a checked-out `atlas/<run>`. What happens to the branch or patch after a no |
| 1 | 17 | The first coder call must cover the checks of the candidate that it will produce |
| 4 | 26 | Whether the person can add a new protected test that is still red, at the level at which LENREK judges |
| 1 | 14 | Whether `atlas accept` confirms, after Git finished, that the project holds exactly the checked files |
| 1 | 12 | When a smaller finding on an earlier candidate counts as still open |
| 4 | 26 | Protected program code whose change does not build without the rest of the request |
| 1 | 7, 11 | Tests that the approved command never runs. An approved replacement that is found but reports a skip or an expected failure. A test identity that appears twice, once passing and once failing |
| 1 | 11, 12 | A changed path outside the approved scope: which kind of fault it is |
| 1 | 14, 18 | Git hooks that start with a branch or a merge |
| 1 | 21 | Who fixes the deadlines. The largest number of continuations is used up while checks are open |
| 1 | 25 | A withheld file must not look deleted in the measured change. A secret in a file name, a path or an encoded error |
| 1 | 23 | A result recorded under another locale, time zone or variable |
| 1 | 4 | A right value followed by an abnormal exit or by unexpected output. Equal values and different diagnostics |
| 1 | 13, 14 | A branch `atlas/<run>` that exists already. A branch or patch that was changed after it was handed over. Two `atlas accept` at the same time |
| 1 | 19, 22 | A receipt that arrives twice. A replacement and the original reply that arrive at the same moment. An answer recorded but not yet indexed when a crash comes |
| 2 | 18 | Two checks that need the last allowed run. An installation that finished while its receipt is uncertain |
| 2 | Section 4 | Two parts that rename files to the same path |
| 4 | 26 | Protection that is removed or changed between the trial and the acceptance |
| 5 | Section 9 | A result finished before the deadline and handed over after it. A reserve task with wrong hidden tests. Usage per correct result when there is none |
| 1 | 7, 26 | Who writes the text of a changed test before the approval, or the text for `lenrek amend` |
| 1 | 3, 6 | The approval says that a custom probe or an example test has not yet run on the original |
| 2 | 17, 19 | A refinement only for a smaller finding: its reply is lost, or the limit does not cover it. The candidate before it keeps its result |
| 4 | 14, 26 | LENREK refuses in the real step after it admitted the trial |
| 1 | 2 | The report shows an approved example beside the criterion that a model worded, because the criterion can say more than the example |
| 1 | 5 | A new test catches the approved fault but also fails on the healthy candidate |
| 1 | 7, 9 | A parametrized test whose set of parameters changes while its text and name stay. A suite that reports success and then loses its list of tests |
| 1 | 2 | The same example stands twice in the request with two different values. The request says what to build and leaves the expected value open: when this is an open question that stops the run, and when only an example without approval. The coder never gets a guessed value as if it were approved |
| 1 | 4, 6 | A probe gets the right value from a fallback while the approved entry point is missing |
| 1 | 12, 13, 23 | A crash after the verdict and before the first report. A crash after the branch or patch was created and before this was recorded. Handing over is impossible, for example because the disk is full: what the report says |
| 1 | 12, 16 | A late finding on a candidate that a new run took over |
| 1 | 14 | Only the executable bit of a file changed. A look with Git refreshes the index of the person |
| 1 | 19, 21 | A valid reply that arrives after the deadline and before the replacement was recorded |
| 2 | 10, 20 | The coder returns exactly an earlier failed candidate |
| 2 | 18 | Two checks that share one installation with network. A command that follows a redirect or repeats a transfer by itself |
| 4 | 26 | `lenrek amend` succeeded and the second run is cancelled |
| 5 | Section 9 | Two tasks that contain the same change. Hidden tests that fail by themselves. A model that changes under the same name between the two runs of a pair |

## 3. Questions that need their own experiment

| | Question | Needed for |
| --- | --- | --- |
| X1 | Can a missing interface be told apart from a broken build in each language, and a failed assertion from any other error? | New behavior, work that only adds tests |
| X2 | Can Rust documentation tests be identified when lines move? | Projects that have them |
| X3 | How long does a coder with tools work on a real task? | Deadlines |
| X4 | What do copies of a 1 GiB project cost in time and space? | Size limit |
| X5 | Can one probe format report values in Python, TypeScript and Rust, also for command-line programs and web interfaces? | Commands and addresses |
| X6 | Which hosts can hand over the person's own message without the model writing it? | Approval inside the host |
| X7 | For how many real examples is a direct probe or an example test possible, and how often does it, or a custom probe, run and ask the right question? | Whether Ready is reached often enough |
| X8 | In which hosts can a ceiling for tokens or money be enforced for one call with tools? | Which kind of limit applies, and whether requests inside a call can be limited |
| X9 | For which languages can imports be found completely enough to say that one is absent? | Goals of refactorings |

## 4. Requests to milestone 0

Milestone 0 belongs to another session. Nothing was changed there.

1. Test `git merge --ff-only --no-overwrite-ignore` itself and not only an own writer. Answer three questions separately: can Git's locks exclude other Git commands, can any other writer be excluded, and is moving a branch that is not checked out safe against `git switch`? "Detected" is not "excluded".
2. Record a read-only role beside the coder, and evidence that each forbidden action was really tried.
3. Use at least one real project for each language besides the generated ones.
4. LENREK: a trial in a disposable copy followed by the real step. The case with a new protected test is no longer needed for a proof, only for `amend`.
5. The explorer may merge two states only if every action has the same effect in both. That includes the trees already submitted, remaining resources, retries, drafts, open checks, the chosen candidate and stale events. Compare the whole state after a refusal and not only the head. Assign each assertion to the rule it tests.
6. `python3 -I` does not find a neighbouring `common.py`. Head equality does not show state equality.
7. Task 7 may only propose changes to the design. The Codex call in it needs the owner's yes.
