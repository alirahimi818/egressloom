use super::*;
use crate::offline::DEFAULT_POLICY;

fn sample() -> Value {
    let identity = json!({
        "device_id":"a".repeat(64),"account_uuid":"",
        "session_id":"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee"
    });
    let cached =
        |text: &str| json!({"type":"text","text":text,"cache_control":{"type":"ephemeral"}});
    json!({
        "model":"claude-test", "tools":[], "metadata":{"user_id":identity.to_string()},
        "messages":[{"role":"user","content":[
            {"type":"text","text":format!("{REMINDER_START}2027-01-01{REMINDER_END}")},
            cached("Check qa@example.invalid / B-AB 1234!")
        ]}],
        "system":[
            {"type":"text","text":"x-anthropic-billing-header: cc_version=2.1.190.e75; cc_entrypoint=sdk-cli;"},
            cached(SDK),cached("Synthetic test.")
        ],
        "max_tokens":1024,"output_config":{"effort":"high"},"stream":true
    })
}

#[test]
fn strips_fixture_metadata_and_restores_only_the_prompt() {
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let (body, vault) = protect(&engine, &sample().to_string()).unwrap();
    let masked = body["messages"][0]["content"][0]["text"].as_str().unwrap();
    assert!(!masked.contains("qa@example.invalid") && !masked.contains("B-AB 1234"));
    assert_eq!(
        body,
        json!({
            "model":"claude-test","system":"Synthetic test.","max_tokens":1024,"stream":true,
            "messages":[{"role":"user","content":[{"type":"text","text":masked}]}]
        })
    );
    assert_eq!(
        vault.display().push(masked.as_bytes()).unwrap(),
        "Check qa@example.invalid / B-AB 1234!"
    );
    let deny = Engine::new(r#"{"base-email":"deny"}"#).unwrap();
    assert_eq!(
        protect(&deny, &sample().to_string()).err(),
        Some(Denial::Policy)
    );
}

#[test]
fn rejects_extra_fields_tools_identity_drift_and_context_edits() {
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    for (path, replacement) in [
        ("/stream", json!(false)),
        ("/tools", json!([{"name":"read"}])),
        (
            "/metadata/user_id",
            json!(r#"{"device_id":"a","device_id":"b"}"#),
        ),
        ("/system/0/text", json!("private@example.invalid")),
        ("/system/2/text", json!("Other instructions")),
        ("/messages/0/content/0/text", json!("user context")),
        ("/messages/0/content/1/type", json!("image")),
        ("/messages/0/role", json!("assistant")),
        (
            "/messages/0/content/1/cache_control",
            json!({"type":"ephemeral","extra":1}),
        ),
    ] {
        let mut body = sample();
        *body.pointer_mut(path).unwrap() = replacement;
        assert!(protect(&engine, &body.to_string()).is_err(), "{path}");
    }
    let mut body = sample();
    body["messages"][0]["content"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"text","text":"extra"}));
    assert!(protect(&engine, &body.to_string()).is_err());
    let mut body = sample();
    body["extra"] = json!("unsupported");
    assert!(protect(&engine, &body.to_string()).is_err());
}
