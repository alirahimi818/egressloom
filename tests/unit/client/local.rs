use super::*;
use serde_json::json;

#[test]
fn the_local_sink_never_echoes_arbitrary_payloads() {
    let a = format!("[EL_{}]", "a".repeat(32));
    let b = format!("[EL_{}]", "b".repeat(32));
    for (mode, body) in [
        (
            Mode::Claude,
            json!({"messages":[{"content":[{"text":format!("{a} / {b}")}]}]}),
        ),
        (
            Mode::Codex,
            json!({"input":[null,null,null,{"content":[{"text":format!("{a} / {b}")}]}]}),
        ),
        (
            Mode::Text,
            json!({"messages":[{"content":format!("\"Check {a} and {b}\"")}]}),
        ),
    ] {
        assert!(reply(mode, &body).is_ok());
        let mut leaked = body.clone();
        leaked["extra"] = json!("qa@example.invalid");
        assert_eq!(reply(mode, &leaked), Err(403));
        let duplicate = serde_json::from_str(&body.to_string().replace(&b, &a)).unwrap();
        assert_eq!(reply(mode, &duplicate), Err(403));
        assert!(reply(mode, &json!({})).is_err());
    }
}
