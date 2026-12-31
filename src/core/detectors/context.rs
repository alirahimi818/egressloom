//! Narrow prose cues and address continuations. Not general entity recognition.
use crate::Denial;
use regex::Regex;
use std::ops::Range;

pub(super) enum Context {
    Person(Regex),
    Address(Regex),
}

impl Context {
    pub fn compile(spec: &serde_json::Value) -> Result<Option<Self>, Denial> {
        let Some(mode) = spec.get("context") else {
            return Ok(None);
        };
        if spec.get("labels").is_none() {
            return Err(Denial::Configuration);
        }
        let compile = |s: &str| Regex::new(s).map_err(|_| Denial::Configuration);
        match (mode.as_str(), spec["entity"].as_str()) {
            (Some("person"), Some("full-name")) => {
                let word = r"\p{Lu}[\p{Ll}\p{M}]+(?:[-'’]\p{Lu}?[\p{Ll}\p{M}]+)*";
                let cue = r"(?i:\b(?:contact|ask for|my name is|please call|bitte kontaktieren sie|mein name ist|ansprechpartner ist))";
                Ok(Some(Self::Person(compile(&format!(
                    r"{cue}[ \t]+({word}(?:[ \t]+{word}){{1,3}})\b"
                ))?)))
            }
            (Some("address"), Some("full-address")) => Ok(Some(Self::Address(compile(
                r"(?i)^[ \t]*(?:unit|apt\.?|suite|floor|wohnung|etage|bâtiment|appartement|piso|interno)[ \t]+[\p{L}0-9-]+[ \t]*$|^[ \t]*[0-9]{4,6}[ \t]+[\p{L}\p{M}.'’ -]+$",
            )?))),
            _ => Err(Denial::Configuration),
        }
    }

    pub fn extend(&self, text: &str, spans: &mut Vec<Range<usize>>) {
        match self {
            Self::Person(pattern) => {
                spans.extend(
                    pattern
                        .captures_iter(text)
                        .map(|c| c.get(1).unwrap().range()),
                );
                spans.sort_unstable_by_key(|s| s.start);
                spans.dedup();
            }
            Self::Address(pattern) => {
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
                        if !pattern.is_match(line) {
                            break;
                        }
                        span.end = text.len() - next.len() + line.trim_end().len();
                        tail = &text[span.end..];
                    }
                }
            }
        }
    }
}
