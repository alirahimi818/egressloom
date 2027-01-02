//! Require a cue and two full words. Initials and particles cannot end a match.
use regex::Regex;

pub(super) fn pattern() -> Result<Regex, regex::Error> {
    let cue = r"(?i:\b(?:contact|ask for|my name is|please call|callback for|rückruf für|bitte kontaktieren sie|mein name ist|ansprechpartner ist))";
    let gap = r"[\p{Zs}\t]+";
    let title = r"(?i:mr|mrs|ms|dr|prof|herr|frau)\.?";
    let word = r"(?:[OD]['’])?\p{Lu}[\p{Ll}\p{M}]+(?:\p{Lu}[\p{Ll}\p{M}]+)*(?:[-'’]\p{Lu}?[\p{Ll}\p{M}]+)*";
    let link = r"(?:\p{Lu}\.|van|von|der|den|de|del|da|di|dos|du|la|le|zu|zur)";
    Regex::new(&format!(
        r"{cue}{gap}(?:{title}{gap})?({word}(?:{gap}(?:{link}{gap})*{word})+)\b"
    ))
}
