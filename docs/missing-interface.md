# A missing function or a broken build

Answers X1 and X2 of the [milestone 1 specification](superpowers/specs/2026-12-30-milestone-1-one-real-change.md), ticket #15. Measured in the cloud on 2026-12-30. The scripts are throwaway code and no part of Atlas. They lie in the project files under `experiments/missing-interface`, with the full output in `RESULTS.md`.

Every "yes" below means: no wrong answer among the cases tried. It is not a proof.

**What the reviews taught.** Three independent reviewers refuted the first five versions. The holes had two causes. A rule trusted a visible sign, such as an error message or an added line, and claimed more than the sign covers. And a rule tried to understand the old text, and took what its reader misread for harmless. So the sixth version does not try to understand the old text. It only asks whether the word is there. This refuses more correct work, and the cost is measured below. A reviewer then found smaller holes in the sixth version too. They are repaired or named below, the reviewer's cases are in the scripts, and **these last repairs were not reviewed again**.

## Answers

| Question | Python | TypeScript | Rust |
| --- | --- | --- | --- |
| **X1** A missing interface told from a broken build | Yes, with two looks | Yes, with two looks | Yes, with two looks. Not for a function in a crate without a library |
| **X1** A failed assertion told from any other error | Only partly: see below | Only partly | Only partly |
| **X2** Documentation tests told from each other when lines move | | | Yes, by their text |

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

**Second look, on the candidate.** The change added the line of the definition, the definition can be read there, and its name is a new word: the original spells it nowhere in the file that holds the definition, nor in the file that the entry point names, comments and strings included. For a method it is enough that the type in which the definition stands has a new word as its name. An old definition that was repaired, switched on or touched spells its name and is refused, whatever its form. Files that the build command writes do not count. 67 cases, 0 wrong, with the second look alone and with both looks. "It failed before and works now" was wrong in 43 of them. Python gives the place at run time, TypeScript through its type checker, stable Rust through the compiler's note "defined here".

| Measured | Python | TypeScript | Rust |
| --- | --- | --- | --- |
| First look: cases, wrongly "not there", missed | 46, 0, 0 | 42, 0, 0 | 42, 0, 2 |
| Real projects: existing names recognised | 323 of 323 (more-itertools, click) | 4 of 4 (ms) | 9 of 9 (semver, itertools) |
| Real projects: invented names "not there", others unclear | 93 of 105 | 6 of 6 | 11 of 12 |
| Same questions after one planted fault: wrongly "not there" | 0 of 105 | 0 of 6 | 0 of 6 |

**Two passes show that the entry point is new, and not that the behavior is.** An old function that was moved to another file or renamed, a new constant that points to it, and a name that the old program put together from pieces while running all pass. These cases stay in the script as known limits.

**Correct work can be refused.** Any use of the word in the old file is enough, such as a method of another class, a local variable or a comment. 8 of the 67 cases show it. The cost in real work was counted between releases of more-itertools, click, Flask and httpx, in Python only and for the new word alone:

| New in a release | Count | Refused, because the old file already spells the word |
| --- | --- | --- |
| Function | 106 | 8 (8%) |
| Method of an existing class | 70 | 27 (39%) |
| Parameter of an existing function | 139 | 87 (63%) |

Some of these refusals are right, because the name was an attribute before. How many was not counted. For new parameters the cost is high. A way out that keeps the rule sound: the approval shows where the original already spells the word, and the person says whether it is the same thing. That is not part of the specification.

A function made by `functools.partial` has no place that Python can name, and a new method on a Rust type that implements any trait is unclear for the first look.

**A new parameter on an existing function.** 29 cases on the original, 0 wrong, against 14 for "any type or compile error".

| Language | What the original does | Rule |
| --- | --- | --- |
| TypeScript | Ignores the argument and answers | No first look needed. The value is an observation and decides |
| Python | Raises a `TypeError` before the body starts. The same error can come from inside | Ask the signature, without a call. A wrapper that disagrees with its function is unclear |
| Rust | Does not compile | The empty target and the bare name build, and only the call in the probe is refused |

In Python and Rust the second look reads the parameters of the candidate's definition, for a class those of `__init__`. The call must be impossible without a parameter whose name is a new word. In a call by position the name is never used, so an old parameter that was renamed while it was switched on passes. This is a known limit. 29 cases on the candidate, 0 wrong, against 16. Refused although correct in 5 of them: a parameter name that another class already uses, a wider type and a relaxed bound in Rust, and a new field of a dataclass.

