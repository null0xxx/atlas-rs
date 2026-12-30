# Census of Atlas v5

Ticket S1. Nobody may discover after the replacement that something v5 did is missing. The [inventory](../fixtures/atlas-v5.tsv) lists the 757 entries of [Atlas 5.1.1](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032). The [places](../fixtures/atlas-v5-places.tsv) give each one a row of the [capability table](superpowers/specs/2026-12-30-atlas-rs-architecture-v2-notes.md#1-where-each-capability-of-v5-goes), or say that it is internal or dropped, with a reason.

- **V1 to V42** are the rows of the capability table in their order.
- **V43 to V50** are rows that the census added, **W1 to W21** details that a row must keep. The owner accepted all of them on 2026-12-30.
- **internal** means that v5 needs it to be built, tested, released or explained, and that no person or host using v5 would miss it. A test of a capability has the row of that capability.
- **dropped** means that it is not carried over, for the reason beside it.

```sh
python3 -I tools/census.py        # prints: without a place: 0
python3 -IB tools/test_census.py
```

A pass shows that every entry has a place and that every named row exists. It does not show that a row is worded well enough. Sections 2 and 3 are the answer to that question, and they come from reading.

**How it was read.** The scripts that a run uses, the skills, roles, hooks and installers of v5 were read as source. Dated plans, recorded runs and developer tests were sorted by their opening text and by what they import. Marks: **M** measured by running code of v5 in the cloud, **R** read in the source. No model, no host program and no installer was run, so everything that v5 only asks of a model in its skill text is read and not observed. Such points are marked **asked**: no program of v5 notices when the model skips them. Paths are paths of v5.

## 1. What the checks of v5 really do

### Nine test formats

`scripts/runsignal.py` reads what the test program printed. It returns the number of passes and whether the run counts. Each format was fed one healthy and one faulty output, and all 18 came out as described (M).

| Format | A pass needs | Also a failure, beyond failed tests |
| --- | --- | --- |
| pytest | The last `=== … ===` line, or the `-q` line with its time | errors, `no tests ran`, a failure in any earlier summary |
| unittest | `Ran N tests in` and `OK` | `FAILED` without numbers |
| go test | JSON events with a test name, else `--- PASS:`, else `ok package` | a package that does not build |
| cargo test | The sum of all `test result:` lines | `could not compile`, `error[…]`, `test failed` |
| jest | The `Tests:` line | a failed test suite whose tests never ran |
| vitest | The `Tests` line without a colon | a failed test file |
| mocha | `N passing` | |
| rspec | `N examples, M failures` | errors outside of examples |
| phpunit | `OK (N tests` | `FAILURES!` |

- Green needs exit code 0, no time limit reached, at least one pass and no failure in any format (`runcheck.py`, function `green`).
- Several test programs in one command are added up. One printed and recognized failure makes all red. A second program that dies before its summary is **not seen** if its exit code is hidden (M). Two runs of the same program are safe only for pytest, unittest, go, cargo and mocha. For jest, vitest, rspec and phpunit a second, red run is **not seen** if its exit code is hidden, for example by `|| true` (M).
- A command that also contains a program v5 cannot read, such as `./gradlew test`, counts as not recognized as a whole, so its failure cannot hide (M). This holds only for a fixed list (Gradle, Maven, .NET, Ant, Bazel, sbt) and for commands of the form `<word> test`. Others beside a known program are **ignored**: `pytest; node --test || true` and `pytest; tox || true` count as pytest alone, and `make test; npm test || true` looks only at the `Makefile` (M).
- Not recognized by v5: Gradle, Maven, .NET, Deno, Bun, `node --test`, Swift, Playwright, `cargo nextest`, and also `yarn test`, `pnpm test`, `npm t`, `make check`, `python manage.py test` (M).
- `make test` and `npm test` are followed one level into `Makefile` and `package.json`. `npm run test:unit` and `make test-unit` are wrongly read as the plain `test` (M). Commands are looked for in the order make, npm, pytest, cargo, go, rspec (`runcheck.py:96`), but a missing command is still asked for, or stops a run without a person.
- Lines are cut at 8,192 characters and output at 2,000,000, keeping the end, so that hostile output cannot stall the reader.
- **Weak points of v5.** It counts and does not name tests. Skipped tests are not mentioned: `1 passed, 5 skipped` is green for pytest, and unittest and rspec are green even if every test was skipped, while phpunit with skipped tests is never green (M). For go, a package with `[no tests to run]` counts as a pass (M). One line of the form `3 passed in 12s` from any program is enough for pytest, which v5 itself notes as open (R).
- **JUnit XML** exists only in the combined check of weave (`suiterun.py:164`), for pytest or for a command with `{junit}`. An ordinary run never uses it (R).

### The eleven single checks

| Check | What it looks at | Result | When it cannot run |
| --- | --- | --- | --- |
| `runcheck` | The test command on the changed project, with network, with memory and time limits | Blocks unless green | Unrecognized output blocks. If the memory limit cannot start, the tests run without it |
| `lint` (`quality.py:408`) | Source changed and no test changed. Debug words such as TODO | Medium | See below: the debug words never arrive. Every Rust change with tests, `.test.ts` and `*.spec.js` are wrongly reported as without a test (M) |
| `pathcheck` | Paths in backticks anywhere in the change must exist, or be in the digest, or share their file name with an existing file | Critical | Reads removed lines too: deleting a sentence that names a removed file blocks falsely (M) |
| `reqcoverage` | A criterion of which no word occurs in added lines. Files outside the scope | Medium, only a hint | Reads only Latin letters: a criterion in Georgian is passed over in silence (M) |
| schema (`validate.py`, `quality.py:69`) | Form of the task and of every review: fields, types, allowed values, ranges | A wrong review blocks | The digest of the scout is checked only on Codex. Elsewhere garbage is accepted (M) |
| AST (`astlens.py`) | Python only: syntax, names used and never defined | High | Undefined names are skipped where the file uses `exec`, `eval`, `globals`, `locals`, `vars` or a star import |
| | Python only: imports never used | Medium | Also reports lines with `# noqa` and re-exports in `__init__.py` (M) |
| SAST (`sast.py`) | semgrep with `p/default` on the files in scope, 120 s | ERROR is High, WARNING Medium, INFO Low | **Silently no findings** when semgrep is missing, fails or has no network. The rules are fetched from the network on every scan. It scans the whole scope, often the whole project, so an old finding in an untouched file blocks (R) |
| syntax (`syntaxlens.py`) | Ruby, PHP, Go and shell with the parsers of these languages. `package.json`, `composer.json`, their lock files, `pyproject.toml`, `Cargo.toml`, `Cargo.lock`, `poetry.lock` | High | No finding when the parser is missing. 40 files, 10 s each, 60 s together |
| `predcov` | How often each of the 11 rules of `floorsynth` fired on 11 recorded runs and 5 other cases | Never blocks. A run prints only that it was not measured | It is a measuring tool for developers. No successor is needed |
| `redgreen` | New and changed tests on the original and on the change, in isolation. **Python only** (M) | Advisory. Observed only if the original fails with an assertion, the change passes, the selected tests really ran and isolation is proved | Recorded as claimed only |
| `floorsynth` | Joins everything: missing evidence, tests not green, empty change, file outside the scope, review missing, outdated or contradicting itself, stages out of order, skipped refinement | High or Critical | Missing evidence itself blocks. Files in `dist`, `build`, `target`, `node_modules`, `venv` and similar folders are never reported as outside the scope (M) |

JavaScript and TypeScript are not checked for syntax on purpose: `node --check` refuses valid JSX (R). Findings of ruff, shellcheck and gofmt are shown and can never block. A command of the person's own linter is planned in the code but never reaches the run (R).

**The debug words are dead in v5.** `debug_tokens` and `test_glob` are not stored with the run (`run_ledger.py:81`) but are read from it (`atlasrun.py:490`). A change with a `TODO` that the task had named gave no finding (M). The rule in the coder's role text was never enforced.

### The six lenses

The lenses are the six questions a change must answer (`references/rubric.md`). A pass needs no Critical or High finding in any of them.

| Lens | Judged by the program | Judged by a model |
| --- | --- | --- |
| Correctness | `pathcheck`, scope, empty change | Correctness critic |
| Code quality | unused imports | Quality critic |
| Security | semgrep, if installed | Security critic |
| Test adequacy | source changed without a test | Correctness critic |
| Does it run | `runcheck`, AST, syntax | |
| Requirements coverage | `reqcoverage`, only a hint | Correctness critic |

### The scanner

It is [semgrep](https://semgrep.dev) with the public rule set `p/default`. v5 looks for it on the path, in `~/.local/bin` and in `/usr/local/bin`. Usage reports are switched off, but the rules are downloaded every time, so a scan without network finds nothing and says nothing (R, and M for a missing program). Its developer check pins version 1.169.0. Rule 11 and F2 of the milestone 1 specification already demand better: a missing scanner is said plainly, and rules lie on the computer.

### What SAFE-2 guarantees

`scripts/safewrap.py` puts text from outside between two fixed marks, with a sentence before it that says it is data and no instruction.

- Exactly one opening and one closing mark: a mark inside the text is defused (M). The label of the source is not defused; no way for a project to choose that label was found.
- The task, the scope and the target stay in separate fields, so the text cannot change them, and a fix of an unknown form is refused. Both belong to functions that only the skill text calls (asked).
- The graph and the skill texts go through it. For the output of the tests and the fixes it is asked. Text of a person or a model reaches a program only as a file and never as program code. The one exception is the test command, which runs through `sh -c` and is trusted on purpose (ADR-0001).
- **Not guaranteed:** that a model obeys the sentence. The architecture says the same: rule 25, and R3 of the specification.

### What ContextGraph guarantees

`scripts/contextgraph.py` builds a summary of the run from its record: parts, tool calls, errors, verdicts and the files of the run, not those of the project.

- Rebuilt from the record on each use, so a refinement does not see an old state. That it is used is asked. Two records that differ only in time give the same bytes.
- **Not guaranteed: its size.** A limit of 24,000 characters that leaves out whole entries and names their number exists (`contextgraph.py:177`), but only tests call it. The coder gets the whole graph (`contextgraph.py:356`): 400 calls of 2,000 characters gave 892,409 characters (M). A single text is cut to 2,000 characters by the hook that records it, but not when it is written in another way.
- On Codex and OpenCode it has no tool calls and no errors of the roles, because these hosts have no recording hooks. On Antigravity most errors are missing (R).
- Text from tools and errors is passed as SAFE-2 data.
- A stage whose role call left no record is marked as PARTIAL. That the final report says so is asked.
- It is a hint and never a condition. If it is missing, the run goes on.

For Atlas RS this means: facts from the record, always fresh, marked as data, never a gate. A hard size limit that names what it left out is new work and not parity.

## 2. New rows

No row of the table spoke of V43 to V50. The owner accepted them on 2026-12-30, and they stand [below the table](superpowers/specs/2026-12-30-atlas-rs-architecture-v2-notes.md#rows-added-by-the-census).

## 3. Sharper wording

Rows existed that could have been called done while a detail was lost. The details W1 to W21 were accepted on the same day and stand [there as well](superpowers/specs/2026-12-30-atlas-rs-architecture-v2-notes.md#details-that-a-row-must-keep). W8 is the one deliberate loss.

## 4. Where the table says more than v5 does

Nothing is lost here. Atlas RS promises more, and these parts are new work without a model in v5.

| Row | What v5 really does |
| --- | --- |
| V4, V14 | With a person, the coder writes **directly into the project** and Discard undoes nothing (`SKILL.md:673`, `:1423`). Only a run without a person is isolated |
| V6 | Evidence that new tests failed first exists only for Python (M) |
| V9 | The scout has no web tool (`agents/context-scout.md:4`), except that nothing takes it away on Codex. Coder and planner look things up, and a planner exists only in weave |
| V16 | A project whose tests are already red never passes in v5 |
| V20 | No handling of submodules, LFS or filters was found in v5 |
| V21 | Three at once is the limit in the text, but the memory plan never allows more than two working parts (M). Without Git the combined check ends as failed, unless only one part is left (R) |
| V34 | Rollback works only in the isolated copy, so never in a run with a person |
| V37 | JUnit XML only in weave |
| V38 | There is no removal, only `plan`, `apply` and `rollback` (`atlasctl.py:1837`) |
| V22 | Several drafts are only offered to the model in two places of the weave text (`skills/atlas-weave/SKILL.md:204`, `:288`). The risk threshold it needs is written nowhere, and no code of v5 calls `bestofn.py` (R) |
| V27, V30 | The size limit of the graph is not connected, see section 1 (M) |
| V39 | The command guard is optional on Claude Code and switched on for Antigravity (`hooks.json`). The stop guard exists only on Claude Code. Codex and OpenCode have no hooks |

V16, V20 and V42 therefore stand on no entry of the places file.

## 5. Dropped

The places file names each entry. Dropped are what only the Python program needed (`hooks/init-env.sh`), what belonged to the retired Kimi host (six probes and `references/kimi-runtime.md`), the old Antigravity adapter that is no longer installed, an early design of weave that the code does not follow, an unused script inside a skill, and settings for developing v5 or marked as inactive.

Worth reusing as tests, although internal: the planted faults in `tests/fixtures/` and in `run_weave_negative_gate.py`, and the cases of installing, upgrading and returning in `host_acceptance.py`.

## 6. Independent checks

Two Claude readers who had not written the census, one after the other. Each first gave places to a random sample from the source without seeing ours, and then tried to refute the text.

| | First reader | Second reader |
| --- | --- | --- |
| Random sample | 40 of 757 | 60 of the other 717 |
| Same main place | 31 | 47 |
| Different, census wrong or too weak | 2 | 2 |
| Different, reader wrong | 2 | 3 |
| Different, both defensible or a rule not written down | 5 | 8 |
| Entries called internal or dropped, opened one by one | | 208: 2 wrong places, 4 incomplete reasons, 2 inconsistent |
| Statements of this text | 5 wrong, 17 too broad | 81 checked: 9 wrong, 35 too broad, 37 stand |

- The first reader's errors were searched for in all entries. All 29 section files of the Antigravity package had carried the rows of their whole command. Names of functions that nothing calls were searched for in all scripts, 752 names: that found V22 and the first gap in W1.
- The second reader found no large capability missing. It found five smaller ones, now W17 to W21.
- Samples: Python `random.Random(seed).sample`. Seeds are the SHA-256 of `fixtures/atlas-v5.tsv` (`d11f16a463a8…`) and of the same file followed by `second sample` (`378d89a27272…`).
- **Not checked.** The last corrections were not read by a third reader. The most important findings were repeated by the author, the others were taken over from the reader. Entries outside both samples and outside the 208 rest on one reading and on the search. No host, model or installer was run, so what v5 asks of a model is read and never observed.
