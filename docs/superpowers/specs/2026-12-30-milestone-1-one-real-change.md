# Milestone 1 specification: one real change

Status: **approved by the owner on 2026-12-30, together with starting group B of section 7.6 early. Reviewed twice by one independent reviewer, last corrections not checked again.** Written on 2026-12-30 against `master` at `ed271fd`, which holds the approved [architecture, version 2](2026-12-30-atlas-rs-architecture-v2.md). It replaces the draft that followed the first architecture. Nothing here is built. E4, E5, T5, T6 and their lines in 5.3, 5.4 and 7.1 were changed on the same day after X1 and X2 were measured. Reviewers refuted every rule that names the cause of a failure. The owner then chose at 18:14 UTC that Atlas names no cause: the accepted test did not pass before and passes after. Many fresh reviewers, all Claude, refuted earlier versions of this wording. E5 and T6 as they stand in pull request 71 were each read by a fresh reviewer who found nothing that blocks them, E5 first and T6 after its last change. The word "example test" is defined by the change of the architecture in pull request 75. The places listed in 7.8 were approved by the owner on 2026-12-30 at 19:30 UTC.

**How to read it.** "Rule 7" is a rule of the architecture, "choice 12" a choice the owner approved, "N7" a case of the [notes](2026-12-30-atlas-rs-architecture-v2-notes.md) (numbered in section 7.3 in the order in which the notes list them). The architecture goes first: where this text differs from a rule, this text is wrong.

| Mark | Meaning |
| --- | --- |
| **UNKNOWN Q1** | Whether writes and reads of each role can be confined on Claude Code. Milestone 0 |
| **UNKNOWN Q2** | Whether real suites run offline in the sandbox in Python, TypeScript and Rust. Milestone 0 |
| Q3, **answered: no** | Whether Git can exclude every other writer between a check and the end of a merge. Milestone 0 |
| **UNKNOWN K** | Whether today's kernel agrees with an independent model of LAW.md. Milestone 0 |
| **UNKNOWN X1 to X9** | Questions of the notes that milestone 0 does not measure |
| **UNKNOWN X10 to X12** | Questions about example tests, added here. Section 7.1 names the ticket that answers each |
| **[policy]** | A number or decision proposed here. No law and no rule of the architecture forces it |

These Q numbers are new and do not match the earlier draft. The LENREK question of milestone 0 does not affect milestone 1.

## 1. Problem Statement

The owner writes a rough coding request and wants a checked change back. In Atlas v5 a model carries out the workflow by following a long instruction, so it can skip a step or stop without saying so. Today's Atlas RS does not solve this yet: it starts from a frozen task packet, edits prepared regions of Python files, and gives its coder no tools. The owner cannot give it an ordinary request in an ordinary project.

## 2. Solution

The owner types `/atlas` and a request in Claude Code, or uses the terminal, in a Python, TypeScript or Rust project. A Rust program conducts everything that follows. It runs the project's tests, asks what is missing, shows a plan with concrete examples, and waits for approval. A coder works in a private copy. The program measures the change, rebuilds the project from it, runs every required check and three critics, and hands over a branch or a patch with one of three verdicts: Ready, Blocked or Unverified. The owner accepts with `atlas accept <run>`.

Milestone 1 does this for one part, with one coder call and **no refinement**: a fault ends the run as Blocked with a report. Refinement, parts and resuming work after a crash come in milestone 2.

## 3. User Stories

**Starting**

1. As the owner, I want to type `/atlas` and a rough request in Claude Code, so that I keep my present habit.
2. As the owner, I want the same run from a terminal, so that I do not depend on one host.
3. As the owner, I want only my own message to start a run, so that a model never spends my allowance by itself.
4. As the owner, I want my project's tests to run on the original before any model is called, so that I learn about a missing dependency for free.
5. As the owner, I want a protected project, a submodule, LFS or a content filter to be refused by name before any call, so that I know at once what milestone 1 cannot do.
6. As the owner, I want a request for more memory than the pool allows to be refused with both numbers, so that nothing fails halfway.

**Clarifying and approving**

7. As the owner, I want my request turned into criteria with one example each, so that I can see what will be checked.
8. As the owner, I want every sentence of my request that no criterion covers to be listed, so that nothing is dropped silently.
9. As the owner, I want questions only about what my request leaves open, so that Atlas never guesses the right answer.
10. As the owner, I want to see what the original does today for each example with a command or an address, and to be told for a function that this is seen only after my approval and before the coder, so that a wrong example is noticed before coding.
11. As the owner, I want to see the exact text of every custom probe and every example test and that it has not run yet, so that I know what I accept.
12. As the owner, I want to approve, adjust or cancel, so that no code is written against my will.
13. As the owner, I want the approval to say in advance when Ready is out of reach and why, so that I can decide whether the run is worth its cost.
14. As the owner, I want to see the largest number of calls and whether tokens and money are a hard limit or an estimate, so that I approve the real cost.
15. As the owner, I want an existing test to change only with its new text in my approval, so that a coder never weakens my tests.
16. As the owner, I want to write an example in a fixed form inside the request, for a function together with the text of its example test, so that it counts without a further question.

**Without a person**

17. As the owner, I want to approve a policy once, with projects, scope, commands, largest numbers and allowed assumptions, so that Atlas can work while I am away.
18. As the owner, I want a run without me to stop before the coder with a list of open questions, so that it never builds on a guess.
19. As the owner, I want to answer that list later and let the run go on, so that the work already paid for is used.
20. As the owner, I want such a run never to accept its own result, so that my project changes only through me.

**Coding and checking**

21. As the owner, I want the coder to create, change and delete files with real tools in a private copy, so that ordinary work is possible and my files stay untouched.
22. As a coder, I want to run the approved test command through a tool, so that I can find my own mistakes.
23. As the owner, I want the program and not the coder to measure what changed, so that a mistaken report has no effect.
24. As the owner, I want the checks to run on a project rebuilt from exactly the change I will receive, so that a forgotten file is noticed.
25. As the owner, I want the same frozen rule applied to the original and the candidate, so that an example that proves nothing is refused.
26. As the owner, I want every original test accounted for by name, so that no test vanishes.
27. As the owner, I want three critics that do not see each other's findings, so that one opinion does not steer the others.
28. As the owner, I want files that look like secrets withheld from every model and their values removed from outputs, so that they do not leave my computer.
29. As the owner, I want the security scan to run where a scanner is installed and its absence to be stated, so that I never assume a scan that did not happen.

**Result and acceptance**

30. As the owner, I want Ready only when every required check passed, so that I can rely on the word.
31. As the owner, I want a Blocked report to name each fault and an Unverified report to name what is missing, so that I know what to look at.
32. As the owner, I want the result on a new branch, or as a patch where a branch is impossible, so that my working files, index and branches stay as they are.
33. As the owner, I want one command that checks everything again and then changes my project, so that newer work which is there at the check is not overwritten.
34. As the owner, I want to accept an Unverified result by naming it so, so that work on looks or style is still usable.
35. As the owner, I want to undo an accepted patch and to repair an interrupted one, so that a crash does not leave my project half changed.
36. As the owner, I want a new run to take over a finished change when my project moved on, so that I do not pay for the same code twice.

**Limits and crashes**

37. As the owner, I want no call to start that my allowance or limit does not cover, so that spending stays within my approval.
38. As the owner, I want a lost or unusable reply replaced within an approved number, so that one lost reply does not end the run.
39. As the owner, I want every started call to stay in the account, also after a crash, so that the reported usage is true.
40. As the owner, I want each waiting run to say what it waits for, so that no run stops silently.
41. As the owner, I want a run that was killed to end with an honest report at the next command, so that no recorded answer or result is lost.

**Building and measuring**

42. As a reviewer, I want each check to state what a pass shows and what it does not, so that I can look for the gap.
43. As a reviewer, I want each check tried with a planted fault, so that I know it can fail.
44. As the owner, I want 12 real tasks compared with v5 at the end, so that I can decide whether to go on.

## 4. Implementation Decisions

### 4.1 Order: two experiments first

The architecture puts X5 and X7 before everything else, because the central idea depends on them. Both use throwaway code. Neither needs a model call. X5 is measured in the cloud, X7 is not.

| Experiment | What is done | Passes when | Otherwise |
| --- | --- | --- | --- |
| **X5** One probe format | For each language, one function, one command and one web address, with the values of decision E3 | In all nine combinations different values stay different on the way to Rust, and an equal value stays equal | The failing combination has no direct probe. **Measured in the cloud:** commands pass, functions fail, addresses pass only partly until an established reader is tried. Functions get an example test (E14), and an address stays unverified until then. The numbers are in [one probe format](../../probe-format.md) |
| **X7** How often an example can be checked | At least 30 real past requests from projects the owner names. For each criterion a person writes the example and says what can check it: a command, an address, an example test, only a custom probe, or nothing | There is no approved threshold. The number is reported by language and kind of work. **[policy]** If a command, an address or an example test can check fewer than half, the owner decides again before anything else is built | Same |

