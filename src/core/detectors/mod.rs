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

mod context;
pub(crate) use context::PersonModel;
mod iban;
mod labels;
mod validators;

/// The lab and offline engine must apply the same candidate validation.
pub struct PackDetector {
    pattern: Regex,
    labelled: bool,
    context: Option<context::Context>,
    accepts: fn(&str) -> bool,
}

impl PackDetector {
    pub(crate) fn is_person(&self) -> bool {
        matches!(self.context, Some(context::Context::Person(_)))
    }

    pub fn compile(spec: &serde_json::Value) -> Result<Self, Denial> {
        let accepts: fn(&str) -> bool = match spec.get("validator") {
            None => |_| true,
            Some(v) => match v.as_str() {
                Some("luhn") => validators::luhn,
                Some("vin-format") => validators::vin_format,
                _ => return Err(Denial::Configuration),
            },
        };
        let source = match (spec.get("pattern"), spec.get("iban"), spec.get("labels")) {
            (Some(pattern), None, None) => {
                pattern.as_str().ok_or(Denial::Configuration)?.to_owned()
            }
            (None, Some(_), None) => iban::pattern(spec)?,
            (None, None, Some(labels)) if spec.get("validator").is_none() => {
                labels::pattern(labels)?
            }
            _ => return Err(Denial::Configuration),
        };
        let pattern = regex::RegexBuilder::new(&source)
            .size_limit(1 << 20)
            .build()
            .map_err(|_| Denial::Configuration)?;
        if pattern.is_match("") {
            return Err(Denial::Configuration);
        }
        Ok(Self {
            pattern,
            accepts,
            context: context::Context::compile(spec)?,
            labelled: spec.get("labels").is_some(),
        })
    }
}

impl Detector for PackDetector {
    fn scan(&self, text: &str) -> Result<FindingSet, Denial> {
        let mut spans = if self.labelled {
            self.pattern
                .captures_iter(text)
                .filter_map(|captures| {
                    let field = captures.get(1)?;
                    let raw = field.as_str();
                    let value = raw.trim();
                    let start = field.start() + raw.len() - raw.trim_start().len();
                    (!value.is_empty()).then_some(start..start + value.len())
                })
                .collect()
        } else {
            self.pattern
                .find_iter(text)
                .filter(|m| (self.accepts)(m.as_str()))
                .map(|m| m.range())
                .collect()
        };
        if let Some(context) = &self.context {
            context.extend(text, &mut spans);
        }
        Ok(FindingSet {
            inspected: 0..text.len(),
            spans,
        })
    }
}
