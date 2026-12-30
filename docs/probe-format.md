# One probe format (M1-01, question X5)

**State on 2026-12-30: first half done, ticket open.** The runs below passed in the cloud. The ticket closes only after the same runs pass on the owner's computer (section 6).

**Answer.** Yes, with limits. All nine combinations of Python, TypeScript and Rust with a function, a command and a web address can report to a Rust program, and one format is enough. No combination loses its direct probe. What a probe can observe differs, and three limits matter for the design:

1. **Only a function reports typed values.** A command reports bytes and how it ended. An address reports what is on the wire. If the program itself turns two values into the same text before that, no probe can see the difference.
2. **Many ordinary results are outside decision E3.** A Python tuple or dataclass, a JavaScript `Map`, `Date` or class instance, and every Rust struct, enum, tuple or `char` are reported as unsupported, so their criteria stay Unverified. How often this happens is unknown and is the question of M1-02.
3. **A Rust function is reachable only if it is public and belongs to a library target.** A private function or a program without a library needs a command or an address.

Marks: **measured** means run here, **projected** follows from it, **unknown** was not tried.

## 1. The format

Every value is a pair of a kind and a string, or a kind and its children. No JSON number occurs, because JSON numbers are where values get lost.

| Kind | Content |
| --- | --- |
| `nothing`, `undefined` | None, null, `()` and Rust's `None`. JavaScript's `undefined` is a kind of its own |
| `bool` | `true` or `false` |
| `int` | Hexadecimal, any size. Python refuses to write numbers above 4,300 digits as decimal text by default |
| `f64`, `f32` | The bits. All NaN are one value, 0.0 and -0.0 are two |
| `text`, `bytes` | Hexadecimal. Text is UTF-8 |
| `list`, `map` | Children. The order of a map does not count, a double key makes it unsupported |
| `error` | Name, and the message. Only the name is compared, the message is shown |
| `other` | Name of the type. Never equal to anything, and never guessed |

A function probe writes to a file of its own, not to standard output, which the project uses too. It writes which definition was reached, and then exactly one result: returned or raised, at once or after waiting. The result counts only if the process then ends with 0.

The comparison is in Rust. An adapter only names what it sees, by exact type and not by "is a kind of".

## 2. Measured

Python 3.13.18, Node 22.24.0, Rust 1.100.1. Each cell gives the different values that were tried. All were reported as expected, equal ones as equal.

| | Function | Command | Web address |
| --- | ---: | ---: | ---: |
| Python | 80 | 42 | 95 |
| TypeScript | 84 | 41 | 79 |
| Rust | 73 | 42 | 83 |

Values that Rust sends as arguments also came back unchanged: 65, 69 and 52. Planted faults, 40 in all, were each noticed because two different values looked the same or a wrong answer was accepted. The runs gave the same results in plain processes and in Bubblewrap 0.9.0 without network, in the cloud.

**What a pass shows:** for these values, versions and small projects the way to Rust loses nothing. **What it does not show:** that no other value is lost, that frameworks behave like the small servers used here, or anything about the owner's sandbox.

## 3. What did not work at first

| Finding (measured) | Consequence for the runner |
| --- | --- |
| Node writes to a pipe without waiting. A program that prints 3 MB and calls `process.exit()` delivers 64 KiB | Output goes to files. Node documents that files are written synchronously |
| Bubblewrap turns "killed by signal 11" into exit code 139, the same as a program that exits with 139 | A small helper of Atlas runs inside the sandbox and records how the program ended |
| The sandbox has its own network, so nothing outside reaches a server in it | The same helper asks the address. It checks that the port was free, that the server is still alive afterwards, and that the answer is complete |
| An answer with neither length nor chunks looks complete when it breaks off | No observation. Python's `http.server` answers like this by default |
| `serde_json` with its default features reads 12345678901234567890123 and ...124 as the same number, and keeps the last of two equal keys | Web answers need a reader without loss: the feature `arbitrary_precision` and a check for double keys, or a reader of our own |
| A module can answer for a name that it does not have, as with `__getattr__` in Python | The adapter looks only at names that the module itself holds |
| What the adapter itself loads can hide a project file with the same name, such as `logging.py`, and then a wrong value looks like a normal result | The Python adapter removes such modules before it loads the project, and compares the file |
| Rust has no name for an error, only its type and a free text | The name is the type. The variant is added only if Atlas finds it in the source of the enum. The prototype has this list by hand, reading it with the parser is **projected** |
| Node alone cannot load many TypeScript projects (section 4) | Use the loader that the project has installed |

An independent reviewer (a Claude agent, no other model) refuted this result twice. The first version merged errors that differ only in their `name` property, compared Rust errors by unstable text, read numbers inside lists in an example wrongly, accepted half an answer, and accepted another program on the same port. The second let the Python adapter hide project modules and still named some Rust errors by their text. These are repaired and have their own checks. **The last repairs were not reviewed a third time.**

**Known limits that remain:**

