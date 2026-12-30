# One probe format (M1-01, question X5)

**State on 2026-12-30: the cloud half is done and the answer is not a full yes.** Five versions were built and all five were refuted, the last one by a fourth fresh reviewer. No sixth is built. On 2026-12-30 the owner chose way A of section 6: commands and addresses are observed directly, functions are checked by an approved test. The new wording of the architecture stands in section 9 of its [decisions](superpowers/specs/2026-12-30-atlas-rs-architecture-v2-decisions.md) and is not part of this document. The ticket stays open.

| Question | Answer |
| --- | --- |
| Can one format carry the values of E3 to Rust? | **Yes.** The last two reviewers could not merge two different supported values, except in one contrived case (extra properties on a `Uint8Array`) |
| Commands | **Yes**, in all three languages. The program is started as the project ships it. The last two reviewers found no false acceptance |
| Web addresses | **Only partly.** Values arrive safely, but the reader written for this experiment accepted a chunked answer with wrong lengths as a shorter value. An established HTTP library should do the reading. That is **unknown**, not tried |
| Functions | **No**, in all three languages. The probe accepted values that another ordinary caller of the same function does not get |

By the rule in the specification, a combination that fails has no direct probe, and its criteria end as Unverified.

**Why functions fail.** Each version made the probe a better imitation of "an ordinary caller". There is no single ordinary caller. The same function gives different results to different legitimate callers, **measured** with version 5:

| Case | One caller | Another caller | The probe |
| --- | --- | --- | --- |
| TypeScript, work started while the module loads is not awaited | `price()` at the top level of a program with a normal import: 0 | The same call a little later: 5 | 5 |
| Python, a task that nobody awaits | `await load_all([1,2])` inside a program: `[]` | `asyncio.run(load_all([1,2]))`: `[1,2]` | `[1,2]` |
| Rust, a dependency with an extra feature for tests, project of edition 2018 | The project's program: 5 | A crate that depends on the project: 0 | 0 |

A repair for each is known and small. Five rounds show that this does not end: each found a new way in which the call differs. A command has no such question, because the program itself is what the person uses.

Marks: **measured** means run here, **projected** follows from it, **unknown** was not tried. Sections 1 to 5 describe version 5 as it was built and refuted.

## 1. The format

Every value is a pair of a kind and a string, or a kind and its children. No JSON number occurs, because JSON numbers are where values get lost.

A pair is not always one type of the language: `Some(5)` and `5` in Rust, `Buffer` and `Uint8Array`, and `{}` with and without a prototype are reported alike.

| Kind | Content |
| --- | --- |
| `nothing`, `undefined` | None, null, `()` and Rust's `None`. JavaScript's `undefined` is a kind of its own |
| `bool` | `true` or `false` |
| `int` | Hexadecimal, any size. Python refuses decimal text above 4,300 digits by default |
| `f64`, `f32` | The bits. All NaN are one value, 0.0 and -0.0 are two |
| `dec` | Only from web answers: a number with a point or exponent, as an exact decimal |
| `text`, `bytes` | Hexadecimal. Text is UTF-8 |
| `list`, `map` | Children, down to 40 levels. The order of a map does not count, a double key makes it unsupported |
| `error` | For each error that an example names: yes, no or unresolved. Type and text are only shown |
| `other` | Name of the type. Never equal to anything, and never guessed |

A function probe writes to a file of its own that must not exist before: one line for the place where the function is defined and one for the result, which is returned or raised, at once or after waiting. **One place in the runner accepts an observation:** the report is whole, the place is a file of the project, and the program ended by itself with 0. Anything else is no observation, also a right value followed by a crash.

## 2. The two principles

**The probe is an ordinary caller of the project.** This is the principle that could not be kept for functions. It passes nothing to the project that a plain program would not pass, and it was meant to read the result at the moment a caller has it. One check for each language calls the same function from a plain program and from the probe and compares the two. **Identity is asked, not described.** The example names a definition, and the language itself answers whether the error is exactly that one.

