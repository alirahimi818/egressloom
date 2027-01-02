//! Address continuations and narrowly cued street addresses in prose.
use regex::Regex;

pub(super) fn patterns() -> Result<(Regex, Regex), regex::Error> {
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
    let german = format!(
        r"(?:{name}{gap})*{name}(?:{gap})?(?i:straße|strasse|str\.?|weg|allee|gasse|platz|ring){gap}{number}"
    );
    // Prepositional street names need not have a conventional street suffix.
    let named = format!(
        r"(?:Am|Im|An{gap}der|Auf{gap}dem|In{gap}der){gap}(?:\p{{Ll}}+{gap})?(?:{name}{gap})+{number}"
    );
    let locality = format!(r"{name}(?:{gap}{name})*");
    // A final dot belongs to the sentence unless a locality follows it.
    let district = format!(r"(?P<link>am|im|an{gap}der|auf{gap}der){gap}(?P<district>{locality})");
    let inline_unit = format!(r",{gap}{unit}{gap}[\p{{L}}0-9-]+\b");
    let city_tail =
        format!(r",{gap}(?:{before}{gap})?{locality}(?:{gap}{district}|,{gap}{us}|{gap}{uk})?");
    let tail = format!(r"\.?(?:{inline_unit})?(?:{city_tail})?");
    let prose = Regex::new(&format!(
        r"{cue}{gap}(?P<value>(?:{english}|{german}|{named})\b{tail})\b"
    ))?;
    Ok((continuation, prose))
}

// A weekday after "am" is delivery timing, not part of a German locality.
pub(super) fn value_range(captures: regex::Captures<'_>) -> std::ops::Range<usize> {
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
