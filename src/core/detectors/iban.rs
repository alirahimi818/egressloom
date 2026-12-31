//! Translate registered BBAN shapes to exact candidate boundaries at startup.
//! Do not use checksum failure as permission to release a mistyped identifier.
use crate::Denial;
use serde_json::Value;

pub(super) fn pattern(spec: &Value) -> Result<String, Denial> {
    let bad = || Denial::Configuration;
    let formats = spec["iban"].as_object().ok_or_else(bad)?;
    let countries = spec["countries"].as_array().ok_or_else(bad)?;
    if formats.is_empty()
        || formats.len() != countries.len()
        || spec["entity"] != "iban"
        || spec.get("validator").is_some()
    {
        return Err(bad());
    }
    let mut variants = Vec::new();
    for (country, shape) in formats {
        if country.len() != 2
            || !country.bytes().all(|b| b.is_ascii_uppercase())
            || !countries.iter().any(|c| c == country)
        {
            return Err(bad());
        }
        let shape = shape.as_str().ok_or_else(bad)?;
        if !(11..=30).contains(&shape.len()) {
            return Err(bad());
        }
        let mut branch = format!("(?i-u:{country})[0-9]{{2}}");
        for (i, symbol) in shape.bytes().enumerate() {
            if i % 4 == 0 {
                branch.push_str(r"[\p{Zs}\t-]?");
            }
            branch.push_str(match symbol {
                b'n' => "[0-9]",
                b'a' => "[A-Za-z]",
                b'c' => "[A-Za-z0-9]",
                _ => return Err(bad()),
            });
        }
        variants.push(branch);
    }
    Ok(format!(r"\b(?:{})\b", variants.join("|")))
}
