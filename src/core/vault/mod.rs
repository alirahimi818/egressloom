//! One volatile vault per request and destination. Never share between tenants.
//! Only a trusted, non-executable display may consume the restored output.
use crate::Denial;
use std::{collections::BTreeMap, fmt::Write};
use zeroize::{Zeroize, Zeroizing};

const MAX_VALUES: usize = 1024;
const MAX_ORIGINAL_BYTES: usize = 64 * 1024;
const MAX_STREAM_BYTES: usize = 1024 * 1024;
const PREFIX: &str = "[EL_";
const TOKEN_LEN: usize = PREFIX.len() + 32 + 1;

#[derive(Default)]
pub struct Vault {
    values: BTreeMap<String, Zeroizing<String>>,
    bytes: usize,
}

impl Drop for Vault {
    fn drop(&mut self) {
        while let Some((mut token, _)) = self.values.pop_first() {
            token.zeroize();
        }
    }
}

impl Vault {
    pub fn new() -> Self {
        Self::default()
    }

    /// Issue only for findings policy permits restoring. No global lookup table.
    pub fn issue(&mut self, original: &str) -> Result<String, Denial> {
        if self.values.len() >= MAX_VALUES || original.len() > MAX_ORIGINAL_BYTES - self.bytes {
            return Err(Denial::Limit);
        }
        let mut random = Zeroizing::new([0u8; 16]);
        getrandom::fill(&mut *random).map_err(|_| Denial::Unsupported)?;
        let mut token = String::with_capacity(TOKEN_LEN);
        token.push_str(PREFIX);
        for byte in random.iter() {
            write!(token, "{byte:02x}").expect("String writes cannot fail");
        }
        token.push(']');
        if self.values.contains_key(&token) {
            return Err(Denial::Unsupported);
        }
        self.values
            .insert(token.clone(), Zeroizing::new(original.to_owned()));
        self.bytes += original.len();
        Ok(token)
    }
}

mod display;
pub use display::DisplayStream;

#[cfg(test)]
#[path = "../../../tests/unit/core/vault.rs"]
mod tests;
