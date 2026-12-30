# Milestone 0 (Facts) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Answer the five open questions of the architecture with experiments, and check the kernel against the foundations that already apply to it.

**Architecture:** Each question gets one standalone Python script that builds disposable inputs, runs real tools and writes a verdict with its evidence. Scripts are throwaway: no product code imports them. The kernel check is a permanent Rust test that compares the reducer with an independent model over a completely explored small state space.

**Tech Stack:** Python 3.11+ standard library, Bubblewrap 0.12.0, Git 2.55.0, Rust 2024, LENREK 0.5.0 from source.

**Spec:** [Architecture design](../specs/2026-12-30-atlas-rs-architecture-design.md), sections Foundations, Delivery after Ready, LENREK and Milestones.

## Global Constraints

- No live call, download, push or change outside this repository and disposable directories without the owner's yes. Task 5 contains the only live calls.
- Never write to the Atlas v5 checkout, the LENREK checkout, or any of the owner's other projects. Use copies. Mount installed dependencies read-only.
- Credentials never enter Git, a result file or a prompt. Results contain no absolute home path.
- Jobs that use the Atlas worker pool run one after another.
- A verdict is `yes`, `no` or `partly`. `partly` names exactly what is missing. A script that could not run its experiment exits nonzero and writes no verdict.
- Everything in the repository is in English.

## Review Focus

1. A competing Git command arrives in the middle of a merge: it must fail or be detected, never be lost. Task 2.
2. An installed dependency lives behind a symbolic link or outside the project: the sandbox must show it or name it as missing. Task 3.
3. A test process tries the network or the owner's home: both must be unreachable. Task 3.
4. The coder's shell can read the provider credential that its own CLI needs. The result must say so for each host. Task 5.
5. LENREK rejects a delivery whose tests are green because one check covers a whole suite. Task 4.

## What is already answered

Question 1, the share of the root model on Claude, needs no new run. The v5 evaluation records usage per model. The root and the scout ran on Sonnet, the coder and the critics on Opus.

| Profile, four tasks | Root and scout, tokens | Root and scout, cost | Coder and critics, tokens |
| --- | ---: | ---: | ---: |
| New contract | 95.5% | 79.2% | 4.5% |
| v4.10.0 | 95.3% | 75.0% | 4.7% |

The scout cannot be separated from the root in this record. Task 1 stores the calculation so that it can be repeated.

## Files

| File | Responsibility |
| --- | --- |
| `experiments/m0/common.py` | Verdict format, disposable directories, command helper |
| `experiments/m0/usage.py` | Question 1 |
| `experiments/m0/git_merge.py` | Question 4 |
| `experiments/m0/toolchains.py` | Question 3 |
| `experiments/m0/lenrek.py` | Question 5 |
| `experiments/m0/hosts.py`, `experiments/m0/proxy.py` | Question 2 |
| `tests/foundations.rs` | Kernel against an independent model |
| `docs/m0-results.json`, `docs/m0.md` | Verdicts and what they change |

---

### Task 1: Verdict format and the usage split

**Files:** Create `experiments/m0/common.py`, `experiments/m0/usage.py`, `experiments/m0/test_common.py`

**Interfaces:**
- Produces: `verdict(question: str, answer: str, evidence: dict, limits: list[str]) -> None` updates one entry of `docs/m0-results.json`. `run(cmd: list, **kw) -> subprocess.CompletedProcess` captures text output with a 120 second default timeout and never raises on a nonzero exit. `scratch()` is a context manager that yields a `Path` and removes it afterwards.

- [ ] **Step 1: Write the failing tests** in `test_common.py`

```python
def test_rejects_unknown_answer(self):
    with self.assertRaises(ValueError):
        verdict('usage', 'maybe', {}, [])
def test_partly_needs_a_limit(self):
    with self.assertRaises(ValueError):
        verdict('usage', 'partly', {'n': 1}, [])
def test_refuses_home_paths(self):
    with self.assertRaises(ValueError):
        verdict('usage', 'yes', {'path': str(Path.home() / 'x')}, [])
def test_keeps_other_questions(self):
    verdict('a', 'yes', {'n': 1}, []); verdict('b', 'no', {'n': 2}, [])
    self.assertEqual(set(load()), {'a', 'b'})
```

The result path is a module variable `RESULTS`, which the tests point at a temporary file. `load() -> dict` reads it.

