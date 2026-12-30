# A missing function or a broken build

Answers X1 and X2 of the [milestone 1 specification](superpowers/specs/2026-12-30-milestone-1-one-real-change.md), ticket #15. Measured in the cloud on 2026-12-30. The scripts are throwaway code and no part of Atlas. They lie in the project files under `experiments/missing-interface`, with the full output in `RESULTS.md`.

Every "yes" below means: no wrong answer among the cases tried. It is not a proof. An independent reviewer refuted the first version of the rules and, in a second round, parts of the second. The repairs after the second round passed their own cases and were not reviewed again.

## Answers

| Question | Python | TypeScript | Rust |
| --- | --- | --- | --- |
| **X1** A missing interface told from a broken build | Yes, with two looks | Yes, with two looks | Yes, with two looks. Not for a function in a crate without a library |
| **X1** A failed assertion told from any other error | Only partly: see below | Only partly | Only partly |
| **X2** Documentation tests told from each other when lines move | | | Yes, by their text. A few stay unidentified |

An error message alone never answers X1. A rule that trusts "not found" was wrong in 28 of 46 Python cases, 27 of 42 in TypeScript and 14 of 42 in Rust.

## X1, missing interface

**First look, on the original.** Load everything around the name without the name. If that fails, the build is broken. Then ask for the name alone, without calling it.

| Language | How | Needed because |
| --- | --- | --- |
| Python | Import the module in its own process, then look the name up without running it | An `ImportError` about the name also comes from a broken module |
| TypeScript | Import the module as a namespace, and run the type check on all it loads | Vitest runs a module whose own imports do not exist. Loading alone is not enough |
| Rust | Build **and run** an empty test target first, then one that names the item. Accept only an error in the probe at that name | Inside the crate the compiler reports the missing name and stops before it reports type errors. Link errors and failing constants appear only in a full build |

The answer has three values: not there, broken, or unclear. Unclear covers a swallowed import error, a feature or platform that is off, names made at run time, a private item, a method that a trait may bring, a wrong import root. Unclear stays Unverified.

This look alone is not complete. It cannot be, because Python and CommonJS create names while running. One case that it gets wrong is kept in the script.

**Second look, on the candidate.** The name must lead to a definition that stands in lines which the measured change added. A repaired build makes an old definition visible, and this look refuses it. It was tested with the first look replaced by "the call failed before": 25 cases, 0 wrong, against 14 wrong without it. Python gives the place at run time, TypeScript through its type checker, stable Rust through the compiler's note "defined here".

| Measured | Python | TypeScript | Rust |
| --- | --- | --- | --- |
| First look: cases, wrongly "not there", missed | 46, 0, 0 | 42, 0, 0 | 42, 0, 2 |
| Real projects: existing names recognised | 323 of 323 (more-itertools, click) | 4 of 4 (ms) | 9 of 9 (semver, itertools) |
| Real projects: invented names "not there", others unclear | 93 of 105 | 6 of 6 | 11 of 12 |
| Same questions after one planted fault: wrongly "not there" | 0 of 105 | 0 of 6 | 0 of 6 |

**What two passes do not show.** An old function that was moved, renamed, wrapped or touched and then exported looks new. The entry point is new then, the behavior may not be.

**Not measured:** a function that exists and gets a new parameter, path aliases, workspaces, projects with a native build step, and whether the first look also works inside the sandbox.

## X1, failed assertion

The rule needs the error itself and not the report. Pytest's JUnit file calls every crash in a test a `failure`. It is an assertion only if its type is one, if it was raised in test code and not in the program or a dependency, and if it is not a statement about a caught error. Python needs a small pytest plugin, TypeScript a reporter for each runner, Rust one process for each test and a look at the source at the reported place.

| Measured | Python (pytest, unittest) | TypeScript (Vitest, Jest, node:test) | Rust (libtest) |
| --- | --- | --- | --- |
| Cases, wrongly "assertion", missed | 29, 0, 0 | 72, 0, 3 | 41, 0, 3 |

**The limit.** A test can catch a crash and then compare: `with pytest.raises(Exception) as e: missing()` followed by `assert "empty" in str(e.value)`, or a check that a child process ended with 0. Its last error really is an assertion. No rule over the last error can see the crash. So the claim that can be kept is **"the failure was raised by an assertion in test code"**, and not "the cause is the approved fault". For work that only adds tests, the other two demands of T6 still hold: the test passes without the fault, and the only difference is the approved fault. The message of the failure belongs in the report.

## X2, documentation tests

Cargo prints file, item and line. When lines move, 196 of 211 names of itertools changed although no test did. A test replaced by an empty one on the same line keeps its name.

**Identity that holds:** file, item, the text of the block with its fence line and the crate's `#![doc(test(...))]` settings, and a count among equal blocks. The printed line is used only to find the block in the same tree. This works on stable Rust.

| Measured | semver | anyhow | itertools |
| --- | --- | --- | --- |
| Tests, identified | 4, 4 | 26, 24 | 211, 210 |
| Lost after moving lines, by text | 0 | 0 | 0 |
| Lost after moving lines, by printed name | 2 | 15 | 196 |
| Text differs from rustdoc's own list | 0 | 0 | 0 |

[Rustdoc's own list](https://doc.rust-lang.org/stable/rustdoc/unstable-features.html) needs an unstable option and served only as a check here. Ten kinds of change gave the expected result. Fourteen weakenings in editions 2021 and 2024 were all seen or left unidentified.

**Not identified, so without a result:** text from a macro, from `#[doc = ...]`, or from an included file, except `#![doc = include_str!(...)]` in edition 2024, and comments that go on in another form. A test that calls a macro of the crate can also change without its text. The suite must run through the approved command, because `doctest = false` hides these tests from `cargo test` and not from `cargo test --doc`.

## What this changes in the specification

Proposed, not approved:

1. **E5:** new behavior needs both looks. "Everything around it loads" means what the entry point loads, with the type check in TypeScript. If either look is unclear, the criterion is Unverified and the approval or report says why.
2. **T6 and section 5.4:** the claim for "only tests" says "raised by an assertion in test code", and the report shows the message.
3. **T5:** documentation tests are identified by text. If one is not identified, the suite is missing.

## Repeat

```text
TS_DEPS=<folder with node_modules> experiments/missing-interface/run.sh <folder with the clones>
```

About three minutes on four cores. Expected: `RESULT holds` nine times and exit code 0. Each script also runs a naive rule as a planted fault and fails if that rule is never wrong. `run.sh` names the npm packages.

Python 3.13.18, pytest 9.1.1, Node 22.24.0, TypeScript 6.0.3, Vitest 5.1.2, Jest 30.5.2, Rust 1.100.1. Clones: more-itertools `a49d0c5`, click `fb0a8e1`, ms `4ff48ce`, semver `9e60e4c`, anyhow `cc48547`, itertools `9ba45b8`.

**Skills** from github.com/mattpocock/skills at `558baad`: `prototype` was followed, except that scripts replace its page with buttons, because the question is a measurement. `research` was read. Its background agent was skipped, the few documents were read directly.
