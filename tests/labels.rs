use egressloom::{
    detectors::PackDetector,
    engine::catalog::PACKS,
    offline::{Engine, DEFAULT_POLICY},
    Denial,
};
use serde_json::{json, Value};

#[test]
fn every_registered_label_preserves_separators_and_restores_exactly() {
    let languages: Value =
        serde_json::from_str(include_str!("generated/profiles/languages.json")).unwrap();
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    for pack in PACKS {
        let spec: Value = serde_json::from_str(pack.source).unwrap();
        let Some(labels) = spec["labels"].as_object() else {
            continue;
        };
        assert_eq!(
            labels.keys().collect::<Vec<_>>(),
            languages.as_object().unwrap().keys().collect::<Vec<_>>()
        );
        for alternatives in labels.values() {
            for name in alternatives.as_array().unwrap() {
                let name = name.as_str().unwrap();
                let text = format!("🧪\r\n{name}\t:  Jean-Luc Éxample  | {name}=Łódź 7; status=ok");
                let (doc, vault) = engine.process(&json!({"input":text}).to_string()).unwrap();
                let value = doc.into_value();
                let output = value["input"].as_str().unwrap();
                assert_eq!(output.matches("[EL_").count(), 2);
                assert!(output.starts_with(&format!("🧪\r\n{name}\t:  [EL_")));
                assert!(output.contains(&format!("]  | {name}=[EL_")));
                assert!(output.ends_with("]; status=ok"));
                let mut stream = vault.display();
                let restored = stream.push(output.as_bytes()).unwrap() + &stream.finish().unwrap();
                assert_eq!(restored, text);
            }
        }
    }
}

#[test]
fn mixed_labels_work_across_text_parts_and_obey_stricter_policies() {
    let wire = json!({"messages":[{"role":"user","content":[
        {"type":"text","text":"FULL  NA"},
        {"type":"text","text":"ME: Alex Example; Anschrift: Test"},
        {"type":"text","text":"weg 7, Teststadt\nOK"}
    ]}]})
    .to_string();
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let (doc, _) = engine.process(&wire).unwrap();
    let body = doc.into_value();
    let parts = &body["messages"][0]["content"];
    assert_eq!(parts[0]["text"], "FULL  NA");
    assert_eq!(
        parts[1]["text"].as_str().unwrap().matches("[EL_").count(),
        2
    );
    assert_eq!(parts[2]["text"], "\nOK");
    for (policy, expected) in [
        (r#"{"base-person-label":"ask"}"#, Denial::ApprovalRequired),
        (
            r#"{"base-person-label":"ask","base-address-label":"deny"}"#,
            Denial::Policy,
        ),
    ] {
        assert_eq!(
            Engine::new(policy).unwrap().process(&wire).err(),
            Some(expected)
        );
    }
}

#[test]
fn overlapping_email_is_still_checked_and_replaced_only_once() {
    let wire = r#"{"input":"Full name: Demo <qa@example.invalid>"}"#;
    let (doc, _) = Engine::new(DEFAULT_POLICY).unwrap().process(wire).unwrap();
    let body = doc.into_value();
    let output = body["input"].as_str().unwrap();
    assert_eq!(output.len(), "Full name: ".len() + 37);
    assert_eq!(
        Engine::new(r#"{"base-email":"deny"}"#)
            .unwrap()
            .process(wire)
            .err(),
        Some(Denial::Policy)
    );
}

#[test]
fn malformed_label_definitions_fail_closed() {
    for spec in [
        json!({"labels":{}}),
        json!({"labels":{"en":[""]}}),
        json!({"labels":{"en":["A|B"]}}),
        json!({"labels":{"en":["Full name"]},"pattern":"."}),
        json!({"labels":{"en":["Name"]},"validator":"luhn"}),
    ] {
        assert!(matches!(
            PackDetector::compile(&spec),
            Err(Denial::Configuration)
        ));
    }
}

#[test]
fn prose_names_and_address_continuations_keep_unrelated_lines() {
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let text="Please contact Léa Test-Smith.\nAnschrift: Testweg 3\r\nWohnung 9\r\n12345 Teststadt\r\nStatus: pending";
    let (doc, vault) = engine.process(&json!({"input":text}).to_string()).unwrap();
    let value = doc.into_value();
    let out = value["input"].as_str().unwrap();
    assert_eq!(out.matches("[EL_").count(), 2);
    assert!(out.starts_with("Please contact [EL_") && out.ends_with("]\r\nStatus: pending"));
    assert!(!out.contains("Wohnung") && !out.contains("Teststadt") && !out.contains("Smith"));
    let mut display = vault.display();
    assert_eq!(
        display.push(out.as_bytes()).unwrap() + &display.finish().unwrap(),
        text
    );
}
