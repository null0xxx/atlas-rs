# What a test program reports, and what a comparison keeps apart

Answers X10 and X12 of the [milestone 1 specification](superpowers/specs/2026-12-30-milestone-1-one-real-change.md), ticket #81 (M1-53). Measured in the cloud on 2026-12-30. The scripts are throwaway code and no part of Atlas. They lie in [tools/test_programs](../tools/test_programs), so another session can repeat everything from a clone.

Every "yes" below means: no wrong answer among the cases tried. It is not a proof.

## Answers

| Question | Python | TypeScript | Rust |
| --- | --- | --- | --- |
| Can one test run alone, by file and name? | Yes: pytest, `unittest` | Yes: Vitest, Jest, `node:test` | Yes: `cargo test` |
| Can passed, failed and no result of decision E5 be told apart? | Yes, with a small listener inside the program | Same. For Jest its own JSON was enough | Yes, from the text, if its counts agree with its lines |
| Can repeating a failed test be switched off? | No, not always. It is seen instead | No, not always. It is seen instead | `cargo test` does not repeat |
| **X10** Is there a strict comparison at every depth? | Not among the usual ones. A fixed function is | Same. A fixed function is, in all three programs | Yes: both values bound to a written type, then their `Debug` texts compared. Not for a type that writes its own `Debug`, and equal `HashMap`s can be refused, because their order is random |
| **X10** Can Rust recognize it in a text? | Only if the whole text has a fixed shape | Same | Same |
| **X12** Can a private function, or one in a crate without a library, have an example test? | | | Yes, if Atlas itself adds the test to the end of the program file. It checks the function only as a test build has it |

## One test alone

`<...>` is filled in. In the patterns every special character of the name is escaped.

| Program | Command | Repeating |
| --- | --- | --- |
| pytest | `python -m pytest -p listen_pytest <file>::<name>` | `--reruns 0` if `pytest-rerunfailures` is installed. A mark in the text still wins. Do not unload the plugin: settings that name `--reruns` then stop the run |
| `unittest` | `python listen_unittest.py <module>.<Class>.<name>` | Has none |
| Vitest | `vitest run --retry=0 --reporter=<listener> -t '^<name>$' <file>` | An option in the text still wins. In version 5 the group and the name are joined by ` > ` |
| Jest | `jest --ci --reporters=<listener> --testNamePattern '^<name>$' --runTestsByPath <file>` | No option. `jest.retryTimes` can stand in the text or in a set-up file |
| `node:test` | `node --test <isolation> --test-name-pattern='^<name>$' --test-reporter=<listener> --test-reporter-destination=stdout <file>` | None used |
| `cargo test` | `cargo test --test <file> -- --exact <name> --format=pretty --color=never` | None |

For `node:test`, use `--experimental-test-isolation=none` for `<isolation>` on Node 22.24.0 and `--test-isolation=none` on Node 24.19.0.

Jest and Vitest must know that they run unattended (`--ci`, `CI=1`). Otherwise a comparison with a stored value that does not exist writes the value and passes. `--format=pretty` is needed because a project can switch the report to dots.

**Vitest searches for the file name inside every path**, so `src/x.test.ts` runs too when `x.test.ts` is asked for. Settings can add files in pytest as well. Every report must therefore name the file, and a result from another file makes the run unclear. Atlas should give the example test a file name that no other path contains.

## How the three words look

A listener is a small file that the program loads and that writes each result down at once. This is what the listeners see when nothing is special:

| Program | Passed | Failed | No result |
| --- | --- | --- | --- |
| pytest | `setup`, `call` and `teardown` of the test all `passed` | One of the three `failed` | No report with this name. For a broken file a failed collection |
| `unittest` | `addSuccess` for the test | `addFailure`, `addError`, or a failed `addSubTest` for it | Nothing for it. A broken file is an error of an invented test `_FailedTest` |
| Vitest | State `passed`, repeats 0, no error on its groups, its file or the run | State `failed`, or `passed` with repeats | No test with this name. A broken file is an error of the file |
| Jest | Status `passed`, `invocations` 1 | Status `failed`, or `passed` with more invocations | No test with this name. `testExecError` for the file |
| `node:test` | `test:pass` for the test and all its parts | `test:fail` for it or a part | No event with this name. A broken file is a failure named like the file |
| `cargo test` | `running 1 test`, `test <name> ... ok`, `1 passed; 0 failed` | `... FAILED`, `0 passed; 1 failed` | `running 0 tests`, no summary after an abort, or a failed build |

