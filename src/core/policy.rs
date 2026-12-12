use std::ops::Range;

#[derive(Clone, Copy)]
pub enum Action {
    Mask,
    Deny,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Denial {
    Policy,
    Incomplete,
    InvalidSpan,
    NoDetector,
    Unsupported,
    Limit,
    ApprovalRequired,
    Configuration,
}

pub struct FindingSet {
    pub inspected: Range<usize>,
    pub spans: Vec<Range<usize>>,
}

pub trait Detector {
    fn scan(&self, text: &str) -> Result<FindingSet, Denial>;
}

/// The only segment the fixture transport may consume. No Debug or Display.
pub struct ReleasedText(String);
impl ReleasedText {
    pub fn into_text(self) -> String {
        self.0
    }
}

/// Require every configured detector to cover the same original UTF-8 input.
pub fn inspect(
    text: &str,
    detectors: &[&dyn Detector],
    action: Action,
) -> Result<ReleasedText, Denial> {
    let mut segments = inspect_parts(&[text], detectors, action)?;
    Ok(segments.pop().expect("one input segment"))
}

/// Scan once across boundaries, but leave each safe byte in its original part.
/// A spanning replacement belongs to the part containing its first byte.
pub(crate) fn inspect_parts(
    parts: &[&str],
    detectors: &[&dyn Detector],
    action: Action,
) -> Result<Vec<ReleasedText>, Denial> {
    let joined = parts.concat();
    let text = joined.as_str();
    if detectors.is_empty() {
        return Err(Denial::NoDetector);
    }
    let mut spans = Vec::new();
    for detector in detectors {
        spans.extend(checked_spans(*detector, text)?);
    }
    if !spans.is_empty() && matches!(action, Action::Deny) {
        return Err(Denial::Policy);
    }
    rewrite(parts, text, spans, |_| Ok("[MASKED]".to_owned()))
        .map(|parts| parts.into_iter().map(ReleasedText).collect())
}

pub(crate) fn checked_spans(
    detector: &dyn Detector,
    text: &str,
) -> Result<Vec<Range<usize>>, Denial> {
    let findings = detector.scan(text)?;
    if findings.inspected != (0..text.len()) {
        return Err(Denial::Incomplete);
    }
    for span in &findings.spans {
        if span.is_empty() || text.get(span.clone()).is_none() {
            return Err(Denial::InvalidSpan);
        }
    }
    Ok(findings.spans)
}

// Merge before issuing a token so restoration also includes overlapping tails.
pub(crate) fn rewrite(
    parts: &[&str],
    text: &str,
    mut spans: Vec<Range<usize>>,
    mut replace: impl FnMut(&str) -> Result<String, Denial>,
) -> Result<Vec<String>, Denial> {
    spans.sort_unstable_by_key(|s| s.start);
    let mut merged: Vec<Range<usize>> = Vec::new();
    for span in spans {
        if let Some(last) = merged.last_mut().filter(|last| span.start < last.end) {
            last.end = last.end.max(span.end);
        } else {
            merged.push(span);
        }
    }
    let mut spans = merged.into_iter().peekable();
    let mut offset = 0;
    let mut cursor = 0;
    let mut result = Vec::with_capacity(parts.len());
    for part in parts {
        let end = offset + part.len();
        let mut output = String::new();
        while let Some(span) = spans.next_if(|s| s.start < end) {
            if span.start >= cursor {
                output.push_str(&text[cursor..span.start]);
                output.push_str(&replace(&text[span.clone()])?);
            }
            cursor = cursor.max(span.end);
        }
        if cursor < end {
            output.push_str(&text[cursor..end]);
            cursor = end;
        }
        result.push(output);
        offset = end;
    }
    Ok(result)
}
