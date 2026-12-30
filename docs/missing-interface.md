# A missing function or a broken build

Answers X1 and X2 of the [milestone 1 specification](superpowers/specs/2026-12-30-milestone-1-one-real-change.md), ticket #15. Measured in the cloud on 2026-12-30. The scripts are throwaway code and no part of Atlas. They lie in the project files under `experiments/missing-interface`, with the full output in `RESULTS.md`. They are not in this repository, so the numbers cannot be repeated from a clone alone. The owner of the project has the files.

Every "yes" below means: no wrong answer among the cases tried. It is not a proof.

**What the reviews taught.** Fresh independent reviewers refuted nine versions, each with a new hole. A rule trusted a visible sign, such as an error message, a trace or a word, and claimed more than the sign covers. The last version only searched for a word, and an old function inside a text that the program executes still passed. So no rule here calls something new. The owner chose that Atlas names no cause and only says what it saw. The status of that wording stands at the top of the specification.

## Answers

| Question | Python | TypeScript | Rust |
| --- | --- | --- | --- |
| **X1** Is the function absent while everything around it loads? | Can be observed | Can be observed | Can be observed, not in a crate without a library |
| **X1** Is it new, or did old code only become reachable? | No safe rule | No safe rule | No safe rule |
| **X1** Did a test fail in its own assertion, or through another error? | No safe rule | No safe rule | No safe rule |
| **X2** Is a documentation test the same after lines moved? | | | No safe rule |

An error message alone never answers the first question. A rule that trusts "not found" was wrong in 28 of 46 Python cases, 27 of 42 in TypeScript and 14 of 42 in Rust.

## X1, is the function absent

Load everything around the name without the name. If that fails, the build is broken. Then ask for the name alone, without calling it.

| Language | How | Needed because |
| --- | --- | --- |
| Python | Import the module in its own process, then look the name up without running it | An `ImportError` about the name also comes from a broken module |
| TypeScript | Import the module as a namespace, and run the type check on all it loads | Vitest runs a module whose own imports do not exist. Loading alone is not enough |
| Rust | Build **and run** an empty test target first, then one that names the item. Accept only an error in the probe at that name | Inside the crate the compiler reports the missing name and stops before it reports type errors. Link errors and failing constants appear only in a full build |

The answer has three values: absent, broken, or unclear. Unclear covers a swallowed import error, a feature or platform that is off, names made at run time, a private item, a method that a trait may bring, and a wrong import root. It is not complete, because Python and CommonJS create names while running. One case that it gets wrong is kept in the script.

| Measured | Python | TypeScript | Rust |
| --- | --- | --- | --- |
| First look: cases, wrongly "not there", missed | 46, 0, 0 | 42, 0, 0 | 42, 0, 2 |
| Real projects: existing names recognised | 323 of 323 (more-itertools, click) | 4 of 4 (ms) | 9 of 9 (semver, itertools) |
| Real projects: invented names "not there", others unclear | 93 of 105 | 6 of 6 | 11 of 12 |
| Same questions after one planted fault: wrongly "not there" | 0 of 105 | 0 of 6 | 0 of 6 |

## X1, is it new

Absent does not mean new. The old code can be hidden, broken, switched off or renamed, and the change only makes it reachable. Nine rules tried to exclude this. They read the changed lines, the old definitions, and at last only asked whether any file of the original spells the name. That last rule never wrongly said "new" in our 73 cases, and refused 11 truly new ones. It was wrong in 8 of 10 further cases that the script lists as known limits, such as a renamed function. The naive rule "it failed before and works now" was wrong in 47 of the 73 cases. Then a reviewer passed old behavior through it: `exec("mean = ...\nmedian = ...")` holds the letters `nmedian`, so a search for the word finds nothing. A method that a hidden class inherits from a built-in type passed too.

The word search also refuses much correct work. Counted between source releases of more-itertools, click, Flask and httpx, public names only, in Python files only:

| New in a release | Count | The old project already spells the name | Lines that spell it: median, highest | Of these it defines a function or method of this name somewhere |
| --- | --- | --- | --- | --- |
| Function | 96 | 11 (11%) | 6, 46 | 4 |
| Method of an existing class | 43 | 30 (70%) | 10, 412 | 22 |
| Method of a new class | 132 | 131 (99%) | 16, 419 | 123 |
| Parameter of an existing function | 114 | 92 (81%) | 19, 1381 | 13 |

Most new classes come from one Flask and one httpx release. How often old code really was moved was not counted.

