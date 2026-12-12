//! Strict document decoding and protocol-specific adapters.
pub mod decode;
mod document;

pub use document::protect;
pub(crate) use document::transform;