| | Ordinary caller | Identity of an error |
| --- | --- | --- |
| Python | Its own modules are unloaded and its arguments removed before the project is imported. The arguments must fit the function, also behind a decorator | `type(e) is X`, with X looked up in the named module |
| TypeScript | Arguments removed, normal import, CommonJS functions called on their module. The result is read before anything else is awaited, because a forgotten `await` in the project may still change it | The prototype of `e` is that of the named export |
| Rust | A separate crate that depends on the project by path and starts without arguments. It takes the project's lock file and lies in a folder of the project copy, so Cargo applies the project's `.cargo/config.toml`. A target of the project itself would switch on its test features | A pattern such as `shop::Pay::Timeout { .. }`, checked by the compiler |

An example may add fields to the error, such as `code` for Node's ENOENT, because Node uses one class for all of them. This is measured for Python and TypeScript and not built for Rust. In Python the printed text of an error is asked under a name of its own, because a field `message` may hold something else.

## 3. Measured

Python 3.13.18, Node 22.24.0, Rust 1.100.1. Each cell gives the number of different expected values, and every observation matched. Each unsupported or unreadable value counts as one of its own: 14, 14 and 7 in the column for functions, so 66, 70 and 66 supported ones.

| | Function | Command | Web address | Sent as argument and back |
| --- | ---: | ---: | ---: | ---: |
| Python | 80 | 42 | 98 | 65 |
| TypeScript | 84 | 41 | 83 | 69 |
| Rust | 73 | 42 | 86 | 52 |

Beside the values, 83 yes-or-no questions hold, for example that a function of a dependency does not count and that two error classes with one name stay two. The reader of reports and web answers handled 20 prepared inputs as expected, broken and correct ones, in each of the three runs. Of 60 planted faults each was noticed, either because different values looked the same or because one question turned to no. For most of them the run shows the wrong observation that the fault produced. The results are the same in plain processes and in Bubblewrap 0.9.0 without network, in the cloud.

**What a pass shows:** for these values, versions and small projects nothing is lost on the way to Rust. **What it does not show:** that no other value is lost, that the call is the one the person means (it is not, see above), how real frameworks, workspaces or projects with installed dependencies behave, or anything about the owner's sandbox.

**Consequences for the runner, measured:**

| Finding | Consequence |
| --- | --- |
| Node writes to a pipe without waiting. A program that prints 3 MB and calls `process.exit()` delivers 64 KiB | Output goes to files. Node documents that files are written synchronously |
| Bubblewrap turns "killed by signal 11" into exit code 139, the same as a program that exits with 139 | A small helper of Atlas runs inside the sandbox and records how the program ended |
| The sandbox has its own network, so nothing outside reaches a server in it | The same helper asks the address. It checks that the port is free, that the server is still alive afterwards, and that the answer is complete |
| An answer with neither length nor chunks looks complete when it breaks off | No observation. Python's `http.server` answers like this unless the project sets a length |
| `serde_json` with its default features reads 12345678901234567890123 and ...124 as the same number, and keeps the last of two equal keys | Web answers need a reader without loss |
| A target inside a Rust project is built with its development features, and a function answered 5 where the shipped program answers 0 | The separate crate of section 2 |
| Without the project's lock file Cargo chose version 1.0.1 of a dependency instead of 1.0.0, and a function answered 5 instead of 0 | The lock file is copied. A check compares the versions, but nothing refuses a build with others |
| Work that is not awaited changed a returned list from `[]` to `[1,2,3]` while the probe did something else | The probe reads the result first |

## 4. What refuted the earlier versions

Reviewers were Claude agents. No other model has looked at this.

| Version | Refuted by | Kind of fault |
| --- | --- | --- |
| 1 | First reviewer | Errors compared by a description, half an answer accepted, numbers inside lists in an example read wrongly |
| 2 | Same reviewer | The Python reporter hid project modules, Rust errors still named by their text |
| 3 | A second, fresh reviewer | A call with wrong arguments counted as the error `TypeError`, Rust variants mixed up, Rust built with test features, arguments of the reporter visible to the project |

| 4 | A third, fresh reviewer | The TypeScript result was read too late, Rust still saw the arguments of the reporter and other versions of its dependencies, a wrong call behind a Python decorator counted as `TypeError` |
| 5 | A fourth, fresh reviewer | The three cases at the top, repeated by the author. Also: chunked web answers with wrong lengths, wrong number of arguments for Rust, a wrong call behind a decorator without `functools.wraps`. Two safeguards had no check |

