//! Match the value of an explicitly labelled form field, never its label.
use crate::Denial;
use serde_json::Value;

pub(super) fn pattern(labels: &Value) -> Result<String, Denial> {
    let groups = labels.as_object().ok_or(Denial::Configuration)?;
    let mut alternatives = Vec::new();
    for group in groups.values() {
        let entries = group
            .as_array()
            .filter(|a| !a.is_empty())
            .ok_or(Denial::Configuration)?;
        for entry in entries {
            let label = entry.as_str().ok_or(Denial::Configuration)?;
            if label.trim().is_empty() || label.contains([':', '=', '：', ';', '|', '\n', '\r']) {
                return Err(Denial::Configuration);
            }
            alternatives.push(
                label
                    .split_whitespace()
                    .map(regex::escape)
                    .collect::<Vec<_>>()
                    .join(r"[\p{Zs}\t]+"),
            );
        }
    }
    if alternatives.is_empty() {
        return Err(Denial::Configuration);
    }
    Ok(format!(
        r"(?:^|[\r\n;|])[\p{{Zs}}\t]*(?i:{})[\p{{Zs}}\t]*[:=：]([^\r\n;|]+)",
        alternatives.join("|")
    ))
}
