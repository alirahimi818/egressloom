//! Compose detectors and document adapters without transport dependencies.
use crate::{adapters, decode, Action, Denial, Detector};
pub mod catalog;
mod incremental;
pub mod offline;
mod registry;
mod schema;
mod terms;
/// Only constructed after the complete document passes inspection.
/// The caller still owns destination and transport policy.
pub struct ReleasedDocument(serde_json::Value);

impl ReleasedDocument {
    pub fn into_value(self) -> serde_json::Value {
        self.0
    }
}

/// Start from wire text so duplicate keys cannot disappear before validation.
pub fn inspect_document(
    input: &str,
    detectors: &[&dyn Detector],
    action: Action,
) -> Result<ReleasedDocument, Denial> {
    if detectors.is_empty() {
        return Err(Denial::NoDetector);
    }
    let decoded = decode::parse(input)?;
    adapters::protect(decoded, detectors, action).map(ReleasedDocument)
}
