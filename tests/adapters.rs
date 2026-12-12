use egressloom::{adapters::protect, detectors::Pattern, Action, Denial};
use serde_json::{json, Value};

fn mask(input: Value) -> Result<Value, Denial> {
    let detector = Pattern::new("Thomas Müller|secret").unwrap();
    protect(input, &[&detector], Action::Mask)
}

#[test]
fn logical_text_across_every_character_boundary() {
    let name = "Thomas Müller";
    for (i, _) in name.char_indices().skip(1) {
        let input = json!({"messages":[{"role":"user","content":[
            {"type":"text","text":format!("Hi {}", &name[..i])},
            {"type":"text","text":format!("{}!", &name[i..])}
        ]}]});
        let result = mask(input.clone()).unwrap();
        assert_eq!(
            result["messages"][0]["content"],
            json!([
                {"type":"text","text":"Hi [MASKED]"},{"type":"text","text":"!"}
            ])
        );
        assert_eq!(mask(input).unwrap(), result);
    }
    let safe = json!({"input":[{"role":"user","content":[
        {"type":"input_text","text":"Hello "},{"type":"input_text","text":"friend"}
    ]}]});
    assert_eq!(mask(safe.clone()).unwrap(), safe);
}

#[test]
fn arguments_are_decoded_before_matching() {
    let call = |args: &str| json!({"input":[{"type":"function_call","name":"demo","call_id":"t","arguments":args}]});
    assert_eq!(
        mask(call(r#"{"name":"Thomas M\u00fcller"}"#)).unwrap(),
        call(r#"{"name":"[MASKED]"}"#)
    );
    let safe = call(r#"{ "name": "good" }"#);
    assert_eq!(mask(safe.clone()).unwrap(), safe);
    for args in [
        "{",
        "null",
        r#"{"name":"secret","name":"ok"}"#,
        r#"{"name":["secret"]}"#,
    ] {
        assert!(mask(call(args)).is_err());
    }
}

#[test]
fn structural_fields_and_unknown_content_fail_closed() {
    for unsafe_input in [
        json!({"messages":[{"role":"tool","tool_call_id":"secret","content":"safe"}]}),
        json!({"input":"hello","tools":[{"type":"function","name":"secret","description":"safe"}]}),
        json!({"messages":[{"role":"user","content":"secret"},{"role":"user","content":false}]}),
        json!({"input":"hello","metadata":{"secret":"ok"}}),
        json!({"input":"hello","messages":[]}),
        json!({"input":[{"role":"user","content":[{"type":"input_image","text":"secret"}]}]}),
        json!({"input":[]}),
        json!(null),
        json!({"input":[false]}),
    ] {
        assert!(mask(unsafe_input).is_err());
    }
    let detector = Pattern::new("secret").unwrap();
    assert_eq!(
        protect(
            json!({"input":"hello","instructions":"secret"}),
            &[&detector],
            Action::Deny
        ),
        Err(Denial::Policy)
    );
}

#[test]
fn safe_parts_stay_in_place_around_multiple_matches() {
    let message = |parts: &[&str]| {
        let content: Vec<_> = parts
            .iter()
            .map(|t| json!({"type":"text","text":t}))
            .collect();
        json!({"messages":[{"role":"user","content":content}]})
    };
    assert_eq!(
        mask(message(&["Hello ", "sec", "", "ret!", "secret", " end"])).unwrap(),
        message(&["Hello ", "[MASKED]", "", "!", "[MASKED]", " end"])
    );
}
