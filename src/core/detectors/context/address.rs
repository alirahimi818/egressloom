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
    let cue = r"(?i:\b(?:ship to|deliver to|send the parcel to|the parcel goes to|meet at|i live at|lieferung an|das paket geht an|treffpunkt ist|ich wohne in|bitte liefern an))";
    let name = r"\p{Lu}[\p{L}\p{M}'’-]*";
    let number = r"[0-9]{1,5}[A-Za-z]?(?:[-/][0-9]{1,5}[A-Za-z]?)?";
    let suffix = r"(?i:street|road|avenue|drive|lane|crescent|way|court|boulevard|place|square)";
    let english = format!(r"{number}{gap}(?:{name}{gap})+{suffix}");
    let german = format!(
        r"(?:{name}{gap})*{name}(?:{gap})?(?i:straße|strasse|weg|allee|gasse|platz|ring){gap}{number}"
    );
    let locality = format!(r"{name}(?:{gap}{name})*");
    let tail = format!(r"(?:,{gap}(?:{before}{gap})?{locality}(?:,{gap}{us}|{gap}{uk})?)?");
    let prose = Regex::new(&format!(
        r"{cue}{gap}(?P<value>(?:{english}|{german}){tail})\b"
    ))?;
    Ok((continuation, prose))
}
