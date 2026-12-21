//! OpenCode lab/sample: one system message followed by one or two user
//! messages. The separate grep mode pins one read-only synthetic tool cycle.
use crate::{decode, offline::Engine, vault::Vault, Denial};
use serde_json::{json, Value};

pub fn protect(engine: &Engine, input: &str) -> Result<(Value, Vault), Denial> {
    let mut envelope = decode::parse(input)?;
    let messages = envelope
        .as_object_mut()
        .and_then(|object| object.remove("messages"))
        .ok_or(Denial::Unsupported)?;
    if envelope
        != json!({
            "model":"sample",
            "max_tokens":32000,
            "stream":true,
            "stream_options":{"include_usage":true}
        })
    {
        return Err(Denial::Unsupported);
    }

    // The offline policy is role-independent. Project only validated text into
    // its user-message shape and restore the fixed system role after inspection.
    // One engine call keeps the policy decision and vault scoped to this request.
    let mut document = json!({});
    document["messages"] = messages;
    let parts = document["messages"]
        .as_array_mut()
        .filter(|parts| (2..=3).contains(&parts.len()))
        .ok_or(Denial::Unsupported)?;
    for (i, message) in parts.iter().enumerate() {
        let role = if i == 0 { "system" } else { "user" };
        if message["role"] != role
            || !message["content"].is_string()
            || !message.as_object().is_some_and(|fields| fields.len() == 2)
        {
            return Err(Denial::Unsupported);
        }
    }
    parts[0]["role"] = json!("user");
    let (release, vault) = engine.process(&document.to_string())?;
    let mut output = release.into_value();
    output["messages"][0]["role"] = json!("system");
    envelope["messages"] = output["messages"].take();
    if envelope.to_string().len() > decode::MAX_BYTES {
        return Err(Denial::Limit);
    }
    Ok((envelope, vault))
}

const GREP_SCHEMA: &str = include_str!("grep.json");
const CALL_ID: &str = "call_one";

fn grep_call() -> Value {
    json!({"role":"assistant","content":"","tool_calls":[{
        "id":CALL_ID, "type":"function",
        "function":{"name":"grep","arguments":r#"{"pattern":"vehicle","include":"fixture.txt"}"#}
    }]})
}

/// Opt-in fixture only. Schema descriptions and arguments are pinned constants,
/// not free-form channels. Never accept arbitrary model-selected operations.
pub fn protect_grep(engine: &Engine, input: &str) -> Result<(Value, Vault), Denial> {
    let mut body = decode::parse(input)?;
    let count = body["messages"]
        .as_array()
        .ok_or(Denial::Unsupported)?
        .len();
    if count == 3 && body["messages"][1]["content"] == "Generate a title for this conversation:\n" {
        return protect(engine, input);
    }
    let schema = decode::parse(GREP_SCHEMA)?;
    if !matches!(count, 2 | 4) || body["tools"] != schema || body["tool_choice"] != "auto" {
        return Err(Denial::Unsupported);
    }
    let envelope = body.as_object_mut().ok_or(Denial::Unsupported)?;
    envelope.remove("tools");
    envelope.remove("tool_choice");
    if count == 4 {
        let messages = body["messages"].as_array_mut().ok_or(Denial::Unsupported)?;
        if messages[2] != grep_call()
            || messages[3]["role"] != "tool"
            || messages[3]["tool_call_id"] != CALL_ID
        {
            return Err(Denial::Unsupported);
        }
        messages.remove(2);
        // Keep the output in the same scan and vault as the prompt. protect
        // rejects any unaccounted fields or non-text content after projection.
        let tool = messages[2].as_object_mut().ok_or(Denial::Unsupported)?;
        tool.remove("tool_call_id");
        tool.insert("role".into(), json!("user"));
    }
    let (mut output, vault) = protect(engine, &body.to_string())?;
    if count == 4 {
        let messages = output["messages"]
            .as_array_mut()
            .ok_or(Denial::Unsupported)?;
        messages[2]["role"] = json!("tool");
        messages[2]["tool_call_id"] = json!(CALL_ID);
        messages.insert(2, grep_call());
    }
    output["tools"] = schema;
    output["tool_choice"] = json!("auto");
    if output.to_string().len() > decode::MAX_BYTES {
        return Err(Denial::Limit);
    }
    Ok((output, vault))
}

#[cfg(test)]
#[path = "../../../tests/unit/adapters/chat/request.rs"]
mod tests;
