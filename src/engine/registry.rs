use crate::{decode, detectors::PackDetector, Denial};

pub const DEFAULT_POLICY: &str = r#"{"base-email":"mask","base-git-identity":"mask","base-secret-assignment":"mask","base-person-label":"mask","base-address-label":"mask","de-plate":"mask","finance-card":"mask","finance-iban":"mask","finance-iban-eu":"mask","automotive-vin":"mask"}"#;
use super::{catalog::PACKS, terms::ProtectedTerms};

#[derive(Clone, Copy)]
pub(super) enum Rule {
    Deny,
    Ask,
    Mask,
    MaskPlate,
    Allow,
}

pub(super) struct Compiled {
    pub rules: Vec<(PackDetector, Rule)>,
    pub terms: Option<ProtectedTerms>,
}

pub(super) fn compile(config: &str) -> Result<Compiled, Denial> {
    let mut settings = decode::parse(config).map_err(|_| Denial::Configuration)?;
    let choices = settings
        .as_object_mut()
        .filter(|v| !v.is_empty())
        .ok_or(Denial::Configuration)?;
    let terms = choices
        .remove("protected-terms")
        .map(ProtectedTerms::compile)
        .transpose()?;
    let mut rules = Vec::new();
    for pack in PACKS.iter().filter(|p| p.offline) {
        let spec = decode::parse(pack.source).map_err(|_| Denial::Configuration)?;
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
        let rule = match (id, rule) {
            ("de-plate", Rule::Mask) => Rule::MaskPlate,
            (_, rule) => rule,
        };
        rules.push((PackDetector::compile(&spec)?, rule));
    }
    if !choices.is_empty() {
        return Err(Denial::Configuration);
    }
    Ok(Compiled { rules, terms })
}
