use crate::{decode, detectors::Pattern, Denial};

pub const DEFAULT_POLICY: &str = r#"{"base-email":"mask","de-plate":"mask"}"#;
const PACKS: [&str; 2] = [
    include_str!("../../packs/base-email.json"),
    include_str!("../../packs/de-plate.json"),
];

pub(super) enum Rule {
    Deny,
    Ask,
    Mask,
    Allow,
}

pub(super) fn compile(config: &str) -> Result<Vec<(Pattern, Rule)>, Denial> {
    let mut settings = decode::parse(config).map_err(|_| Denial::Configuration)?;
    let choices = settings
        .as_object_mut()
        .filter(|v| !v.is_empty())
        .ok_or(Denial::Configuration)?;
    let mut rules = Vec::new();
    for pack in PACKS {
        let spec = decode::parse(pack).map_err(|_| Denial::Configuration)?;
        let id = spec["id"].as_str().ok_or(Denial::Configuration)?;
        let rule = match choices.remove(id) {
            None => Rule::Mask,
            Some(value) => match value.as_str() {
                Some("deny") => Rule::Deny,
                Some("ask") => Rule::Ask,
                Some("mask") => Rule::Mask,
                Some("allow") => Rule::Allow,
                _ => return Err(Denial::Configuration),
            },
        };
        let pattern = spec["pattern"].as_str().ok_or(Denial::Configuration)?;
        rules.push((
            Pattern::new(pattern).map_err(|_| Denial::Configuration)?,
            rule,
        ));
    }
    if !choices.is_empty() {
        return Err(Denial::Configuration);
    }
    Ok(rules)
}
