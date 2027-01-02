//! Shape hints only, applied exclusively after an explicitly labelled address.
use regex::Regex;

pub(super) fn pattern() -> Result<Regex, regex::Error> {
    let unit = r"(?i:unit|apt\.?|suite|floor|wohnung|etage|bâtiment|appartement|piso|interno)";
    let gap = r"[\p{Zs}\t]+";
    let city = r"\p{L}[\p{L}\p{M}.'’ -]*";
    // Numeric, PL, PT, NL and spaced central European postcode forms.
    let before =
        r"(?:[0-9]{4,6}|[0-9]{2}-[0-9]{3}|[0-9]{4}-[0-9]{3}|[0-9]{4} ?[A-Z]{2}|[0-9]{3} [0-9]{2})";
    let uk = r"[A-Z]{1,2}[0-9][A-Z0-9]? [0-9][A-Z]{2}";
    let us = r"[A-Z]{2}[ \t]+[0-9]{5}(?:-[0-9]{4})?";
    Regex::new(&format!(
        r"^[ \t]*(?:{unit}{gap}[\p{{L}}0-9-]+|{before}{gap}{city}|{city}{gap}{uk}|{city},{gap}{us})[ \t]*$"
    ))
}