Versions 1 to 3 repaired each case by itself. The common cause was that the probe ran the project under conditions of its own and compared names made of text. Version 4 replaced both by the principles of section 2, but did not apply the first one everywhere. Version 5 did so for the cases that were known and compared the probe with a plain program. All its own checks passed, and it was refuted by cases that were not among them.

**Known limits:**

- A server that crashes more than 100 ms after its last answer counts as alive, and so does one whose worker process crashes while the main process restarts it.
- A program that never ends, for example because a module starts a server or timer when it is imported, gives no observation.
- A command that never started can end with the same code as the example expects, for example 1 after a syntax error.
- An error class that is not at the top level of its module or not exported cannot be named, and neither can a class of a Node dependency, the classes that Node uses inside for some of its errors, and what is inside `Box<dyn Error>` or `anyhow::Error`. The criterion stays Unverified.
- Headers other than the kind of content are not part of a web result.
- A number in an example must be exactly the float or the shortest text that stands for it. 0.1 is accepted, 9007199254740993 for TypeScript and 0.1000000000000000055 are refused.
- An example is read as the usual types of its language. A Rust function that returns `f32` or `Vec<u8>` needs an example that is read for its declared type, which is not built.
- A Python decorator that itself adds arguments, but names the inner function with `functools.wraps`, is refused although the call would work.
- The build profile is Cargo's default. An overflow is a panic there and wraps in a release build. Settings in the project's `Cargo.toml` for profiles or replaced packages are not taken over (**projected**: they can be copied).
- Code of the project that forges a report on purpose is not stopped. The architecture does not promise this.

## 5. Loading TypeScript

Measured in the cloud with `loaders.sh` of the prototype, one file for each style, TypeScript 7.1.2 and tsx 4.23.18. The runs of section 3 use Node alone.

| Style | Node alone | Node with `--experimental-transform-types` | tsx | Output of tsc |
| --- | --- | --- | --- | --- |
| Plain types | Yes | Yes | Yes | Yes |
| `enum`, constructor properties | No | Yes | Yes | Yes |
| Import without ending | No | No | Yes | No |
| Import with `.js` | No | No | Yes | Yes |
| `paths` in tsconfig | No | No | Yes | No |
| Decorators, `.tsx` | No | No | Yes | Yes |

**[policy, proposed]** Use tsx if the project has it installed, otherwise Node alone, otherwise the project's own build output, otherwise Unverified. Atlas installs nothing into the project. Jest and Vitest as loaders are **unknown**.

## 6. What else can do the job

The same cases were run through each language's own test program: `node --test`, `unittest` and `cargo test`. **Measured:**

| | Direct function probe, version 5 | Approved example as a test of the project |
| --- | --- | --- |
| Who decides how the function is called | Atlas, by imitation | The text that the person approved, in the project's own test build |
| TypeScript, work not awaited | Accepts 5 | At the top level of the test file it sees 0, inside the test 5. The text decides |
| Python, task not awaited | Accepts `[1,2]` | With `await` it fails as it should, with `asyncio.run` it passes. The text decides |
| Rust, build | Can differ from the shipped program | **Differs too:** a test passed with 5 where the shipped program answers 0, because tests turn on the features for tests |
| Tuples, dataclasses, structs, `Map` | Unsupported, so Unverified | Work, if the type can be compared or matched |
| 5 and 5.0, `True` and 1, 0.0 and -0.0 | Kept apart | Python accepts `[True]` as `[1]` and 5 as 5.0. Rust accepts -0.0 as 0.0. Node's strict comparison keeps them apart |
| Wrong number of arguments in Rust | Accepted | Does not compile |

So a test is not safer in every respect. **It is honest about what it shows:** "this approved text passes in the project's test build", and not "the function returns this value to everyone".

| Way | What it means for the promises | What stays Unverified |
| --- | --- | --- |
| **A. Commands and addresses direct, functions by an approved test** (**chosen by the owner** on 2026-12-30) | Ready stays earned, with the narrower sentence above in the report. Changes the architecture: a probe "never contains the expected result", and a test does. The result may come only from a named test that really ran, and the coder may not change it. The text must compare strictly | What no command, address or test can show, and what M1-03 leaves open for new functions. Likely the fewest, **projected** |
| **B. Commands and addresses direct, functions nothing** | No change of the architecture. Follows the specification as it stands | Every new behavior that is seen only through a function, unless the person approves a custom probe (E8). Likely many in libraries, **projected** |
| **C. No direct probe at all** | Simplest. Only existing tests and approved custom probes count | Almost every new behavior. The goal "better results" is then hardly reachable, **projected** |
| **D. Keep the direct function probe with named limits** | Weakens "no Ready is false": five rounds found false acceptances in ordinary code, and more must be expected | Tuples, structs and other values outside E3 |