In every program a run is passed only if the exit status is also 0 and nothing outside the test failed.

203 cases were planted, each with the answer that E5 demands, fixed by hand. E5 wants the test to run alone, so a run in which another file took part is unclear. The listeners were right in all of them. Exit status alone, the planted fault, said "passed" wrongly in 65.

| Program | Cases | Listener wrong | Exit status wrongly passed | The program's own report wrongly passed |
| --- | --- | --- | --- | --- |
| pytest | 52 | 0 | 12 | 3 (JUnit) |
| `unittest` | 27 | 0 | 6 | 0 (text) |
| Vitest | 35 | 0 | 13 | 5 (JSON) |
| Jest | 29 | 0 | 11 | 0 (JSON) |
| `node:test` | 33 | 0 | 15 | 2 (JUnit) |
| `cargo test` | 27 | 0 | 8 | It has only its text |

The cases that decide the profile:

| Program | What happens | What it reports |
| --- | --- | --- |
| pytest | Whole file skips itself | The file is skipped, the test is not named. Unclear, not "no result" |
| pytest | Expected to fail and passes | Its JUnit file says passed. The listener sees the mark |
| pytest | The package `flaky` repeats a test | The first failure is reported nowhere. Only a second setup of the same test shows it. Unclear |
| pytest | The settings lie in another folder | Names in the report are relative to that folder. The listener writes the whole path |
| pytest, `unittest` | The test replaces `open()` or clears the environment | A listener that opens its file for each result loses the result. It must open the file once, before any test |
| pytest | Runs in worker processes | Only the main process may write the report. A test that ends its process is then failed, without workers it has no result. Both sides must run the same way (measured by a reviewer, not in the scripts) |
| `unittest` | `setUpClass` or `setUpModule` fails | Only the class or module is named. No result for the test |
| `unittest` | Unexpected success | A state of its own. Unclear |
| `unittest` | A name that cannot be loaded | An error of an invented test. Compare the whole name with its module |
| Vitest | `beforeAll` throws | The test is skipped, the group has an error. Unclear |
| Vitest | The test passed after a `retry` | Passed in JSON. The listener sees the number of repeats. Failed |
| Vitest | Settings ignore errors outside tests (`dangerouslyIgnoreUnhandledErrors`) | Exit status 0 and a clean JSON. The listener still gets them |
| Vitest | Settings filter such errors (`onUnhandledError`) | Nobody gets them. The listener sees only that a filter exists. Unclear, so such a project has no example test in Vitest |
| Vitest | `repeats` in the text | Passed in JSON. The listener sees it. Unclear |
| Vitest | The pattern fits nothing | Exit status 0. Every other test of the file is called skipped. No result |
| Jest | Skipped, or left out by the pattern | Both are called pending. Compare the name |
| Jest | `testFailureExitCode: 0` | Exit status 0 over a failed test |
| `node:test` | `after` of a group fails | Exit status 0. The failure stands on the group |
| `node:test` | A whole group is skipped and one of its tests is asked for | Nothing. The file passes and the test is not named. By E5 that is no result, so it can refuse the original although the text was only skipped there. Vitest and Jest say that it is skipped |
| `node:test` | A test inside another test is asked for | It cannot be started alone. Exit status 0 and no result. An example test must stand at the top or in a group |
| `node:test` | A group has the name of the test | It is reported like a passed test. Only its type tells |
| `node:test` | The process ends itself with 0 | The file is called passed, the test is not named. No result |
| `cargo test` | Name does not exist, or the test is not compiled | Exit status 0, `running 0 tests` |
| `cargo test` | A program started by the test writes without an end of line | The result line is torn and cannot be read. The summary still counts it. **Lines and counts must agree, otherwise the run is unclear.** Without this rule a passed or failed test looks like "no result", which refuses the original |

