//! Match full names in explicit cues, requests and subject positions.
use regex::Regex;

mod model;
pub(crate) use model::PersonModel;

const GAP: &str = r"[\p{Zs}\t]+";

fn name_pattern() -> String {
    let gap = GAP;
    let title = r"(?i:mr|mrs|ms|dr|prof|herr|frau)\.?";
    let word = r"(?:[OD]['’])?\p{Lu}[\p{Ll}\p{M}]+(?:\p{Lu}[\p{Ll}\p{M}]+)*(?:[-'’]\p{Lu}?[\p{Ll}\p{M}]+)*";
    let link = r"(?:\p{Lu}\.|van|von|der|den|de|del|da|di|dos|du|la|le|zu|zur)";
    format!(
        r"(?P<title>{title}{gap})?(?P<value>(?P<given>{word})(?:{gap}(?:{link}{gap})*{word})+)\b"
    )
}

pub(in crate::core::detectors) struct Patterns {
    cues: [Regex; 3],
    predicate: Regex,
    clause: Regex,
}

pub(super) fn patterns() -> Result<Patterns, regex::Error> {
    let cue = r"(?i:\b(?:(?P<contact>contact|bitte kontaktieren sie|reviewed by|approved by|signed off by|spoke (?:to|with)|geprüft von|freigegeben von)|the assigned consultant is|our colleague is|unsere kollegin heißt|unser kollege heißt|ask for|my name is|ich heiße|ich heisse|please call|callback for|rückruf für|mein name ist|ansprechpartner ist))";
    let gap = GAP;
    let name = name_pattern();
    let closing =
        r"(?i:\b(?:best regards|kind regards|viele grüße|herzliche grüße|mit freundlichen grüßen))";
    let separator = r"(?:,[\p{Zs}\t]+|,?[\p{Zs}\t]*\r?\n[\p{Zs}\t]*)";
    let direct = Regex::new(&format!(r"(?:{cue}{gap}|{closing}{separator}){name}"))?;

    // A rejected introduction must not consume an independent direct cue.
    let intro = r"(?i:\b(?P<intro>ich bin|i am|i['’]m|(?P<speaker>this is)))";
    let role = r"(?i:\b(?P<role>new hire|manager|colleague|customer|consultant|client|kollegin|kollege|kunde|kundin|berater|beraterin)),";
    let introduction = Regex::new(&format!(r"(?:{intro}|{role}){gap}{name}"))?;

    // Keep requests separate: a rejected subject must not hide a direct cue.
    let subject = r"(?i:\b(?P<contact>could|can|would|dafür ist|für (?:die|den|das) \p{L}+ ist))";
    let action =
        r"(?:take|review|send|join|call|check|confirm|help|share|zuständig|verantwortlich)";
    let request = Regex::new(&format!(r"{subject}{gap}{name}{gap}{action}\b"))?;

    // Clause boundaries prevent arbitrary capitalized fragments in prose
    // from becoming subjects. A name alone is not sufficient evidence.
    let boundary = r"(?:^|[\r\n.!?,:;])[\p{Zs}\t]*";
    let predicate = r"(?:called|sent|replied|arrived|signed|confirmed|asked|wrote|joined|responded|emailed|ruft|antwortete|unterschrieb|schrieb|meldet sich|hat (?:(?:heute|gestern|gerade|bereits) )?angerufen|kommt (?:heute|morgen|später)|fragte)";
    let clause = Regex::new(&format!(r"(?P<clause>{boundary}){name}{gap}{predicate}\b"))?;
    Ok(Patterns {
        cues: [direct, request, introduction],
        predicate: Regex::new(predicate)?,
        clause,
    })
}

impl Patterns {
    pub fn extend(&self, text: &str, spans: &mut Vec<std::ops::Range<usize>>) {
        // Avoid scanning every line for name candidates in logs with no
        // relevant verb. Both expressions use the same predicate source.
        let clause = self.predicate.is_match(text).then_some(&self.clause);
        for pattern in self.cues.iter().chain(clause) {
            spans.extend(
                pattern
                    .captures_iter(text)
                    .filter(|c| accepts(c, text))
                    .map(|c| c.name("value").unwrap().range()),
            );
        }
    }
}

fn accepts(captures: &regex::Captures<'_>, text: &str) -> bool {
    let value = captures.name("value").unwrap();
    let tail = &text[value.end()..];
    let role = captures.name("role").is_some();
    if role && !tail.starts_with(',') {
        return false;
    }
    // "This is" also introduces products and headings. Require affiliation.
    if captures.name("speaker").is_some() && !tail.starts_with(" from ") {
        return false;
    }
    if captures.name("title").is_some() {
        return true;
    }
    let weak = role || captures.name("clause").is_some() || captures.name("intro").is_some();
    if weak && unlikely_subject(value.as_str()) {
        return false;
    }
    // Never veto self-identification by name, signatures or explicit fields.
    !(weak || captures.name("contact").is_some()) || !is_department(value.as_str())
}

fn unlikely_subject(value: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "The", "Our", "Das", "Die", "Der", "Unsere", "Unser", "Not", "Very", "Heute", "Please",
        "Contact", "Project", "Projekt",
    ];
    const SUFFIXES: &[&str] = &[
        "Team",
        "Service",
        "Notes",
        "System",
        "Bot",
        "Support",
        "Desk",
        "Department",
        "Office",
        "Airlines",
        "Corp",
        "Inc",
        "Ltd",
        "Company",
        "Plattform",
    ];
    let mut words = value.split_whitespace();
    words.next().is_some_and(|first| PREFIXES.contains(&first))
        || words
            .next_back()
            .is_some_and(|last| SUFFIXES.contains(&last))
}

fn is_department(value: &str) -> bool {
    let mut words = value.split_whitespace();
    matches!(
        (words.next(), words.next(), words.next()),
        (
            Some("Technical" | "Customer" | "Product"),
            Some("Support"),
            None
        ) | (Some("Customer"), Some("Service"), None)
            | (Some("Quality"), Some("Assurance"), None)
            | (Some("Interne"), Some("Revision"), None)
            | (Some("Human"), Some("Resources"), None)
            | (Some("Service" | "Help"), Some("Desk"), None)
            | (
                Some("Technischer" | "Technischen"),
                Some("Support" | "Kundendienst"),
                None
            )
    )
}
