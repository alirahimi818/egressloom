//! Combine local name evidence with the same full-name grammar as prose.
use super::{is_department, name_pattern, unlikely_subject};
use crate::{policy, Denial, Detector, FindingSet};
use regex::Regex;
use std::cmp::Reverse;

pub(crate) struct PersonModel<D> {
    model: D,
    candidate: Regex,
}

impl<D> PersonModel<D> {
    pub(crate) fn new(model: D) -> Result<Self, Denial> {
        let candidate = Regex::new(&format!(r"^(?:[^\w'’-])?{}", name_pattern()))
            .map_err(|_| Denial::Configuration)?;
        Ok(Self { model, candidate })
    }
}

impl<D: Detector> Detector for PersonModel<D> {
    fn scan(&self, text: &str) -> Result<FindingSet, Denial> {
        let mut evidence = policy::checked_spans(&self.model, text)?;
        // Prefer an explicit surname boundary over greedy expansion from
        // the same leading word, e.g. before a capitalized German noun.
        evidence.sort_unstable_by_key(|s| (s.start, Reverse(s.end)));
        evidence.dedup();
        let mut spans = Vec::new();
        let mut consumed = 0;
        for hit in evidence {
            if hit.start < consumed {
                continue;
            }
            // Include one preceding code point so a suffix of a word (even
            // after a combining mark) cannot masquerade as a given name.
            let offset = text[..hit.start]
                .char_indices()
                .next_back()
                .map_or(0, |(i, _)| i);
            let full = text[hit.clone()].contains(char::is_whitespace);
            let tail = &text[hit.end..];
            let limit = if full {
                if !tail.is_empty()
                    && !tail.starts_with(char::is_whitespace)
                    && !tail.starts_with(['.', ',', ':', ';', '!', '?', ')', ']', '"'])
                {
                    continue;
                }
                hit.end
            } else if tail.starts_with(char::is_whitespace) {
                text.len()
            } else {
                continue;
            };
            let Some(candidate) = self.candidate.captures(&text[offset..limit]) else {
                continue;
            };
            let given = candidate.name("given").unwrap();
            let value = candidate.name("value").unwrap();
            let expected = if full { value.end() } else { given.end() };
            if offset + given.start() != hit.start || offset + expected != hit.end {
                continue;
            }
            if unlikely_subject(value.as_str()) || is_department(value.as_str()) {
                continue;
            }
            consumed = offset + value.end();
            spans.push(hit.start..consumed);
        }
        Ok(FindingSet {
            inspected: 0..text.len(),
            spans,
        })
    }
}