**For Atlas.** The language profile holds one listener for each program except Cargo. All of them write to a file, not to a pipe, and open it before any test runs. A state that a listener does not know is unclear. The rule in `judge` of `programs.py` follows the definitions of E5. It covers one run, not the table for two runs on each side.

**Not measured:** `cargo nextest`, Mocha, Bun and other programs, other versions than those below, projects with several packages, programs inside the sandbox. A program without a profile has no example test, and the approval says so.

## X10, which comparisons are strict

Pairs of different values, bare and inside lists, maps, keys and deeper. A way is strict if it accepted none, and usable if it also accepted equal values that were built separately.

| Language | Way | Pairs | Wrongly accepted | Examples |
| --- | --- | --- | --- | --- |
| Python | `assert a == b`, `assertEqual` | 126 | 79 | `[True]` for `[1]`, 5 for 5.0, -0.0 for 0.0 |
| Python | Type compared at the top, then `==` | 126 | 67 | `[True]` for `[1]` |
| Python | `pytest.approx` | 126 | 63 | Also 0.3 for 0.1 + 0.2 |
| Python | `repr` of both | 126 | 6 | Text and a subclass of text. Refuses equal maps in another order |
| Python | **Fixed function `same`** | 126 | **0** | Compares the type at every depth. Refuses types that it does not know |
| Node | `assert.deepEqual` | 185 | 93 | `[true]` for `[1]`, -0 for 0 |
| Node, Vitest, Jest | `assert.deepStrictEqual` of `node:assert` | 185 | 30 | What an object hides: private fields, promises, `URLSearchParams`, properties that are not enumerable, a getter in place of a value |
| Vitest | `toEqual`, `toStrictEqual` | 185 | 54, 32 | `toStrictEqual`: also a missing property for `undefined` inside a Map or Set, and an object that calls itself a matcher |
| Jest | `toEqual`, `toStrictEqual` | 185 | 72, 38 | Also errors with another cause |
| Vitest, Jest | `toStrictEqual`, if the project adds its own rule of equality in a set-up file | 185 | 185 | Everything |
| Node, Vitest, Jest | **Fixed function `same`** | 185 | **0** | Only plain values, lists and plain objects. Refuses everything else, also equal bytes |
| Rust | `assert_eq!` | 43 | 17 | -0.0 for 0.0, `String` for `&str`, a type whose own equality is always true |
| Rust | **Both bound to a written type, `Debug` texts compared** | 43 | **3** | One kind only: a type whose own `Debug` hides the value |

The two fixed functions are [same.py.txt](../tools/test_programs/same.py.txt) and [same.js.txt](../tools/test_programs/same.js.txt). Their price is a poorer message, because the program no longer shows the difference. The Python one ignores the sign of "not a number" and can mistake maps in which more than one key is "not a number".

`assert.deepStrictEqual` has a second fault in Jest: it refuses equal lists and objects that Node itself created, such as `structuredClone([1])`. A right candidate would be blocked. The fixed function accepts them.

`toBe`, `Object.is`, `assert.strictEqual` of `node:assert` and `is` accepted no wrong pair, but refuse equal lists and maps. They serve only for single values.

JavaScript has one number for 5 and 5.0. In Rust the compiler keeps most types apart by itself.

## X10, recognizing it in a text

Two designs were compared. **Searching for the word** called 51 of 52 deceptive texts strict: the name in a comment, `or True` behind it, inside `try`, in a function that nobody calls, a changed `same`, an `assert` from the project.

**A fixed shape** called none of them strict. [strict.rs](../tools/test_programs/strict.rs) reads the module, the function, the arguments, the wanted value and for Rust the type. The last ones may only consist of literals. Then it writes the whole text again and compares every byte. So it recognizes only what it could have written itself. It also refuses a literal that the language changes before comparing, such as 9007199254740993 or `'\d'` in JavaScript, `(1)` in Python, which is no tuple, a wanted floating point number with more than 15 digits (6 for `f32`), or one key twice. 104 texts of this shape ran in the six real programs: all 50 near values were refused, all 54 equal ones passed. A third design, reading the syntax tree, was not built: it has to list every way to spoil a comparison, while the fixed shape lists only what is allowed.