X7 judged by hand shows what is possible. How often the model finds the right example is seen only in the gate. X1 (missing interface), X2 (Rust documentation tests), X3 (duration of a coder) and X4 (cost of large copies) follow before the work that needs them. X6, X8 and X9 have a safe answer below until they are measured.

After the experiments the first complete path is thin: one repair with one command as example in one language, from request to acceptance. Example tests for functions come directly after it. Then it is widened. This keeps every later step testable from the command line.

### 4.2 Modules

Words follow section 3 of the architecture. "New" means that nothing of it exists.

| Module | Interface | In milestone 1 |
| --- | --- | --- |
| Conductor | Takes the recorded state and one event, returns the next question, effect or ending | New. Only decides. All effects are carried out outside it |
| Intake | Takes the request, answers and observations, returns questions or a contract | New |
| Kernel | Takes an event, returns the new state or a refusal. Gives the verdict | New rules for the conductor beside today's reducer, decision K1 |
| Store | Saves before an effect, replays, keeps the account | Extended: limits from the contract, receipts after the verdict, a small counter record, a replaceable file layer |
| Pool | Gives memory for a set of workers, all or nothing | Extended: size as a setting, coder and test worker reserved together |
| Workspace | Takes the original, returns private copies, the measured change and the rebuilt candidate | Extended: whole tree with modes and links, records of copies |
| Worker | Takes role, prompt and copy, returns reply and usage | Extended: roles with tools on Claude Code, and a scripted stand-in |
| Runner | Takes a command, a probe or one named test and a copy, returns evidence with identities | Extended: three languages, probes, the same example test on two states, disposable writable layer |
| Floor | Takes candidate and contract, returns faults and what is missing | New: scope, syntax, cited places, evidence per criterion, scan |
| Review | Takes the candidate, returns reports | Exists. New: read-only tools, replacements |
| Delivery | Takes the sealed change and the verdict, hands over, accepts, records | New for branch and acceptance, extended for the patch |

**K1. The kernel for the conductor stands beside the old one.** Both share identities and the chained journal. The old driver keeps its reducer unchanged until it is removed, as LAW.md demands.

| Design | Judged |
| --- | --- |
| New rules beside the old reducer, shared journal | **Chosen.** Neither side can weaken the other, and replays of old runs stay valid |
| One reducer with a switch | Every old rule would need an exception, for example the permanent suspension after an unknown reply |
| Keep the old reducer for the conductor | It knows neither Unverified nor a check that was given up. It contradicts rules 12 and 19 |

Consequence: the answer **UNKNOWN K** says something about the old reducer only. The new rules need the same comparison with an independent model, and it belongs to this milestone (section 5.4).

### 4.3 What milestone 1 does where a later milestone does more

| Situation | Milestone 1 |
| --- | --- |
| A fault on the candidate | Blocked. The contract sets the largest number of refinements to 0. Smaller findings are shown |
| A test that needs network | The command runs without network. The affected tests are red or missing on the original, and the approval says so. No permission for network can be given |
| A missing dependency | Stops before any call and says what to install |
| A request that needs a new dependency | Stops before the coder and names it. If the coder changes a manifest outside the approved scope, that is a fault |
| A used-up limit | Waits and says so. The only way on is to end the run (rule 12 then decides). Raising the limit comes with continuing, in milestone 2 |
| A crash | The next command settles the account, starts no new call and no new check, and closes the run: section 4.8 |
| Several parts | One part only. A plan with several parts is not proposed |
| Protected project | Refused before anything runs |
| Submodules, LFS, filters | Refused by name until milestone 3 |
| Web lookups | None |
| Security scanner installed | It runs and is required, decision F2 |

Waiting for a person is not a crash. Questions, the approval and the acceptance are recorded states without a running process, and the next command goes on from there. This is needed because each step in a host is a separate command.

### 4.4 Request, examples and approval

**E1. Fixed forms (N1).** Read by Rust without a model. Values are JSON, so 5 and "5" differ.

```text
example <name>: call <entry point> with <values> => returns <value>   or: raises <error>
example test <name>: <file> <test>                                 the next lines, between two fences, are its text,
                                                                   and the fences are longer than any inside it
example unchanged: tests [<test>, <test>]                          existing tests, as JSON strings
example: run <command> with input <text> => prints <text>          or: exits <number>
example: request <method> <path> with <values> => answers <status> <value>
  then: <another run or request, with its own result>
  then: restart
  then: read <path> => contains <text>
fact: <module> does not import <module>
fault: <file>: <old text> => <new text>                            both texts as JSON
```

**Changed or unchanged.** Every example has one of these two kinds, and it is part of what is approved. A line that begins with `example:` or `example <name>:` means changed behavior. `unchanged` and `test` are no names. `example unchanged:` means unchanged behavior. A name may stand in every form (`example unchanged total: ...`), and a function needs one, because its example test refers to it. A model may propose a kind only for its own proposals. If an example for changed behavior is already accepted on the original, it proves nothing: Atlas asks before the coder. In a run without a person, an approved example of this sort stops the run there as an open question. One that is only a proposal is listed, and its criterion stays unverified. If an example for unchanged behavior is refused on the original, the same follows. If either appears only after the approval, rule 3 ends the run without a verdict.

A line that lacks a part is not an example. It is reported and becomes a question. What a model completed from prose is only a proposal. A structural `fact` is offered only for a language in which **UNKNOWN X9** is answered. Until then it stays unverified.

**A function has a line and a text.** The line says for people what is expected, and `<name>` ties the text to it. For a function the values in the line may be written in the project's language, because JSON has no tuple, struct or `undefined`. Rust shows them and compares them only as text, to notice two different results for one example. The acceptance rule is the text (E14). Rust does not check that line and text say the same, and the approval says so. A line without a text approves the example only, and its criterion then needs an accepted text, a custom probe or, if unchanged, existing tests.

**Existing tests as example.** `example unchanged: tests ...` names tests by the identity of T4. They must be kept with their text, at least one must have passed actively on the original, and all that passed there must pass on the candidate.

**E2. Entry points (N2).** A function belongs to the project if its module resolves to a file of the original, or is named in the example as new. A command belongs to it if its program is a file of the project, a script that the project's manifest declares, or a program that the manifest builds. The project's own build command counts too, if it comes from the fixed order of E12 or from the person. It is started as a list of arguments and never through a shell, so shell text in a value is only text. An address is requested on the project's own server inside the sandbox. A function is never called by Rust. Its example test reaches it in the way that its text says. Before the approval commands and addresses run only on a disposable copy without network. Any other proposed command of a dependency or the system is not run.

**E3. Values (N3).** For commands and addresses Rust compares. Supported: nothing, true and false, whole numbers of any size, floating point numbers by exact value, text, bytes, lists, maps and a named error. The type counts at every depth. A tolerance is part of the rule and applies to both sides. An adapter for a language counts only after a check with pairs of nearly equal values. Any other value makes the criterion unverified. Today's comparison treats `[1]` and `[true]` as equal, and it is not reused. For a function the comparison happens in the text of the example test, in its language, and is only as strict as that text. **Measured:** `unittest` in Python accepts `[True]` as `[1]` and 5 as 5.0, `assert_eq!` in Rust accepts -0.0 as 0.0, and the strict comparison of `node --test` keeps 0 and -0 apart. JavaScript has one number for 5 and 5.0. Vitest, Jest and pytest were not measured. The language profile lists the ways of comparing that were shown to be strict, with pairs of nearly equal values. If a text uses none of them, approval and report say that a value of another type could pass. Which ways are strict at every depth, and whether Rust can recognize them in a text, is **UNKNOWN X10**. Until it is answered for a language, this sentence stands beside every example test there.

**E4. The report shows more than the value (N46, N55).** An operation counts only if the approved entry point itself was reached and the process ended as the example says, normally by default. A right value followed by a crash is a failure. If the entry point is missing and something else answered, there is no observation. For an example test E5 decides instead, and a crash of the candidate after the passed test is a failure there too. Whether an example test reached the right function is shown only as far as its text shows it. Unexpected output is shown and is not a fault unless the example names the output.

**E5. What refuses the original (N4).** Atlas names no cause. An example test, that is a test whose exact text the person accepted, runs alone, without other tests, twice on each side, one run after the other, each in a fresh copy. The two runs are one attempt.

Three words are defined strictly. Whatever fits none of them is unclear, and unclear is unverified:

- **Passed.** The run ends by itself with exit status zero. The test program reports exactly this test, once, as passed. Nothing in the whole run is reported as a failure or an error, also not outside this test. No part of this test is reported as skipped, repeated, expected to fail or passed against expectation.
- **Failed.** The test program reports a failure or an error on this test itself. Its own setup, teardown and subtests are parts of it, and a setup or teardown shared with other tests only if the program reports the error on this test. This holds also if the run is cut off afterwards, and if the program repeats the test after a failure and then reports it as passed. A failure that the program reports as expected is not failed but unclear.
- **No result.** The run ends by itself, and the test program reports no result for this test. That the test started or is pending is not a result. A reported skip of the file or group that holds the test is unclear, not no result.

