use egressloom::{
    detectors::Pattern,
    offline::{Engine, RecordSchema},
    Denial,
};
use serde_json::json;

fn engine(terms: &[&str]) -> Engine {
    Engine::new(&json!({"protected-terms":terms}).to_string()).unwrap()
}

#[test]
fn every_split_and_overlapping_suffix_is_covered_and_reversible() {
    let engine = engine(&["Äbc", "bcde", "de🌍", "Äbcde", "🌍Z"]);
    let text = "before Äbcde🌍Z after";
    let token = regex::Regex::new(r"\[EL_[0-9a-f]{32}\]").unwrap();
    for split in text.char_indices().map(|(i, _)| i).chain([text.len()]) {
        let wire = json!({"messages":[{"role":"user","content":[
            {"type":"text","text":&text[..split]},
            {"type":"text","text":&text[split..]}
        ]}]});
        let (doc, vault) = engine.process(&wire.to_string()).unwrap();
        let body = doc.into_value();
        let output: String = body["messages"][0]["content"]
            .as_array()
            .unwrap()
            .iter()
            .map(|part| part["text"].as_str().unwrap())
            .collect();
        assert_eq!(token.replace_all(&output, "#"), "before # after");
        let mut display = vault.display();
        assert_eq!(
            display.push(output.as_bytes()).unwrap() + &display.finish().unwrap(),
            text
        );
    }
}

#[test]
fn independent_of_model_pack_exceptions_and_warm_record_cache() {
    let engine =
        Engine::new(r#"{"protected-terms":["briar","QA-X 15"],"base-person-label":"allow"}"#)
            .unwrap()
            .with_person_model(Pattern::new("absent").unwrap())
            .unwrap();
    let schema = RecordSchema::new(r#"{"id":["release-id",["QA-X 15"]],"note":"scan"}"#).unwrap();
    let mut session = engine.record_session(&schema).unwrap();
    let wire =
        json!({"id":"QA-X 15","note":format!("briar {}", "padding ".repeat(12))}).to_string();
    for iteration in 0..2 {
        let (doc, _) = session.process(&wire).unwrap();
        let output = doc.into_value();
        for key in ["id", "note"] {
            assert!(output[key].as_str().unwrap().starts_with("[EL_"));
        }
        assert_eq!(session.reused_fields(), iteration);
    }
}

#[test]
fn structural_and_output_only_hits_fail_closed() {
    let engine = engine(&["call_private", "user", "EL_", "field\"key"]);
    for wire in [
        r#"{"input":[{"type":"function_call_output","call_id":"call_private","output":"ok"}]}"#,
        r#"{"messages":[{"role":"user","content":"ok"}]}"#,
        r#"{"input":"x@example.invalid"}"#,
    ] {
        assert_eq!(engine.process(wire).err(), Some(Denial::Policy));
    }
    let schema = RecordSchema::new(r#"{"field\"key":"scan"}"#).unwrap();
    assert_eq!(
        engine
            .process_record(r#"{"field\"key":"ok"}"#, &schema)
            .err(),
        Some(Denial::Policy)
    );
}

#[test]
fn escaped_arguments_are_checked_after_decoding_and_pack_denial_still_wins() {
    let engine =
        Engine::new(r#"{"protected-terms":["key-42","x@example.invalid"],"base-email":"deny"}"#)
            .unwrap();
    let wire = json!({"input":[{"type":"function_call","call_id":"demo_1","name":"demo","arguments":r#"{"name":"key-\u00342"}"#}]});
    let (doc, _) = engine.process(&wire.to_string()).unwrap();
    let output = doc.into_value();
    assert!(output["input"][0]["arguments"]
        .as_str()
        .unwrap()
        .contains("[EL_"));
    assert_eq!(
        engine.process(r#"{"input":"x@example.invalid"}"#).err(),
        Some(Denial::Policy)
    );
}

#[test]
fn invalid_lists_and_excessive_overlap_do_not_fall_back() {
    for values in [
        json!([]),
        json!([" "]),
        json!(["a", "a"]),
        json!([42]),
        json!("allow"),
    ] {
        assert!(matches!(
            Engine::new(&json!({"protected-terms":values}).to_string()),
            Err(Denial::Configuration)
        ));
    }
    let engine = engine(&["a", "aa", "aaa", "aaaa"]);
    let input = json!({"input":"a".repeat(20000)});
    assert_eq!(
        engine.process(&input.to_string()).err(),
        Some(Denial::Limit)
    );
}
