//! Strict document decoding and protocol-specific adapters.
pub mod chat;
pub mod claude;
pub mod decode;
mod document;
pub mod responses;

pub use document::protect;
pub(crate) use document::transform;
