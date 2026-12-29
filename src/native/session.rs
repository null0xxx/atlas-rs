//! Explicit operator launch. Host-native events remain on stdout.
use super::*;
use std::{os::unix::process::CommandExt, process::Command};

pub(super) fn launch(b: &Binding, pat: &str, cli: &str) -> R<()> {
    b.check()?;
    if b.packaged()? {
        return Err(
            "session uses project install mode. Load the packaged plugin in the host.".into(),
        );
    }
    let cli = fs::canonicalize(cli).map_err(io)?;
    if !cli.is_file() {
        return Err("expected CLI executable".into());
    }
    let mut cmd = Command::new(cli);
    cmd.current_dir(&b.root);
    let model = b.policy(1)?.profiles.remove(0).model;
    let args = json!(["native", "serve", b.host, b.root, pat]);
    let prompt = format!(
        "Use the project skill {} to verify {pat}. Use the bound atlas_verify MCP tool once. Return only the complete JSON receipt verbatim. Do not edit files, use the shell, or run other commands. If unavailable report blocked.",
        b.name()
    );
    match b.host {
        Host::Claude => {
            let cfg = json!({"mcpServers":{"atlas":{"command":b.bin,"args":args}}});
            cmd.args([
                "-p",
                "--model",
                &model,
                "--permission-mode",
                "dontAsk",
                "--tools",
                "Skill",
                "--allowedTools",
                "Skill(atlas-claude)",
                "mcp__atlas__atlas_verify",
                "--strict-mcp-config",
                "--mcp-config",
                &cfg.to_string(),
                "--no-session-persistence",
                "--output-format",
                "stream-json",
                "--verbose",
                "--max-budget-usd",
                "0.65",
                "--",
                &format!("/atlas-claude {prompt}"),
            ]);
        }
        Host::Codex => {
            cmd.args([
                "exec",
                "--ephemeral",
                "--ignore-user-config",
                "--sandbox",
                "read-only",
                "-m",
                &model,
                "-c",
                "model_reasoning_effort=\"low\"",
                "-c",
                &format!("mcp_servers.atlas.command={}", json!(b.bin)),
                "-c",
                &format!("mcp_servers.atlas.args={args}"),
                "-c",
                "mcp_servers.atlas.required=true",
                "-c",
                "mcp_servers.atlas.tools.atlas_verify.approval_mode=\"approve\"",
                "--json",
                &format!("$atlas-codex {prompt}"),
            ]);
        }
        Host::Agy => {
            cmd.args(["--no-server","--model",&model,"--output-format","stream-json","--print-timeout","110s","-p",&format!("/atlas-agy Verify {pat} using exactly the command in this skill once. Return only its complete JSON receipt. Do not modify any files or run other commands. If denied report blocked.")]);
        }
        Host::OpenCode => {
            let cfg = json!({"permission":{"*":"deny","skill":{"atlas-opencode":"allow"},"atlas_atlas_verify":"allow"},"share":"disabled","mcp":{"atlas":{"type":"local","command":[b.bin,"native","serve",b.host,b.root,pat],"enabled":true}}});
            cmd.env("OPENCODE_DISABLE_AUTOUPDATE", "true")
                .env("OPENCODE_CONFIG_CONTENT", cfg.to_string())
                .args([
                    "run",
                    "--standalone",
                    "--archived",
                    "--format",
                    "json",
                    "-m",
                    &model,
                    &prompt,
                ]);
        }
    }
    cmd.stdin(std::process::Stdio::null());
    Err(io(cmd.exec()))
}