**Not measured:** commands and web addresses, a new field in the type of an existing Rust parameter, path aliases, workspaces, projects with a native build step, and whether the first look also works inside the sandbox.

## X1, failed assertion

The rule needs the error itself and not the report. Pytest's JUnit file calls every crash in a test a `failure`. It is an assertion only if its type is one, if it was raised in test code and not in the program or a dependency, and if it is not a statement about a caught error. Python needs a small pytest plugin, TypeScript a reporter for each runner, Rust one process for each test, a look at the source at the reported place, and the backtrace. `#[track_caller]` moves the printed place from the program into the test, but not the first frame of the backtrace outside the toolchain. A frame without a place makes the answer unclear, so a project that builds its tests without debug information gets none.

| Measured | Python (pytest, unittest) | TypeScript (Vitest, Jest, node:test) | Rust (libtest) |
| --- | --- | --- | --- |
| Cases, wrongly "assertion", missed | 29, 0, 0 | 72, 0, 3 | 47, 0, 4 |

**The limit.** A test can catch a crash and then compare: `with pytest.raises(Exception) as e: missing()` followed by `assert "empty" in str(e.value)`, or a check that a child process ended with 0. Its last error really is an assertion. No rule over the last error can see the crash. In JavaScript a program can also remove its own functions from the trace of an error (`stackStartFn`, `Error.captureStackTrace`), and then its assertion looks like one of the test in Vitest and node:test. New Rust documentation tests are not measured here. For the others the claim is **"the failure was raised by an assertion in test code, and not in program code"**. That the fault causes it follows from something else: the same test passes without the fault, and the fault is the only difference.

## X2, documentation tests

Cargo prints file, item and line. When lines move, 196 of 211 names of itertools changed although no test did. A test replaced by an empty one on the same line keeps its name.

**Identity that holds:** file, item, the exact text of the block with its fence line and the attributes between its lines, every attribute of the package that contains both `doc` and `test`, whole, with the item on which it stands, Cargo's configuration files, and a count among equal blocks. The printed line is used only to find the block in the same tree. This works on stable Rust.

| Measured | semver | anyhow | itertools |
| --- | --- | --- | --- |
| Tests, identified | 4, 4 | 26, 24 | 211, 211 |
| Lost after moving lines, by text | 0 | 0 | 0 |
| Lost after moving lines, by printed name | 2 | 15 | 196 |
| Text differs from rustdoc's own list | 0 | 0 | 0 |

[Rustdoc's own list](https://doc.rust-lang.org/stable/rustdoc/unstable-features.html) needs an unstable option and served only as a check here. Ten kinds of change gave the expected result. Twenty-five weakenings in editions 2021 and 2024 were all seen or left unidentified.

**Not identified, so without a result:** a block that mentions `cfg`, because a feature or a build script can switch its assertion off, text from a macro, a test that begins inside `#[doc = ...]`, text from an included file, except `#![doc = include_str!(...)]` in edition 2024, and comments that go on in another form. One such test makes the whole suite missing. anyhow has two blocks with `cfg`, so its suite would be missing. semver and itertools have no such test. A pass means that rustdoc reported success: blocks marked `no_run` or `compile_fail` are not executed. What a block takes from outside its text can also change: a macro, another file, an environment variable that a build script sets. The suite must run through the approved command, because `doctest = false` hides these tests from `cargo test` and not from `cargo test --doc`.

## What this changes in the specification

E5 (missing interface), T6 (only tests) and T5 (documentation tests), with their lines in 5.4 and 7.1. The texts stand there.

## Repeat

```text
TS_DEPS=<folder with node_modules> experiments/missing-interface/run.sh <folder with the clones>
```

About five minutes on four cores. `cost.py` counts the refusals between releases. Expected: `RESULT holds` ten times and exit code 0. Each script also runs a naive rule as a planted fault and fails if that rule is never wrong. `run.sh` names the npm packages.

Python 3.13.18, pytest 9.1.1, Node 22.24.0, TypeScript 6.0.3, Vitest 5.1.2, Jest 30.5.2, Rust 1.100.1. Clones: more-itertools `a49d0c5`, click `fb0a8e1`, ms `4ff48ce`, semver `9e60e4c`, anyhow `cc48547`, itertools `9ba45b8`.

**Skills** from github.com/mattpocock/skills at `558baad`: `prototype` was followed, except that scripts replace its page with buttons, because the question is a measurement. `research` was read. Its background agent was skipped, the few documents were read directly.
