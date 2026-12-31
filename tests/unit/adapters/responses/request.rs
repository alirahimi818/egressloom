use super::*;
use crate::offline::DEFAULT_POLICY;

fn sample() -> Value {
    let messages: Vec<_> = (0..4).map(|i|json!({
        "role": if i<2 {"developer"} else {"user"}, "type":"message",
        "id":format!("msg_00000000-0000-0000-0000-00000000000{i}"),
        "content":[{"type":"input_text","text":"qa@"},{"type":"input_text","text":"example.invalid"}]
    })).collect();
    json!({"input":messages,"instructions":"B-AB 1234"})
}

#[test]
fn inspects_developer_user_and_instructions_together() {
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let original = sample();
    let (output, vault) = inspect_text(&engine, original.clone()).unwrap();
    for i in 0..4 {
        assert_eq!(output["input"][i]["role"], original["input"][i]["role"]);
        assert_eq!(output["input"][i]["id"], original["input"][i]["id"]);
        let text = &output["input"][i]["content"];
        assert_eq!(text[1]["text"], "");
        let token = text[0]["text"].as_str().unwrap();
        assert!(token.starts_with("[EL_"));
        assert_eq!(
            vault.display().push(token.as_bytes()).unwrap(),
            "qa@example.invalid"
        );
    }
    assert!(output["instructions"].as_str().unwrap().starts_with("[EL_"));
}

#[test]
fn rejects_attachment_unexpected_field_and_malformed_id() {
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    for (path, replacement) in [
        (
            "/input/0/content/0",
            json!({"type":"input_image","image_url":"data:"}),
        ),
        (
            "/input/1/content/0",
            json!({"type":"input_text","text":"ok","extra":true}),
        ),
        ("/input/2/role", json!("assistant")),
        ("/input/3/id", json!("msg_qa@example.invalid")),
    ] {
        let mut input = sample();
        *input.pointer_mut(path).unwrap() = replacement;
        assert!(inspect_text(&engine, input).is_err());
    }
}

#[test]
fn accepts_observed_sandbox_labels_only_with_read_only_metadata() {
    let id = "00000000-0000-0000-0000-000000000001";
    let window = format!("{id}:0");
    let mut inner = json!({
        "installation_id":id,"session_id":id,"thread_id":id,
        "agent_name":"/root","turn_id":id,"window_id":window,"window_number":0,
        "context_window_id":id,"request_kind":"turn","history_initialization":"new",
        "root_turn_id":id,"thread_source":"user","turn_trigger":"exec","sandbox":"seatbelt",
        "sandbox_mode":"read-only","auto_review_enabled":false,"node_repl_auto_review_required":false,
        "node_repl_disabled":false,"turn_started_at_unix_ms":1,"analytics_enabled":true,"model":"gpt-5"
    });
    let check = |turn: &Value| {
        metadata(&json!({"prompt_cache_key":id,"client_metadata":{
            "session_id":id,"thread_id":id,"x-codex-window-id":window,
            "originator":"codex_exec","root_turn_id":id,"turn_id":id,
            "x-codex-installation-id":id,"x-codex-turn-metadata":turn.to_string()
        }}))
    };
    for label in ["seatbelt", "seccomp"] {
        inner["sandbox"] = json!(label);
        assert!(check(&inner).is_ok());
        inner["sandbox_mode"] = json!("workspace-write");
        assert!(check(&inner).is_err());
        inner["sandbox_mode"] = json!("read-only");
    }
    for value in [json!("none"), json!("seccomp "), json!(null), json!(true)] {
        inner["sandbox"] = value;
        assert!(check(&inner).is_err());
    }
    inner.as_object_mut().unwrap().remove("sandbox");
    assert!(check(&inner).is_err());
}
