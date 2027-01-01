//! Strict single-text-block Messages SSE for the pinned synthetic destination.
use crate::{decode, vault::Vault, Denial};
use serde_json::{json, Value};
use zeroize::Zeroizing;

const MAX_BODY: usize = 1024 * 1024;

fn start() -> [Value; 2] {
    [
        json!({"type":"message_start","message":{
            "id":"msg_demo","type":"message","role":"assistant","content":[],
            "model":"claude-test","stop_reason":null,"stop_sequence":null,
            "usage":{"input_tokens":1,"output_tokens":0}
        }}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}),
    ]
}

fn delta(text: &str) -> Value {
    json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":text}})
}

fn end() -> [Value; 3] {
    [
        json!({"type":"content_block_stop","index":0}),
        json!({"type":"message_delta","delta":{"stop_reason":"end_turn","stop_sequence":null},
               "usage":{"output_tokens":1}}),
        json!({"type":"message_stop"}),
    ]
}

fn parse(frame: &str) -> Result<Value, Denial> {
    let (name, data) = frame
        .strip_prefix("event: ")
        .and_then(|frame| frame.split_once("\ndata: "))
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
    let name = event["type"].as_str().ok_or(Denial::Unsupported)?;
    out.extend_from_slice(b"event: ");
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(b"\ndata: ");
    let start = out.len();
    serde_json::to_writer(&mut *out, event).map_err(|_| Denial::Unsupported)?;
    out.extend_from_slice(b"\n\n");
    if out.len() - start - 2 > decode::MAX_BYTES || out.len() > MAX_BODY {
        return Err(Denial::Limit);
    }
    Ok(())
}

/// Only for trusted display. A tool event, extra block, or incomplete turn
/// invalidates the entire buffered reply, including already decoded deltas.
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
    let mut frames = wire.split_terminator("\n\n").map(parse);
    let mut out = Zeroizing::new(Vec::new());
    for event in start() {
        if frames.next().ok_or(Denial::Unsupported)?? != event {
            return Err(Denial::Unsupported);
        }
        emit(&mut out, &event)?;
    }

    let [block_stop, turn, stop] = end();
    let mut display = vault.display();
    let mut seen = false;
    loop {
        let event = frames.next().ok_or(Denial::Unsupported)??;
        if event == block_stop {
            break;
        }
        let text = event["delta"]["text"].as_str().ok_or(Denial::Unsupported)?;
        if text.is_empty() || event != delta(text) {
            return Err(Denial::Unsupported);
        }
        seen = true;
        let piece = Zeroizing::new(display.push(text.as_bytes())?);
        if !piece.is_empty() {
            emit(&mut out, &delta(&piece))?;
        }
    }
    if !seen
        || frames.next().ok_or(Denial::Unsupported)?? != turn
        || frames.next().ok_or(Denial::Unsupported)?? != stop
        || frames.next().is_some()
    {
        return Err(Denial::Unsupported);
    }
    let tail = Zeroizing::new(display.finish()?);
    if !tail.is_empty() {
        emit(&mut out, &delta(&tail))?;
    }
    for event in [block_stop, turn, stop] {
        emit(&mut out, &event)?;
    }
    Ok(std::mem::take(&mut *out))
}

#[cfg(all(unix, feature = "routes"))]
pub(crate) fn synthetic(text: &str) -> Result<Vec<u8>, Denial> {
    let mut out = Vec::new();
    for event in start().into_iter().chain([delta(text)]).chain(end()) {
        emit(&mut out, &event)?;
    }
    Ok(out)
}

#[cfg(test)]
#[path = "../../../tests/unit/adapters/claude_stream.rs"]
mod tests;
