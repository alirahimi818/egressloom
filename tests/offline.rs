//! Independent synthetic request and trusted-display checks for the offline slice.
use egressloom::{offline::Engine, Denial};
use serde_json::json;

const MASK: &str = r#"{"base-email":"mask","de-plate":"mask"}"#;

#[test]
fn rejects_bad_config_and_incomplete_inputs() {
    for config in [
        "{}",
        r#"{"base-email":"mask","de-plate":"ignore"}"#,
        r#"{"base-email":"mask","de-plate":"mask","unknown":"allow"}"#,
        r#"{"base-email":"deny","base-email":"mask","de-plate":"mask"}"#,
        r#"{"base-email":false,"de-plate":"mask"}"#,
    ] {
        assert_eq!(Engine::new(config).err(), Some(Denial::Configuration));
    }
    let engine = Engine::new(MASK).unwrap();
    for input in [
        r#"{"input":"qa@example.invalid","input":"safe"}"#,
        r#"{"input":"qa@example.invalid","extra":true}"#,
        r#"{"input":"qa@example.invalid""#,
    ] {
        assert!(engine.process(input).is_err());
    }
}

#[test]
fn stricter_findings_prevent_partial_release_in_either_order() {
    for action in ["ask", "deny"] {
        let config = json!({"base-email":"mask", "de-plate":action});
        let engine = Engine::new(&config.to_string()).unwrap();
        for (first, last) in [
            ("qa@example.invalid", "B-AB 1234"),
            ("B-AB 1234", "qa@example.invalid"),
        ] {
            let input = json!({"input":first,"instructions":last});
            let denial = engine.process(&input.to_string()).err();
            assert_eq!(
                denial,
                Some(if action == "ask" {
                    Denial::ApprovalRequired
                } else {
                    Denial::Policy
                })
            );
        }
    }
    let engine = Engine::new(r#"{"base-email":"allow","de-plate":"mask"}"#).unwrap();
    let input = json!({"input":"qa@example.invalid"});
    let (doc, _) = engine.process(&input.to_string()).unwrap();
    assert_eq!(doc.into_value(), input);
}

#[test]
fn mapping_is_unique_per_request_and_never_resolves_foreign_tokens() {
    let engine = Engine::new(MASK).unwrap();
    let input = r#"{"input":"qa@example.invalid"}"#;
    let (a, _first) = engine.process(input).unwrap();
    let (b, second) = engine.process(input).unwrap();
    let foreign = a.into_value();
    assert_ne!(foreign, b.into_value());
    let mut stream = second.display();
    let bytes = foreign["input"].as_str().unwrap().as_bytes();
    let mut text = stream.push(bytes).unwrap();
    text.push_str(&stream.finish().unwrap());
    assert_eq!(text.as_bytes(), bytes);
}

#[test]
fn generated_structure_and_byte_splits() {
    // 200 distinct structured requests, each reconstructed at every byte boundary
    // of a 49-byte response: 10,000 checks, including empty chunks and split UTF-8.
    let engine = Engine::new(MASK).unwrap();
    for i in 0..200 {
        let secret = if i % 2 == 0 {
            format!("qa+{i}@example.invalid")
        } else {
            format!("B-AB {}", i + 1)
        };
        let split = 1 + (i / 2) % (secret.len() - 1);
        let message = |left: &str, right: &str| {
            json!({"messages":[{"role":"user","content":[
                {"type":"text","text":format!("🧪 {left}")},
                {"type":"text","text":format!("{right} end")}
            ]}]})
        };
        let request = message(&secret[..split], &secret[split..]);
        let (doc, vault) = engine.process(&request.to_string()).unwrap();
        let body = doc.into_value();
        let token = body["messages"][0]["content"][0]["text"]
            .as_str()
            .unwrap()
            .strip_prefix("🧪 ")
            .unwrap();
        let id = token
            .strip_prefix("[EL_")
            .unwrap()
            .strip_suffix(']')
            .unwrap();
        assert_eq!(id.len(), 32);
        assert!(id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
        assert_eq!(body, message(token, ""));
        let response = format!("💡 {token}Grüße");
        let expected = format!("💡 {secret}Grüße");
        assert_eq!(response.len(), 49);
        for at in 0..=response.len() {
            let (left, right) = response.as_bytes().split_at(at);
            let mut stream = vault.display();
            let mut restored = stream.push(left).unwrap();
            restored.push_str(&stream.push(right).unwrap());
            restored.push_str(&stream.finish().unwrap());
            assert_eq!(restored, expected, "request {i}, split {at}");
        }
    }
}

#[test]
fn denial_wins_over_pending_approval_and_omissions_still_mask() {
    let both = r#"{"input":"qa@example.invalid","instructions":"B-AB 1234"}"#;
    for policy in [
        r#"{"base-email":"ask","de-plate":"deny"}"#,
        r#"{"base-email":"deny","de-plate":"ask"}"#,
    ] {
        let engine = Engine::new(policy).unwrap();
        assert_eq!(engine.process(both).err(), Some(Denial::Policy));
    }
    let engine = Engine::new(r#"{"base-email":"allow"}"#).unwrap();
    let (doc, _) = engine.process(both).unwrap();
    let body = doc.into_value();
    assert_eq!(body["input"], "qa@example.invalid");
    assert!(body["instructions"].as_str().unwrap().starts_with("[EL_"));
}
