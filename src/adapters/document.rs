//! Strict synthetic subset, not a general Chat Completions or Responses parser.
//! Consume the entire document so failures cannot expose a partially edited value.
use crate::{decode, Action, Denial, Detector};
use serde_json::Value;

type Result<T> = std::result::Result<T, Denial>;

fn fields(value: &Value, allowed: &[&str]) -> Result<()> {
    let object = value.as_object().ok_or(Denial::Unsupported)?;
    if object.keys().any(|k| !allowed.contains(&k.as_str())) {
        return Err(Denial::Unsupported);
    }
    Ok(())
}

fn text(value: &Value) -> Result<&str> {
    value.as_str().ok_or(Denial::Unsupported)
}

fn items(value: &mut Value) -> Result<&mut Vec<Value>> {
    value
        .as_array_mut()
        .filter(|v| !v.is_empty())
        .ok_or(Denial::Unsupported)
}

type Rewrite<'a> = dyn FnMut(&[&str], bool) -> Result<Vec<String>> + 'a;

struct Adapter<'a> {
    apply: &'a mut Rewrite<'a>,
}

impl Adapter<'_> {
    fn rewrite(&mut self, value: &mut Value) -> Result<()> {
        let [released]: [String; 1] = (self.apply)(&[text(value)?], false)?
            .try_into()
            .map_err(|_| Denial::Incomplete)?;
        *value = Value::String(released);
        Ok(())
    }

    // IDs and function names participate in protocol linkage; never rewrite them.
    fn identifier(&mut self, value: &Value) -> Result<()> {
        let id = text(value)?;
        if id.is_empty()
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return Err(Denial::Unsupported);
        }
        if (self.apply)(&[id], true)? != [id] {
            return Err(Denial::Policy);
        }
        Ok(())
    }

    fn content(&mut self, value: &mut Value, kind: &str) -> Result<()> {
        if value.is_string() {
            return self.rewrite(value);
        }
        let parts = items(value)?;
        let mut segments = Vec::with_capacity(parts.len());
        for part in parts.iter() {
            fields(part, &["type", "text"])?;
            if part["type"] != kind {
                return Err(Denial::Unsupported);
            }
            segments.push(text(&part["text"])?);
        }
        let released = (self.apply)(&segments, false)?;
        if released.len() != segments.len() {
            return Err(Denial::Incomplete);
        }
        for (part, segment) in parts.iter_mut().zip(released) {
            part["text"] = Value::String(segment);
        }
        Ok(())
    }

    fn response_item(&mut self, item: &mut Value) -> Result<()> {
        match item.get("type").and_then(Value::as_str) {
            Some("function_call_output") => {
                fields(item, &["type", "call_id", "output"])?;
                self.identifier(&item["call_id"])?;
                self.rewrite(&mut item["output"])
            }
            Some("function_call") => {
                fields(item, &["type", "call_id", "name", "arguments"])?;
                self.identifier(&item["call_id"])?;
                self.identifier(&item["name"])?;
                let mut args = decode::parse(text(&item["arguments"])?)?;
                // Only the synthetic demo signature is known. Do not treat
                // arbitrary nested keys, arrays or numbers as display text.
                if item["name"] != "demo" {
                    return Err(Denial::Unsupported);
                }
                fields(&args, &["name"])?;
                let before = args.clone();
                self.rewrite(&mut args["name"])?;
                if args != before {
                    item["arguments"] = Value::String(args.to_string());
                }
                Ok(())
            }
            None if item["role"] == "user" => {
                fields(item, &["role", "content"])?;
                self.content(&mut item["content"], "input_text")
            }
            _ => Err(Denial::Unsupported),
        }
    }
}

pub fn protect(input: Value, detectors: &[&dyn Detector], action: Action) -> Result<Value> {
    transform(input, &mut |parts, structural| {
        let policy = if structural { Action::Deny } else { action };
        Ok(crate::policy::inspect_parts(parts, detectors, policy)?
            .into_iter()
            .map(crate::ReleasedText::into_text)
            .collect())
    })
}

/// Inspect each logical text value once. The callback must return one string
/// per part and must leave structural identifiers unchanged or deny the document.
pub(crate) fn transform(mut input: Value, rewrite: &mut Rewrite<'_>) -> Result<Value> {
    let mut adapter = Adapter { apply: rewrite };
    if input.get("messages").is_some() {
        fields(&input, &["messages"])?;
        for message in items(&mut input["messages"])? {
            match message["role"].as_str() {
                Some("user") => fields(message, &["role", "content"])?,
                Some("tool") => {
                    fields(message, &["role", "content", "tool_call_id"])?;
                    adapter.identifier(&message["tool_call_id"])?;
                }
                _ => return Err(Denial::Unsupported),
            }
            adapter.content(&mut message["content"], "text")?;
        }
    } else {
        fields(&input, &["input", "instructions", "tools", "metadata"])?;
        if input["input"].is_string() {
            adapter.rewrite(&mut input["input"])?;
        } else {
            for item in items(&mut input["input"])? {
                adapter.response_item(item)?;
            }
        }
        if let Some(instructions) = input.get_mut("instructions") {
            adapter.rewrite(instructions)?;
        }
        if let Some(tools) = input.get_mut("tools") {
            for tool in items(tools)? {
                fields(tool, &["type", "name", "description"])?;
                if tool["type"] != "function" {
                    return Err(Denial::Unsupported);
                }
                adapter.identifier(&tool["name"])?;
                adapter.rewrite(&mut tool["description"])?;
            }
        }
        if let Some(metadata) = input.get_mut("metadata") {
            fields(metadata, &["label"])?;
            adapter.rewrite(&mut metadata["label"])?;
        }
    }
    Ok(input)
}

#[cfg(test)]
#[path = "../../tests/unit/adapters/document.rs"]
mod tests;
