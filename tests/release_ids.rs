use egressloom::{
    detectors::Pattern,
    offline::{Engine, RecordSchema, DEFAULT_POLICY},
    Denial,
};
use serde_json::json;

const SCHEMA: &str = r#"{"release":["release-id",["QA-X 73"]],"note":"scan"}"#;
const INPUT: &str = r#"{"release":"QA-X 73","note":"QA-X 73"}"#;

#[test]
fn approval_is_exact_local_and_preserves_ordinary_plate_protection() {
    let schema = RecordSchema::new(SCHEMA).unwrap();
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let mut session = engine.record_session(&schema).unwrap();
    for candidate in [
        "QA-X 73",
        "QA-X 74",
        "qa-x 73",
        " QA-X 73",
        "QA-X 73; next",
        "QA-X 73",
    ] {
        let wire = json!({"release":candidate,"note":"QA-X 73"}).to_string();
        let (doc, vault) = session.process(&wire).unwrap();
        let body = doc.into_value();
        assert!(body["note"].as_str().unwrap().starts_with("[EL_"));
        let value = body["release"].as_str().unwrap();
        if candidate == "QA-X 73" {
            assert_eq!(value, candidate);
        } else {
            assert!(value.starts_with("[EL_"));
            let mut display = vault.display();
            assert_eq!(
                display.push(value.as_bytes()).unwrap() + &display.finish().unwrap(),
                candidate
            );
        }
    }
    let (doc, _) = engine.process(r#"{"input":"Release QA-X 73"}"#).unwrap();
    assert!(!doc.into_value().to_string().contains("QA-X 73"));
}

#[test]
fn approval_does_not_weaken_deny_ask_or_independent_detectors() {
    let schema = RecordSchema::new(SCHEMA).unwrap();
    let wire = r#"{"release":"QA-X 73","note":"ok"}"#;
    for (action, expected) in [("deny", Denial::Policy), ("ask", Denial::ApprovalRequired)] {
        let engine = Engine::new(&json!({"de-plate":action}).to_string()).unwrap();
        assert_eq!(engine.process_record(wire, &schema).err(), Some(expected));
    }
    let engine = Engine::new(DEFAULT_POLICY)
        .unwrap()
        .with_required_detector(Pattern::new("QA-X 73").unwrap());
    assert!(!engine
        .process_record(INPUT, &schema)
        .unwrap()
        .0
        .into_value()
        .to_string()
        .contains("QA-X 73"));
}

#[test]
fn invalid_release_dictionaries_fail_closed() {
    for values in [
        json!([]),
        json!([""]),
        json!(["*"]),
        json!(["QA-X 73", "QA-X 73"]),
        json!(["a@example.invalid"]),
        json!([42]),
        json!(["X".repeat(33)]),
    ] {
        assert!(RecordSchema::new(&json!({"build":["release-id",values]}).to_string()).is_err());
    }
}

#[test]
fn listed_values_cannot_suppress_another_pack_or_a_partial_plate() {
    let schema = RecordSchema::new(
        r#"{"vin":["release-id",["TESTABC12DE345678"]],"tag":["release-id",["RELEASE QA-X 73"]]}"#,
    )
    .unwrap();
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let input = r#"{"vin":"TESTABC12DE345678","tag":"RELEASE QA-X 73"}"#;
    let (doc, _) = engine.process_record(input, &schema).unwrap();
    let body = doc.into_value();
    assert!(body["vin"].as_str().unwrap().starts_with("[EL_"));
    assert!(body["tag"].as_str().unwrap().starts_with("RELEASE [EL_"));
}
