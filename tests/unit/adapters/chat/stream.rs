use super::*;
use serde_json::json;

fn event(delta: Value, reason: Option<&str>) -> String {
    let chunk = json!({"object":"chat.completion.chunk","id":"demo","model":"sample","created":1,
        "choices":[{"index":0,"delta":delta,"finish_reason":reason}]});
    format!("data: {chunk}\n\n")
}

#[test]
fn restores_split_display_only_and_escapes_control_characters() {
    let mut vault = Vault::new();
    let token = vault.issue("Müller\n\ndata: [DONE]").unwrap();
    let wire = event(json!({"role":"assistant"}), None)
        + &event(json!({"content":&token[..12]}), None)
        + &event(json!({"content":&token[12..]}), None)
        + &event(json!({}), Some("stop"))
        + "data: [DONE]\n\n";
    let result = restore(&vault, wire.replace('\n', "\r\n").as_bytes()).unwrap();
    let text = String::from_utf8(result).unwrap();
    assert!(text.contains(r#"Müller\n\ndata: [DONE]"#));
    assert_eq!(text.matches("data: [DONE]\n\n").count(), 1);
    assert!(!text.contains(&token));
}

#[test]
fn rejects_all_truncations_and_invalid_event_sequences() {
    let vault = Vault::new();
    let start = event(json!({"content":"hi"}), None);
    let stop = event(json!({}), Some("stop"));
    let done = "data: [DONE]\n\n";
    let valid = format!("{start}{stop}{done}");
    assert!(restore(&vault, valid.as_bytes()).is_ok());
    for len in 0..valid.len() {
        assert!(restore(&vault, &valid.as_bytes()[..len]).is_err());
    }
    for invalid in [
        format!("{start}{done}"),
        format!("{start}{stop}{stop}{done}"),
        format!("{valid}{done}"),
        format!("{start}{stop}{start}{done}"),
        format!("{start}{}{done}", stop.replace("demo", "other")),
        valid.replace("\"index\":0", "\"index\":1"),
        valid.replace("\"content\":\"hi\"", "\"tool_calls\":[]"),
        valid.replace(
            "\"content\":\"hi\"",
            "\"content\":\"hi\",\"function_call\":{}",
        ),
        valid.replace("\"content\":\"hi\"", "\"content\":\"hi\",\"content\":\"x\""),
    ] {
        assert!(restore(&vault, invalid.as_bytes()).is_err());
    }
    assert_eq!(restore(&vault, &vec![0; MAX_BODY + 1]), Err(Denial::Limit));
}

#[test]
fn only_the_fixed_unsplit_grep_fixture_is_executable() {
    let args = r#"{"pattern":"vehicle","include":"fixture.txt"}"#;
    let call = |arguments: &str| {
        event(
            json!({"role":"assistant","tool_calls":[{
                "index":0,"id":"call_one","type":"function",
                "function":{"name":"grep","arguments":arguments}
            }]}),
            None,
        )
    };
    let wire = |start: String| {
        (start + &event(json!({}), Some("tool_calls")) + "data: [DONE]\n\n")
            .replace("\"id\":\"demo\"", "\"id\":\"chatcmpl-demo\"")
    };
    let valid = wire(call(args));
    assert_eq!(grep_call(valid.as_bytes()).unwrap(), valid.as_bytes());
    assert!(restore(&Vault::new(), valid.as_bytes()).is_err());
    let fragment = event(
        json!({"tool_calls":[{"index":0,"function":{"arguments":&args[10..]}}]}),
        None,
    );
    for bad in [
        valid.replace("grep", "shell"),
        valid.replace("call_one", "call_two"),
        valid.replace("fixture.txt", "**/*"),
        valid.replace("vehicle", "[EL_00000000000000000000000000000000]"),
        valid.replace("\"role\":", "\"content\":\"hi\",\"role\":"),
        wire(call(
            r#"{"pattern":"vehicle","include":"fixture.txt","path":".."}"#,
        )),
        wire(call(&args[..10]) + &fragment),
        valid.replace("data: [DONE]\n\n", ""),
        format!("{valid}{valid}"),
    ] {
        assert!(grep_call(bad.as_bytes()).is_err());
    }
}