**What it costs.** Every other text keeps the sentence of E3, also a really strict one such as `toBe('a')` (5 of 5). Maps in Rust, sets, long floating point numbers, own classes and asynchronous functions are outside the shape. It does not protect from a project that changes `node:assert`, Python's built-in functions or the test program itself.

**For Atlas.** The scout names the parts and Rust writes the text. Then most texts can have the shape. If the scout or the person writes freely, the sentence stands and the approval names the loose words that it saw.

## X12, private functions in Rust

| Design | 14 shapes of a project |
| --- | --- |
| **The test is added to the end of the program file** as a module of its own | 13 of 14: right function passed, wrong one failed, missing one gave no result. Not for a private function in a module that is written inside the file, which the end of the file cannot see |
| Own test file with `include!` of the program file | 9 of 14. Also not if the file names `crate::`, starts with attributes or documentation, or is without `std` |
| Own test file with `#[path] mod` | 0 of 14. The function stays private |

The shapes include a crate without a library, a program beside a library, nested private modules, a crate for procedural macros and one that forbids unused things. In semver and itertools four private functions gave the three right answers. A real crate without a library was not tried.

**Who adds the module matters.** 22 things that a coder could do were planted, among them a test that is not compiled and a changed frozen test. In 20 of them the function stays wrong. Six of these are right only in a test build and stand in their own column.

| Way | Wrongly Ready, 14 cases | Wrongly Ready, 6 cases right only in a test build |
| --- | --- | --- |
| Module in the coder's folder, exit status alone (planted fault) | 10 | 6 |
| Module in the coder's folder, must stand there letter by letter | 4: the module is switched off or its file is no longer used, and a weak one takes its name | 6 |
| **Atlas adds the module to its own copies, under a random name that the coder never sees** | **0** | **6** |
| Same, with plain `assert_eq!` | 1: a macro of the same name in the program file replaces it | 6 |
| Same, but under a name that the coder knows | 3: a weak module of that name runs in its place | 6 |

**The known hole: the test build.** Such a test sees the code as `cargo test` builds it. If the function is right there and wrong in the ordinary build, by `cfg(test)`, `cfg!(test)` or a method in a test module, the example passes over a wrong function. Every ordinary unit test in Rust has the same hole, and a test file of its own does not have it for `cfg(test)`. Features that only the dependencies for tests switch on affect both kinds. Reviewers measured these two sentences, they are not in the scripts. Two versions of a rule that searched the text for such places were refuted by reviewers, each time with a new spelling. So there is no rule. The approval and the report have to say it. Running the module in the ordinary build was not tried.

So the module names `std::assert_eq!`, `std::format!` and also `std::vec!` in the values, because a `macro_rules!` macro in the program file replaces the short names. It allows its own `extern crate std` and is run as `<module>::<random name>::test_new` with `--lib` or `--bin <name>`. Only that target is checked: if a library and a program both use the file, the function can behave differently in the other one (measured by a reviewer, not in the scripts). The original gets it before the coder starts, the candidate after the coder has finished, under the same name. The coder reads the text of the test but not this name. The name is hidden from the coder, not from code that runs during the build or the test. A procedural macro, a build script or a test harness of the project can still change the module or forge its result, as decision V6 says for every check. Reviewers did this on purpose, it is not in the scripts. If the file is switched off, or the function moves to another file and no import of it is left, there is no result and the criterion is unverified. If the file still imports a function of that name, the imported one is checked, even if the program uses another. E4 says so for every example test: which function is reached is shown only as far as the text shows it.

**What it means for E14.** For a private function the text is not in a file of its own and not in the coder's starting state. It joins the program file in Atlas's copies and in the sealed result. This is an exception to E14. The specification lists it in 7.2 for the owner.

## What is still unknown

- Whether the listeners and the six commands behave the same inside the sandbox. This must run on the owner's computer.
- X11, how a handed over example test behaves in real projects. It belongs to #82, #48 and #50.
- How many accepted texts will have the fixed shape.
- How often real Rust projects have code that differs in a test build.
- `strict.rs` does not know the shape of the module for private functions yet, so the sentence of E3 stands there.

