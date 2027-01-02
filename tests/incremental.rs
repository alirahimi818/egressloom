use egressloom::{
    offline::{Engine, RecordSchema, DEFAULT_POLICY},
    Denial, Detector, FindingSet,
};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};

#[test]
fn edits_and_reordering_match_full_scans_without_reusing_tokens() {
    let schema = RecordSchema::new(r#"{"rows":["scan"]}"#).unwrap();
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let mut session = engine.record_session(&schema).unwrap();
    let token = regex::Regex::new(r"\[EL_[0-9a-f]{32}\]").unwrap();
    let mut previous = String::new();
    for edit in 0..50 {
        let mut rows = vec![
            format!("{} owner: zoë@example.invalid", "note ".repeat(20)),
            format!("{}\nAnschrift: Testweg 7\n12-345 Łódź", "log ".repeat(18)),
            format!("{} Contact Mia McDemo. #{edit}", "context ".repeat(10)),
        ];
        rows.rotate_left(edit % 3);
        let wire = json!({"rows":rows}).to_string();
        let (reference, _) = engine.process_record(&wire, &schema).unwrap();
        let (doc, vault) = session.process(&wire).unwrap();
        assert_eq!(session.reused_fields(), if edit == 0 { 0 } else { 2 });
        let value = doc.into_value();
        assert_eq!(
            token.replace_all(&value.to_string(), "#"),
            token.replace_all(&reference.into_value().to_string(), "#")
        );
        for (i, text) in rows.iter().enumerate() {
            let masked = value["rows"][i].as_str().unwrap();
            let id = token.find(masked).unwrap().as_str();
            assert!(!previous.contains(id));
            let mut display = vault.display();
            assert_eq!(
                display.push(masked.as_bytes()).unwrap() + &display.finish().unwrap(),
                *text
            );
        }
        previous = value.to_string();
    }
}

struct FailingAfterFirst(AtomicBool);
impl Detector for FailingAfterFirst {
    fn scan(&self, text: &str) -> Result<FindingSet, Denial> {
        if self.0.swap(true, Ordering::SeqCst) {
            return Err(Denial::Incomplete);
        }
        Ok(FindingSet {
            inspected: 0..text.len(),
            spans: vec![],
        })
    }
}

#[test]
fn warm_hits_never_skip_required_detectors_or_cache_failed_decisions() {
    let schema = RecordSchema::new(r#"{"note":"scan"}"#).unwrap();
    let prefix = "example ".repeat(12);
    let clean = json!({"note":prefix}).to_string();
    let engine = Engine::new(DEFAULT_POLICY)
        .unwrap()
        .with_required_detector(FailingAfterFirst(AtomicBool::new(false)));
    let mut session = engine.record_session(&schema).unwrap();
    assert!(session.process(&clean).is_ok());
    assert_eq!(session.process(&clean).err(), Some(Denial::Incomplete));
    assert_eq!(session.reused_fields(), 0);
    for (policy, error) in [("ask", Denial::ApprovalRequired), ("deny", Denial::Policy)] {
        let engine = Engine::new(&json!({"base-email":policy}).to_string()).unwrap();
        let mut session = engine.record_session(&schema).unwrap();
        let dirty = json!({"note":format!("{prefix}qa@example.invalid")}).to_string();
        for _ in 0..2 {
            session.process(&clean).unwrap();
            assert_eq!(session.reused_fields(), 0);
            session.process(&clean).unwrap();
            assert_eq!(session.reused_fields(), 1);
            assert_eq!(session.process(&dirty).err().as_ref(), Some(&error));
        }
    }
}

#[test]
fn schema_actions_apply_to_identical_text_and_cache_size_is_bounded() {
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let schema = RecordSchema::new(r#"{"notes":["scan"],"private":"mask"}"#).unwrap();
    let mut session = engine.record_session(&schema).unwrap();
    let notes: Vec<_> = (0..180)
        .map(|i| format!("{} {i}", "test ".repeat(15)))
        .collect();
    let wire = json!({"notes":notes,"private":notes[0]}).to_string();
    session.process(&wire).unwrap();
    let (doc, _) = session.process(&wire).unwrap();
    assert_eq!(session.reused_fields(), 128);
    let body = doc.into_value();
    assert_eq!(body["notes"][0], notes[0]);
    assert!(body["private"].as_str().unwrap().starts_with("[EL_"));
    session.clear();
    session.process(&wire).unwrap();
    assert_eq!(session.reused_fields(), 0);
    let small = json!({"notes":[notes[0]],"private":notes[0]}).to_string();
    let (doc, _) = session.process(&small).unwrap();
    assert_eq!(session.reused_fields(), 2);
    assert_ne!(doc.into_value()["private"], notes[0]);
}

#[test]
fn edits_at_the_field_boundary_and_invalid_revisions_force_fresh_inspection() {
    let schema = RecordSchema::new(r#"{"text":"scan"}"#).unwrap();
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let mut session = engine.record_session(&schema).unwrap();
    let prefix = format!("{} owner@", "status ".repeat(20));
    let clean = json!({"text":format!("{prefix}example")}).to_string();
    let dirty = json!({"text":format!("{prefix}example.invalid")}).to_string();
    for wire in [&clean, &dirty, &clean, &dirty] {
        let (doc, _) = session.process(wire).unwrap();
        assert_eq!(session.reused_fields(), 0);
        let value = doc.into_value();
        assert_eq!(
            value["text"].as_str().unwrap().contains("[EL_"),
            wire == &dirty
        );
    }
    for bad in [
        r#"{"text":"a","text":"b"}"#,
        r#"{"text":null}"#,
        r#"{"text":"ok","unknown":"data"}"#,
    ] {
        assert!(session.process(bad).is_err());
        session.process(&dirty).unwrap();
        assert_eq!(session.reused_fields(), 0);
    }
}

#[path = "generated/random.rs"]
mod random;
#[path = "incremental/revisions.rs"]
mod revisions;