**A new parameter.** TypeScript ignores the argument and answers, so the value decides. In Python the signature, and in Rust the compiler at the call, shows that the original refuses it: 0 wrong in the 20 Python and Rust cases. Whether an old form of the function already took the parameter has no safe rule.

**Not measured:** commands and web addresses, a new field in the type of an existing Rust parameter, path aliases, workspaces, projects with a native build step, and whether this works inside the sandbox.

## X1, failed assertion

Pytest's JUnit file calls every crash in a test a `failure`. The rules tried looked at the error's type and at the code that raised it. They were right in our own cases (Python 29, TypeScript 72 with 3 missed, Rust 49 with 5 missed), and reviewers then refuted each:

- **Python:** a program function `fail_ = unittest.TestCase().fail` raises an assertion that looks like the test's own.
- **TypeScript:** so does `invariant = assert.ok` in node:test and Vitest. The trace shows only the line of the test.
- **Rust:** libtest gives only text. A program macro named `assert!` that crashes looks like the test's own, and a test can catch its assertion and fail later for another reason.
- **All:** a test can catch a crash and then compare. Its last error really is an assertion.

What can be observed is less: the new test passes without the fault and fails with it, and the fault is the only difference.

## X2, documentation tests

Cargo prints file, item and line. When lines move, 186 of 211 names of itertools changed although no test did. A test replaced by an empty one on the same line keeps its name. [Rustdoc's own list](https://doc.rust-lang.org/stable/rustdoc/unstable-features.html) needs an unstable option.

The best rule compared the whole documentation of the item letter by letter. It identified 211 of 211 tests in itertools, 24 of 26 in anyhow and 4 of 4 in semver, lost none when lines moved, and saw 28 of 28 planted weakenings. Then a reviewer weakened a test unseen: rustdoc joins documentation on both sides of a line of code, and the reader looked at one side. So a project that has documentation tests stays Unverified. This concerns many Rust libraries, because `cargo test` runs them by default. How many was not counted.

## What the specification does instead

E5 names no cause. The accepted text runs twice on each side. It did not pass on the original and passes on the candidate, or the criterion is not proved. If the original gives no result for the text, for example because it cannot be built there, this counts only if an existing test passes on the original without the text. On the candidate a pass followed by a crash is a fault.

70 planted cases with pytest, Vitest, node:test and Cargo, script `way_three.py`. Whether a hidden test would accept the candidate was fixed by hand for each case.

| Measured | Result |
| --- | --- |
| Right candidates | 39, of which 26 Ready. The others: build broken on the original, a typing error in the accepted text, a run cut off, a name reported twice, an ignored or skipped test, a shared setup that hides the result |
| Wrong candidates | 31, of which 15 **falsely Ready**, all through an accepted text that is too weak |

**What this gives up.** Ready can be wrong in three ways:

1. The accepted text compares nothing, or its example does not show the error (12 cases). For the six new functions among them, a perfect rule for the cause would say Ready too.
2. The text does not pass on the original for an unrelated reason, such as a new helper, and this hides that it would have passed there otherwise (3 cases). Knowing the cause would prevent this.
3. Chance or time. A reviewer gave a function an order that changes from run to run. Code whose behavior had not changed passed in 8 of 100 tries, with two runs on each side.

How often each happens in real work was not measured.

T6 (only tests) follows the same way. T5 leaves projects with Rust documentation tests unverified. The texts stand in the specification, with their lines in 5.4 and 7.1.

## Repeat

```text
TS_DEPS=<folder with node_modules> experiments/missing-interface/run.sh <folder with the clones>
```

About six minutes on four cores. `cost_word.py` counts between releases. Expected: `RESULT holds` eleven times and exit code 0. It means that the rule held on the cases of the script. The rules for new names, assertions and documentation tests were refuted afterwards by cases that are described above and are mostly not in the scripts. The scripts whose names begin with `x1` also run a naive rule as a planted fault and fail if that rule is never wrong. `run.sh` names the npm packages.

Python 3.13.18, pytest 9.1.1, Node 22.24.0, TypeScript 6.0.3, Vitest 5.1.2, Jest 30.5.2, Rust 1.101.0. Clones: more-itertools `a49d0c5`, click `fb0a8e1`, ms `4ff48ce`, semver `9e60e4c`, anyhow `cc48547`, itertools `9ba45b8`.

**Skills** from github.com/mattpocock/skills at `558baad`: `prototype` was followed, except that scripts replace its page with buttons, because the question is a measurement. `research` was read. Its background agent was skipped, the few documents were read directly.
