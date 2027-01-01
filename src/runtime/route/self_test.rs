//! Only the fixed synthetic prompt may receive an in-memory reply. No provider I/O.
use super::Mode;
use crate::{adapters::claude, responses_sse, sse};
use serde_json::Value;

pub(super) fn reply(mode: Mode, body: &Value) -> Result<Vec<u8>, u16> {
    let wire = body.to_string();
    if wire.contains("qa@example.invalid") || wire.contains("B-AB 1234") {
        return Err(403);
    }
    let text = match mode {
        Mode::Claude => body.pointer("/messages/0/content/0/text"),
        Mode::Codex => body.pointer("/input/3/content/0/text"),
        Mode::Text => body["messages"]
            .as_array()
            .and_then(|v| v.last())
            .and_then(|v| v.get("content")),
        _ => return Err(403),
    }
    .and_then(Value::as_str)
    .ok_or(422u16)?;
    let tokens = if mode == Mode::Text {
        text.strip_prefix("\"Check ")
            .and_then(|s| s.strip_suffix('"'))
            .and_then(|s| s.split_once(" and "))
    } else {
        text.split_once(" / ")
    };
    let (a, b) = tokens.ok_or(422u16)?;
    let valid = |s: &str| {
        s.strip_prefix("[EL_")
            .and_then(|s| s.strip_suffix(']'))
            .is_some_and(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    };
    if a == b || !valid(a) || !valid(b) {
        return Err(403);
    }
    let text = format!("{a} / {b}");
    match mode {
        Mode::Claude => claude::stream::synthetic(&text),
        Mode::Codex => responses_sse::synthetic(&text),
        Mode::Text => sse::synthetic(&format!("OK {text}!")),
        _ => return Err(403),
    }
    .map_err(|_| 422)
}

#[cfg(test)]
#[path = "../../../tests/unit/client/local.rs"]
mod tests;
