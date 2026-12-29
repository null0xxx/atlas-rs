# Live role benchmark and readiness

## Agreed scope

Compare the seven legacy Atlas role prompts in a restricted driver with Rust local-start on green and _tail. Use the same pinned Atlas source, Claude Sonnet model, single-turn tool-free generation, task contracts and independently executed Rust verify suites. Record behavior, token usage including cache, elapsed time and worker peak memory. Preserve the original checkout. Keep provider traces private. Review against 3d52763. This pilot does not exercise the interactive legacy plugin.

## Acceptance

The original must fail each suite. Each candidate must preserve the function signature, pass all 85 existing tests and all task and independent tests, with no application to the checkout. Report incomplete measurements and failures explicitly. A successful envelope containing an explicit incomplete Claude stop reason must fail closed.

## Results on the hardened v0.20 build

| Task | Workflow | Calls | Active tests | Tokens | Largest worker MiB | Seconds including verification |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| green | Legacy roles | 7 | 93 | 64,205 | 138.9 | 39.427 |
| green | Rust | 6 | 93 | 28,203 | 114.9 | 30.729 |
| _tail | Legacy roles | 7 | 92 | 63,570 | 135.2 | 32.873 |
| _tail | Rust | 6 | 92 | 27,419 | 106.3 | 16.065 |

Both originals failed. Both workflows repaired the defects, preserved signatures and documented their changes. The tail implementations matched after stripping outer whitespace. They check nonpositive bounds before slicing, including negative line limits. The independent cases also tested CRLF, Unicode and combined bounds. The green implementations used a compound predicate in the legacy arm and early returns in Rust's candidate. Both rejected malformed optional flags and accepted a large valid count. The observable code quality was comparable. No blind human maintainability scoring was performed. The two suites share 85 existing tests.

Across the two tasks Rust used 55,622 reported tokens against 127,775, down 56.5%. Cache reads accounted for 7,788 versus 86,470. Excluding those reads leaves 47,834 versus 41,305, so a smaller total alone does not establish lower cost. Combined elapsed time was 46.794 versus 72.300 seconds, down 35.3%. Maximum observed worker memory was 17.2% lower.

[Measurements](live-results.json) include a preliminary run on v0.19 and the repeat on v0.20. The preliminary driver shared the Atlas slice, lacked the final identity checks and ran before the incomplete-turn guard. Its first baseline scoring attempts produced no receipt while live work was active. Both controls were rerun successfully after dispatch finished. Results are separated by build. In all, 52 live task calls across the two rounds reported 366,297 tokens. Design discussions are excluded.

## Readiness decision

The evidence supports supervised use on these two single-function tasks. A synthetic success envelope carrying max_tokens exposed a missing completion check. Rust now rejects explicit nonterminal or unknown reasons and null while preserving older envelopes without a stop reason. The live runs showed no such truncation. The offline suite also passed four host replays, one joint replay and three intent cases.

One final observation per task is insufficient for a general speed or reliability guarantee. The independent tests were written during the pilot and withheld from the model prompts. Before broad deployment, repeat under controlled cold and warm caches, include multi-file jobs and interrupted sessions, measure the entire process group, and compare actual provider charges. The pilot does not establish unattended readiness.

## Design

Atlas v5.1.1 at `d66321e6041818658060c9a20f03aeaf040b6032` supplied both the work and the legacy role definitions. All paid task calls used the same installed Claude CLI and requested `claude-sonnet-5-6`. The run order was Rust green, legacy green, legacy tail, Rust tail. Each request used a new session with tools disabled and a 0.75 USD CLI budget limit. No automatic retries. Account caches were shared. Claude separately challenged the benchmark design and recommended tracking cache reads, writes and worker peaks.

The [legacy driver](../tools/live_trial.py) supplies the seven v5 role bodies as system instructions with a tool-free override. The scout, plan and coder reply feed the following roles. Critics see the proposal independently. Their responses are advisory. The driver does not implement the v5 root skill, native hooks, autonomous editing, remediation or downstream decision policy. Its test runner is external.

Rust runs local-start with the Claude-only policy. Its single-region routing invokes six roles. The integration critic is reserved for multiple regions. Internal testing and gating are included in its time. The two arms differ in prompt size, output requirements and review work. This measures the approved workflows together. It cannot isolate a language effect.

Each trial measures elapsed subprocess time plus a separate [verification pass](../tools/score_live.py). The driver sums its seven subprocess durations. Timing excludes setup, source copying, preprocessing between calls and the design consultation. Worker memory is the largest observed Linux cgroup memory.peak across Claude services, sampled every 25 ms. It includes charged cache, excludes the coordinator and separate verification services, and can miss a final spike. It is not simultaneous total system RAM. The legacy driver uses an independent systemd benchmark slice under the same per-user exclusion lock. It does not run under Rust's adaptive admission policy.

Token totals add input, output, cache creation and cache reads once. They describe reported token volume. Cache hits and writes may carry different prices. No dollar savings or subscription quota conversion can be inferred.

## Reproduction

Use a clean disposable clone without ignored files on a Linux host meeting the [execution requirements](execution.md). Use Python 3.11 or newer. Set ATLAS_V5 to its absolute path. The following command sequence initiates live usage. Keep the private directory outside Git and retain it for recovery. Each engine and task pair needs a fresh output folder. Never rerun an interrupted paid task without checking its ledger.

```bash
set -eu
umask 077
cargo build --release --locked --bin atlas-kernel
K="$(realpath "${CARGO_TARGET_DIR:-target}/release/atlas-kernel")"
D="$(mktemp -d)"
export ATLAS_RECOVERY_OWNER="$(id -un)"
python3 -IB tools/register_hosts.py "$D/hosts.json" --claude "$(command -v claude)"
python3 -IB tools/new_host_task.py fixtures/hosts/claude.task.json "$D/green.json"
python3 -IB tools/new_host_task.py fixtures/hosts/tail.task.json "$D/tail.json"
for pair in rust-green legacy-green legacy-tail rust-tail; do
  python3 -IB tools/live_trial.py "${pair%-*}" "$K" "$ATLAS_V5" "$D/${pair#*-}.json" "$D/$pair"
done
for task in green tail; do
  python3 -IB tools/score_live.py "$K" "$ATLAS_V5" "$D/$task.json"
  for engine in legacy rust; do
    python3 -IB tools/score_live.py "$K" "$ATLAS_V5" "$D/$task.json" "$D/$engine-$task"
  done
done
```

## Standards

Review flagged linked write paths, mixing an external driver with the governed worker pool, incomplete envelope validation and missing task binding. The scorer refuses linked write targets, verifies the clean pinned checkout, requires the same task and kernel hashes, and requires a completion marker. The legacy process runs outside the governed pool under a separate 3 GiB per-call limit. It holds the same exclusion lock. A shared validator resolves duplicate checks in the legacy driver and scorer.

## Spec

Review found that a failed final turn could be counted, a missing role could be replaced by an unrelated file and the source could change before scoring. The driver checks every response before forwarding it. The scorer verifies the exact legacy role set and revalidates each envelope and the input identity. The manifest is local bookkeeping and assumes a trusted operator.

Standards identified four issues and one possible duplication. The most serious was a potential write through a link. Spec identified three issues, led by accepting failed role output.
