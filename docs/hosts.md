# Atlas RS 0.13 • Four Hosts

The Rust kernel launches an already authorized CLI. This integration works in the direction from Atlas to the host. No menu or plugin is installed in the clients. Bash and Python are used for helper commands and checks.

## What we tested

The starting project is [Atlas v5.1.1](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032). In four independent trials, the task was to stop the green function in scripts/runcheck.py from accepting a self-contradictory record as a success. Each passed 85 existing and 5 new tests. The combined assignment added _count_jest and 11 checks for ambiguous results.

| CLI | Requested model | Calls | Tokens | Tests |
|---|---|---:|---:|---:|
| Claude 2.1.358 | claude-sonnet-5-6 | 6 | 28,305 | 90 |
| Codex 0.179.0 | gpt-6.3-astra | 6 | 76,342 | 90 |
| AGY 1.6.5 | gemini-helium-low | 6 | 91,362 | 90 |
| OpenCode 2.7.0 | opencode-go/deepseek-v4.1-flash | 6 | 14,806 | 90 |
| All four | Those listed above | 8 | 97,437 | 101 |

AGY selected the context. Claude planned two independent changes. Codex handled Jest and AGY handled green. The work completed in one wave was checked on a single combined tree. Claude assessed correctness, OpenCode quality, AGY security and Codex integration. OpenCode noticed that the code had lost the explanation of why a suite that fails to load counts as a failure even when Jest reports "0 failed". This is a low-severity finding and it remains on record. All five results are Ready, applied=false. The original project is unchanged.

The figures include the usage reported by the CLIs for these five completed runs, including cache. Preparatory trials and consultations are not included in the table. The initial Codex model was unavailable to the account, and an earlier OpenCode trial had a quota problem. The final profiles were selected separately. A single measurement is not enough to establish price or a consistent advantage.

## Verification without new model calls

Run the commands from the atlas-rs directory. ATLAS_V5 must be a clean checkout of the commit linked above. You need Linux, a systemd user session, cgroup v2 and Python 3.11 or newer.

```bash
cargo build --release --locked --bin atlas-kernel
KERNEL="${CARGO_TARGET_DIR:-target}/release/atlas-kernel"
python3 -I tools/check_hosts.py "$KERNEL" "$ATLAS_V5"
```

fixtures/hosts stores the tasks, policies and normalized responses. The script checks request and response hashes, roles, the requested model, tokens, findings, waves and the hash of the accepted tree. It reruns the tests. The recording goes through the weave-host interface and does not recheck the live CLI, account status or provider server.

## A new run on OpenCode Go

This example uses a subscription. You need a CLI that is already authorized for Go. On this computer, /usr/bin/opencode is a different program. The registry contains no keys. Choose a new directory and save its path for recovery.

```bash
umask 077
SESSION=$(mktemp -d)
echo "$SESSION"
export ATLAS_RECOVERY_OWNER="$(id -un)"
python3 -I tools/register_hosts.py "$SESSION/hosts.json" --allow-requested-only --opencode "$HOME/.opencode/bin/opencode"
python3 -I tools/new_host_task.py fixtures/hosts/opencode.task.json "$SESSION/task.json"
"$KERNEL" local-start "$ATLAS_V5" fixtures/hosts/opencode.policy.json "$SESSION/task.json" "$SESSION/state" 6 "$SESSION/hosts.json"
```

For long-term storage, set SESSION to a permanent private directory outside the project. To recover, use local-resume with the same parameters and owner. The number 6 is the upper limit on additional calls in one run. Zero stops new calls. An interrupted request with uncertain cost is not retried automatically. Do not delete the checkpoint, so that you avoid paying twice.

In single-host mode, choose the matching policy and task pair and only one of the --claude, --codex, --agy or --opencode parameters. Claude alone does not need --allow-requested-only. For a joint trial, create the registry in a new SESSION with the command below, use joint.task.json as the template and joint.policy.json as the policy, and allow 8 calls.

```bash
python3 -I tools/register_hosts.py "$SESSION/hosts.json" --allow-requested-only \
  --claude "$(command -v claude)" --codex "$(command -v codex)" \
  --agy "$(command -v agy)" --opencode "$HOME/.opencode/bin/opencode"
```

For another project, adapt the goal, code areas, permitted files and tests. The examples are tied to the old Atlas. Parallel runs on one checkout may stop with a resource busy reason.

## Decisions adopted after discussion with Claude

- The registry matches the policy exactly. The SHA-256 of the executable is checked before every call. After an update, verify the new version again. The check does not cover every library or a possible file replacement between the check and the launch.
- Claude's modelUsage must match the request. For the other three CLIs in these formats, we store requested and reported=null. Atlas does not switch to another host on its own. We cannot confirm internal rerouting or retries on the server.
- Codex cache and AGY reasoning tokens are not counted twice. The kernel's reserve controls new calls. Actual spending on the provider account may differ.
- A reply that is empty or longer than 16 KiB is charged with the usage that the CLI reports. So is a cut-off reply, which Claude marks with its stop reason and OpenCode with `length`. If the host reports an error or more than one turn, its usage may miss a part, so the full reservation stays unless the reported usage is higher. The recorded number is then a minimum. A report that Atlas cannot read, zero usage or another model also leave the full reservation. If the CLI fails after a complete and usable reply, the call stays uncertain and its original receipt can still settle it.
- Each process group has 1 GiB RAM, zero swap, 96 tasks and 135 seconds. Two parallel groups may together reach up to 2 GiB, in addition to the kernel and other processes. The limit is 32 KiB for a request, 16 KiB for accepted text and 1 MiB for the full CLI response.
- Claude runs in one constant, empty, read-only directory so that calls can share cached context. The other CLIs receive a temporary working directory. Each CLI uses the user's HOME for authorization. OpenCode runs in standalone mode. This does not provide full file and network isolation. The AGY request is visible in process arguments and may end up in a log. Use trusted clients and only code that is permitted to be shared. Confidential work first requires a separate account and file and network access controls.
