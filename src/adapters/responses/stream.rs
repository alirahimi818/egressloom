//! Buffered, single-message Responses fixture. Never pass tool events to the vault.
use crate::{decode, vault::Vault, Denial};
use serde_json::{json, Value};
use zeroize::Zeroizing;

const MAX_BODY: usize = 1024 * 1024;

fn created() -> Value {
    json!({"type":"response.created","response":{
        "id":"resp_1","object":"response","status":"in_progress","output":[]}})
}

fn added() -> Value {
    json!({"type":"response.output_item.added","output_index":0,"item":{
        "type":"message","id":"msg_1","role":"assistant","content":[],"status":"in_progress"}})
}

fn delta(text: &str) -> Value {
    json!({"type":"response.output_text.delta","item_id":"msg_1",
        "output_index":0,"content_index":0,"delta":text})
}

fn terminal(text: &str) -> [Value; 2] {
    let item = json!({"type":"message","id":"msg_1","role":"assistant","status":"completed",
        "content":[{"type":"output_text","text":text,"annotations":[]}]});
    [
        json!({"type":"response.output_item.done","output_index":0,"item":item}),
        json!({"type":"response.completed","response":{
            "id":"resp_1","object":"response","status":"completed","output":[item]}}),
    ]
}

fn parse_frame(frame: &str) -> Result<Value, Denial> {
    let (name, data) = frame
        .strip_prefix("event: ")
        .and_then(|s| s.split_once("\ndata: "))
        .ok_or(Denial::Unsupported)?;
    if data.contains('\n') {
        return Err(Denial::Unsupported);
    }
    let event = decode::parse(data)?;
    if event["type"] != name {
        return Err(Denial::Unsupported);
    }
    Ok(event)
}

fn emit(out: &mut Vec<u8>, event: &Value) -> Result<(), Denial> {
    out.extend_from_slice(b"event: ");
    out.extend_from_slice(
        event["type"]
            .as_str()
            .ok_or(Denial::Unsupported)?
            .as_bytes(),
    );
    out.extend_from_slice(b"\ndata: ");
    let start = out.len();
    serde_json::to_writer(&mut *out, event).map_err(|_| Denial::Unsupported)?;
    if out.len() - start > decode::MAX_BYTES || out.len() + 2 > MAX_BODY {
        return Err(Denial::Limit);
    }
    out.extend_from_slice(b"\n\n");
    Ok(())
}

/// Only for a trusted display. Both terminal snapshots must agree with the
/// original deltas before any restored output can leave this function.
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
    let mut frames = wire.split_terminator("\n\n").map(parse_frame);
    let mut out = Zeroizing::new(Vec::new());
    for expected in [created(), added()] {
        if frames.next().ok_or(Denial::Unsupported)?? != expected {
            return Err(Denial::Unsupported);
        }
        emit(&mut out, &expected)?;
    }

    let mut masked = String::new();
    let mut restored = Zeroizing::new(String::new());
    let mut display = vault.display();
    let done = loop {
        let event = frames.next().ok_or(Denial::Unsupported)??;
        if event["type"] == "response.output_item.done" {
            break event;
        }
        let text = event["delta"].as_str().ok_or(Denial::Unsupported)?;
        if text.is_empty() || event != delta(text) {
            return Err(Denial::Unsupported);
        }
        masked.push_str(text);
        if masked.len() > decode::MAX_BYTES {
            return Err(Denial::Limit);
        }
        let piece = display.push(text.as_bytes())?;
        restored.push_str(&piece);
        if restored.len() > decode::MAX_BYTES {
            return Err(Denial::Limit);
        }
        emit(&mut out, &delta(&piece))?;
    };
    let completed = frames.next().ok_or(Denial::Unsupported)??;
    if masked.is_empty() || frames.next().is_some() || [done, completed] != terminal(&masked) {
        return Err(Denial::Unsupported);
    }
    let tail = display.finish()?;
    if !tail.is_empty() {
        restored.push_str(&tail);
        emit(&mut out, &delta(&tail))?;
    }
    for event in terminal(&restored) {
        emit(&mut out, &event)?;
    }
    Ok(std::mem::take(&mut *out))
}

#[cfg(all(unix, feature = "routes"))]
pub(crate) fn synthetic(text: &str) -> Result<Vec<u8>, Denial> {
    let mut out = Vec::new();
    for event in [created(), added(), delta(text)]
        .into_iter()
        .chain(terminal(text))
    {
        emit(&mut out, &event)?;
    }
    Ok(out)
}

#[cfg(test)]
#[path = "../../../tests/unit/adapters/responses/stream.rs"]
mod tests;
