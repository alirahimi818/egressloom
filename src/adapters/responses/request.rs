//! Strict text-only Responses fixture. The pinned schema describes tool
//! capabilities, never attachments or permission to execute a tool.
use crate::{decode, offline::Engine, vault::Vault, Denial};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

// SHA-256 of compact UTF-8 JSON with recursively sorted object keys (the
// default serde_json::Value representation). Schema drift requires review.
const TOOLS: &str = "1ed09615fd12013a72b799faba523a85479f9893cd5368c97feecbaa502a02a3";

fn uuid(value: &Value, prefix: &str) -> Result<(), Denial> {
    let id = value
        .as_str()
        .and_then(|s| s.strip_prefix(prefix))
        .ok_or(Denial::Unsupported)?;
    if id.len() != 36
        || !id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(&b),
        })
    {
        return Err(Denial::Unsupported);
    }
    Ok(())
}

fn metadata(body: &Value) -> Result<(), Denial> {
    let session = &body["prompt_cache_key"];
    let meta = &body["client_metadata"];
    let installation = &meta["x-codex-installation-id"];
    let turn = &meta["turn_id"];
    let raw = meta["x-codex-turn-metadata"]
        .as_str()
        .ok_or(Denial::Unsupported)?;
    let inner = decode::parse(raw)?;
    // Client-reported metadata only, never evidence of enforced isolation.
    let sandbox = inner["sandbox"]
        .as_str()
        .filter(|name| matches!(*name, "seatbelt" | "seccomp"))
        .ok_or(Denial::Unsupported)?;
    let context = &inner["context_window_id"];
    for field in [session, installation, turn, context] {
        uuid(field, "")?;
    }
    let window = format!("{}:0", session.as_str().ok_or(Denial::Unsupported)?);
    let timestamp = inner["turn_started_at_unix_ms"]
        .as_u64()
        .ok_or(Denial::Unsupported)?;
    if meta
        != &json!({
            "session_id":session,"thread_id":session,"x-codex-window-id":window,
            "originator":"codex_exec","root_turn_id":turn,"turn_id":turn,
            "x-codex-installation-id":installation,"x-codex-turn-metadata":raw
        })
        || inner
            != json!({
                "installation_id":installation,"session_id":session,"thread_id":session,
                "agent_name":"/root","turn_id":turn,"window_id":window,"window_number":0,
                "context_window_id":context,"request_kind":"turn","history_initialization":"new",
                "root_turn_id":turn,"thread_source":"user","turn_trigger":"exec","sandbox":sandbox,
                "sandbox_mode":"read-only","auto_review_enabled":false,"node_repl_auto_review_required":false,
                "node_repl_disabled":false,"turn_started_at_unix_ms":timestamp,"analytics_enabled":true,"model":"gpt-5"
            })
    {
        return Err(Denial::Unsupported);
    }
    Ok(())
}

pub fn protect(engine: &Engine, input: &str) -> Result<(Value, Vault), Denial> {
    let mut body = decode::parse(input)?;
    metadata(&body)?;
    let schema = format!("{:x}", Sha256::digest(body["tools"].to_string()));
    if schema != TOOLS {
        return Err(Denial::Unsupported);
    }
    let fields = body.as_object_mut().ok_or(Denial::Unsupported)?;
    let mut document = json!({});
    document["input"] = fields.remove("input").ok_or(Denial::Unsupported)?;
    if let Some(instructions) = fields.remove("instructions") {
        document["instructions"] = instructions;
    }
    let mut options = fields.clone();
    for key in ["tools", "prompt_cache_key", "client_metadata"] {
        options.remove(key);
    }
    if Value::Object(options)
        != json!({
            "model":"gpt-5","stream":true,"tool_choice":"auto","parallel_tool_calls":true,
            "reasoning":{"summary":"auto"},"store":false,"include":["reasoning.encrypted_content"]
        })
    {
        return Err(Denial::Unsupported);
    }
    let (release, vault) = inspect_text(engine, document)?;
    for (key, value) in release.as_object().ok_or(Denial::Unsupported)? {
        body[key] = value.clone();
    }
    if body.to_string().len() > decode::MAX_BYTES {
        return Err(Denial::Limit);
    }
    Ok((body, vault))
}

fn inspect_text(engine: &Engine, mut document: Value) -> Result<(Value, Vault), Denial> {
    let messages = document["input"]
        .as_array_mut()
        .filter(|v| v.len() == 4)
        .ok_or(Denial::Unsupported)?;
    let mut ids = Vec::new();
    for (index, message) in messages.iter_mut().enumerate() {
        let role = if index < 2 { "developer" } else { "user" };
        if message["type"] != "message" || message["role"] != role || !message["content"].is_array()
        {
            return Err(Denial::Unsupported);
        }
        let fields = message.as_object_mut().ok_or(Denial::Unsupported)?;
        if fields.len() != 4 {
            return Err(Denial::Unsupported);
        }
        let id = fields.remove("id").ok_or(Denial::Unsupported)?;
        uuid(&id, "msg_")?;
        if ids.contains(&id) {
            return Err(Denial::Unsupported);
        }
        ids.push(id);
        fields.remove("type");
        message["role"] = json!("user");
    }
    // One role-independent inspection validates every input_text part,
    // handles cross-part spans, and binds instructions to the same vault.
    let (release, vault) = engine.process(&document.to_string())?;
    let mut result = release.into_value();
    for (i, id) in ids.into_iter().enumerate() {
        let message = &mut result["input"][i];
        message["id"] = id;
        message["type"] = json!("message");
        if i < 2 {
            message["role"] = json!("developer");
        }
    }
    Ok((result, vault))
}

#[cfg(test)]
#[path = "../../../tests/unit/adapters/responses/request.rs"]
mod tests;
