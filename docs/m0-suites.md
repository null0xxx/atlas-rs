# Milestone 0 Task 3 — controls before the sandbox

**Q2 is unknown.** Run the controls from the repository root with PYTHON set to the virtual environment's Python executable. Keep its original path so Python finds the environment.

```sh
PYTHON="$ATLAS_WORK/venv/bin/python" python3 -IB experiments/m0/test_toolchains.py
```

The command runs only generated code in fresh temporary directories, outside Bubblewrap. The default experiment command without `--controls` exits nonzero and writes no verdict. A pass establishes that the installed tools distinguish the expected cases for these fixtures.

| Runner | Correct | Planted wrong multiplier | Empty | Correct again |
| --- | --- | --- | --- | --- |
| pytest 9.2.0 | test_double | test_double failed | exit 5, no cases | test_double |
| TypeScript 6.0.3 and Node 24.19.0 | test_double | test_double failed | exit 0, file wrapper | test_double |
| Rust 1.100.1 with Cargo offline | test_double | test_double failed | exit 0, zero tests | test_double |

The wrong function triples 3 instead of doubling it. Each runner must name the failing test and report the planted assertion. A compiler error or a missing test name cannot count as that failure. The readers require the measured assertion diagnostics for 9 versus 6. A real pytest RuntimeError echoed the marker in a source line and fooled the original reader. The revised reader rejects that traceback. Separate negative checks cover an inconsistent pytest count, a skipped or renamed test and missing Rust output.

The generated TypeScript control checks for Node 24 before compilation. The independent cloud review reported that Node 22.24.0 omitted the expected file name even with the experimental flag. A simulated Node 22 version must stop before invoking tsc. This restriction belongs to this JUnit experiment only.

Direct execution of a TypeScript file failed with an unknown extension. The control compiles the function with tsc and tests its JavaScript output with Node's built-in assertions. A fresh process runs each file with Node's inner isolation off. A second TypeScript control uses a forwarding wrapper that rejects the stable isolation option and requires the experimental spelling. This tests flag selection, not Node 22 itself. Node reported one passing case named check.mjs when the generated file contained no tests. That name is known to be a wrapper only in this fixture. Counting all green cases would wrongly count one test. These readers are specific to the generated files. Applying this rule to arbitrary project tests could silently discard a real test with that name.

Python uses pytest.approx and Rust uses the cached serde_json 1.0.157. The TypeScript control lacks the planned external package. No other project was read. The sandbox, read-only dependency mounts, network and home checks, real projects in all three languages and the memory-limited run remain outstanding. Nothing here demonstrates isolation or permits advancing the milestone gate.
