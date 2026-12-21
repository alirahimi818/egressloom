use super::*;
use crate::offline::DEFAULT_POLICY;

fn sample() -> Value {
    json!({
        "model":"sample", "max_tokens":32000, "stream":true,
        "stream_options":{"include_usage":true},
        "messages":[
            {"role":"system","content":"qa@example.invalid"},
            {"role":"user","content":"B-AB 1234"}
        ]
    })
}

#[test]
fn one_vault_covers_every_message_including_system() {
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let mut input = sample();
    input["messages"]
        .as_array_mut()
        .unwrap()
        .push(json!({"role":"user","content":"safe"}));
    let (mut output, vault) = protect(&engine, &input.to_string()).unwrap();
    for i in 0..2 {
        let masked = output["messages"][i]["content"].as_str().unwrap();
        assert!(masked.starts_with("[EL_"));
        let restored = vault.display().push(masked.as_bytes()).unwrap();
        output["messages"][i]["content"] = Value::String(restored);
    }
    assert_eq!(output, input);
}

#[test]
fn rejects_unknown_fields_and_unsupported_modes() {
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    for (path, replacement) in [
        ("/model", json!("different")),
        ("/stream", json!(false)),
        ("/stream_options", json!({"include_usage":true,"extra":42})),
        ("/messages/1/role", json!("assistant")),
        ("/messages/0/content", json!([{"type":"image"}])),
    ] {
        let mut input = sample();
        *input.pointer_mut(path).unwrap() = replacement;
        assert!(matches!(
            protect(&engine, &input.to_string()),
            Err(Denial::Unsupported)
        ));
    }
    let mut input = sample();
    input["messages"][1]["extra"] = json!("unknown");
    assert!(protect(&engine, &input.to_string()).is_err());
    let mut input = sample();
    input["tools"] = json!([]);
    assert!(protect(&engine, &input.to_string()).is_err());
}

#[test]
fn blocked_system_text_bars_entire_request() {
    let engine = Engine::new(r#"{"base-email":"deny"}"#).unwrap();
    assert!(matches!(
        protect(&engine, &sample().to_string()),
        Err(Denial::Policy)
    ));
}

fn grep_fixture() -> Value {
    let mut input = sample();
    input["tools"] = decode::parse(GREP_SCHEMA).unwrap();
    input["tool_choice"] = json!("auto");
    input["messages"].as_array_mut().unwrap().extend([
        grep_call(),
        json!({"role":"tool","tool_call_id":CALL_ID,"content":"vehicle=B-AB 1234"}),
    ]);
    input
}

#[test]
fn grep_is_opt_in_and_inspects_the_tool_result() {
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let mut input = grep_fixture();
    input["messages"][1]["content"] = json!("safe");
    assert!(protect(&engine, &input.to_string()).is_err());
    let (output, vault) = protect_grep(&engine, &input.to_string()).unwrap();
    assert_eq!(output["messages"][2], grep_call());
    assert_eq!(output["messages"][3]["tool_call_id"], CALL_ID);
    let text = output["messages"][3]["content"].as_str().unwrap();
    assert!(text.starts_with("vehicle=[EL_"));
    assert_eq!(
        vault.display().push(text.as_bytes()).unwrap(),
        "vehicle=B-AB 1234"
    );
    let deny = Engine::new(r#"{"de-plate":"deny"}"#).unwrap();
    assert!(matches!(
        protect_grep(&deny, &input.to_string()),
        Err(Denial::Policy)
    ));
}

#[test]
fn grep_rejects_schema_drift_and_broken_linkage() {
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    for path in [
        "/tools/0/function/description",
        "/messages/2/tool_calls/0/function/arguments",
        "/messages/2/tool_calls/0/id",
        "/messages/3/tool_call_id",
        "/messages/2/content",
    ] {
        let mut input = grep_fixture();
        *input.pointer_mut(path).unwrap() = json!("unexpected");
        assert!(protect_grep(&engine, &input.to_string()).is_err());
    }
}
