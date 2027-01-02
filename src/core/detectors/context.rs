//! Narrow prose cues and address continuations. Not general entity recognition.
mod address;
mod person;

use crate::Denial;
use regex::Regex;
use std::ops::Range;

pub(super) enum Context {
    Plate(Regex),
    Person([Regex; 2]),
    Address { continuation: Regex, prose: Regex },
}

impl Context {
    pub fn compile(spec: &serde_json::Value) -> Result<Option<Self>, Denial> {
        let Some(mode) = spec.get("context") else {
            return Ok(None);
        };
        if mode == "de-plate" && spec["entity"] == "vehicle-plate" && spec["id"] == "de-plate" {
            let source = spec["pattern"].as_str().ok_or(Denial::Configuration)?;
            let cue = r#"(?i:\b(?:kennzeichen|nummernschild|license plate|licence plate|plate|vehicle)["']?[ \t]*[:=][ \t]*["']?)"#;
            let pattern = Regex::new(&format!(r"{cue}(?P<value>(?i:{source}))"))
                .map_err(|_| Denial::Configuration)?;
            return Ok(Some(Self::Plate(pattern)));
        }
        if spec.get("labels").is_none() {
            return Err(Denial::Configuration);
        }
        let context = match (mode.as_str(), spec["entity"].as_str()) {
            (Some("person"), Some("full-name")) => person::patterns().map(Self::Person),
            (Some("address"), Some("full-address")) => {
                address::patterns().map(|(continuation, prose)| Self::Address {
                    continuation,
                    prose,
                })
            }
            _ => return Err(Denial::Configuration),
        };
        context.map(Some).map_err(|_| Denial::Configuration)
    }

    pub fn extend(&self, text: &str, spans: &mut Vec<Range<usize>>) {
        match self {
            Self::Plate(pattern) => {
                spans.extend(
                    pattern
                        .captures_iter(text)
                        .map(|c| c.name("value").unwrap().range()),
                );
            }
            Self::Person(patterns) => {
                for pattern in patterns {
                    spans.extend(
                        pattern
                            .captures_iter(text)
                            .filter(|c| !person::is_department(c))
                            .map(|c| c.name("value").unwrap().range()),
                    );
                }
            }
            Self::Address { prose, .. } => {
                spans.extend(prose.captures_iter(text).map(address::value_range));
            }
        }
        spans.sort_unstable_by_key(|s| s.start);
        spans.dedup();
        if let Self::Address { continuation, .. } = self {
            for span in spans {
                let mut tail = &text[span.end..];
                for _ in 0..3 {
                    let rest = tail.trim_start_matches([' ', '\t']);
                    let Some(next) = rest
                        .strip_prefix("\r\n")
                        .or_else(|| rest.strip_prefix('\n'))
                    else {
                        break;
                    };
                    let line = next.split(['\r', '\n']).next().unwrap();
                    if !continuation.is_match(line) {
                        break;
                    }
                    span.end = text.len() - next.len() + line.trim_end().len();
                    tail = &text[span.end..];
                }
            }
        }
    }
}
