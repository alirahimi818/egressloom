//! Require a cue and two full words. Initials and particles cannot end a match.
use regex::Regex;

pub(super) fn pattern() -> Result<Regex, regex::Error> {
    let cue = r"(?i:\b(?:(?P<contact>contact|bitte kontaktieren sie|reviewed by|approved by|geprüft von|freigegeben von)|the assigned consultant is|our colleague is|unsere kollegin heißt|unser kollege heißt|ask for|my name is|please call|callback for|rückruf für|mein name ist|ansprechpartner ist))";
    let gap = r"[\p{Zs}\t]+";
    let title = r"(?i:mr|mrs|ms|dr|prof|herr|frau)\.?";
    let word = r"(?:[OD]['’])?\p{Lu}[\p{Ll}\p{M}]+(?:\p{Lu}[\p{Ll}\p{M}]+)*(?:[-'’]\p{Lu}?[\p{Ll}\p{M}]+)*";
    let link = r"(?:\p{Lu}\.|van|von|der|den|de|del|da|di|dos|du|la|le|zu|zur)";
    Regex::new(&format!(
        r"{cue}{gap}(?P<title>{title}{gap})?(?P<value>{word}(?:{gap}(?:{link}{gap})*{word})+)\b"
    ))
}

// A bare contact, review or approval cue can name a department. Never apply this to
// self-identification, titled people or independently detected form fields.
pub(super) fn is_department(captures: &regex::Captures<'_>) -> bool {
    if captures.name("contact").is_none() || captures.name("title").is_some() {
        return false;
    }
    let mut words = captures["value"].split_whitespace();
    matches!(
        (words.next(), words.next(), words.next()),
        (
            Some("Technical" | "Customer" | "Product"),
            Some("Support"),
            None
        ) | (Some("Customer"), Some("Service"), None)
            | (Some("Human"), Some("Resources"), None)
            | (Some("Service" | "Help"), Some("Desk"), None)
            | (
                Some("Technischer" | "Technischen"),
                Some("Support" | "Kundendienst"),
                None
            )
    )
}
