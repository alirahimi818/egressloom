//! Address continuations, prose cues and standalone postal shapes.
use regex::Regex;

pub(in crate::core::detectors) struct Patterns {
    pub continuation: Regex,
    prose: Regex,
    postal: Regex,
}

pub(super) fn patterns() -> Result<Patterns, regex::Error> {
    let unit = r"(?i:unit|apt\.?|suite|floor|wohnung|etage|bâtiment|appartement|piso|interno)";
    let gap = r"[\p{Zs}\t]+";
    let city = r"\p{L}[\p{L}\p{M}.'’ -]*";
    // Numeric, PL, PT, NL and spaced central European postcode forms.
    let before =
        r"(?:[0-9]{4,6}|[0-9]{2}-[0-9]{3}|[0-9]{4}-[0-9]{3}|[0-9]{4} ?[A-Z]{2}|[0-9]{3} [0-9]{2})";
    let uk = r"[A-Z]{1,2}[0-9][A-Z0-9]? [0-9][A-Z]{2}";
    let us = r"[A-Z]{2}[ \t]+[0-9]{5}(?:-[0-9]{4})?";
    let continuation = Regex::new(&format!(
        r"^[ \t]*(?:{unit}{gap}[\p{{L}}0-9-]+|{before}{gap}{city}|{city}{gap}{uk}|{city},{gap}{us})[ \t]*$"
    ))?;

    // Require both a delivery/location cue and a street shape. Keep punctuation,
    // instructions and task identifiers outside the replacement.
    let cue = r"(?i:\b(?:ship to|deliver to|(?:send|forward|ship) (?:it|the (?:parcel|package|letter))(?: over)? to|the (?:parcel|package|letter) goes to|meet at|(?:the|our) office is at|i live at|lieferung an|(?:das paket|der brief|der umschlag) (?:geht|soll) an|(?:senden|schicken) sie (?:das paket|den brief) an|treffpunkt ist|wir treffen uns (?:am|in der)|ich wohne in|bitte liefern an))";
    let name = r"\p{Lu}[\p{L}\p{M}'’-]*";
    let number = r"[0-9]{1,5}[A-Za-z]?(?:[-/][0-9]{1,5}[A-Za-z]?)?";
    let suffix = r"(?i:street|road|avenue|drive|lane|crescent|way|court|boulevard|place|square|st|rd|ave|dr|ln|blvd)";
    let english = format!(r"{number}{gap}(?:{name}{gap})+{suffix}");
    let street = format!(
        r"{name}(?:{gap})?(?i:straße|strasse|str\.?|weg|allee|gasse|platz|ring){gap}{number}"
    );
    let german = format!(r"(?:{name}{gap})*{street}");
    // Prepositional street names need not have a conventional street suffix.
    let named = format!(
        r"(?:Am|Im|An{gap}der|Auf{gap}dem|In{gap}der){gap}(?:\p{{Ll}}+{gap})?(?:{name}{gap})+{number}"
    );
    let locality = format!(r"(?:(?:St|Ste|Ft|Mt)\.{gap})?{name}(?:{gap}{name})*");
    // A final dot belongs to the sentence unless a locality follows it.
    let district = format!(r"(?P<link>am|im|an{gap}der|auf{gap}der){gap}(?P<district>{locality})");
    let inline_unit = format!(r",{gap}{unit}{gap}[\p{{L}}0-9-]+\b");
    let place = format!(r"{locality}(?:{gap}{district}|,{gap}{us}|{gap}{uk})?");
    let city_tail = format!(r",{gap}(?:{before}{gap})?{place}");
    let tail = format!(r"\.?(?:{inline_unit})?(?:{city_tail})?");
    let prose = Regex::new(&format!(
        r"{cue}{gap}(?P<value>(?:{english}|{german}|{named})\b{tail})\b"
    ))?;
    // Distinctive compound streets can stand without a postcode. Keep the
    // postcode requirement for ambiguous forms like "String 1, Boolean".
    let compound = format!(r"{name}(?i:straße|strasse|str\.?|weg|allee|gasse|platz){gap}{number}");
    let separator = format!(r"\b\.?(?:{inline_unit})?,{gap}");
    let postal = Regex::new(&format!(
        r"\b(?P<value>(?:(?:{english}|{compound}){separator}(?:{before}{gap})?|(?:{street}|{named}){separator}{before}{gap})(?:{unit}{gap}[\p{{L}}0-9-]+\b|{place}))\b"
    ))?;
    Ok(Patterns {
        continuation,
        prose,
        postal,
    })
}

impl Patterns {
    pub fn extend(&self, text: &str, spans: &mut Vec<std::ops::Range<usize>>) {
        let start = spans.len();
        spans.extend(self.prose.captures_iter(text).map(value_range));
        if !text.contains(',') {
            return;
        }
        // A title-cased cue can itself look like part of a German street.
        // Prefer the narrower cued match when both cover the same address.
        let end = spans.len();
        let mut next = start;
        for captures in self.postal.captures_iter(text) {
            let span = value_range(captures);
            while next < end && spans[next].end <= span.start {
                next += 1;
            }
            if next < end && spans[next].start < span.end && spans[next].end >= span.end {
                continue;
            }
            // Do not discard a real address just because a colon follows it.
            let field = text[span.clone()].rsplit_once(',').unwrap().1.trim();
            if matches!(field, "Status" | "Priority" | "Build" | "Version")
                && text[span.end..]
                    .trim_start_matches([' ', '\t'])
                    .starts_with([':', '='])
            {
                continue;
            }
            spans.push(span);
        }
    }
}

// A weekday after "am" is delivery timing, not part of a German locality.
fn value_range(captures: regex::Captures<'_>) -> std::ops::Range<usize> {
    let value = captures.name("value").unwrap();
    if let (Some(link), Some(district)) = (captures.name("link"), captures.name("district")) {
        if link.as_str() == "am"
            && matches!(
                district.as_str().split_whitespace().next(),
                Some(
                    "Montag"
                        | "Dienstag"
                        | "Mittwoch"
                        | "Donnerstag"
                        | "Freitag"
                        | "Samstag"
                        | "Sonntag"
                        | "Wochenende"
                )
            )
        {
            let street = &value.as_str()[..link.start() - value.start()];
            return value.start()..value.start() + street.trim_end().len();
        }
    }
    value.range()
}
