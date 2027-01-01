#![cfg(unix)]

use serde_json::{json, Value};
use std::process::{Command, Output};

fn doctor(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_egressloom-doctor"))
        .env_clear()
        .env("PATH", "/nonexistent-egressloom-fixture")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn no_implicit_probes_or_arbitrary_commands() {
    for args in [
        &[][..],
        &["unknown@example.invalid"],
        &["codex", "--help"],
        &["/bin/sh"],
    ] {
        let out = doctor(args);
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
        assert_eq!(
            out.stderr,
            b"Usage: egressloom-doctor codex|opencode|claude\n"
        );
    }
    let help = doctor(&["--help"]);
    assert!(help.status.success());
    assert!(String::from_utf8(help.stdout)
        .unwrap()
        .contains("No traffic protection"));
}

#[test]
fn missing_client_is_not_a_protection_claim() {
    for name in ["codex", "opencode", "claude"] {
        let out = doctor(&[name]);
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stderr.is_empty());
        assert_eq!(
            serde_json::from_slice::<Value>(&out.stdout).unwrap(),
            json!({"client":name,"probe":{"status":"not-found"},"protected":false})
        );
    }
}

fn fake_client(name: &str, version: &str) -> Output {
    use std::{fs, os::unix::fs::PermissionsExt};

    let root =
        std::env::temp_dir().join(format!("doctor fixture {:016x}", getrandom::u64().unwrap()));
    fs::create_dir(&root).unwrap();
    let client = root.join(name);
    let script = r#"#!/bin/sh
set -eu
test "$#" -eq 1
test "$1" = --version
test -z "${OPENAI_API_KEY+x}${OPENCODE_CONFIG_CONTENT+x}"
test "$HOME" = "$CODEX_HOME"
test "$HOME" -ef .
test ! -e "$HOME/parent-settings"
echo "diagnostic@example.invalid" >&2
"#;
    fs::write(root.join("parent-settings"), b"synthetic").unwrap();
    fs::write(&client, format!("{script}echo '{version}'\n")).unwrap();
    fs::set_permissions(&client, fs::Permissions::from_mode(0o700)).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_egressloom-doctor"))
        .env_clear()
        .env("PATH", &root)
        .env("HOME", &root)
        .env("CODEX_HOME", &root)
        .env("OPENAI_API_KEY", "synthetic")
        .env("OPENCODE_CONFIG_CONTENT", "synthetic")
        .arg(name)
        .output();
    fs::remove_dir_all(&root).unwrap();
    result.unwrap()
}

#[test]
fn matching_clients_get_only_a_version_probe_in_a_private_home() {
    for (name, line, version) in [
        ("claude", "2.1.190 (Claude Code)", "2.1.190"),
        ("codex", "codex-cli 0.180.0", "0.180.0"),
        ("opencode", "1.19.6", "1.19.6"),
    ] {
        let out = fake_client(name, line);
        assert!(out.status.success());
        assert!(out.stderr.is_empty());
        assert_eq!(
            serde_json::from_slice::<Value>(&out.stdout).unwrap(),
            json!({"client":name,"probe":{"status":"version-match","version":version},"protected":false})
        );
    }
}

#[test]
fn mismatched_client_does_not_echo_version_or_diagnostics() {
    let out = fake_client("codex", "codex-cli 0.181.0 private@example.invalid");
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stderr.is_empty());
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stdout).unwrap(),
        json!({"client":"codex","probe":{"status":"unsupported-version"},"protected":false})
    );
}
