# Atlas RS 0.15 • Host Installation

## Quick Start

You need Linux x86_64, a systemd user session, busctl, cgroup v2, PSI, bubblewrap, Python 3 and Git. Use only a trusted project. Run the commands from the Rust project directory. PROJECT must point to the target project, which has Python unittest tests in its tests/ folder. If you use a prebuilt binary, skip compilation and set KERNEL to its permanent absolute path.

```bash
cargo build --locked --release --bin atlas-kernel
KERNEL="$(realpath "${CARGO_TARGET_DIR:-target}/release/atlas-kernel")"
PROJECT=/absolute/path/to/project
HOST=claude
"$KERNEL" native install "$HOST" "$PROJECT"
"$KERNEL" native doctor "$HOST" "$PROJECT"
"$KERNEL" native route "$HOST" "$PROJECT" 2
```

Choose one row. Only the selected CLI and its account need to be available. The install, doctor, route and verify commands do not call a model.

| HOST | Project file | Name to activate in the host | CLI |
|---|---|---|---|
| claude | .claude/skills/atlas-claude/SKILL.md | /atlas-claude | claude |
| codex | .agents/skills/atlas-codex/SKILL.md | $atlas-codex | codex |
| agy | .agent/skills/atlas-agy/SKILL.md | /atlas-agy | agy |
| opencode | .opencode/skills/atlas-opencode/SKILL.md | Use the atlas-opencode skill | ~/.opencode/bin/opencode |

Open the project in a new session. For example, type `/atlas-claude Verify test_verdict.py` in Claude. The embedded command requires host permission and access to both the binary and systemd. If the host shell cannot provide these, use the session form below. Installing into a project adds a single SKILL.md. It contains local absolute paths. Review git status before publishing to a shared repository.

## Embedded Session Command

This command uses your account and consumes your model limit. The tests below belong to Atlas v5. For another project, specify your own test pattern. On this computer, the OpenCode CLI path is ~/.opencode/bin/opencode.

```bash
case "$HOST" in
  claude) CLI="$(command -v claude)"; SUITE=test_verdict.py ;;
  codex) CLI="$(command -v codex)"; SUITE=test_resume.py ;;
  agy) CLI="$(command -v agy)"; SUITE=test_plandag.py ;;
  opencode) CLI="$HOME/.opencode/bin/opencode"; SUITE='test_runsignal*.py' ;;
esac
TRACE=$(mktemp)
"$KERNEL" native session "$HOST" "$PROJECT" "$SUITE" "$CLI" >"$TRACE"
python3 -I tools/native_receipt.py "$KERNEL" "$HOST" "$PROJECT" "$SUITE" "$TRACE"
```

The last command finds the tool result in the log and reruns the same test from the kernel. It compares the code tree, policy, binary hash, host and test count. The service ID must differ for each run. The log is private and may contain context and account metadata. Do not upload it publicly. If you only need verification, use the following command directly.

```bash
"$KERNEL" native verify "$HOST" "$PROJECT" "$SUITE"
```

In session mode, Claude, Codex and OpenCode receive an MCP configuration created only for that run. Within a single MCP process, atlas_verify accepts one specific pattern once. In Codex, a one-time permission for this tool proved necessary because exec cannot receive interactive approval. AGY uses the Skill and a direct shell command. The first AGY attempt ended with code 127 because the binary was not visible in that environment. The same command then succeeded. On the AGY side, MCP does not enforce single use.

The selected CLI replaces the session process. Its exit code is the host's exit code. Check the tool record you receive. The local account is not digitally signed. The session runs in the user's CLI environment, outside the cgroup intended for Atlas workers. The test is run by an isolated Linux checker with limits of 256 MiB and 85 seconds. TestSignal confirms the active tests matching this pattern. The change is not applied automatically.

## Multi-Agent Work and Recovery

The route command shows the roles in a single-host plan. The policy command creates its JSON policy. A value of 1–6 is the number of independent code areas. One area requires six calls and two areas require eight. These commands do not start using a model. Running all roles requires a separate task approved by the operator. Below is a two-area example on a clean copy of the old Atlas. The helper scripts require Python 3.11 or newer.

```bash
umask 077
RUN=$(mktemp -d)
echo "$RUN"
export ATLAS_RECOVERY_OWNER="$(id -un)"
"$KERNEL" native policy "$HOST" "$PROJECT" 2 >"$RUN/policy.json"
python3 -I tools/new_host_task.py fixtures/hosts/joint.task.json "$RUN/task.json"
python3 -I tools/register_hosts.py "$RUN/hosts.json" --allow-requested-only "--$HOST" "$CLI"
"$KERNEL" local-start "$PROJECT" "$RUN/policy.json" "$RUN/task.json" "$RUN/state" 8 "$RUN/hosts.json"
```

Keep RUN outside the project. To recover, use local-resume with the same files and binary. On the three hosts other than Claude, --allow-requested-only means that the exact model identity cannot always be confirmed in the response received. The live native trials were validation. The [description and limits](hosts.md) of the multi-agent code generation engine are documented separately. The included Skill does not launch additional model sessions on its own.

## Alternative Package Form

If you need a plugin directory instead of the project Skill, first remove the install form for the same host. Then use `"$KERNEL" native package "$HOST" "$PROJECT"`. You will get a .atlas/plugins/atlas-HOST directory bound to the project. This command does not publish the package or change global settings. In package mode, the host uses its own loader. The embedded session command is intended for install mode.

- For Claude, use `claude --plugin-dir "$PROJECT/.atlas/plugins/atlas-claude"` and `/atlas-rs:atlas-claude`. The manifest passed claude plugin validate --strict.
- The Codex directory contains .codex-plugin/plugin.json and .agents/plugins/marketplace.json. In a separate test CODEX_HOME, `codex plugin marketplace add "$PROJECT/.atlas/plugins/atlas-codex"` and `codex plugin add atlas-rs@atlas-local` completed successfully.
- The AGY package contains .antigravity-plugin/plugin.json. The agy plugin validate --strict command recognizes one Skill. Check your CLI's plugin install mode for a way to install a local directory.
- OpenCode uses native install directly. It does not need an additional JavaScript package.

## Update and Removal

```bash
"$KERNEL" native remove "$HOST" "$PROJECT"
```

Before removal, use the same binary you installed with. When updating, first remove the old version, then run install with the new binary. Another user's file, a modified Skill or a new binary path causes rejection. A copy installed manually into the host's own catalog is removed with that host's manager. Changing the location of the binary or project requires rebinding. Protect the binary directory from changes. A hash does not replace a trusted distribution channel.

The [live results](native-results.json) were obtained on four independent copies of the old Atlas. Only one new Skill was installed in each. The differing SKILL.md files are also reflected in the tree hash. To repeat the check at no cost, use `python3 -I tools/check_native.py "$KERNEL" "$ATLAS_V5"`. This script checks MCP and direct-path results instead of the CLIs.
