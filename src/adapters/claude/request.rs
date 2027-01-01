//! Claude Code 2.1.190 in bare mode. Only one text turn is supported.
use crate::{decode, offline::Engine, vault::Vault, Denial};
use serde_json::{json, Value};

const REMINDER_START: &str = "<system-reminder>\nAs you answer the user's questions, you can use the following context:\n# currentDate\nToday's date is ";
const REMINDER_END: &str = ".\n\n      IMPORTANT: this context may or may not be relevant to your tasks. You should not respond to this context unless it is highly relevant to your task.\n</system-reminder>\n\n";
const SDK: &str = "You are a Claude agent, built on Anthropic's Claude Agent SDK.";
const SYSTEM: &str = "Synthetic test.";

fn matches_shape(text: &str, len: usize, separators: &[usize], hex: bool) -> bool {
    text.len() == len
        && text.bytes().enumerate().all(|(i, b)| {
            if separators.contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_digit() || (hex && (b'a'..=b'f').contains(&b))
            }
        })
}

// Validate the nested JSON as well, but never send identity fields upstream.
fn validate_identity(raw: &str) -> Result<(), Denial> {
    let identity = decode::parse(raw)?;
    let device = identity["device_id"].as_str().ok_or(Denial::Unsupported)?;
    let session = identity["session_id"].as_str().ok_or(Denial::Unsupported)?;
    if !matches_shape(device, 64, &[], true)
        || !matches_shape(session, 36, &[8, 13, 18, 23], true)
        || identity != json!({"device_id":device,"session_id":session,"account_uuid":""})
    {
        return Err(Denial::Unsupported);
    }
    Ok(())
}

pub fn protect(engine: &Engine, input: &str) -> Result<(Value, Vault), Denial> {
    let body = decode::parse(input)?;
    let identity = body["metadata"]["user_id"]
        .as_str()
        .ok_or(Denial::Unsupported)?;
    validate_identity(identity)?;
    let parts = &body["messages"][0]["content"];
    let reminder = parts[0]["text"].as_str().ok_or(Denial::Unsupported)?;
    let date = reminder
        .strip_prefix(REMINDER_START)
        .and_then(|s| s.strip_suffix(REMINDER_END))
        .ok_or(Denial::Unsupported)?;
    let billing = body["system"][0]["text"]
        .as_str()
        .ok_or(Denial::Unsupported)?;
    let suffix = billing
        .strip_prefix("x-anthropic-billing-header: cc_version=2.1.190.")
        .and_then(|s| s.strip_suffix("; cc_entrypoint=sdk-cli;"))
        .ok_or(Denial::Unsupported)?;
    let prompt = parts[1]["text"].as_str().ok_or(Denial::Unsupported)?;
    let cache = json!({"type":"ephemeral"});
    // Match the complete envelope before discarding anything, including the
    // generated context. Unrecognized user text must never silently disappear.
    if !matches_shape(date, 10, &[4, 7], false)
        || !matches_shape(suffix, 3, &[], true)
        || body
            != json!({
                "model":"claude-test", "tools":[], "metadata":{"user_id":identity},
                "messages":[{"role":"user","content":[
                    {"type":"text","text":reminder},
                    {"type":"text","text":prompt,"cache_control":cache}
                ]}],
                "system":[
                    {"type":"text","text":billing},
                    {"type":"text","text":SDK,"cache_control":cache},
                    {"type":"text","text":SYSTEM,"cache_control":cache}
                ],
                "max_tokens":1024,"output_config":{"effort":"high"},"stream":true
            })
    {
        return Err(Denial::Unsupported);
    }
    let (release, vault) = engine.process(&json!({"input":prompt}).to_string())?;
    let output = json!({
        "model":"claude-test","system":SYSTEM,"max_tokens":1024,"stream":true,
        "messages":[{"role":"user","content":[{"type":"text","text":release.into_value()["input"]}]}]
    });
    if output.to_string().len() > decode::MAX_BYTES {
        return Err(Denial::Limit);
    }
    Ok((output, vault))
}

#[cfg(test)]
#[path = "../../../tests/unit/adapters/claude_request.rs"]
mod tests;
