use crate::{Denial, Detector, FindingSet};
use regex::Regex;

/// Compile once at startup, never while making a release decision.
pub struct Pattern(Regex);
impl Pattern {
    pub fn new(pattern: &str) -> Result<Self, regex::Error> {
        Regex::new(pattern).map(Self)
    }
}
impl Detector for Pattern {
    fn scan(&self, text: &str) -> Result<FindingSet, Denial> {
        Ok(FindingSet {
            inspected: 0..text.len(),
            spans: self.0.find_iter(text).map(|m| m.range()).collect(),
        })
    }
}
