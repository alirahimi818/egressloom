use egressloom::{
    offline::{Engine, RecordSchema, DEFAULT_POLICY},
    Denial,
};
use serde_json::json;

#[test]
fn nested_fields_mask_whole_strings_and_scan_notes() {
    let schema =
        RecordSchema::new(r#"{"people":[{"name":"mask","address":"mask","note":"scan"}]}"#)
            .unwrap();
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let input = json!({"people":[{"name":"Ada Example","address":"Weg 7, Teststadt","note":"To: demo@example.invalid"},{"name":"Léa Test","address":"Unit 42","note":"unchanged"}]});
    let (doc, vault) = engine.process_record(&input.to_string(), &schema).unwrap();
    let output = doc.into_value();
    for i in 0..2 {
        for key in ["name", "address"] {
            let token = output["people"][i][key].as_str().unwrap();
            assert!(token.starts_with("[EL_") && token.len() == 37);
            let mut display = vault.display();
            assert_eq!(
                display.push(token.as_bytes()).unwrap() + &display.finish().unwrap(),
                input["people"][i][key]
            );
        }
    }
    assert!(output["people"][0]["note"]
        .as_str()
        .unwrap()
        .starts_with("To: [EL_"));
    assert_eq!(output["people"][1]["note"], "unchanged");
}

#[test]
fn invalid_schema_or_shape_does_not_release_a_record() {
    for raw in [
        r#"{}"#,
        r#"{"a":"allow"}"#,
        r#"{"a":"mask","a":"scan"}"#,
        r#"{"a":[]}"#,
        r#"{"a":["deny","scan"]}"#,
        r#"["mask"]"#,
    ] {
        assert!(matches!(RecordSchema::new(raw), Err(Denial::Configuration)));
    }
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let schema = RecordSchema::new(r#"{"a":["mask"]}"#).unwrap();
    for raw in [
        r#"{}"#,
        r#"{"a":["ok",null]}"#,
        r#"{"a":[123]}"#,
        r#"{"a":"text"}"#,
        r#"{"a":[],"extra":"x"}"#,
        r#"{"a":[],"a":[]}"#,
        r#"{"b":[]}"#,
    ] {
        assert_eq!(
            engine.process_record(raw, &schema).err(),
            Some(Denial::Unsupported)
        );
    }
}

#[test]
fn policies_can_tighten_but_not_weaken_field_masks() {
    let schema = RecordSchema::new(r#"{"a":"mask"}"#).unwrap();
    let input = r#"{"a":"Contact: demo@example.invalid"}"#;
    for (action, denial) in [("deny", Denial::Policy), ("ask", Denial::ApprovalRequired)] {
        let engine = Engine::new(&json!({"base-email":action}).to_string()).unwrap();
        assert_eq!(engine.process_record(input, &schema).err(), Some(denial));
    }
    let engine = Engine::new(r#"{"base-email":"allow"}"#).unwrap();
    let (doc, _) = engine.process_record(input, &schema).unwrap();
    assert!(doc.into_value()["a"].as_str().unwrap().starts_with("[EL_"));
    let schema = RecordSchema::new(r#"{"a":"ask","z":"deny"}"#).unwrap();
    assert_eq!(
        engine
            .process_record(r#"{"a":"safe","z":"safe"}"#, &schema)
            .err(),
        Some(Denial::Policy)
    );
}

#[test]
fn masked_record_expansion_is_bounded() {
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let schema = RecordSchema::new(r#"{"a":["mask"]}"#).unwrap();
    for count in [1024, 1025] {
        let input = json!({"a":vec!["x"; count]});
        let result = engine.process_record(&input.to_string(), &schema);
        if count > 1024 {
            assert_eq!(result.err(), Some(Denial::Limit));
        } else {
            assert!(result.is_ok());
        }
    }
    let schema = RecordSchema::new(r#"{"a":["mask"],"b":"scan"}"#).unwrap();
    let input = json!({"a":vec!["x";1000],"b":"z".repeat(30000)}).to_string();
    assert!(input.len() < egressloom::decode::MAX_BYTES);
    assert_eq!(
        engine.process_record(&input, &schema).err(),
        Some(Denial::Limit)
    );
}

#[test]
fn record_masks_are_independent_of_language_and_field_spelling() {
    let profiles: serde_json::Value =
        serde_json::from_str(include_str!("generated/profiles/languages.json")).unwrap();
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    for words in profiles.as_object().unwrap().values() {
        let key = words["health"].as_str().unwrap();
        let schema = RecordSchema::new(&json!({(key):"mask"}).to_string()).unwrap();
        let value = words["text"][0].as_str().unwrap();
        let (doc, vault) = engine
            .process_record(&json!({(key):value}).to_string(), &schema)
            .unwrap();
        let body = doc.into_value();
        let token = body[key].as_str().unwrap();
        assert!(token.starts_with("[EL_"));
        let mut display = vault.display();
        assert_eq!(
            display.push(token.as_bytes()).unwrap() + &display.finish().unwrap(),
            value
        );
    }
}
