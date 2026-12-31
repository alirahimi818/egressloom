//! Offline, synthetic-only policy. No runtime plug-ins, network, or persistence.
use crate::{adapters, decode, detectors::PackDetector, policy, vault::Vault, Denial};

pub use super::registry::DEFAULT_POLICY;
use super::registry::{self, Rule};
use super::schema::Field;
pub use super::schema::RecordSchema;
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
        self.inspect(input, None)
    }

    /// Inspect a record against a separately supplied, trusted schema.
    pub fn process_record(
        &self,
        input: &str,
        schema: &RecordSchema,
    ) -> Result<(ReleasedDocument, Vault), Denial> {
        self.inspect(input, Some(schema))
    }

    fn inspect(
        &self,
        input: &str,
        schema: Option<&RecordSchema>,
    ) -> Result<(ReleasedDocument, Vault), Denial> {
        let decoded = decode::parse(input)?;
        let mut vault = Vault::new();
        let mut pending = false;
        let mut rewrite = |parts: &[&str], structural: bool, field: Field| {
            match field {
                Field::Deny => return Err(Denial::Policy),
                Field::Ask => pending = true,
                _ => (),
            }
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
            // A whole-field mask supersedes narrower matches, never a denial.
            if matches!(field, Field::Mask) && !text.is_empty() {
                masks.clear();
                masks.push(0..text.len());
            }
            policy::rewrite(parts, &text, masks, |original| vault.issue(original))
        };
        let output = match schema {
            None => adapters::transform(decoded, &mut |parts, structural| {
                rewrite(parts, structural, Field::Scan)
            })?,
            Some(schema) => schema.transform(decoded, |text, field| {
                rewrite(&[text], false, field)?
                    .pop()
                    .ok_or(Denial::Incomplete)
            })?,
        };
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
