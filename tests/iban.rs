use egressloom::{
    offline::{Engine, DEFAULT_POLICY},
    Denial,
};
use serde_json::json;

#[test]
fn iban_is_one_reversible_mask_across_every_character_boundary() {
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    // Includes deliberately invalid checksums. Privacy is not account validation.
    for sep in ["", " ", "-", "\u{a0}", "\u{202f}", "\t"] {
        let value = ["de00", "4111", "1111", "1111", "1111", "42"].join(sep);
        for (split, _) in value.char_indices().skip(1) {
            let input = json!({"messages":[{"role":"user","content":[
                {"type":"text","text":format!("Pay: {}",&value[..split])},
                {"type":"text","text":format!("{}.",&value[split..])}
            ]}]});
            let (doc, vault) = engine.process(&input.to_string()).unwrap();
            let body = doc.into_value();
            let parts = &body["messages"][0]["content"];
            assert_eq!(parts[1]["text"], ".");
            let token = parts[0]["text"]
                .as_str()
                .unwrap()
                .strip_prefix("Pay: ")
                .unwrap();
            assert!(token.starts_with("[EL_") && token.ends_with(']') && token.len() == 37);
            let mut display = vault.display();
            assert_eq!(
                display.push(token.as_bytes()).unwrap() + &display.finish().unwrap(),
                value
            );
        }
    }
}

#[test]
fn iban_policy_is_independent_of_card_approval() {
    let wire = r#"{"input":"IBAN: DE00 1234 5678 9012 3456 78"}"#;
    for (action, expected) in [("deny", Denial::Policy), ("ask", Denial::ApprovalRequired)] {
        let config = json!({"finance-card":"allow","finance-iban":action});
        assert_eq!(
            Engine::new(&config.to_string())
                .unwrap()
                .process(wire)
                .err(),
            Some(expected)
        );
    }
    let engine = Engine::new(r#"{"base-email":"allow"}"#).unwrap();
    assert!(!engine
        .process(wire)
        .unwrap()
        .0
        .into_value()
        .to_string()
        .contains("DE00"));
}
