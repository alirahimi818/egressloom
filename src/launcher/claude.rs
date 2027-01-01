//! Fixed Claude Code synthetic profile. No personal configuration or real account.
use std::{path::Path, process::Command};

pub(super) fn configure(command: &mut Command, home: &Path, port: u16, key: &str) -> &'static str {
    let prompt = "qa@example.invalid / B-AB 1234";
    command
        .env("CLAUDE_CONFIG_DIR", home)
        .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
        .env("DISABLE_AUTOUPDATER", "1")
        .env("CLAUDE_CODE_DISABLE_THINKING", "1")
        .env("CLAUDE_CODE_MAX_OUTPUT_TOKENS", "1024")
        .env("ANTHROPIC_AUTH_TOKEN", key)
        .env("ANTHROPIC_BASE_URL", format!("http://127.0.0.1:{port}"))
        .args([
            "--bare",
            "--no-session-persistence",
            "--strict-mcp-config",
            "--disable-slash-commands",
            "--tools",
            "",
            "--system-prompt",
            "Synthetic test.",
            "--model",
            "claude-test",
            "-p",
            prompt,
        ]);
    prompt
}
