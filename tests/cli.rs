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
