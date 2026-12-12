use super::{Vault, MAX_STREAM_BYTES, PREFIX, TOKEN_LEN};
use crate::Denial;
use zeroize::Zeroizing;

impl Vault {
    /// Use a separate stream per display output, even within the same request.
    pub fn display(&self) -> DisplayStream<'_> {
        DisplayStream {
            vault: self,
            pending: Zeroizing::new(Vec::new()),
            input_left: MAX_STREAM_BYTES,
            output_left: MAX_STREAM_BYTES,
            failed: false,
        }
    }
}

pub struct DisplayStream<'a> {
    vault: &'a Vault,
    pending: Zeroizing<Vec<u8>>,
    input_left: usize,
    output_left: usize,
    failed: bool,
}

impl DisplayStream<'_> {
    pub fn push(&mut self, chunk: &[u8]) -> Result<String, Denial> {
        if self.failed {
            return Err(Denial::Unsupported);
        }
        self.failed = true;
        self.input_left = self
            .input_left
            .checked_sub(chunk.len())
            .ok_or(Denial::Limit)?;
        self.pending.extend_from_slice(chunk);
        let text = match std::str::from_utf8(&self.pending) {
            Ok(text) => text,
            Err(e) if e.error_len().is_none() => {
                std::str::from_utf8(&self.pending[..e.valid_up_to()])
                    .map_err(|_| Denial::Unsupported)?
            }
            Err(_) => return Err(Denial::Unsupported),
        };

        // Read only source bytes, never replacements (including token-like originals).
        let mut rest = text;
        let mut output = Zeroizing::new(String::new());
        while !rest.is_empty() {
            let plain = rest.find('[').unwrap_or(rest.len());
            let (n, value) = if plain > 0 {
                (plain, &rest[..plain])
            } else if rest.len() < TOKEN_LEN
                && (PREFIX.starts_with(rest) || rest.starts_with(PREFIX))
            {
                break;
            } else if let Some(value) = rest
                .get(..TOKEN_LEN)
                .and_then(|token| self.vault.values.get(token))
            {
                (TOKEN_LEN, value.as_str())
            } else {
                (1, "[")
            };
            self.output_left = self
                .output_left
                .checked_sub(value.len())
                .ok_or(Denial::Limit)?;
            output.push_str(value);
            rest = &rest[n..];
        }
        let consumed = text.len() - rest.len();
        self.pending = Zeroizing::new(self.pending[consumed..].to_vec());
        self.failed = false;
        Ok(std::mem::take(&mut *output))
    }

    /// Incomplete tokens stay literal; an incomplete UTF-8 scalar is an error.
    pub fn finish(self) -> Result<String, Denial> {
        if self.failed {
            return Err(Denial::Unsupported);
        }
        if self.pending.len() > self.output_left {
            return Err(Denial::Limit);
        }
        std::str::from_utf8(&self.pending)
            .map(str::to_owned)
            .map_err(|_| Denial::Unsupported)
    }
}