The first row that fits decides:

| Side | What the two runs show | Meaning |
| --- | --- | --- |
| Candidate | At least one is failed | Refused |
| Candidate | At least one reports this test as an ordinary pass and also reports a failure or an error elsewhere, even if it is cut off afterwards, or ends by itself with an exit status that is not zero, for example after a crash at the end | Refused, as in E4 |
| Candidate | Both are passed | Accepted |
| Original | The name is reported more than once | Unverified |
| Original | Both are failed | Refused |
| Original | Both have no result, for example because the text cannot be built or loaded there. And the test command, on the original without the text, reported at least one existing test as passed (T1) | Refused |
| Original | Both are passed | Not refused. For changed behavior E1 says what follows |
| Either | Anything else, such as a run that is cut off without a reported failure, a skipped test, two different results on the original, or no result on the candidate | Unverified |

Rule 9 says whether a refused candidate is a fault. A warning is not an error. The report that Atlas reads must show the results and errors outside this test too. If it cannot, no run is passed. How each test program reports these things is part of the language profile and is tested there with planted cases. A report that the profile does not know is unclear. Tests that were not selected do not count as skipped. The name is the name without parameters, so a test with several parameter sets is reported more than once. Setup, teardown, subtests and repeats of one execution are one report. Atlas does not read the text to judge it. So a text that tells the program to expect a failure and is then reported as an ordinary pass, such as `test.fails` or `should_panic`, is passed, because the person accepted that text. Only a run that is cut off by time without a reported failure allows the second attempt of L1. A test program that ends with an error although every test passed, for example because of a limit on coverage, needs a test command without that limit.

For changed behavior the report says: "This text did not pass in two runs on the original and passed in two runs on the candidate. Why it did not pass was not examined." It shows the output of both. It never says that a function is new or that a comparison failed.

So a repair, a new function and a new parameter can all become Ready. Beside the risks that section 8 of the architecture names for every check, Ready can still be wrong in three known ways: the accepted text is too weak, it does not pass on the original for an unrelated reason that hides how weak it is, or a function whose answer changes with chance or time passes twice although nothing was repaired. The approval says this beside each text.

A custom probe refuses the original only if the program reported a value there and the value is not the one of the example. If it reported none, the criterion is unverified. For an example that is not an example test, a missing command or web address is unverified too, because this was not measured (**UNKNOWN X1**). The measurements are in [a missing function or a broken build](../../missing-interface.md).

**E6. Sequences (N6).** `then` runs further steps on the same disposable copy, and `restart` starts a new process on it. Both hold for commands and addresses, and so does reading a stored file. Several steps of a function are possible only inside one example test. Function steps across a restart or mixed with commands need a custom probe, otherwise they are unverified. Two changes at the same time, "exactly once" and limits on time or memory cannot be shown this way and are unverified.

**E7. Open or only unapproved (N54).** An example of a function states the whole interface: the file or module, the enclosing type if there is one, the name, and the arguments with their names where the language uses them. The coder receives it. The model must point to the place in the request that states the expected result, and Rust checks that this text is there. If there is one, the example is a proposal, and without a person its criterion is unverified. If there is none, the question is open and a run without a person stops. Two different results for the same example are always an open question. The coder is told which values are approved and which are only proposed. If an example is approved and the text of its test is not, the coder gets the example and is told that nothing accepted checks it. The text is not given to it.

**E8. Custom probes and example tests (N33, N50).** Both live by the same rules. The approval shows the text and says that it has not run on the original. After the approval it runs there before the coder starts. A different result than approved ends the run without a verdict. If it was cut off and no attempt is left, the criterion is unverified and the run goes on. In a run without a person a custom probe runs only if the policy contains exactly this text, and an example test only if the request, an answer or the policy does. If a text is approved and its example is not, the text is not run and the criterion is unverified.

**E9. Example beside criterion (N51).** Approval and report always show them together, with the text of the example test, because the wording can say more than the example.

**E10. Who approves.** Approval, acceptance, policy and allowance are given in a terminal. These commands refuse to run when they are not started from one, so a host's model that starts `atlas accept` by itself is refused (N22). Accepting stays one step. Whether Claude Code can pass on the person's own message is **UNKNOWN X6**. If it can, the approval moves into the host. This guards against a mistaken model and not against a malicious one, as the architecture assumes.

**Starting.** The `/atlas` command is installed so that Claude Code's model cannot call it by itself. Whether that holds is part of **UNKNOWN X6**. Without a policy, a run that was started wrongly can use at most the allowance and stops at the approval. Under a policy it could spend up to the policy's numbers. Therefore a run without a person can be started only from a terminal or by a schedule that the person set up there, and never through the host.

**E11. Changed tests (N49, N35).** The scout proposes the exact new text as data, and the person approves or replaces it. Rust puts it into the coder's starting state. If the need appears only later, the coder's word changes nothing: the unchanged test fails and the result is Blocked, or the test was changed without approval, which is also a fault. The report names the test, so that a new run can start with it. The text for `lenrek amend` belongs to milestone 4, because protected projects are refused here.

**E12. Test command.** It comes from the person or from a fixed order of known project files, never from a model. A project that names none and has no tests gets the test program of its language as the last place in that order, if it is installed. The approval names it as Atlas's choice, and a policy must cover it. It runs the example tests and does not turn the project into one with a suite (T9).

**E13. Policy for runs without a person.** It names projects, scope, commands, provider, the largest numbers, allowed assumptions, and the exact text of allowed custom probes and example tests. As in v5, assumptions may concern only naming, style, equivalent implementations and the place of tests. An open question stops the run before the coder. The answers continue it.

**E14. Example tests (M1-01).** An example test checks one example of a function. The scout proposes its text, or the person writes it. The coder never does. E5 says how it runs and what its result means. E14 says what surrounds it.

| Point | Decision |
| --- | --- |
| Place | One new test file for each example test, at a path where the test command finds it. A path that exists in the original is refused. Whatever it needs beyond existing files stands in its text |
| One test | The text holds one test without sets of parameters, because E5 leaves a name that is reported more than once unverified. Otherwise the approval says so and advises one test for each example |
| What it reads | A test can read any file of the project, also through a fixture, and Rust does not try to find out which. Therefore, in a run with an example test, an existing file that is neither program code nor a test is changed only if the approved scope names this file itself and not only its folder. Otherwise the change is a fault. Test files are frozen by T5. The report lists every new or changed file beside the one of the function and says that the test may have read it |
| What it replaces | Rust lists the calls for mocks and the fixtures in the text that the profile knows, and the scout adds others. C2 decides about each. If the function itself is replaced, the example has no check and its criterion is unverified |
| Before the approval | Rust reads the text without running it. A text that cannot be read as the language is shown as such and cannot be accepted |
| How it is started | With the test command of the contract, limited to this one test by file and name. The language profile says how, and the way is the same on both sides. Repeating a failed test is switched off. If the command cannot run one test and report its name, no example test is possible, and the approval says so |
| When it runs | On the original after the approval and before the coder. If E5 leaves the criterion unverified there, the run goes on as in E8: the test is not run on the candidate and not handed over |
| In the result | A test that E5 counts as refused by the original, or for unchanged behavior as passed there, goes into the coder's starting state and is handed over with the change, so that the project keeps it. Its path is in the scope through the approval. If the coder changes, moves or removes it, that is a fault. How this behaves in real projects is **UNKNOWN X11** |

**Unchanged behavior.** The original must pass by E5, and so must the candidate. If the original refuses the text, E1 and rule 3 end the run.

**A project without tests** has no existing test that passes. By E5 a text that gives no result on the original is then unverified, for example one that names a new function while its file is loaded. The approval says so in advance. In Python and TypeScript the text can name the function inside the body of the test, and the test program then reports a failed test. Rust does not build such a text.

**Limits.** A function that a test file of its own cannot reach, such as a private one in Rust or one in a crate without a library, has no example test until **UNKNOWN X12** is answered. Its criterion needs a command, a custom probe or existing tests.

### 4.5 Tests, candidate and evidence

**One principle for faults.** If Rust measured that a requirement is broken, it is a **fault**. If it could not measure, the evidence is **missing**. Milestone 1 applies this everywhere below.

**T1. Original (N21, N30).** The suite runs on the original in a disposable copy. If it is green, it runs once. If anything fails, a second and separate check, "stability of the original", runs it once more to find tests that fail only sometimes. It removes no failure of the first. Such tests are listed as unstable and count as red on the original. Example tests are no part of this run, because they are not approved yet. Their own runs are in E5.