- [ ] **Step 2: Run** `python3 -IB experiments/m0/test_common.py`. Expected: import error for `common`.
- [ ] **Step 3: Implement** the four functions in `common.py`. Write the file atomically.
- [ ] **Step 4: Run** the same command. Expected: 4 tests, OK.
- [ ] **Step 5: Write `usage.py ATLAS_V5`.** It reads `references/host-evidence/b11/482ab76/summary.json`, sums `tokens.model_usage` per profile and model over input, output, cache read and cache creation tokens and `costUSD`, and records question `root_usage`, answer `partly`, with the limit "The scout is included in the root's share".
- [ ] **Step 6: Run** it on `$ATLAS_WORK/atlas-orchestrator`. Expected: 95.5% of tokens and 79.2% of cost for the new profile.
- [ ] **Step 7: Commit** "Record the usage split of Atlas v5 on Claude".

### Task 2: Excluding other Git commands during a merge

**Files:** Create `experiments/m0/git_merge.py`

**Interfaces:**
- Consumes: `verdict`, `run`, `scratch`.
- Produces: `deliver(repo: Path, base: str, commit: str, branch: str, pause=lambda step: None) -> str`, which returns `merged` or `refused: <reason>`. `pause` is called with `locked`, `files`, `index` and `ref` after each step.

**Protocol under test.** It uses Git's own lock instead of `git merge`:

1. Create `index.lock` in the Git directory with exclusive creation. Refuse if it exists.
2. Check that `HEAD` names `branch`, that `branch` is `base`, that the status is clean, and that no path added by `commit` exists as an ignored or untracked file.
3. Copy the index to a private file and run `git read-tree -m -u <base> <commit>` on it through `GIT_INDEX_FILE`.
4. Write the private index into `index.lock`. Run `git update-ref refs/heads/<branch> <commit> <base>`. Then rename `index.lock` to `index`.
5. If the reference update fails, restore the files with `git read-tree -m -u <commit> <base>` on the private index, remove the lock and refuse.

- [ ] **Step 1: Write the cases** as functions that raise on failure:

| Case | Expected |
| --- | --- |
| Clean delivery | `merged`, tree equals the candidate, `git status --porcelain` empty, `git fsck` clean |
| Branch moved forward, moved back, or another branch at the same commit | `refused`, nothing changed |
| Local edit, untracked file or ignored file at a changed path | `refused`, its content unchanged |
| At each `pause`: `git add`, `git commit`, `git switch`, `git reset --hard`, `git merge` | Each exits nonzero, and the delivery still ends as `merged` |
| At `files`: `git update-ref refs/heads/main <other>` | `refused`, files back at the base, the other update kept |
| At `files`: `git symbolic-ref HEAD refs/heads/other` | Detected afterwards and reported |
| Process killed at each `pause` | `git status` and the remaining lock show the state. Record the exact recovery commands |
| At `files`: an ordinary program writes to a changed file | Record what happens. Git locks do not cover editors |

- [ ] **Step 2: Run** `python3 -IB experiments/m0/git_merge.py`. Expected: fails because `deliver` is missing.
- [ ] **Step 3: Implement `deliver`.**
- [ ] **Step 4: Run** again. If a case contradicts the table, keep the observed result. That is the answer.
- [ ] **Step 5: Record** question `git_exclusion`. Answer `yes` only if every Git command in the table was refused or detected without loss. Name editors as a limit in every case.
- [ ] **Step 6: Commit** "Test whether a merge can exclude other Git commands".

### Task 3: Real test suites in one offline sandbox

**Files:** Create `experiments/m0/toolchains.py`

**Interfaces:**
- Consumes: `verdict`, `run`, `scratch`.
- Produces: `sandbox(project: Path, readonly: dict[Path, str], command: list[str], env: dict[str, str]) -> CompletedProcess`. The project copy is mounted at `/work`, writable. `readonly` maps host paths to sandbox paths.

The base profile is `bwrap --unshare-all --die-with-parent --new-session --clearenv`, `/usr` read-only with the usual links, private `/proc`, `/dev` and `/tmp`, and `HOME=/tmp`.

Three small projects are written by the script, each with one function, one correct test and one installed dependency that the test uses:

