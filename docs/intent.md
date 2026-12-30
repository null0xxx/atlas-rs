# Atlas RS 0.16 • From a natural-language request to a verified change

## Three paths

1. **ask** recognizes predefined Georgian and English phrases for two known bugs in the legacy Atlas. You can request both in a single task. The criteria and tests come from fixtures/hosts/joint.task.json. The code must exactly match the original functions. Any unrecognized part stops the entire request.
2. **ask with examples** also works on other projects. The first line describes the fix and begins with `Fix`, `Correct`, or a supported Georgian equivalent. Then provide one example per line in the form module.function(JSON arguments) -> expected JSON. This lets Rust determine the function's original text itself and create unittest tests.
3. **draft** takes free text from stdin and, from a separate file, JSON examples proposed by a host or a person. The author of a claim can specify the function, arguments, and result. The core validates the format, limits, and code. A person checks the meaning of the sentences and whether all conditions are covered.

In a host, use the [Skill updated for 0.16](native.md). Ask it to propose examples from natural-language text. It can also prepare a preliminary plan if it has access to files and the CLI. Automatic approval is not among the Skill's responsibilities. Before changing an old Skill, run native remove with the same binary you used to install it.

## Hands-on trial

The Linux requirements are listed in the [installation instructions](native.md). With the prebuilt package, set KERNEL="$(realpath ./atlas-kernel)". To build from source, use the first two commands below. ATLAS_V5 is the d66321e checkout of the legacy Atlas.

```bash
cargo build --release --locked --bin atlas-kernel
KERNEL="$(realpath "${CARGO_TARGET_DIR:-target}/release/atlas-kernel")"
export ATLAS_RECOVERY_OWNER="$(id -un)"
umask 077
WORK=$(mktemp -d)
echo "$WORK"
CLI="$(command -v claude)"
printf '%s' 'Reject duplicate Jest summaries and fix false positives in runcheck.green' |
  "$KERNEL" ask claude "$ATLAS_V5" "$WORK/session" "$CLI" >"$WORK/preview.json"
cat "$WORK/preview.json"
```

Review the request, regions, original code, tests, CLI path, model, permissions, planned calls, and token reserve. If necessary, prepare the request again with a new directory. Approval may result in code being sent to an external provider and in subscription charges. The cost of the host's own session used to obtain the plan is a separate expense. After receiving the plan, if you agree with it, insert the approval value.

```bash
APPROVAL='replace-with-reviewed-digest'
"$KERNEL" approve "$WORK/session" "$APPROVAL" 2
```

In this example, the planned pause after two calls has exit code 3. When continuing, specify the number of additional calls to allow. To run everything in one pass, use 8 in the first approve command.

```bash
"$KERNEL" continue "$WORK/session" "$APPROVAL" 6 >"$WORK/result.json"
"$KERNEL" status "$WORK/session/state"
```

Read the result of a completed session with `"$KERNEL" result "$WORK/session/state"`. Check result.phase, result.edits, result.checks, and result.findings. Ready means a candidate for review. The target project remains unchanged. To use the result, see [below](#apply-the-result). For long-running work, keep WORK in a permanent private directory outside the project. When upgrading, keep the old binary for unfinished work.

## Apply the result

These steps work for a finished `ask` or `draft` session that is Ready. They make no provider call. Atlas reads the project and you change it.

```bash
"$KERNEL" review "$WORK/session"
less "$WORK/session/candidate.patch"
# Run the command that review printed as "apply".
"$KERNEL" check "$WORK/session"
```

`review` rebuilds the candidate from the current project, runs the tests again and writes the patch. It also lists the findings and the regressions, which are not added to the project. It prints complete commands for `apply` and `undo`. Use them as printed: a plain `git apply` can pick another file or rewrite line endings, depending on the directory and your Git settings. It refuses if the project, Python, Git, the sandbox or the Atlas verifier changed since the run. Start a new session in that case. An earlier patch is then left in place, so do not apply it. The commands are printed only after the patch is safe from a power cut. If saving it fails, `review` ends with an error and prints none. An earlier patch then stays or is replaced by the whole new one. Run `review` again.

`check` prints one verdict. Only `Matches` has exit code 0.

| Verdict | Meaning |
| --- | --- |
| Matches | The project holds exactly the verified code |
| NotApplied | The original code is still there |
| Partial | Some files were changed and some were not |
| Differs | Something changed that is not part of the candidate |

Run `check` before you continue to edit. It does not look into directories that snapshots skip, such as `.git`, `target`, `.venv` and `node_modules`. To take the change back, run the printed `undo` command. Git does not need a repository for this. `git apply` keeps the executable bit and sets the other permissions from your umask, so check files with restricted permissions. Use the same `ATLAS_RECOVERY_OWNER` as for the run.

## Free text

```bash
printf '%s' 'When ok and new_tests_collected are both true in runcheck.green, a test_count value of true must not be counted as one test. Success requires a positive integer. Preserve support for valid records.' >"$WORK/request"
cat >"$WORK/examples.json" <<'JSON'
[
  "runcheck.green({\"ok\": true, \"new_tests_collected\": true, \"test_count\": true}) -> false",
  "runcheck.green({\"ok\": true, \"new_tests_collected\": true, \"test_count\": 1}) -> true",
  "runcheck.green({\"ok\": true, \"new_tests_collected\": true, \"test_count\": 0}) -> false"
]
JSON
"$KERNEL" draft claude "$ATLAS_V5" "$WORK/free" "$CLI" "$WORK/examples.json" 'test_runsignal*.py' <"$WORK/request"
```

This case requires six calls. Use the new hash and the "$WORK/free" directory. The CLI choices are claude, codex, agy, or opencode. Specify the corresponding authenticated binary. On this computer, the OpenCode CLI is located at ~/.opencode/bin/opencode. Each session uses only one host. For hosts other than Claude, the core records the model identity as the requested one.

## Limits and evidence

- The profile covers bug fixes in simple Python functions. It requires scripts/MODULE.py and tests/. One top-level function with a single-line signature is allowed per module. Line-based selection does not perform full AST analysis. Check the function boundaries shown in advance. The maximums are 6 modules, 12 examples, and 2,048 bytes per request.
- JSON positional arguments and a corresponding result are required. The test also compares the type of every value, including those inside lists and maps, so `[1]` does not pass for `[true]` and `1.0` does not pass for `1`. Arguments and results reach the test as written, so large numbers, fractions and the order of names in a map are kept. Arbitrary Python expressions are not accepted as arguments. The generated tests must first fail against the core with an assertion failure. An import error or an already passing test is not sufficient.
- The usual pattern is test*.py. The legacy Atlas examples can use test_runsignal*.py. This is a selected set containing 85 existing tests. It does not include every test in the repository.
- The preliminary plan does not call the provider. It contains project code. Protect access to it. The hash reveals changes but cannot rule out a local attacker or a recreated working directory. Do not delete the checkpoint. The CLI binary's hash does not cover all of its dependencies.
- The [live report](intent-results.json) reflects three Claude Sonnet 5.6 runs. The first two were performed with an intermediate binary. Claude's Skill prepared the free-text examples, and after they were reviewed, the final binary's draft and approve were run separately. An additional 23,323 tokens, including cache, were recorded for composing the examples.
- `python3 -I tools/check_intent.py "$KERNEL" "$ATLAS_V5"` recreates all three plans, checks the zero budget, and replays the saved responses without new model calls. In the first two cases, the tree hash also matches. The project in the third live trial had a local Skill added, and the full tree of a clean copy differs.