## Additional counterexamples after the original measurement

The counts above describe the original scripts. Run `python3 -B tools/test_programs/test_boundaries.py` separately. Its nine checks cover the following cases.

- A named Node test containing U+2028 and U+2029 must still yield a single JSON event for that name. Splitting on Unicode line boundaries broke the record.
- Node 22.24.0 rejected the stable isolation flag with a bad option error in the cloud review. The command probes the installed version with each flag and `--version`, preferring the stable spelling. Only the selected spelling reaches the test. A forwarding wrapper rejects the stable flag, then requires the experimental flag for a real named Node test. This checks selection and event delivery without emulating the Node 22 runtime.
- A second executed test, including a non-strict xfail, in the same file invalidates isolation. With pytest 9.2.0, adding `addopts = test_x.py::test_other` selected both tests despite the explicit target. The exit status was zero and the revised listener decision was unclear.
- A subclass named Array can have private fields. Its prototype fails the array test even though its constructor name matches. Ordinary arrays from another realm still compare equal. A class named Object with a null parent no longer qualifies by constructor name alone.
- A JavaScript import called undefined, NaN or Infinity can shadow a literal. The recognizer declines that form.
- A Rust import can introduce both a function and a type alias called `i32`. A compiled example passed with two `u8` values despite the written `i32`. The recognizer refuses imports named like a supported type.
- A missing result or unrelated build error does not demonstrate rejection of a nearby value. The four incompatible Rust type pairs require a diagnostic at the generated assignment.
- A failed report command must fail the run even with eight positive markers in an unrelated older file.

A further review found three gaps. A pytest call can mutate state and then skip. With that extra call, the target passed and pytest exited zero, but the revised listener returned unclear. Any additional pytest test phase invalidates isolation. The JS comparison now rejects proxies before reading descriptors, using Node's built-in util.types.isProxy via process.getBuiltinModule. This needs a Node runtime providing that API. The Rust comparison script now checks JSON diagnostics at the generated expression, including macro expansions, and distinguishes assertion panics from unexpected exits. Supported equal values must pass. The unordered map remains outside the fixed shape. A planted linker failure stops the script.

The original scripts failed to reject the extra test, disguised objects, shadowed literals and stale totals. The additional outcome check separates missing results from failures. These focused checks do not establish that the complete matrix passes after the changes.

## Partial repeat on 2026-12-31

With Node 24.19.0 the default child process reported only a file wrapper even for a named passing test. Each generated file already runs in a fresh Node process. Disabling Node's inner process isolation for that one file restored the named results. This flag does not replace the Atlas sandbox. The original Node 22 measurement used the default isolation.

In sequential runs the listeners matched all 87 expected outcomes. Exit status alone falsely passed 6 of 27 unittest cases, 8 of 27 Cargo cases and 15 of 33 Node cases. The recognizer checks covered 14 pytest, 14 unittest, 12 Cargo and 20 Node examples. The Python and Rust comparison scripts and the synthetic private Rust experiment passed. The Rust comparison still depends on excluding custom Debug implementations.

This repeat did not cover the full pytest plugin set, Jest, Vitest, the external Rust projects or the Atlas sandbox. The original 203 cases above remain historical evidence.

## Repeat

```text
NODE_DEPS=<folder with node_modules> PYTHON=<python with the packages> tools/test_programs/run.sh <folder for reports> [folder with clones of semver and itertools]
```

The eight reports now run in sequence. The earlier timing was measured with concurrent jobs. The script names the packages and their versions. Expected: `RESULT holds` eight times and exit code 0. Each script also runs a naive rule as a planted fault and fails if that rule is never wrong.

Python 3.13.18, pytest 9.2.0, Node 22.24.0, Vitest 5.1.2, Jest 30.5.2, Rust 1.100.1. Clones: semver `9e60e4c`, itertools `9ba45b8`.

**Skills** from github.com/mattpocock/skills at `558baad`: `prototype` was followed, except that scripts replace its page with buttons, because the question is a measurement, and the scripts stay in the repository, because the next session sees nothing else. `research` was read. Its background agent was skipped, the programs themselves were the source.