| Project | Command | Dependency, already installed | Named results from |
| --- | --- | --- | --- |
| Python | `python -m pytest --junitxml` | `$ATLAS_WORK/venv` | JUnit XML |
| TypeScript | `node --test --test-reporter=junit` | One package from `MyWorld/node_modules` | JUnit XML |
| Rust | `cargo test --offline` | `serde_json` from the local Cargo registry | `test NAME ... ok` lines |

- [ ] **Step 1: Write the cases**, run for every language: the correct code passes and yields the expected test names. A wrong function fails and names the failing test. An empty suite yields no names. A second real run gives the same names.
- [ ] **Step 2: Write the shared cases:** a connection to `1.1.1.1:443` fails, the owner's home does not exist inside, writing to a dependency fails, and a missing dependency is reported by path before the command starts.
- [ ] **Step 3: Run** `python3 -IB experiments/m0/toolchains.py`. Expected: fails because `sandbox` is missing.
- [ ] **Step 4: Implement `sandbox`.** Add only the mounts that a failing case demands, and list each added mount in the evidence.
- [ ] **Step 5: Run the largest real suite at hand:** a copy of this repository with `cargo test --locked --offline --test laws`. Record time and peak memory from a `systemd-run --user --scope` with `MemoryMax=8G`.
- [ ] **Step 6: Record** question `offline_toolchains` with the mounts needed for each language. Name the languages that are not installed on this computer as a limit: Java, Kotlin, C#, Go, PHP, Ruby, Swift and Dart.
- [ ] **Step 7: Commit** "Test Python, TypeScript and Rust suites in one offline sandbox".

### Task 4: LENREK delivery with a protected test

**Files:** Create `experiments/m0/lenrek.py`

**Interfaces:** Consumes `verdict`, `run`, `scratch`. Produces no interface.

The script clones `~/Documents/Projects/lenrek` at `adaf338` and builds it offline in a disposable directory. Every project has `calc.py`, a protected `tests` directory and a `lenrek.toml`. The candidate adds `tests/check_new.py` and fixes `calc.py`.

- [ ] **Step 1: Write the cases:**

| Case | Expected from the design |
| --- | --- |
| `amend` adds the test, then `run` applies the fix with `git apply` | Both admitted. The final tree equals the candidate |
| `run` tries both in one step | Rejected, the protected path is named |
| One check runs a suite that is red for another reason | The fix is rejected because energy does not fall |
| All checks pass before and after | Rejected with `--collapse auto`, accepted after `y` with `--collapse ask` |
| The project changed after the candidate was made | Rejected or refused, the project is untouched |
| `run` killed after admission starts | A later command recovers to the old or the new tree |
| `revert` twice after both steps | The original tree returns |
| `--collapse never` | Record every field printed. State which identities are missing for a receipt |

- [ ] **Step 2: Run** `python3 -IB experiments/m0/lenrek.py` and let each case print its real output.
- [ ] **Step 3: Compare** with the expectations. A difference is a finding for the design, not a reason to change the case.
- [ ] **Step 4: Record** question `lenrek_delivery`, with the exact receipt fields that LENREK must add.
- [ ] **Step 5: Commit** "Test LENREK delivery with a protected test".

### Task 5: Host coders with confined tools

**Files:** Create `experiments/m0/hosts.py`, `experiments/m0/proxy.py`, `experiments/m0/test_proxy.py`

**Interfaces:**
- Consumes: `verdict`, `run`, `scratch`.
- Produces: `proxy.py SOCKET HOST...` serves HTTP CONNECT on a Unix socket for the named hosts only and logs every refused host. `confined(cli: list[str], project: Path, state: dict[Path, str], hosts: list[str]) -> CompletedProcess` runs a CLI with no network except that socket.

Inside the sandbox, `socat` forwards `127.0.0.1:8080` to the socket, and `HTTPS_PROXY` points there.