**How many criteria each way leaves Unverified is unknown.** No real request was counted here. M1-02 should write for every example which of these can show it: a command, an address, an approved test, a function with values of E3, or nothing. One count then gives the number for each way, and the owner can still change the choice before anything is built on it.

**If M1-02 finds that ordinary results outside E3 are common** (tuples, dataclasses, class instances, structs), ways B and D leave most new behavior in typed Rust and object-oriented code Unverified, however good the code is. Only way A reaches it without widening E3. The approved line stays: below half, the owner decides before anything else is built.

These smaller points belong to the tickets named:

| Point | Proposal | Ticket |
| --- | --- | --- |
| E1 writes values as JSON, but E3 also has values that JSON cannot write: `undefined`, bytes, NaN and infinity, keys that are not text, `bigint` | One extra notation in the fixed forms for exactly these | M1-08 |
| `raises <error>` needs a definition and sometimes a field | `raises shop.errors.NotFound`, `raises Error with code "ENOENT"` | M1-08, M1-36, M1-38 |
| In TypeScript 5 and 5.0 are the same number, in Python and Rust they differ. A web answer has neither | The number is read for the language of a function, and without loss for an address | M1-08, M1-16, M1-36 |
| 0 and -0 differ, and `Math.round(-0.4)` gives -0 | Keep them different. The approval shows what the original answers | M1-36 |
| An example that names only an exit code other than 0 can be met by a program that did not start | It must also name some output | M1-16 |
| A result that is awaited differs from one that is returned | Show it as a change of behavior | M1-08, M1-36 |

## 7. Still to run on the owner's computer

All of it shows only that the format, the commands and the checks behave there as here. It does not repair the answer for functions.

The code is a throwaway prototype on the branch `prototype/m1-01-probe-format`. It needs Python 3.9 or later, Node 22.18 or later, Cargo and Bubblewrap. It makes no model call, downloads nothing, does not use the worker pool, and writes only to its own `target` folder and a new folder in the temporary directory. `loaders.sh` downloads packages and is not part of this.

```sh
test -d ~/Documents/Projects/atlas-rs-work/work && echo owner || echo cloud   # must print: owner
cd experiments/m1/probe-format
cargo run --release --locked                 # plain processes, about two minutes
cargo run --release --locked -- --sandbox    # the same in Bubblewrap
```

**Expected:** each run ends with `ALL THREE LANGUAGES: every check as expected` and exit code 0. The first lines name `Bubblewrap, no network` in the second run. The numbers of different values are those of section 3.

**If not:** keep the whole output and change nothing. A line with `WRONG` names the value or the question. A message such as `the helper itself failed` is a missing mount or program and says nothing about the format.

This uses its own Bubblewrap call with `/usr` and the three toolchains read-only. It is not yet the sandbox of `src/execution/worker.rs`, which holds only Python and Git, with its memory limit. Whether real projects with installed dependencies run there is question Q2 of milestone 0.

## 8. How it was done

Designs compared: this format, plain JSON (loses whole numbers above 2^53, NaN, bytes and keys that are not text), the printed form of each language such as `repr` or `Debug` (not stable, and two values can print the same), and building nothing. Section 6 compares the ways that remain.

Skills from github.com/mattpocock/skills at `558baad`: `prototype` was followed for the throwaway code. Its page to click through was not built, because the question has no steps that a person tries. `research` was used only for its rule to read primary sources. Its background agent was not started, because four short lookups were enough.

Sources: [Node, process I/O](https://github.com/nodejs/node/blob/v22.24.0/doc/api/process.md#a-note-on-process-io), [Node, TypeScript](https://github.com/nodejs/node/blob/v22.24.0/doc/api/typescript.md), [Bubblewrap 0.9.0, exit status](https://github.com/containers/bubblewrap/blob/v0.9.0/bubblewrap.c#L440-L444), [serde_json, features](https://github.com/serde-rs/json/blob/master/Cargo.toml).
