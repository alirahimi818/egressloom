#![cfg(all(unix, feature = "routes"))]

use std::process::{Command, Output};

fn invoke(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_egressloom"))
        .env_clear()
        .env("PATH", "/nonexistent-fixture")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn launcher_does_not_expose_fault_fixture_modes_or_remote_destinations() {
    for args in [
        &[][..],
        &["1", "--supervised"],
        &["launch", "codex", "--port", "0", "--ca", "missing"],
        &[
            "launch",
            "codex",
            "--port",
            "https://example.invalid",
            "--ca",
            "missing",
        ],
        &["launch", "codex", "--port", "1"],
    ] {
        let out = invoke(args);
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn bad_trust_root_stops_without_printing_the_path_or_starting_a_client() {
    for name in ["claude", "codex", "opencode"] {
        let out = invoke(&[
            "launch",
            name,
            "--port",
            "1",
            "--ca",
            "/missing/private-test.pem",
        ]);
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert_eq!(out.stderr, b"Synthetic launch stopped: trust-root\n");
    }
}

#[test]
fn one_binary_runs_offline_checks_and_client_preflight() {
    let offline = invoke(&["self-test"]);
    assert!(offline.status.success());
    assert_eq!(
        offline.stdout,
        b"Offline self-test passed: mask, display, denial. No network tested.\n"
    );
    let probe = invoke(&["doctor", "codex"]);
    assert_eq!(probe.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&probe.stdout).unwrap();
    assert_eq!(report["protected"], false);
    assert_eq!(report["probe"]["status"], "not-found");
}

#[test]
fn local_checks_never_fall_back_to_another_client() {
    let missing = invoke(&["self-test", "codex"]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(missing.stdout.is_empty());
    assert!(missing
        .stderr
        .ends_with(b"Local self-test stopped: not-found\n"));
    let disabled = invoke(&["self-test", "copilot"]);
    assert_eq!(disabled.status.code(), Some(1));
    assert!(disabled.stdout.is_empty());
    assert!(disabled
        .stderr
        .ends_with(b"Local self-test stopped: route-disabled\n"));
}

#[test]
fn user_settings_block_launch_before_client_discovery() {
    let home = std::env::temp_dir().join(format!("route-home-{:016x}", getrandom::u64().unwrap()));
    let dir = if cfg!(target_os = "macos") {
        home.join("Library/Application Support/EgressLoom")
    } else {
        home.join(".config/egressloom")
    };
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("routes.json");
    for (input, failure) in [
        ("{}", "invalid-settings"),
        (
            r#"{"schema":1,"routes":{"codex":{"provider":"openai","model":"gpt-5","enabled":false,"timeout_seconds":10}}}"#,
            "route-disabled",
        ),
    ] {
        std::fs::write(&file, input).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_egressloom"))
            .env_clear()
            .env("HOME", &home)
            .env("PATH", "/missing")
            .args(["self-test", "codex"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert!(out
            .stderr
            .ends_with(format!("Local self-test stopped: {failure}\n").as_bytes()));
    }
    std::fs::remove_dir_all(home).unwrap();
}
