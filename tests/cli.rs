use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn cli(args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_egressloom-offline"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn emits_only_completed_documents_and_value_free_errors() {
    assert!(cli(&["self-test"], b"").status.success());
    let result = cli(
        &["inspect"],
        br#"{"input":"qa@example.invalid / B-AB 1234"}"#,
    );
    assert!(result.status.success() && result.stderr.is_empty());
    let output = String::from_utf8(result.stdout).unwrap();
    assert_eq!(output.matches("[EL_").count(), 2);
    assert!(!output.contains("qa@") && !output.contains("B-AB 1234"));
    for (args, code) in [
        (vec!["inspect"], 5),
        (vec!["inspect", "--policy", "missing-qa@example.invalid"], 2),
    ] {
        let result = cli(&args, br#"{"input":"qa@example.invalid","extra":false}"#);
        assert_eq!(result.status.code(), Some(code));
        assert!(result.stdout.is_empty());
        assert!(!String::from_utf8(result.stderr).unwrap().contains("qa@"));
    }
}

#[test]
fn inventory_distinguishes_scope_from_offline_availability() {
    let output = cli(&["packs"], b"");
    assert!(output.status.success());
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
    let iban = rows.iter().find(|r| r["id"] == "finance-iban").unwrap();
    assert_eq!(iban["countries"][0], "DE");
    assert_eq!(iban["industries"][0], "finance");
    assert_eq!(iban["offline"], true);
    assert!(rows
        .iter()
        .any(|r| r["id"] == "health-mrn" && r["offline"] == false));
    assert!(rows
        .iter()
        .any(|r| r["id"] == "finance-card" && r["offline"] == true));
}

#[test]
fn version_matches_the_package() {
    let output = cli(&["--version"], b"");
    assert!(output.status.success() && output.stderr.is_empty());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        concat!("egressloom-offline ", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn record_cli_fails_closed_without_echoing_input() {
    let schema = "examples/offline/record-schema.json";
    let args = ["inspect-record", "--schema", schema];
    let input = include_bytes!("../examples/offline/record.json");
    let result = cli(&args, input);
    assert!(result.status.success() && result.stderr.is_empty());
    let output = String::from_utf8(result.stdout).unwrap();
    assert_eq!(output.matches("[EL_").count(), 4);
    assert!(output.contains("Reply to ") && !output.contains("Testville"));

    let mut invalid: serde_json::Value = serde_json::from_slice(input).unwrap();
    invalid["people"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"unexpected":"private marker"}));
    let mixed = invalid.to_string();
    for (flags, data, code) in [
        (args.to_vec(), mixed.as_bytes(), 5),
        (vec!["inspect-record"], input.as_slice(), 2),
        (
            vec![
                "inspect-record",
                "--schema",
                schema,
                "--policy",
                "examples/offline/deny.json",
            ],
            input.as_slice(),
            3,
        ),
    ] {
        let rejected = cli(&flags, data);
        assert_eq!(rejected.status.code(), Some(code));
        assert!(rejected.stdout.is_empty());
        let error = String::from_utf8(rejected.stderr).unwrap();
        assert!(!error.contains("Testville") && !error.contains("private marker"));
    }
}

#[test]
fn unified_cli_never_generates_reports_implicitly_or_echoes_stale_content() {
    let dir = std::env::temp_dir().join(format!("cli-{:016x}", getrandom::u64().unwrap()));
    std::fs::create_dir(&dir).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_egressloom"))
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap()
    };
    for arg in ["--panel", "--check"] {
        let result = run(&[arg]);
        assert_eq!(result.status.code(), Some(1));
        assert!(!String::from_utf8_lossy(&result.stderr).contains("panicked"));
    }
    std::fs::create_dir(dir.join("panel")).unwrap();
    let path = dir.join("panel/results.js");
    std::fs::write(&path, "private marker").unwrap();
    assert_eq!(run(&[]).status.code(), Some(2));
    let stale = run(&["--check"]);
    assert_eq!(stale.status.code(), Some(1));
    assert!(!String::from_utf8_lossy(&stale.stderr).contains("private marker"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "private marker");
    assert!(run(&["--panel"]).status.success());
    assert!(run(&["--check"]).status.success());
    std::fs::remove_dir_all(dir).unwrap();
}
