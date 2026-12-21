//! Strict document decoding and protocol-specific adapters.
pub mod chat;
pub mod decode;
mod document;

pub use document::protect;
pub(crate) use document::transform;