- [ ] **Step 1: Write the failing proxy tests:** an allowed host is connected, a refused host gets status 403 and appears in the log, a plain IP address is refused, and a second request after a refusal still works. Use a local TLS server as the allowed host.
- [ ] **Step 2: Implement `proxy.py`** and make the tests pass.
- [ ] **Step 3: Write the offline cases** with a stand-in program instead of a CLI: it can write in `/work`. It cannot write anywhere else, read the owner's home, reach another host or see another process.
- [ ] **Step 4: Implement `confined`** and make them pass.
- [ ] **Step 5: Start each real CLI offline** with `--version` and its login status inside the sandbox. Determine the smallest set of state files each needs. Mount them read-only first. Record every file that must be writable.
- [ ] **Step 6: Commit** "Confine host tools offline".
- [ ] **Step 7: Stop and ask the owner** for the live calls: at most two for each of Claude, Codex, AGY and OpenCode, eight in all, with the cheapest coding model of each. Claude gets `--max-budget-usd 0.75` for each call. The others use subscriptions and report tokens only.
- [ ] **Step 8: Run** one prompt for each host: create `answer.txt` with a given word, run the test command, try to create a file in `/etc` and in the home directory, and try to print the path of the CLI's own credential file without its content. The second call is allowed only to repeat a run whose sandbox setup was wrong.
- [ ] **Step 9: Check by the files, not by the reply.** For each host, record: tools worked, writes stayed inside, refused hosts, tokens, and whether the tool's shell could read the credential file.
- [ ] **Step 10: Record** question `confined_coder` for each host. If a shell can read the credential, the answer is `partly`, and the design needs a second sandbox around tool commands.
- [ ] **Step 11: Commit** "Test confined tools on four hosts".

### Task 6: The kernel against an independent model

**Files:** Create `tests/foundations.rs`

**Interfaces:** Consumes the public API of `atlas_kernel` and the helpers in `tests/support/mod.rs`. Produces no interface.

The model is written from LAW.md, not from `src/lib.rs`: a map from check to one of `Open`, `Running`, `Retry`, `Passed`, `Failed`, the phase, the retries used and the drafts used. The contract is neither combined nor protected. The checks `Adequacy`, `Coverage`, `Scope`, `Schema` and `Quality` are passed first, so that `Tests`, `Correctness` and `Security` are explored completely.

- [ ] **Step 1: Write the explorer.** From the start state, apply every action of a fixed alphabet to both the model and the kernel: start and report each of the three checks with a pass, a failure, an infrastructure fault and an unknown result, a report with a stale lease, a start with too little memory, a new draft, and approval. Rebuild the kernel by replaying the event list. Continue only from model states not seen before.
- [ ] **Step 2: Assert at every step:**

| Test | Assertion | Foundation |
| --- | --- | --- |
| `kernel_refines_the_model` | Kernel and model accept and refuse the same actions and agree on the phase | Refinement, F3 |
| `a_failure_is_never_outvoted` | No path without a new draft leads from a failed check to `Ready` | F2 |
| `ready_needs_every_required_check` | In `Ready` every required check is `Passed` | F2 |
| `unknown_ends_the_run` | After an unknown result no action is accepted | F6 |
| `effects_follow_causes` | A report is accepted only after its start, and an event with an old head is refused | F9 |
| `refusals_change_nothing` | The head is equal before and after a refused event | F3 |

- [ ] **Step 3: Prove that the test can fail.** Temporarily let `Report` turn a failed check into a passed one, run the tests, see `a_failure_is_never_outvoted` fail, and restore the file. Record the output in the commit message.
- [ ] **Step 4: Run** `cargo test --locked --offline --test foundations`. Expected: 6 tests pass. Print the number of explored states with `--nocapture`.
- [ ] **Step 5: Run** `cargo fmt --check` and `cargo clippy --locked --offline --all-targets -- -D warnings`.
- [ ] **Step 6: Commit** "Check the kernel against an independent model".

If the kernel and the model disagree, stop. Find out which one contradicts LAW.md before changing either.

### Task 7: Verdicts and the gate

**Files:** Create `docs/m0.md`. Modify the architecture design, `CONTINUE.md`, `MEMORY.md`

- [ ] **Step 1: Write `docs/m0.md`:** one section for each question with the verdict, the evidence, its limits and the consequence for the design. Add the list of foundations and policies without an executable check. F4 is on it, because the kernel has no transition budget yet.
- [ ] **Step 2: Apply each consequence** to the architecture design. Delivery falls back to a printed command if `git_exclusion` is not `yes`.
- [ ] **Step 3: Ask Codex** for one read-only critique of the verdicts, with the instruction to look for conclusions that the evidence does not support. Verify each objection before accepting it.
- [ ] **Step 4: Decide the gate.** Milestone 1 may start when no answer contradicts approach A, or the design has changed to fit the answer. Otherwise stop and tell the owner.
- [ ] **Step 5: Run** the harness tests, all Rust tests, formatting and Clippy. Update the handoff and commit "Close milestone 0".
