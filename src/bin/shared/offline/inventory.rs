//! Built-in availability only; this does not assert live traffic coverage.
use egressloom::{decode, engine::catalog::PACKS, Denial};
use serde_json::json;

pub(super) fn list() -> Result<String, Denial> {
    let mut rows = Vec::new();
    for pack in PACKS {
        let spec = decode::parse(pack.source).map_err(|_| Denial::Configuration)?;
        rows.push(json!({
            "id": spec["id"], "entity": spec["entity"],
            "countries": spec["countries"], "industries": spec["industries"],
            "offline": pack.offline
        }));
    }
    Ok(serde_json::Value::Array(rows).to_string())
}
