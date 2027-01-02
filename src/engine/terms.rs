//! Policy-owned literals, independent of language, pack decisions and models.
use crate::{decode, Denial};
use aho_corasick::AhoCorasick;
use serde_json::Value;
use std::{collections::BTreeSet, ops::Range};

pub(super) struct ProtectedTerms(AhoCorasick);

impl ProtectedTerms {
    pub fn compile(value: Value) -> Result<Self, Denial> {
        let terms = value
            .as_array()
            .filter(|v| !v.is_empty())
            .ok_or(Denial::Configuration)?;
        let mut unique = BTreeSet::new();
        for term in terms {
            let term = term
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or(Denial::Configuration)?;
            if !unique.insert(term) {
                return Err(Denial::Configuration);
            }
        }
        AhoCorasick::new(unique)
            .map(Self)
            .map_err(|_| Denial::Configuration)
    }

    pub fn masks(&self, text: &str, structural: bool) -> Result<Vec<Range<usize>>, Denial> {
        let mut masks: Vec<Range<usize>> = Vec::new();
        // Standard matches arrive in end order. Retain the union, including
        // suffix/prefix overlaps, rather than one allocation per matching term.
        for (index, hit) in self.0.find_overlapping_iter(text).enumerate() {
            if structural {
                return Err(Denial::Policy);
            }
            if index >= decode::MAX_BYTES {
                return Err(Denial::Limit);
            }
            let mut start = hit.start();
            while let Some(last) = masks.last().filter(|last| last.end > start) {
                start = start.min(last.start);
                masks.pop();
            }
            masks.push(start..hit.end());
        }
        Ok(masks)
    }

    pub fn verify(&self, text: &str) -> Result<(), Denial> {
        if self.0.is_match(text) {
            return Err(Denial::Policy);
        }
        Ok(())
    }

    // Recheck the finished document, including keys and protocol constants
    // that the text adapters are not permitted to rewrite.
    pub fn verify_document(&self, value: &Value) -> Result<(), Denial> {
        match value {
            Value::String(text) => self.verify(text),
            Value::Array(items) => items.iter().try_for_each(|v| self.verify_document(v)),
            Value::Object(fields) => fields.iter().try_for_each(|(key, v)| {
                self.verify(key)?;
                self.verify_document(v)
            }),
            _ => Ok(()),
        }
    }
}