**T2. Time and memory (N8).** An attempt cut off by time is repeated once. One stopped by memory is not. After that the suite is missing. If this already happens on the original, the approval says that Ready is out of reach.

**T3. Totals (N8).** Without names there is never a pass. More failures than on the original are a fault. The same number or fewer leaves the check unverified. If the original showed no failure, any failure is a fault.

**T4. Identity and fate (N19, N40, N53).** The identity of a test contains its file, its name and its parameters. An example test has no counterpart on the original. In the suite of the candidate it must pass like a new test, and its evidence for the criterion is its own runs (E5).

| On the candidate | Result |
| --- | --- |
| A test that passed in every run on the original is red, skipped or marked as expected to fail | Fault |
| A test or a parameter set is absent from a complete list of results | Fault |
| The list itself is lost or incomplete, whatever the suite reported | Missing |
| An approved replacement is found but does not pass, also by a skip | Fault |
| A test moved to another file without approval | Fault: one is absent, one is new |
| The same identity appears twice | Missing, and a fault if one of them failed |
| A test that was red before stays red | Fault if the request asks to repair it, otherwise missing |
| A test that was red before is now skipped, or marked as expected to fail | Fault: its outcome was taken away |
| A test that was skipped or expected to fail on the original keeps exactly that status | Listed, proves nothing and does not prevent Ready **[policy]** |
| Such a test changes from one of the two to the other | Fault |
| Such a test now passes | Shown, no effect |
| Such a test now fails | Fault |
| A test that was red and is now green without being asked (N31) | Shown, no effect |
| A test of the original that the command never runs | The approval names it and proposes a command that includes it. Otherwise it has no result, so the suite is missing |
| A new test of the coder fails | Fault |

**T5. What belongs to the tests (N5, N19).** The language profile lists test files, fixtures, stored snapshots and test configuration. An example test may use them, and its own file is frozen with its approval. The text of existing test items and of everything they share is frozen unless the contract contains a new one. New test items may be added, also in an existing test file or test module, if every existing item keeps its text, nothing shared changes, and no new item takes a name that the file already uses. A new import in an existing test file counts as something shared, because existing tests can see it. A new test that needs one goes into a new file. In Python a second test of the same name replaces the first one unseen. A new file that changes how existing tests or an example test run counts as a change of configuration. The profile lists such files: fixture and set-up files that the test program loads by itself, folders of mocks, and a module that hides one of the project or of a dependency. In Rust the existing content of a test module is frozen, and the program code in the same file is free. Where tests and code cannot be separated, the file counts as a test file, so changing its existing text needs approval, and its change is never "only tests". Rust documentation tests have no identity that holds: Cargo prints only file, item and line, and reviewers weakened a test unseen under every rule that read its text (X2). So a project that has them stays unverified.

**T6. Only tests (N52).** Everything outside what belongs to the tests (T5) must be equal to the original. Inside it, T5 says what may be added. Otherwise the criterion is unverified. The old text of the approved fault must occur exactly once in the original file, and that place must lie outside what belongs to the tests. Only that place is changed. Otherwise the criterion is unverified too. A new test is one that the test command (E12) reports on the candidate and not on the original. Each new test runs alone, twice in each state, as in E5. Here each parameter set is a test of its own, as in T4. At least one new test passes in both runs without the approved fault and is reported as failed, not skipped, in both runs with it. No result does not count here, because every test that needs the build would catch a fault that breaks it. A new test that the candidate rows of E5 refuse without the fault is a fault of the candidate. If the request names several faults, each is applied alone, and each must be caught. An example test (E14) does not count as a new test here. If no new test catches the fault, the criterion is unverified. The report shows the messages and does not say that a comparison failed. It is not told apart whether only an import, a call without a comparison or a shared setup failed, or whether the test failed by chance or with time.

**T7. Refactoring (N20).** Whether a change contains new behavior cannot be decided in general. Rust lists new public names, commands and addresses that no criterion covers. A new command or address makes the result Unverified. For each new name the correctness critic must answer whether it is new behavior or only moved code. New behavior, or no answer, makes the result Unverified. The report names all of them.

**T8. A suite that cannot be built (N32).** The repair is proved by an example such as `run <build command> => exits 0`. The original has no list of tests, so nobody can show that none vanished. The suite is missing and the result is at best Unverified. If no existing test passes there, an example test without a result on the original is unverified too (E5).

**T9. No tests (choice 3).** Approval and report say plainly that no older behavior is protected. Ready is possible through the examples, also through example tests with the command of E12. An example test does not protect older behavior. The command of E12 also runs tests that the coder adds. Without an approved command they have no result and the suite is missing. If tests exist but not one of them passes actively on the original, approval and report say the same sentence. If at least one passed there, a candidate without an active pass has a fault by T4. If the candidate has tests and none passes actively, the suite is missing.

**C1. Candidate.** Rust stops the coder, measures the change against the copy that it was given, builds the commit or patch, and rebuilds the project from it in a fresh place. The sealed change consists of what the coder changed or the run took over (D8) and of the files that Atlas put in place with the approval: replaced tests (E11) and example tests (E14). Contents, executable bits, links and binary files are part of the identity (N10, N58). Every file that Git tracks belongs to the original, whatever its folder is called. If nothing was changed or taken over, there is no candidate: the run ends without a verdict and says that nothing was changed.

**C2. What a command writes (N7).** Each execution starts from a fresh disposable layer. Afterwards Rust compares.

| Written | Effect |
| --- | --- |
| Caches and build products that the profile knows and Git does not track | None |
| A file that is handed over, such as a bundle the coder forgot to rebuild or generated documentation | The pass does not count, so the check is missing. A failure still counts. The report names the file |
| The same, but the example names the file with `read` as stored data | Allowed for that example |
| Another new file, such as a configuration with a fake service | On the original: named in the approval as a replaced part, like a mock in an example test. New on the candidate and not named in the approval: the checks that ran with it are missing, and the report names it |

The scout says which criteria depend on a replaced part, and a critic can add one later. Such a criterion is unverified. This is a judgment and is named as a risk. A file that only an example test wrote is seen after the approval. If it is a cache, a build product or a temporary file that the profile knows and Git does not track, it has no effect. Otherwise a run that is passed by E5 does not count and leaves the criterion unverified, also on the original, where the run goes on as in E14. Everything else counts as in E5. A replaced part that an existing fixture brings is treated like any other. The project's normal test build, with the features it turns on, is not a replaced part. The claim in 5.4 names it.

**C3. Environment (N45).** Locale, time zone and the list of variables are fixed and are part of the identity of every result. A result is used only within its own run. After a crash the recorded results of the same candidate, contract and environment count, rule 23. No pass from another run is reused. Failures follow D8.

**C4. Outside the approved scope (N41).** A measured breach, therefore a fault: Blocked.

**F1. Floor.** Scope, readable syntax of changed files, existence of cited places, and evidence for every criterion.

**F2. Security scan (N27).** If a scanner is installed that Atlas has an adapter for, with rules on this computer, the scan is a required check without network. The adapter maps the scanner's classes to High, Critical or smaller **[policy]**, and the approval names the mapping. Findings of the first two that the original does not have are faults, all others are shown. A class that is not mapped counts as High. A scan that was required and could not run is missing. A scanner that would have to fetch its rules, or for which there is no adapter, counts as not installed, and approval and report say so by name. Milestone 1 has one adapter, for the scanner that v5 uses. Which one that is must be read in the v5 checkout on the owner's computer (unknown here).

### 4.6 Verdict

**V1. One table (N9).** Every required check ends as passed, failed or missing. The verdict is computed from the set and not from the order: any failure gives Blocked, otherwise anything missing or unverified gives Unverified, otherwise Ready. Checks still open when a run is ended count as missing.

**V2. Ending by the person (N28).** Cancelling, or ending a run that waits at its limit, stops the running calls and leaves them charged. With a sealed candidate rule 12 gives the verdict and the result is handed over. Without one the run ends without a verdict.

**V3. Findings that are still open (N39).** Milestone 1 has one candidate for each run, so every smaller finding on it is open. A finding on a change that was taken over from another run is listed as open unless a check shows that it is gone.

**V4. Late information (N26, N57).** A late reply is added to the account and to the report under its own heading, with the candidate it judged. A High or Critical finding makes the verdict Blocked. If another run took over the change, that run lists the finding too. If both candidates are the same project state, it blocks both. If the change was already accepted, the acceptance stays as history, permits nothing more, and the person is told at the next command. Atlas does not undo it.

**V5. Damaged replies (N34).** An unusable reply is never a pass. If Rust can read a complete High or Critical finding in it, that finding counts, because it can only make the verdict worse. Otherwise the report says that a damaged reply exists.

**V6. Every report** with an example test names the three ways of E5. **Every report** names the three risks that no rule removes: an example can miss what was meant, a candidate can recognize the example, and code can behave differently in ordinary use. It also says that code running beside a check could forge its report.

