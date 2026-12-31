//! Offline, synthetic-only policy. No runtime plug-ins, network, or persistence.
use crate::{adapters, decode, detectors::PackDetector, policy, vault::Vault, Denial};

pub use super::registry::DEFAULT_POLICY;
use super::registry::{self, Rule};
use super::ReleasedDocument;

pub struct Engine {
    rules: Vec<(PackDetector, Rule)>,
}

impl Engine {
    /// Partial configs retain masking for all omitted packs.
    pub fn new(config: &str) -> Result<Self, Denial> {
        let rules = registry::compile(config)?;
        Ok(Self { rules })
    }

    /// The caller must drop this request's vault on completion or cancellation.
    pub fn process(&self, input: &str) -> Result<(ReleasedDocument, Vault), Denial> {
        let decoded = decode::parse(input)?;
        let mut vault = Vault::new();
        let mut pending = false;
        let output = adapters::transform(decoded, &mut |parts, structural| {
            let text = parts.concat();
            let mut masks = Vec::new();
            for (detector, rule) in &self.rules {
                let hits = policy::checked_spans(detector, &text)?;
                if hits.is_empty() {
                    continue;
                }
                match rule {
                    Rule::Deny => return Err(Denial::Policy),
                    Rule::Ask => pending = true,
                    Rule::Mask if structural => return Err(Denial::Policy),
                    Rule::Mask => masks.extend(hits),
                    Rule::Allow => (),
                }
            }
            policy::rewrite(parts, &text, masks, |original| vault.issue(original))
        })?;
        // Never publish partial results. A later hard denial wins over ask.
        if pending {
            return Err(Denial::ApprovalRequired);
        }
        if output.to_string().len() > decode::MAX_BYTES {
            return Err(Denial::Limit);
        }
        Ok((ReleasedDocument(output), vault))
    }
}
