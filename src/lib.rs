//! Public entry points for the offline engine and synthetic protocol fixtures.
pub mod adapters;
pub mod core;
pub mod engine;

// Preserve existing callers while keeping implementations in their own modules.
pub use adapters::{chat, decode, responses};
pub use adapters::{chat::stream as sse, responses::stream as responses_sse};
pub(crate) use core::policy;
pub use core::policy::{inspect, Action, Denial, Detector, FindingSet, ReleasedText};
pub use core::{detectors, vault};
pub use engine::{inspect_document, offline, ReleasedDocument};

#[cfg(unix)]
pub mod launcher;
pub mod runtime;
pub mod settings;