### 4.7 Handing over and accepting

**D1. Branch (N42, N47, N58).** For a clean Git project one commit on `atlas/<run>` on top of the original commit. The commit's content and date are recorded first, so its identity is known before it exists. An existing branch of that name is never touched, and the next free name is used. Git runs with hooks switched off, without cleaning up and without refreshing the index. The report says that hooks did not run.

**D2. Patch.** For uncommitted work or a project without Git. It carries modes, links and binary files, and is proved by rebuilding the candidate from it.

Directly before a branch or patch is made, Atlas looks for a `lenrek.toml` again. If one appeared during the run, neither is made. The candidate is kept as a file to read.

**D3. Handing over fails or is interrupted (N56).** A verdict that was not handed over is not reported as a verdict. The report says "judged, not handed over", names the known faults and the cause, and the next command tries again, at most three times **[policy]**. After that the run ends, and the report keeps saying what was found and that nothing was handed over. A crash after the branch was created is recognized by the recorded identity.

**D4. `atlas accept <run>` (N10, N11, N36, N47).** One lock admits one acceptance at a time. The command first prints that a file which another program saves during the acceptance can be overwritten without Atlas noticing it, and that editors and other tools should not write to the project until it ends. Directly before the change it checks:

| Check | Refuses when |
| --- | --- |
| Verdict | It is Blocked, or Unverified and not named so, or a worse one arrived |
| Result | Branch or patch is not exactly what was handed over |
| Project | The checked-out branch does not stand on the original commit, also if it moved back, or if `atlas/<run>` itself is checked out. For a patch: any file differs from the original |
| Open work | Something uncommitted that was not part of the original |
| Ignored files | One would be overwritten. New ignored files are otherwise no difference |
| Protection | A `lenrek.toml` exists now, also an ignored one |

Then Git runs `merge --ff-only --no-overwrite-ignore`, or applies the patch. Another program can still change something between the check and the end, and Git does not exclude that (Q3, answered: no). A file saved in this short moment can be overwritten without Atlas noticing it. This was measured for the merge. For a patch it is assumed. So no yes inside the host accepts.

**D5. After Git (N22, N38).** Atlas compares the project's files, and for a merge also the commit, with the candidate, and the checked-out branch with the one seen in D4, and reports a difference. If all are equal, this does not show that nothing was overwritten in the short moment of D4. The report says so, also after a crash. The intention, with the checked-out branch seen in D4, is recorded before Git starts. After a crash the next command makes the same comparison: if all are equal, this is recorded as found, without a claim about who did it.

**D6. Undo and interruption (N10).** Before a patch is applied, the previous contents are saved. After an interruption the command names each file as old, new or neither, and offers to finish or to undo. Directly before either, protection is looked for again, and in a protected project both are refused. The short moment of D4 exists here too, and the same warning is printed first. Finishing also needs every check of D4, with one difference: each file of the project is exactly as in the original or exactly as in the candidate. Undo touches only files that are new and names the others.

**D7. After a no (N36).** Branch or patch stays until the person deletes it.

**D8. The project moved on (N23).** A new run can start from an earlier one. It takes over criteria, examples, the texts of example tests and the change as a proposal and needs a new approval. If the change can be applied, the coder is skipped. A High or Critical finding belongs to the project state and not to the run. A recorded failure holds for the same state and the same check, which means the same example, test text, scope and environment. The scope is always compared without the paths of example tests. While the scope and environment of the suite are the same, a failure of an example test in it goes only if the new contract no longer holds its text, and every other failure of the suite stays. Otherwise the failures of the suite go. Each failure that goes is listed with its reason. Every finding stays, also a finding about a wrong test text, because Rust cannot judge what a finding is about. So the same program state stays blocked by it after the text was corrected, and the approval of the new run says so. If the new candidate is the same state, both block it from the start, and Atlas says so before any call. If the new contract no longer contains that check, the failure is listed with this reason. Before a change is taken over, Rust removes the example tests of the earlier run from it, and two states are compared without them, so that a corrected test text neither meets its old version nor hides a finding. For a different state both are listed with what shows that they are gone, or that nothing shows it. If the person changes an example, the finished change is judged against the new one.

### 4.8 Calls, limits and crashes

**L1. Numbers. All [policy]. The person can change them in the approval, those before the approval with the allowance.**

| Kind of work | Largest number | Deadline |
| --- | --- | --- |
| Calls before approval, for each run | 6 from the standing allowance | 5 minutes each |
| Coder calls | 1 | 30 minutes, **UNKNOWN X3** |
| Critic calls | 3 | 10 minutes each |
| Replacements after approval, for all roles together | 2 | As the replaced call |
| Attempts at one check | 2, the second only without a conclusive result. The two runs of an example test on one side are one attempt (E5) | 60 to 3,600 seconds |
| Test runs by the coder's tool | 5 | Inside the coder's deadline |
| Attempts to hand over | 3 | 5 minutes each |
| Closing after a crash | 5 | 10 minutes each |

So a run needs four calls after approval and never makes more than six. The contract fixes every number and deadline (N43).

**L2. Admission (N37).** The coder starts only if the limit covers it and three critics. In the phase before approval a call starts only if the allowance covers it and the rest of that phase. A limit below four calls is refused at the approval.

**L3. Allowance (N24).** It is one account for all runs, changed under one lock, so two runs cannot spend the same part. Each run may use at most the number in L1, which the person sets together with the allowance and can change there. Question rounds have no limit of their own. A lost or unusable reply before the approval is replaced from the same number. When the number or the allowance is used up, the run waits and says which. The person can raise it, because before the approval no contract exists.

**L4. Requests inside a call (N13).** The number of calls is a hard maximum. The number of requests inside one is counted and shown where Claude Code reports it. Whether tokens or money can be limited for a call with tools is **UNKNOWN X8**. Until then the approval calls them an estimate.

**L5. Replies (N48, N59).** A complete reply that lies in the store counts as long as neither a replacement nor giving up was recorded, also after the deadline. Once a replacement is recorded, only that one can fulfil the duty. Once the duty is given up, nothing can. An attempt is running until its answer or its end is recorded. The record after which no attempt of an open duty is running and the contract allows no further one also gives this duty up. Answers that already lie in the store are recorded before anything is replaced or given up. A later reply then only settles the account and can make the verdict worse. The order in the record decides. The same receipt twice is counted once. Two different receipts for one call are a conflict: the full charge stays and every High finding in either counts. Usage in an unusable reply is recorded. A proof that a call was refused without cost is always accepted, however often it happened.

**L6. After a crash (N14, N25, N43, N48).** A small record holds only the counters. The next command raises its counter there and flushes it before it reads anything else. Then a fixed sequence follows: end programs of this run that are still alive, settle what is recorded, treat an answer that was saved but not indexed as answered, charge open calls in full, seal the coder's copy if its reply is recorded and no candidate exists, count open checks as missing, give the verdict by rule 12 if a candidate was sealed, hand over, report. If the counter is used up, the run is ended for good: "ended without a reported verdict, closing failed five times", with every recorded fault that can be read and what is missing. If the store cannot be read, the report says that faults may be missing from it.

**L7. Memory (N12, N16).** The size of the pool is a setting, 7,168 MiB as today by default. A test may ask for 256 to 8,192 MiB. A test that does not fit into the pool is refused before any call, with the setting that would allow it. Coder and test worker are reserved together, and the test worker may then start while its coder runs. Today's admission refuses any work in an occupied pool, so this is a change of the pool. If both do not fit, the coder works without the test tool, and the approval says so. The conductor gets a hard limit of its own, 512 MiB **[policy]**, to be confirmed by measuring.

**L8. Size (N17).** Up to 1 GiB and 100,000 files without dependencies, and more only by a setting for the project. The cost of copies is **UNKNOWN X4**.

**L9. Temporary copies (N15).** They lie in one folder of Atlas that only the person can open. Each is recorded before it is created. Only a recorded and unlocked copy is deleted, and never the copy of an answered coder call before it is sealed.

### 4.9 Roles and secrets

**R1. Roles.** Clarifier without tools. Scout and critics with reading tools in a private copy. Coder with reading, writing and the test tool in another. No role has network except to its provider. Whether this can be enforced is **UNKNOWN Q1**.

**R2. Secrets (N18, N29, N44).** Files whose names mark them as secret are withheld from all roles. Templates such as `.env.example` are ordinary. The coder's copy is compared with what it was given, so a withheld file never looks deleted. A file that the coder creates at such a path is a fault. An ignored file that a test needs is named by the person once for the project and is mounted read-only for tests only. Before any text reaches a model, known values are removed, also in their JSON, URL and Base64 forms, in paths and in errors. Where a file cannot be split into values, models get only names and results of tests. This lowers the risk and does not exclude it.

**R3. Marked as data.** Text from the project, tools and tests is passed as data. That a model obeys this mark is an assumption.

## 5. Testing Decisions

