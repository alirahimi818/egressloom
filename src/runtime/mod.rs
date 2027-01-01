//! In-process session boundary. The caller authenticates the principal and
//! resolves the destination before passing a scope; never trust request IDs.
mod sessions;
pub use sessions::{Handle, Scope, Sessions};

#[cfg(feature = "routes")]
pub mod route;
