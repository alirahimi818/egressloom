use egressloom::{
    detectors::Pattern,
    offline::{Engine, RecordSchema, DEFAULT_POLICY},
    Denial, Detector, FindingSet,
};

struct Broken(usize);
impl Detector for Broken {
    fn scan(&self, text: &str) -> Result<FindingSet, Denial> {
        match self.0 {
            0 => Err(Denial::Incomplete),
            1 => Ok(FindingSet {
                inspected: 0..text.len() - 1,
                spans: vec![],
            }),
            _ => Ok(FindingSet {
                inspected: 0..text.len(),
                spans: std::iter::once(1..2).collect(),
            }),
        }
    }
}

#[test]
fn provider_failure_truncation_and_invalid_utf8_offsets_block_release() {
    for (mode, reason) in [
        (0, Denial::Incomplete),
        (1, Denial::Incomplete),
        (2, Denial::InvalidSpan),
    ] {
        let engine = Engine::new(DEFAULT_POLICY)
            .unwrap()
            .with_required_detector(Broken(mode));
        assert_eq!(engine.process(r#"{"input":"Émile"}"#).err(), Some(reason));
    }
}

#[test]
fn extra_findings_merge_with_rules_and_cannot_be_waived_by_allow() {
    let engine = Engine::new(r#"{"base-email":"allow"}"#)
        .unwrap()
        .with_required_detector(Pattern::new("demo@example.invalid").unwrap())
        .with_required_detector(Pattern::new("Example B-AB").unwrap());
    let schema = RecordSchema::new(r#"{"note":"scan"}"#).unwrap();
    let (doc, vault) = engine
        .process_record(
            r#"{"note":"demo@example.invalid / Example B-AB 1234"}"#,
            &schema,
        )
        .unwrap();
    let body = doc.into_value();
    let out = body["note"].as_str().unwrap();
    assert_eq!(out.len(), 2 * 37 + 3);
    let mut display = vault.display();
    assert_eq!(
        display.push(out.as_bytes()).unwrap() + &display.finish().unwrap(),
        "demo@example.invalid / Example B-AB 1234"
    );
}

#[test]
fn structural_findings_are_never_rewritten() {
    let engine = Engine::new(DEFAULT_POLICY)
        .unwrap()
        .with_required_detector(Pattern::new("call_demo").unwrap());
    assert_eq!(
        engine
            .process(
                r#"{"input":[{"type":"function_call_output","call_id":"call_demo","output":"ok"}]}"#
            )
            .err(),
        Some(Denial::Policy)
    );
}