### 5.1 What makes a good test

It uses only what a user or a caller sees: a request goes in, and a report, a branch or patch and a readable record come out. It does not look at inner functions. It fails when the promise is broken, which is shown with a planted fault. No automatic test calls a provider. A scripted worker plays the host.

### 5.2 Where it is tested

The owner approved three places (choice 6). No other seam is added.

| Seam | Used for | Prior art in the repository |
| --- | --- | --- |
| Command line, with a scripted worker | Whole runs in three languages, all stops, delivery, acceptance, crashes by kill | The replayed Claude worker and the black-box check scripts |
| Interface of the kernel | Every combination of endings in every order | The tests of the laws and of replay |
| File layer of the store | Loss of power | The recovery tests, which kill processes but do not lose unflushed data |

Tests with the real sandbox, pool and Git run on the owner's computer. A cloud result for them does not count.

### 5.3 Groups

| Group | Must hold |
| --- | --- |
| Promises | For each of P1 to P7 at least one attempt to break it. P4 only as far as refusing. P6 without any network |
| False Ready | In each language: wrong fix, empty suite, skipped test, removed test, weakened test, changed fixture, build broken for all tests, so that the example test has no result, shown as a reproduction, probe answered by a fallback. Example test that is not collected, is skipped, is repeated until it passes, replaces its function in a way that the profile knows, or is changed by the coder. A new fixture file, a hiding module, or a changed data file that the scope does not name itself |
| Said and not refused | The three known ways of E5. The accepted text counts as too weak also when it compares loosely, when it replaces a part of the project by a mock that Atlas did not recognize, or when it takes the expected value from a new or changed file in the scope. The approval names a loose comparison where the profile sees it, and the report lists the files |
| Original untouched | After every ending before acceptance the files, index and existing branches are byte for byte the same |
| Verdict | All endings of all checks in all orders give the verdict of rule 12 (N9). The table is generated |
| Confinement | Each forbidden action of each role is really tried and fails |
| Critics | Runs that differ only in another critic's reply give identical requests |
| Account | Every started call is in it after every ending |
| Acceptance | Each refusal in D4, interruption at every step, undo |
| Language check | A correct change passes and a wrong one fails on one real project for each of the three languages |

Section 7.3 names the decision for each of the 59 cases. **Each case gets its own test.**

### 5.4 Three additions the owner accepted

**Power loss in the store.** In a copy all three flushes to disk were removed, and all 113 Rust tests still passed (measured in the cloud on `bae704b`). The store code therefore writes through a narrow file layer. Its test version remembers what was flushed, cuts the power at every step and opens the store in each state that could remain. After every cut a sent call is in the record or the store refuses to open, a damaged record is never read as an empty one, and no call is sent twice. Accepted when removing any one flush makes a test fail. Assumption: a flush that is reported as done is done.

**Models of two protocols.** Written in TLA+ before the code they describe. The checker is a separate tool and not part of Atlas.

| Model | Must hold | State |
| --- | --- | --- |
| Call record: reserve, flush, send, settle, replace, give up | A sent call is in the record. No duty has two answers that count | A trial without replacement passed for three calls and three faults. Replacing and giving up are missing |
| Acceptance: record the intention, check, Git, compare, record | A change that belongs neither to the original nor to the candidate and is there when its file is checked is never overwritten, and every interruption can be recognized. A change saved after that and before the end can be lost unseen (D4), so a variant that forbids this loss must fail | An experiment with Git reproduces the loss, and a first part of the model shows it. The rest is not written |

Accepted when each model passes and each deliberately wrong variant fails. A pass covers only its bounds and the model, not the Rust code.

**The kernel rules of K1** are compared with an independent model in the way milestone 0 does it for the old reducer. Two states may be merged only if every later action has the same effect in both.

**One exact claim for each check.** The report prints these sentences.

| Check | A pass shows | It does not show |
| --- | --- | --- |
| Criterion with an example | The frozen rule refused the original and accepted the candidate, or accepted both for unchanged behavior. For an example test of changed behavior: this text did not pass in two runs on the original and passed in two runs on the candidate (E5) | That the example says everything the person meant, or that the program does not recognize the example. For an example test of changed behavior also: why it did not pass on the original |
| Example test | As in the row above, with this test command. For unchanged behavior: this text passed in two runs on each side | That the shipped program, which can be built differently, or another caller gets the same. That the comparison is strict, unless the report says so. That nothing was replaced beyond what the approval names. That no new or changed file supplied the expected value. That the text says what the example says |
| Custom probe | This program reported this value | That it observes what its description says |
| Only tests | At least one new test is reported as passed without this fault and as failed with it, in two runs each | Anything about other faults, that a comparison noticed the fault, or that chance played no part |
| Structural fact | The named relation is absent | That the design is better |
| Suite | The frozen command ran on this candidate, and every named test met its fate | That the code is right, or that the report was not forged by code running beside it |
| Scope | Rust measured no change outside the approved paths | That the change is needed or harmless |
| Floor | Changed files can be read and cited places exist | That statements about them are true |
| Security scan | The scanner reported no new High or Critical finding with these rules and this mapping | That the change is secure |
| Each critic | It reported no High or Critical finding | That there is none. Agreement gives no probability |

For each claim at least one planted fault makes it false, and the check must refuse. At the end of the milestone mutation testing changes the kernel rules and the new checks. Each change that no test notices gets a test or a written reason. In a first run on today's kernel 81 of 82 usable changes were caught.

### 5.5 The gate

1. **Before it:** the owner approves 12 real tasks, separate from the later 75, of the supported kinds and from all three languages, sealed with hidden tests before either system runs. The owner also approves models, number of calls and spending. With the numbers above Atlas RS needs at most 12 calls for each task, so at most 144. The cost of v5 is unknown.
2. **Both systems** run each task once without a person, with the same request, starting state, models, limit and deadline. Because nobody approves during the run, the request itself must contain its examples in the fixed forms, for a function with the text of its example test. Both systems get the same text, and v5 may use it. The hidden tests differ from it.
3. **Passed when** no Ready is false, Atlas RS has not fewer correct results than v5, and there is at least one correct Ready in each language.
4. **Otherwise** the cause is found before anything else is built.
5. **Usage** is reported for both, failures included. It does not decide.

Twelve tasks cannot show that Atlas RS is better, only that something is wrong. Without refinement it starts at a disadvantage against v5. If it falls behind for that reason, this counts as the cause and is reported as such.

## 6. Out of Scope

- Refinement, several parts, several drafts, a planner. Milestone 2.
- Going on with work after a crash or a used-up limit, raising a limit. Milestone 2.
- Network for tests, new dependencies, web lookups. Milestone 2.
- The other checks of the v5 floor and the engineering skills by role. Milestone 2.
- Other languages, wrapped commands with names, submodules, LFS, filters. Milestone 3.
- Any change in a protected project. Milestone 4.
- Codex, OpenCode, Antigravity, `atlas-weave`, `atlas-resume`, installing and replacing v5. Milestone 5.
- Removing the old driver, speed work, a graphical interface.
- Changing milestone 0, its plan or its answers.

## 7. Further Notes

### 7.1 What each unknown changes

| Unknown | If the answer is good | If it is not |
| --- | --- | --- |
| Q1 confinement | R1 stands | A role that cannot be confined to reading gets a packet and no tools. If the coder cannot be confined, there is no safe coder with the host's own tools, and the owner decides again |
| Q2 suites offline | Stand as written | That language or kind of project leaves milestone 1, and "one correct Ready in each language" cannot be reached. The owner decides again |
| Q3 Git | A yes in the host may accept, if X6 allows it | **Answered: no.** `atlas accept` in the terminal, with the warning of D4 |
| K kernel | The old reducer keeps its use, and the method is known to work | Its fault is repaired first. K1 is checked by itself in both cases |
| X1 missing interface | New behavior and only-tests can become Ready | **Answered: no safe rule names the cause.** The owner chose to name none, so functions and only-tests can become Ready with the smaller claim of E5 and T6. Missing commands and web addresses that a probe checks were not measured and stay Unverified |
| X2 documentation tests | Rust projects with them are supported | **Answered: no safe rule found.** They stay Unverified (T5) |
| X3, X4 | Numbers in L1 and L8 are corrected | Same |
| X5 one probe format | **Answered in the cloud:** commands yes, functions no. The run in the owner's sandbox is open | Functions are checked by example tests (E14). Addresses stay unverified until an established reader passes (M1-16) |
| X7 how often | Work goes on | Section 4.1 |
| X6 person's message | Approval inside Claude Code | Terminal. If the model can also start `/atlas` by itself, this is named as a risk that costs at most the allowance |
| X8 ceiling | Tokens or money become a hard maximum | Estimate, and the approval says so |
| X9 imports | Structural facts count | Unverified |
| X10 strict comparison in the language | Rust names a loose comparison before the approval | The sentence of E3 stands beside every example test. Measured in M1-53 |
| X11 example test in the result | It is handed over as in E14 | The owner decides again whether it stays outside the result. M1-52, then M1-36 and M1-38 for their languages |
| X12 private functions in Rust | They get an example test | They need a command, a custom probe or existing tests. Measured in M1-53, used in M1-38 |

