//! Bounded, buffered Chat Completions SSE subsets for display and one fixed lab tool.
//! Do not return any bytes until both the stop chunk and terminal event validate.
use crate::{decode, vault::Vault, Denial};
use serde_json::Value;
use zeroize::Zeroizing;

const MAX_BODY: usize = 1024 * 1024;

fn fields(value: &Value, allowed: &[&str]) -> Result<(), Denial> {
    let object = value.as_object().ok_or(Denial::Unsupported)?;
    if object.keys().any(|key| !allowed.contains(&key.as_str())) {
        return Err(Denial::Unsupported);
    }
    Ok(())
}

fn append(out: &mut Vec<u8>, chunk: &Value) -> Result<(), Denial> {
    out.extend_from_slice(b"data: ");
    serde_json::to_writer(&mut *out, chunk).map_err(|_| Denial::Unsupported)?;
    out.extend_from_slice(b"\n\n");
    if out.len() > MAX_BODY {
        return Err(Denial::Limit);
    }
    Ok(())
}

/// The caller must guarantee a trusted, non-executable display consumer.
pub fn restore(vault: &Vault, body: &[u8]) -> Result<Vec<u8>, Denial> {
    if body.len() > MAX_BODY {
        return Err(Denial::Limit);
    }
    let wire = std::str::from_utf8(body)
        .map_err(|_| Denial::Unsupported)?
        .replace("\r\n", "\n");
    if wire.contains('\r') || !wire.ends_with("\n\n") {
        return Err(Denial::Unsupported);
    }
    let mut display = Some(vault.display());
    let mut identity = None;
    let mut output = Zeroizing::new(Vec::new());
    let mut events = wire.split_terminator("\n\n");
    while let Some(event) = events.next() {
        let data = event.strip_prefix("data:").ok_or(Denial::Unsupported)?;
        let data = data.strip_prefix(' ').unwrap_or(data);
        if data.contains('\n') {
            return Err(Denial::Unsupported);
        }
        if data == "[DONE]" {
            if display.is_some() || events.next().is_some() {
                return Err(Denial::Unsupported);
            }
            output.extend_from_slice(b"data: [DONE]\n\n");
            if output.len() > MAX_BODY {
                return Err(Denial::Limit);
            }
            return Ok(std::mem::take(&mut *output));
        }
        let mut chunk = decode::parse(data)?;
        fields(&chunk, &["object", "id", "model", "created", "choices"])?;
        if chunk["object"] != "chat.completion.chunk"
            || chunk.get("id").is_some_and(|v| !v.is_string())
            || chunk.get("created").is_some_and(|v| !v.is_u64())
            || chunk.get("model").is_some_and(|v| !v.is_string())
            || chunk["choices"].as_array().map(Vec::len) != Some(1)
        {
            return Err(Denial::Unsupported);
        }
        let first = identity.is_none();
        let metadata = ["id", "model", "created"].map(|k| chunk.get(k).cloned());
        if identity.as_ref().is_some_and(|old| old != &metadata) {
            return Err(Denial::Unsupported);
        }
        identity = Some(metadata);
        let choice = &mut chunk["choices"][0];
        fields(choice, &["index", "delta", "finish_reason"])?;
        if choice["index"] != 0 {
            return Err(Denial::Unsupported);
        }
        match choice.get("finish_reason") {
            Some(Value::Null) => {
                let stream = display.as_mut().ok_or(Denial::Unsupported)?;
                let delta = &mut choice["delta"];
                fields(delta, &["role", "content"])?;
                if let Some(role) = delta.get("role") {
                    if !first || role != "assistant" {
                        return Err(Denial::Unsupported);
                    }
                } else if delta.get("content").is_none() {
                    return Err(Denial::Unsupported);
                }
                if let Some(content) = delta.get_mut("content") {
                    let text = content.as_str().ok_or(Denial::Unsupported)?;
                    *content = Value::String(stream.push(text.as_bytes())?);
                }
            }
            Some(reason) if reason == "stop" && !first => {
                fields(&choice["delta"], &[])?;
                let tail = display.take().ok_or(Denial::Unsupported)?.finish()?;
                if !tail.is_empty() {
                    let mut extra = chunk.clone();
                    extra["choices"][0]["finish_reason"] = Value::Null;
                    extra["choices"][0]["delta"]["content"] = tail.into();
                    append(&mut output, &extra)?;
                }
            }
            _ => return Err(Denial::Unsupported),
        }
        append(&mut output, &chunk)?;
    }
    Err(Denial::Unsupported)
}

/// Permit only the complete, fixed OpenCode lab call. No vault or restoration:
/// tools are executable consumers, not trusted display channels.
pub fn grep_call(body: &[u8]) -> Result<Vec<u8>, Denial> {
    use serde_json::json;

    if body.len() > decode::MAX_BYTES {
        return Err(Denial::Limit);
    }
    let wire = std::str::from_utf8(body)
        .map_err(|_| Denial::Unsupported)?
        .replace("\r\n", "\n");
    let mut frames = wire.split("\n\n");
    let expected = [
        json!({"index":0,"finish_reason":null,"delta":{
            "role":"assistant",
            "tool_calls":[{"index":0,"id":"call_one","type":"function",
                "function":{"name":"grep","arguments":r#"{"pattern":"vehicle","include":"fixture.txt"}"#}}]
        }}),
        json!({"index":0,"finish_reason":"tool_calls","delta":{}}),
    ];
    let mut output = Vec::new();
    for choice in expected {
        let data = frames
            .next()
            .and_then(|frame| frame.strip_prefix("data:"))
            .ok_or(Denial::Unsupported)?;
        if data.contains(['\n', '\r']) {
            return Err(Denial::Unsupported);
        }
        let chunk = json!({"object":"chat.completion.chunk","id":"chatcmpl-demo",
            "model":"sample","created":1,"choices":[choice]});
        if decode::parse(data)? != chunk {
            return Err(Denial::Unsupported);
        }
        // Rebuild from the approved shape rather than forwarding untrusted bytes.
        append(&mut output, &chunk)?;
    }
    if frames.next() != Some("data: [DONE]") || frames.next() != Some("") || frames.next().is_some()
    {
        return Err(Denial::Unsupported);
    }
    output.extend_from_slice(b"data: [DONE]\n\n");
    Ok(output)
}

#[cfg(all(unix, feature = "routes"))]
pub(crate) fn synthetic(text: &str) -> Result<Vec<u8>, Denial> {
    use serde_json::json;
    let mut out = Vec::new();
    for (delta, finish) in [
        (json!({"role":"assistant"}), Value::Null),
        (json!({"content":text}), Value::Null),
        (json!({}), json!("stop")),
    ] {
        append(
            &mut out,
            &json!({"id":"chatcmpl-demo","object":"chat.completion.chunk",
            "model":"sample","created":1,"choices":[{"index":0,"delta":delta,"finish_reason":finish}]}),
        )?;
    }
    out.extend_from_slice(b"data: [DONE]\n\n");
    Ok(out)
}

#[cfg(test)]
#[path = "../../../tests/unit/adapters/chat/stream.rs"]
mod tests;