- A server that crashes more than 100 ms after its last answer counts as alive.
- Two Rust errors of a type whose variants Atlas cannot read, for example two kinds of `std::io::Error`, have the same name. The report shows the text beside it.
- Two Python classes with the same name created inside the same function have the same name.
- A Python name that a project module only imports is reported as reached in that module.
- Redirect targets and other headers of a web answer are not part of the result.
- A number with an exponent in an example takes the nearest number the language has, as the language itself does.
- Code of the project that forges a report on purpose is not stopped. The architecture does not promise this.

## 4. Loading TypeScript

Measured with one file for each style, TypeScript 7.1.2 and tsx 4.23.18.

| Style | Node alone | Node with `--experimental-transform-types` | tsx | Output of tsc |
| --- | --- | --- | --- | --- |
| Plain types | Yes | Yes | Yes | Yes |
| `enum`, constructor properties | No | Yes | Yes | Yes |
| Import without ending | No | No | Yes | No |
| Import with `.js` | No | No | Yes | Yes |
| `paths` in tsconfig | No | No | Yes | No |
| Decorators, `.tsx` | No | No | Yes | Yes |

**[policy, proposed]** Use tsx if the project has it installed, otherwise Node alone, otherwise the project's own build output, otherwise Unverified. Atlas installs nothing into the project. Jest and Vitest as loaders are **unknown**.

## 5. What the specification must still decide

These change no rule. They belong to the tickets named, and the owner sees them there.

| Point | Proposal | Ticket |
| --- | --- | --- |
| E1 writes values as JSON, but E3 also has values that JSON cannot write: `undefined`, bytes, NaN and infinity, maps with keys that are not text, whole numbers as `bigint`, an error inside a list | One extra notation in the fixed forms for exactly these. Until then such a criterion has only a proposal | M1-08 |
| In TypeScript 5 and 5.0 are the same number. In Python and Rust they differ | The number in an example is read for the language, at every depth. A number that the language cannot hold exactly is refused with a message | M1-08, M1-36 |
| 0 and -0 differ, and `Math.round(-0.4)` gives -0 | Keep them different. The approval shows what the original answers | M1-36 |
| An `f32` is compared at its own width | The text 0.1 is read as `f32` where the function returns one | M1-38 |
| An error is compared by name only | Keep. Two messages are not reliable: Rust can print a map in a different order each time | M1-08 |
| A command that never started can end with the same code as the example expects, for example 1 after a syntax error | An example that names only a code other than 0 proves nothing by itself. It must also name some output | M1-16 |
| A result that is awaited differs from one that is returned | Show it. A change from one to the other is a change of behavior | M1-08, M1-36 |
| Lists and maps deeper than 40 levels | Unsupported | M1-08 |

## 6. Still to run on the owner's computer

The code is a throwaway prototype on the branch `prototype/m1-01-probe-format`. It needs Python 3.9 or later, Node 22.18 or later, Cargo and Bubblewrap. It makes no model call, downloads nothing, does not use the worker pool, and writes only to its own `target` folder and a new folder in the temporary directory.

```sh
test -d ~/Documents/Projects/atlas-rs-work/work && echo owner || echo cloud   # must print: owner
cd experiments/m1/probe-format
cargo run --release --locked                 # plain processes, about 40 seconds
cargo run --release --locked -- --sandbox    # the same in Bubblewrap
```

**Expected:** each run ends with `ALL THREE LANGUAGES: every check as expected` and exit code 0. The first lines name `Bubblewrap, no network` in the second run. The numbers of different values are those of section 2.

**If not:** keep the whole output and change nothing. A line with `WRONG` names the value. A combination that fails gets no direct probe, and its criteria end as Unverified. A message such as `the helper itself failed` is a missing mount or program and says nothing about the format.

This uses its own Bubblewrap call with `/usr` and the three toolchains read-only. It is not yet the sandbox of `src/execution/worker.rs`, which holds only Python and Git, with its memory limit. Whether real projects with installed dependencies run there is question Q2 of milestone 0.

## 7. How it was done

Designs compared: this format, plain JSON (loses whole numbers above 2^53, NaN, bytes and keys that are not text), the printed form of each language such as `repr` or `Debug` (not stable, and two types can print the same), and building nothing (then only commands, addresses and existing tests could be evidence).

Skills from github.com/mattpocock/skills at `558baad`: `prototype` was followed for the throwaway code. Its page to click through was not built, because the question has no steps that a person tries. `research` was used only for its rule to read primary sources. Its background agent was not started, because four short lookups were enough. An independent reviewer checked the result.

Sources: [Node, process I/O](https://github.com/nodejs/node/blob/v22.24.0/doc/api/process.md#a-note-on-process-io), [Node, TypeScript](https://github.com/nodejs/node/blob/v22.24.0/doc/api/typescript.md), [Bubblewrap 0.9.0, exit status](https://github.com/containers/bubblewrap/blob/v0.9.0/bubblewrap.c#L440-L444), [serde_json, features](https://github.com/serde-rs/json/blob/master/Cargo.toml).