### 7.2 Decisions the owner should see

They follow from no rule, or a reader may not expect them.

1. **Accepting happens in the terminal** (Q3). **Approving happens there** until X6 is answered, although the run starts with `/atlas`.
2. **A crash or a used-up limit ends a run in milestone 1.** What was finished is reported. Going on comes in milestone 2.
3. **Tests that the command never runs keep a result from being Ready.** Rule 7 asks for a result of every kept test. The way out is a command that includes them.
4. **Git hooks do not run** when Atlas creates the branch or merges, because a hook can have effects outside the computer.
5. **The numbers in L1.**

### 7.3 Where each case of the notes is decided

| Case | Rule | From the notes | Decided in |
| --- | --- | --- | --- |
| N1 | 2 | The exact fixed forms of an example in a request, with values as JSON. An example that a model completed is only a proposal | E1, E14 |
| N2 | 3 | Which entry points count as belonging to the project. A proposed maintenance command, shell text in a value, a command that needs network | E2 |
| N3 | 4, 6 | Values compared without loss: whole numbers of any size, floating point, text, bytes, lists, maps, named errors, types at every depth. An adapter counts only after different values were shown to stay different | E3 |
| N4 | 4 | A missing interface told apart from a broken build (X1) | E5 |
| N5 | 5, 7 | Tests in the same file as the code, as in Rust. If tests and code cannot be separated, a change of both is not "only tests" | T5 |
| N6 | 6 | Sequences of operations: data that survives a restart, a stored file. What one value cannot show: two changes at once, exactly once, limits on time | E6 |
| N7 | 8 | A preparation or `npm start` that rebuilds a tracked bundle which the coder forgot to update. Generated documentation. Preparation that creates a configuration with a fake service. Caches and build products of each language | C2 |
| N8 | 9 | A suite that exceeds its time or memory, on the original and on the candidate. Wrapped commands with totals: the same number of failures, one more failure | T2, T3 |
| N9 | 12, 19, 20 | Every combination of a failed check, a High finding, a given-up review and a cut-off network command, in every order. One table, generated from rule 12 | V1 |
| N10 | 13, 14 | Executable bit, links, binary files. A branch that moved back. Ignored files that would be overwritten. A project that adopted LENREK after the result was handed over. `git apply` interrupted halfway, and undo | C1, D4, D6 |
| N11 | 14 | `git merge --ff-only --no-overwrite-ignore` as the step that Git carries out | D4 |
| N12 | 17 | Two worker configurations: coder with a test tool, both reserved together, and coder without it, said in the approval | L7 |
| N13 | 17, 19 | Hosts that send several requests in one call, and what can be limited (X8) | L4 |
| N14 | 21, 23 | A small record that can be read and counted up before the whole state is loaded, so that a continuation that is killed again still counts | L6 |
| N15 | 23 | Temporary copies in a folder of Atlas with a record of each one. Today `sweep` in `src/execution/snapshot.rs` goes by name | L9 |
| N16 | 24 | Size of the pool as a setting, so that a test of 8,192 MiB fits where the computer has it. Requests from 256 to 8,192 MiB and 60 to 3,600 seconds | L7 |
| N17 | 13, 24 | Up to 1 GiB and 100,000 files without dependencies, can be raised for a project (X4) | L8 |
| N18 | 25 | Known secret values in test output. Templates such as `.env.example` are ordinary files | R2 |
| N19 | 7 | Shared fixtures, test configuration and stored snapshots that change while the text of the tests stays. A test that passed before and is skipped now. A test moved to another file | T4, T5 |
| N20 | 5 | A refactoring whose measured change contains new behavior that no criterion names | T7 |
| N21 | 13, P3 | The first run of the suite on the original also uses a disposable copy | T1 |
| N22 | 14 | A crash after Git finished and before Atlas recorded it. A host's model that starts `atlas accept` by itself | D5, E10 |
| N23 | 16 | An example that the person changes in the new run, although the finished change already exists | D8 |
| N24 | 17 | Two runs that share one standing allowance. An unknown number of rounds of questions | L3 |
| N25 | 18, 23 | What milestone 1 does with a used-up limit, a crash and tests that need network, before milestone 2 brings them | 4.3, L6 |
| N26 | 19 | A late reply about an earlier candidate, or with only smaller findings: where it is reported | V4 |
| N27 | 11 | A scanner that is installed but fetches its rules from the network | F2 |
| N28 | 12, 20 | The person cancels, or declines a higher limit, while checks of a sealed candidate are still open | V2 |
| N29 | 18, 25 | An ignored file that a test needs: how it reaches the test and stays withheld from models | R2 |
| N30 | 9, 10 | A test that fails only sometimes: whether the suite runs more than once on the original | T1 |
| N31 | 9, 11 | A red test that nobody asked to repair and that turns green | T4 |
| N32 | 4, 9 | An original whose suite cannot be built, and exactly this is to be repaired | T8 |
| N33 | 3 | A custom probe that is cut off on the original and has no attempt left | E8, E5 |
| N34 | 19 | An unusable reply that still visibly contains a High finding | V5 |
| N35 | 7 | What ends a run early when an existing test must change, other than the coder's word | E11 |
| N36 | 13, 14 | What counts as a difference from the original: new ignored files, a checked-out `atlas/<run>`. What happens to the branch or patch after a no | D4, D7 |
| N37 | 17 | The first coder call must cover the checks of the candidate that it will produce | L2 |
| N38 | 14 | Whether `atlas accept` confirms, after Git finished, that the project holds exactly the checked files | D5 |
| N39 | 12 | When a smaller finding on an earlier candidate counts as still open | V3 |
| N40 | 7, 11 | Tests that the approved command never runs. An approved replacement that is found but reports a skip or an expected failure. A test identity that appears twice, once passing and once failing | T4 |
| N41 | 11, 12 | A changed path outside the approved scope: which kind of fault it is | C4 |
| N42 | 14, 18 | Git hooks that start with a branch or a merge | D1 |
| N43 | 21 | Who fixes the deadlines. The largest number of continuations is used up while checks are open | L1, L6 |
| N44 | 25 | A withheld file must not look deleted in the measured change. A secret in a file name, a path or an encoded error | R2 |
| N45 | 23 | A result recorded under another locale, time zone or variable | C3 |
| N46 | 4 | A right value followed by an abnormal exit or by unexpected output. Equal values and different diagnostics | E4, E5 |
| N47 | 13, 14 | A branch `atlas/<run>` that exists already. A branch or patch that was changed after it was handed over. Two `atlas accept` at the same time | D1, D4 |
| N48 | 19, 22 | A receipt that arrives twice. A replacement and the original reply that arrive at the same moment. An answer recorded but not yet indexed when a crash comes | L5, L6 |
| N49 | 7, 26 | Who writes the text of a changed test before the approval, or the text for `lenrek amend` | E11 |
| N50 | 3, 6 | The approval says that a custom probe has not yet run on the original | E8 |
| N51 | 2 | The report shows an approved example beside the criterion that a model worded, because the criterion can say more than the example | E9 |
| N52 | 5 | A new test catches the approved fault but also fails on the healthy candidate | T6 |
| N53 | 7, 9 | A parametrized test whose set of parameters changes while its text and name stay. A suite that reports success and then loses its list of tests | T4 |
| N54 | 2 | The same example stands twice in the request with two different values. The request says what to build and leaves the expected value open: when this is an open question that stops the run, and when only an example without approval. The coder never gets a guessed value as if it were approved | E7 |
| N55 | 4, 6 | A probe gets the right value from a fallback while the approved entry point is missing | E4, E5 |
| N56 | 12, 13, 23 | A crash after the verdict and before the first report. A crash after the branch or patch was created and before this was recorded. Handing over is impossible, for example because the disk is full: what the report says | D3 |
| N57 | 12, 16 | A late finding on a candidate that a new run took over | V4 |
| N58 | 14 | Only the executable bit of a file changed. A look with Git refreshes the index of the person | C1, D1 |
| N59 | 19, 21 | A valid reply that arrives after the deadline and before the replacement was recorded | L5 |

### 7.4 LAW.md, section by section

"Stays" means that the sentence also holds for a run of the conductor. "Old" means that it holds only for the old driver, because a rule of the architecture says otherwise. Numbers are the items of a section. A reviewer still has to check this list.

