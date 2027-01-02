use egressloom::{
    detectors::Pattern,
    offline::{Engine, RecordSchema, DEFAULT_POLICY},
    Denial, Detector, FindingSet,
};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};

fn engine(action: &str) -> Engine {
    Engine::new(&json!({"base-person-label":action}).to_string())
        .unwrap()
        .with_person_model(Pattern::new("Zoë|Tom|Sue|Technical|1234|Ana").unwrap())
        .unwrap()
}

#[test]
fn evidence_expands_across_parts_and_restores_exactly() {
    let wire = json!({"messages":[{"role":"user","content":[
        {"type":"text","text":"🔎 for Zo"},
        {"type":"text","text":"ë van Berg and Tom "},
        {"type":"text","text":"Green."}
    ]}]})
    .to_string();
    let (doc, vault) = engine("mask").process(&wire).unwrap();
    let body = doc.into_value();
    let out: String = body["messages"][0]["content"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["text"].as_str().unwrap())
        .collect();
    let tokens = regex::Regex::new(r"\[EL_[0-9a-f]{32}\]").unwrap();
    assert_eq!(tokens.replace_all(&out, "#"), "🔎 for # and #.");
    let mut display = vault.display();
    assert_eq!(
        display.push(out.as_bytes()).unwrap() + &display.finish().unwrap(),
        "🔎 for Zoë van Berg and Tom Green."
    );
}

#[test]
fn weak_or_partial_evidence_does_not_promote_a_name() {
    let input = concat!(
        "Ticket 1234 North Road; Technical Support; Tomás Green; ",
        "McTom Green; x\u{301}Tom Green; Jo-Ana Hill; Sue."
    );
    let (doc, _) = engine("deny")
        .process(&json!({"input":input}).to_string())
        .unwrap();
    assert_eq!(doc.into_value()["input"], input);
}

#[test]
fn policy_applies_to_model_only_hits_and_overlaps() {
    let wire = r#"{"input":"Assigned to Sue North."}"#;
    let (plain, _) = Engine::new(DEFAULT_POLICY).unwrap().process(wire).unwrap();
    assert_eq!(plain.into_value()["input"], "Assigned to Sue North.");
    for (mode, reason) in [("ask", Denial::ApprovalRequired), ("deny", Denial::Policy)] {
        assert_eq!(engine(mode).process(wire).err(), Some(reason));
    }
    for mode in ["allow", "mask"] {
        let (doc, _) = engine(mode)
            .process(r#"{"input":"Please contact Sue North."}"#)
            .unwrap();
        let body = doc.into_value();
        let text = body["input"].as_str().unwrap();
        assert_eq!(text.len(), "Please contact .".len() + 37);
        assert!(!text.contains("Sue"));
    }
}

struct Changing(AtomicUsize);
impl Detector for Changing {
    fn scan(&self, text: &str) -> Result<FindingSet, Denial> {
        match self.0.fetch_add(1, Ordering::Relaxed) {
            0 => Ok(FindingSet {
                inspected: 0..text.len(),
                spans: vec![],
            }),
            1 => Ok(FindingSet {
                inspected: 0..text.len() - 1,
                spans: vec![],
            }),
            2 => Ok(FindingSet {
                inspected: 0..text.len(),
                spans: std::iter::once(1..2).collect(),
            }),
            _ => Err(Denial::Limit),
        }
    }
}

#[test]
fn cache_hits_still_require_valid_current_inference() {
    let engine = Engine::new(DEFAULT_POLICY)
        .unwrap()
        .with_person_model(Changing(AtomicUsize::new(0)))
        .unwrap();
    let schema = RecordSchema::new(r#"{"note":"scan"}"#).unwrap();
    let mut session = engine.record_session(&schema).unwrap();
    let wire = r#"{"note":"Éva Hill"}"#;
    assert!(session.process(wire).is_ok());
    for reason in [Denial::Incomplete, Denial::InvalidSpan, Denial::Limit] {
        assert_eq!(session.process(wire).err(), Some(reason));
    }
}

#[test]
fn explicit_surname_end_wins_over_a_longer_capitalized_phrase() {
    struct Both;
    impl Detector for Both {
        fn scan(&self, text: &str) -> Result<FindingSet, Denial> {
            Ok(FindingSet {
                inspected: 0..text.len(),
                spans: vec![0..3, 0..8],
            })
        }
    }
    let engine = Engine::new(DEFAULT_POLICY)
        .unwrap()
        .with_person_model(Both)
        .unwrap();
    let (doc, _) = engine
        .process(r#"{"input":"Eva Nord Bescheid geben."}"#)
        .unwrap();
    let body = doc.into_value();
    let text = body["input"].as_str().unwrap();
    assert_eq!(&text[37..], " Bescheid geben.");
}

#[test]
fn missing_model_hits_never_remove_rule_masks_and_deny_beats_ask() {
    let wire = r#"{"input":"Assigned to Sue North. Contact Lea Test."}"#;
    let (doc, _) = engine("mask").process(wire).unwrap();
    let body = doc.into_value();
    let text = body["input"].as_str().unwrap();
    assert_eq!(text.matches("[EL_").count(), 2);
    assert!(!text.contains("North") && !text.contains("Lea"));
    let mixed = Engine::new(r#"{"base-person-label":"ask","base-email":"deny"}"#)
        .unwrap()
        .with_person_model(Pattern::new("Sue").unwrap())
        .unwrap();
    let data = r#"{"messages":[{"role":"user","content":"Assigned to Sue North."},{"role":"user","content":"x@example.invalid"}]}"#;
    assert_eq!(mixed.process(data).err(), Some(Denial::Policy));
}
