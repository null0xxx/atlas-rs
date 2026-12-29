# Atlas RS 0.19 verification study

## Acceptance criteria

Use the actual legacy runcheck and Rust verify interfaces against the same trusted Atlas v5 sources, suite patterns and candidate edits. Require stable results on the repeated suites, reject incomplete runs and count only distinct active successes. Exercise Rust orchestration separately with recorded replies. Preserve the original Atlas checkout. Measure both CLI wall times and report limitations. No live coding quality or billing comparison is in scope.

## Protocol

The [paired harness](../tools/check_paired.py) checks the exact v5 revision and uses a disposable copy. It hashes file contents before and after each verification. The legacy verifier runs from the original clean checkout, so candidate edits in the copy cannot change the verifier. Only use the legacy shell profile with a trusted fixture. Both sides get the same Python unittest discovery pattern, a 256 MiB nominal memory limit and an 85 second deadline. Rust runs in its isolated profile, with Bash explicitly enabled for the activation suite. The two execution environments differ. The result measures the cost of each complete CLI invocation, including isolation and startup.

We alternate which engine runs first across three repetitions per existing suite. The candidate and control cases each run once per engine. The expected suite counts come from the previous release. Recorded coder replacements are applied to unique Python definitions located independently through the standard library AST. Regression tests for Jest and green come from the reviewed joint task. The tail probe checks two nonpositive bounds and one normal slice. A successful comparison on this corpus does not establish general equivalence.

## Reproduction

Run the commands from the crate root on a Linux host with [execution prerequisites](execution.md). Supply clean pinned checkouts of Atlas v5 and AIWorkHub. Avoid concurrent verifier runs because the local supervisor serializes resource ownership.

```bash
cargo build --release --locked --bin atlas-kernel --example agent_trial
BIN="${CARGO_TARGET_DIR:-target}/release"
python3 -I tools/check_counts.py "$BIN/atlas-kernel"
python3 -I tools/check_paired.py "$BIN/atlas-kernel" "$ATLAS_V5" 3
python3 -I tools/check_intent.py "$BIN/atlas-kernel" "$ATLAS_V5"
python3 -I tools/check_execution.py "$BIN/atlas-kernel" "$ATLAS_V5" "$AIWORKHUB"
python3 -I tools/check_hardening.py "$BIN/examples/agent_trial" "$ATLAS_V5"
python3 -I tools/check_native.py "$BIN/atlas-kernel" "$ATLAS_V5"
python3 -I tools/check_release.py "$BIN/atlas-kernel" "$ATLAS_V5"
```

## Verification results

[Raw observations](validation-results.json) include the reference revision, measured kernel digest, individual wall times and verdicts. There are 31 invocations per engine across 21 cases. The five existing suites account for 273 tests per repetition. Counts overlap with other checks in this report.

| Suite | Tests | Legacy median ms | Rust median ms |
| --- | ---: | ---: | ---: |
| plandag | 52 | 151.5 | 151.2 |
| resume | 38 | 194.6 | 159.3 |
| verdict | 37 | 199.1 | 157.3 |
| activation_contract | 61 | 7991.7 | 3438.0 |
| runsignal | 85 | 258.6 | 248.7 |

The host also ran Cargo checks during part of the comparison. Three samples per suite on one machine are descriptive. The activation suite deserves separate profiling before changing isolation policy. Bash access remains opt-in.

| Candidate | Original | Partial repair | Complete repair |
| --- | --- | --- | --- |
| Jest count parsing | Failed | — | 11 passed |
| Green verdict | Failed | Failed with only the green edit | 5 passed with both edits |
| Output tail bounds | Failed | — | 3 passed |

Both verifiers agreed on all seven snapshots. The green regression includes a cross-module case that exercises Jest parsing. The partial repair passed four of five checks. The full candidate had to fix both functions. The engines evaluated identical edits supplied by the harness.

| Control | Legacy CLI | Rust CLI |
| --- | --- | --- |
| Empty discovery | Rejected | NoTests |
| Only skipped tests | Accepted | NoTests |
| Only expected failures | Accepted | NoTests |
| One pass plus one skipped test | Accepted, reported 2 | 1 active |
| One pass plus two skipped subtests under another parent | Accepted, reported 2 | 1 active |
| Duplicate ID | Accepted | Unconfirmed |
| Stop before failing test | Accepted | Unconfirmed |
| Import error | Rejected | Unconfirmed |
| Assertion failure printing OK | Rejected | TestFailure |

Legacy acceptance means a successful runcheck CLI exit. Downstream Atlas policies may impose additional requirements. The nine controls were selected to expose specific failure modes. Four disagreements do not estimate a production error rate.

## What changed since 0.18

[Supplementary observations](validation-extra.json) include the same nine controls run against the saved v0.18 binary and the Rust-only replay and resource checks. The previous adapter accepted duplicate tests and an early stop. It also rejected a valid mixed run when several subtests skipped under one parent. The new adapter snapshots IDs before a suite can discard them and distinguishes skip events from skipped parents. Rust checks the resulting manifest against the runner summary. Confirmed empty discovery on Python versions returning code 5 now yields NoTests. The [focused checks](../tools/check_counts.py) also exercise silent omission, inconsistent callbacks and exit without evidence.

Enumeration costs memory proportional to the number of distinct IDs, capped at 65,536. The adapter requires stable test IDs and repeatable enumeration. A skipped class fixture can prevent individual tests from starting, which conservatively leaves the run unconfirmed. No evidence here establishes that discovery selected every relevant test or that code executing in the reporter's interpreter is trustworthy.

## Rust orchestration and recovery

The [intent replay](../tools/check_intent.py) compiled requests, exercised approval and pause handling with no dispatch, then drove weave-host using recorded replies. The multi-edit, tail and natural-language candidates reached Ready with 101, 89 and 88 active tests. None was applied. The natural-language fixture uses a machine-specific skill in the original recording, so its candidate tree hash is recorded without requiring equality to the original live tree.

Offline adapter checks covered Claude, Codex, OpenCode and AGY separately. The execution tests included AIWorkHub's nine token-budget tests, resource exhaustion, cleanup after supervisor termination and concurrent ownership refusal. Recovery checks covered substituted tests, context drift, timeout, partial responses and rebuilding the worker. An incomplete reply left the charge uncertain. Claude reviewed the design and challenged the completeness criterion separately. The paired experiment and replays made no live provider calls.

## Standards

Review against 797b7ff found that a custom TestCase could start one object, report success on another and get credit for the first. The isolated reproducer returned OK. The adapter now requires the same object for success and stop, with two CLI regressions. The milestone handoff and verification record have been updated. Reviewers also flagged possible duplication between the focused tests and paired controls. These remain independent so the focused test can run without a legacy checkout.

## Spec

A stable legacy verdict alone could conceal a reduced suite or a failed startup. The paired harness now checks the expected legacy pass count and child exit, and requires the full regression count and failure summary on red snapshots. Control differences remain observable.

Standards had one evidence defect, one pending handoff and one possible duplication. The most consequential finding was incorrect callback attribution. Spec had one gap in legacy completion checks.