| Section | Stays | Old, and what replaces it |
| --- | --- | --- |
| Opening, Scope boundary | A log never gives the right to write. The reducer trusts its caller | "Never writes the target" stays for the kernel. Delivery lets Git write after the person's act, rule 14. "v1 is not an execution sandbox, host plugin" describes the old state |
| I Identity | Whole section | |
| II Evidence | Whole section. A second attempt follows only an inconclusive one | |
| III Contradiction | A failure stays with its tree. New adverse information can revoke | "Suspends the run permanently": rule 19. A failure that the original already had: rule 9. Two further candidates: the contract of milestone 1 allows none |
| IV Resources | Capacity for checks is reserved first. No credit comes back | "Proposal costs are upper bounds": only where the host enforces them, rule 17 |
| V Approval | Stale heads refused, invalidation is final, no claim of correctness | Acceptance is recorded by Delivery and changes no verdict, rule 22 |
| VI Recovery | Intent before effect. No blind retry | An approved replacement is not a blind retry, rule 19 |
| Evidence 0.2 | 1 to 6 | In 4, "zero active passes is blocking": a project without tests can become Ready through its examples, choice 3 |
| Execution 0.3 | 1 except as beside, 2 to 6 | 1: the whole project is copied, not a declared part. A command that a model proposed may run to look before the approval, and later only from the contract, rule 3. 2: tests write into a disposable layer, rule 8. 4: names, results and values are kept, not only counts and hashes |
| Agent Runtime | 4. In 1, models cannot alter authority. In 5, no agent can publish and recorded answers are untrusted | 1: calls before the approval come before the freeze, rule 17, and there are no regions or hidden regressions. 5: the person's acceptance lets Git write, rule 14. 2: prepared regions, now the measured change. 3: equal counts and added regressions, now identities and examples |
| Context 0.5 | 3, 4. In 2 the grants per role | 1, 2, 5: compact packets and spans for roles that read their own copy, rule 25. The clarifier still gets a packet |
| Skills 0.6 | 3, 4 | 1, 2: the kind of work is proposed by a model and settled by the measured change, rule 5. Only-tests and refactoring are supported. Milestone 1 delivers no engineering skill |
| Routing 0.7 | 1, 3 without "stop", 4 | 2: reservation holds inside each phase, rule 17. 3: an overrun counts against the limit and rule 17 decides. 5 does not apply, one part |
| Weave 0.8 | 2, 3 for batches of critics | 1, 4 and 5 do not apply, one part |
| Recovery 0.9 | 1, 2, 5, and in 4 that replay gives no right to write | 4: a recorded result counts again for exactly the same state, contract and environment, rule 23. 3: a call without an answer may be replaced or given up, rule 19 |
| Remediation 0.10, planning 0.11 | Nothing is touched | Neither applies, no refinement and no planner |
| Integration 0.12 | 1 without "stop", 2 without "stop", 5 | 1: one more attempt inside the contract. 2: an open call stops others only until it is replaced or given up. 3: an overrun does not forbid Ready. 4: identities now in three languages. 6: Bash is available if the test command needs it, and its identity is part of the environment |
| Hosts 0.13 | Exact host and program identity, no silent change of host, usage charged once, no approval by a host | "Cannot justify automatic retry": rule 19 |
| Resources 0.14, limits 0.14.1 | Both, with the pool size as a setting, except as beside | "Refuse new work if the pool is occupied" and the lock held through the batch: not for a test worker that was reserved with its coder, choice 12. "Exhausted grant pauses" stays as waiting. "Never rerun a dispatched request on the assumption that it failed": a replacement does not assume failure, it charges both |
| Extensions 0.15 | Installation local to host and project, checked identities, no recursive paid work | "Consume its one call" for the evidence tool: the coder's tool has the number in L1 |
| Intent 0.16 | A model's example is only a proposal. The request is kept. Clauses without a criterion are shown | Function regions: now criteria and examples. "Ready is a proposal. No source write is authorized" stays until the person's act |
| Structure 0.17 | Whole section | An absent import may prove an approved structural fact, rule 5, after X9 |
| Graph 0.18 | Nothing is touched | Does not apply, roles read their copy |
| Unittest 0.19 | For Python's unittest | Other formats get their own profile with the same demands |
| Live completion 0.20 | The last turn must end normally | "Single-turn": earlier turns may use tools |
| Worker directory 0.21 | For roles without a copy | Roles with a copy work in that copy |
| Abandoned snapshots 0.21 | Whole section, and L9 makes it true | |
| Review waves 0.22 | Batches of three, role order, no view of peers, a High finding blocks | "Stops the run without a verdict": a given-up review is missing, and rule 12 decides |
| Handing over 0.23 | The patch must rebuild the candidate | The suite does not run a second time. Atlas starts the change through Git, rules 13 to 15 |

### 7.5 For the plan of tickets

The tickets belong to the plan and not to this file. These dependencies must hold:

1. X5 and X7 come first and need the owner's yes for the projects that X7 reads.
2. The file layer with its power-loss test, and the model of the call record, are finished before the store gets new kinds of calls.
3. The model of the acceptance is finished before `atlas accept`, and it uses the answer to Q3.
4. The kernel rules and their table (V1) come before any check that reports to them.
5. The coder with tools needs Q1. Each language needs Q2.
6. Each check comes together with its claim and its planted fault.
7. The gate needs its own approval for tasks, calls and spending.
8. **Security scan:** milestone 1 delivers decision F2 with one adapter. Milestone 2 keeps the other scanners and the remaining lenses.
9. **Four faults in today's program** (nested values, lost usage, a fourth refusal, clean-up by name): the first three are avoided by E3 and L5 only for the conductor. The old driver keeps them until it is removed, so separate tickets still make sense. The clean-up is one piece of code for both, so its ticket and L9 are the same work.

### 7.6 What can be built before milestone 0 ends

None of these parts depends on Q1 to Q3. "Cloud" means that its tests are valid there. "Cloud first" means that it is developed there and accepted only after its tests ran on the owner's computer.

Two groups differ. **Group A** may start as soon as its tickets are approved, because it consists of the experiments and what they need. **Group B** would start before milestone 0 and before X5 and X7 are answered. The architecture puts both first, so this needed the owner's yes, given on 2026-12-30. The work may be lost if X5 or X7 fail.

| Group | Part | Where | Remark |
| --- | --- | --- | --- |
| A | X1, X2 | Cloud | Language tools only |
| A | X5 | Cloud first | Values and commands in the cloud, then inside the sandbox |
| A | Values (E3) and fixed forms (E1) | Cloud | Pure functions, needed by X5 |
| B | File layer of the store with the power-loss test | Cloud | The present store is enough |
| B | Model of the call record | Cloud | A separate tool |
| B | Kernel rules with the generated table (V1) and their independent model | Cloud | Only the pure rules. Connecting them to the shared journal waits for K |
| B | Account, admission, counters, closing (L2 to L6) | Cloud first | After the file layer and the model. Ending real programs needs the owner's computer |
| B | Fate of tests (T4) | Cloud | Works on lists of results |
| B | Copies, sealing, rebuilding (C1, L9), branch and patch (D1, D2) | Cloud first | Files and Git, nothing is merged |

**Must wait:** the coder and every role with tools (Q1), running suites and probes in the sandbox (Q2), `atlas accept` (its model, D4). X7 needs the owner's projects, the scan needs the v5 checkout, and the pool needs the owner's computer.

### 7.7 How this text was made

- **Skills** from github.com/mattpocock/skills at `558baad`: `ask-matt` and `to-spec` were followed, `codebase-design` and `domain-modeling` were read and used for words and modules. Differences from `to-spec`: the text was not published to the issue tracker and got no `ready-for-agent` label, because the owner approved the document and its place in the repository, not issues. Case tables were added, because the notes demand a decision and a test for each. **Skipped:** `grill-with-docs` and `grilling` were not repeated, since the essence and 30 choices were confirmed in another thread, and `to-tickets` belongs to the plan. `prototype` comes with X5.
- **Review:** one reviewer with fresh context, also a Claude model, tried to refute the text and found 4 blocking, 12 major and 4 minor faults. All were corrected. Its second look, at the corrections only, found 1 blocking, 3 major and 2 minor new faults, 2 gaps in earlier repairs and 4 faults in section 7.6. These were corrected too and **not** checked again. Codex has not seen it, and every call to it needs the owner's yes.
- **Not verified here:** everything marked UNKNOWN, all numbers marked [policy], which scanner v5 uses, and every behavior that needs the owner's computer.
- **Nothing was run** for this text except reading and a check that all 59 cases have a decision.

### 7.8 Example tests for functions

Written on 2026-12-30 after M1-01 was measured and the owner chose example tests for functions. The wording of the architecture was approved with the merge of pull request 75. New: E14, X10 to X12. Changed: user stories 10, 11 and 16, section 4.1, the Runner, E1 to E4, E6 to E9, E12, E13, T1, T4 to T6, T8, T9, C1, C2, V6, D8, L1, and sections 5.3 to 5.5, 7.1 and 7.3. **Unknown:** everything marked X10 to X12. Each needs a check with planted faults in the ticket named in 7.1. No example test has run in Atlas yet.
