//! Offline, synthetic-only policy. No runtime plug-ins, network, or persistence.
use crate::{adapters, decode, detectors::PackDetector, policy, vault::Vault, Denial, Detector};

pub use super::incremental::RecordSession;
pub use super::registry::DEFAULT_POLICY;
use super::registry::{self, Rule};
use super::schema::Field;
pub use super::schema::RecordSchema;
use super::ReleasedDocument;

pub struct Engine {
    rules: Vec<(PackDetector, Rule)>,
    required: Vec<(Box<dyn Detector + Send + Sync>, Rule)>,
}

impl Engine {
    /// Partial configs retain masking for all omitted packs.
    pub fn new(config: &str) -> Result<Self, Denial> {
        let rules = registry::compile(config)?;
        Ok(Self {
            rules,
            required: Vec::new(),
        })
    }

    /// Attach a trusted in-process detector. Failures never fall back to rules alone.
    /// Additional findings can only strengthen the built-in policy.
    pub fn with_required_detector(
        mut self,
        detector: impl Detector + Send + Sync + 'static,
    ) -> Self {
        self.required.push((Box::new(detector), Rule::Mask));
        self
    }

    /// Attach trusted local inference returning leading name words or full names as byte spans.
    /// Full-name candidates inherit ask/deny and always mask at minimum.
    pub fn with_person_model(
        mut self,
        model: impl Detector + Send + Sync + 'static,
    ) -> Result<Self, Denial> {
        let rule = self
            .rules
            .iter()
            .find(|(pack, _)| pack.is_person())
            .map(|(_, rule)| *rule)
            .ok_or(Denial::Configuration)?;
        let detector = crate::detectors::PersonModel::new(model)?;
        self.required.push((Box::new(detector), rule));
        Ok(self)
    }

    /// The caller must drop this request's vault on completion or cancellation.
    pub fn process(&self, input: &str) -> Result<(ReleasedDocument, Vault), Denial> {
        self.inspect(input, None, None)
    }

    /// Inspect a record against a separately supplied, trusted schema.
    pub fn process_record(
        &self,
        input: &str,
        schema: &RecordSchema,
    ) -> Result<(ReleasedDocument, Vault), Denial> {
        self.inspect(input, Some(schema), None)
    }

    pub(super) fn inspect(
        &self,
        input: &str,
        schema: Option<&RecordSchema>,
        mut cache: Option<&mut super::incremental::Cache>,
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
            let mut scan = || {
                let mut masks = Vec::new();
                for (detector, rule) in &self.rules {
                    let hits = policy::checked_spans(detector, &text)?;
                    if hits.is_empty() {
                        continue;
                    }
                    match rule {
                        Rule::Deny => return Err(Denial::Policy),
                        Rule::Ask => pending = true,
                        Rule::MaskPlate
                            if matches!(field, Field::ApprovedReleaseId)
                                && hits.len() == 1
                                && hits[0] == (0..text.len()) =>
                        {
                            continue;
                        }
                        Rule::Mask | Rule::MaskPlate if structural => return Err(Denial::Policy),
                        Rule::Mask | Rule::MaskPlate => masks.extend(hits),
                        Rule::Allow => (),
                    }
                }
                Ok(masks)
            };
            // Only successful records are committed. Ask and deny can never
            // become cache hits. Schema and required detectors run on every edit.
            let mut masks = match cache.as_deref_mut() {
                Some(cache) if !matches!(field, Field::ApprovedReleaseId) => {
                    cache.scan(&text, scan)?
                }
                _ => scan()?,
            };
            for (detector, rule) in &self.required {
                let hits = policy::checked_spans(detector.as_ref(), &text)?;
                if hits.is_empty() {
                    continue;
                }
                if structural || matches!(rule, Rule::Deny) {
                    return Err(Denial::Policy);
                }
                if matches!(rule, Rule::Ask) {
                    pending = true;
                } else {
                    masks.extend(hits);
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
