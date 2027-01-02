//! Optional reuse for successive versions of a single closed record.
//! Never cache wire documents, field contents, external detector results or tokens.
use super::{offline::Engine, schema::RecordSchema, ReleasedDocument};
use crate::{vault::Vault, Denial};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    ops::Range,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

type Key = [u8; 32];
type Spans = Vec<Range<usize>>;
type Entries = BTreeMap<Key, Spans>;

/// Borrow one fixed policy and schema. Drop the session when the document closes.
pub struct RecordSession<'a> {
    engine: &'a Engine,
    schema: &'a RecordSchema,
    cache: Cache,
    updated: Option<Instant>,
}

pub(super) struct Cache {
    salt: Zeroizing<Key>,
    previous: Entries,
    next: Entries,
    hits: usize,
}

impl Engine {
    pub fn record_session<'a>(
        &'a self,
        schema: &'a RecordSchema,
    ) -> Result<RecordSession<'a>, Denial> {
        let mut salt = Zeroizing::new([0; 32]);
        getrandom::fill(&mut *salt).map_err(|_| Denial::Incomplete)?;
        Ok(RecordSession {
            engine: self,
            schema,
            updated: None,
            cache: Cache {
                salt,
                previous: Entries::new(),
                next: Entries::new(),
                hits: 0,
            },
        })
    }
}

impl RecordSession<'_> {
    pub fn process(&mut self, input: &str) -> Result<(ReleasedDocument, Vault), Denial> {
        if self
            .updated
            .is_some_and(|t| t.elapsed() >= Duration::from_secs(60))
        {
            self.clear();
        }
        self.cache.hits = 0;
        let result = self
            .engine
            .inspect(input, Some(self.schema), Some(&mut self.cache));
        if result.is_ok() {
            self.cache.previous = std::mem::take(&mut self.cache.next);
            self.updated = Some(Instant::now());
        } else {
            self.clear();
        }
        result
    }

    pub fn reused_fields(&self) -> usize {
        self.cache.hits
    }

    pub fn clear(&mut self) {
        self.cache.previous.clear();
        self.cache.next.clear();
        self.cache.hits = 0;
        self.updated = None;
    }
}

impl Cache {
    pub(super) fn scan(
        &mut self,
        text: &str,
        scan: impl FnOnce() -> Result<Spans, Denial>,
    ) -> Result<Spans, Denial> {
        // Hash complete decoded fields only. An edit anywhere invalidates that field.
        if text.len() < 64 || self.next.len() >= 128 {
            return scan();
        }
        let key: Key = Sha256::new()
            .chain_update(self.salt.as_slice())
            .chain_update(text.as_bytes())
            .finalize()
            .into();
        let masks = if let Some(found) = self.previous.get(&key) {
            self.hits += 1;
            found.clone()
        } else {
            scan()?
        };
        if masks.len() <= 64 {
            self.next.insert(key, masks.clone());
        }
        Ok(masks)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/engine/incremental.rs"]
mod tests;
