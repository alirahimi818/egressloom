//! Test exact synthetic spans inside common developer and support artifacts.
use egressloom::{detectors::PackDetector, engine::catalog::PACKS, Detector};
use std::time::Instant;

fn settings() -> Vec<(String, PackDetector)> {
    PACKS
        .iter()
        .map(|pack| {
            let p: serde_json::Value = serde_json::from_str(pack.source).unwrap();
            (
                p["id"].as_str().unwrap().into(),
                PackDetector::compile(&p).unwrap(),
            )
        })
        .collect()
}

#[test]
fn synthetic_workflows() {
    let rules = settings();
    let mut cases = Vec::new();
    for i in 1..=100 {
        let email = format!("claim+{i}@example.invalid");
        let mrn = format!("MRN-{i:06}");
        let plate = format!("B-XY {i}");
        let claim = format!("CLM-2026-{i:06}");
        let ssn = format!("000-00-{i:04}");
        let iban = format!("DE00 0000 0000 0000 0000 {n:02}", n = i % 100);
        for (pack,text,value) in [
            ("base-email",format!("proxy.log:{i}: ERROR delivery failed for <{email}>; retry=false"),email.clone()),
            ("base-email",format!("--- old\n+++ new\n+  owner: {email}\n-  owner: null"),email.clone()),
            ("health-mrn",format!("Ward,Patient,Status\r\nA,{mrn},pending\r\n"),mrn.clone()),
            ("insurance-claim",serde_json::json!({"type":"function_call_output","output":{"claim":claim,"contact":email}}).to_string(),claim.clone()),
            ("de-plate",format!("Schadenfall {claim}: Fahrzeug {plate}, Rückfrage offen."),plate.clone()),
            ("finance-iban",format!("BEGIN;\nUPDATE transfers SET account='{iban}' WHERE id={i};\nROLLBACK;"),iban),
            ("us-ssn",format!("<employee id='{i}'><ssn>{ssn}</ssn></employee>"),ssn),
            ("gb-postcode",format!("Shipment #{i} → SW1A 1AA\nstatus: dispatched"),"SW1A 1AA".to_owned()),
            ("de-postal",format!("Lieferung {i}: 80331 München\nKontakt: {email}"),"80331 München".to_owned()),
        ]{
            if let Some((_,rule))=rules.iter().find(|r|r.0==pack){
                cases.push((rule,text,value));
            }
        }
    }
    assert_eq!(cases.len(), 900);
    let start = Instant::now();
    for (rule, text, value) in &cases {
        assert_eq!(
            rule.scan(text)
                .unwrap()
                .spans
                .into_iter()
                .map(|r| &text[r])
                .collect::<Vec<_>>(),
            [value.as_str()]
        );
    }
    println!(
        "{} positive checks in {:?} excluding compilation; not a latency guarantee",
        cases.len(),
        start.elapsed()
    );
}

#[test]
fn long_input_checks_both_ends_and_middle() {
    for (id, rule) in settings() {
        if id != "base-email" {
            continue;
        }
        let padding = "INFO refresh completed\n".repeat(4096);
        let text = format!(
            "start@example.invalid\n{padding}mid@example.invalid\n{padding}end@example.invalid"
        );
        assert_eq!(rule.scan(&text).unwrap().spans.len(), 3);
    }
}

#[cfg(not(debug_assertions))]
fn sample(mut run: impl FnMut()) -> (u128, u128) {
    for _ in 0..5 {
        run();
    }
    let mut us = [0; 100];
    for elapsed in &mut us {
        let start = Instant::now();
        run();
        *elapsed = start.elapsed().as_micros();
    }
    us.sort_unstable();
    (us[49], us[94])
}

/// Measure one in-process request at a time; exclude process startup and network.
#[test]
#[cfg(not(debug_assertions))]
fn full_engine_latency() {
    use egressloom::{
        decode,
        offline::{Engine, DEFAULT_POLICY},
    };
    use std::hint::black_box;

    let start = Instant::now();
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    println!("engine initialization: {} µs", start.elapsed().as_micros());
    let terms: Vec<_> = (0..1000).map(|i| format!("reserved-{i:04}")).collect();
    let layered = Engine::new(&serde_json::json!({"protected-terms":terms}).to_string()).unwrap();
    for bytes in [4096, 32768] {
        let payload = |padding: &str| {
            let text = format!(
                "Callback for Mia McDemo.\n{padding}\nreply: zoë@example.invalid\nAnschrift: Demo 8\n12-345 Łódź"
            );
            serde_json::json!({"input": text}).to_string()
        };
        let spare = bytes - payload("").len();
        let line = "INFO Übersicht: synthetic check complete\n";
        let encoded = payload(line).len() - payload("").len();
        let input = payload(&(line.repeat(spare / encoded) + &" ".repeat(spare % encoded)));
        assert_eq!(input.len(), bytes);
        let (doc, _) = engine.process(&input).unwrap();
        let body = doc.into_value();
        let masked = body["input"].as_str().unwrap();
        assert_eq!(masked.matches("[EL_").count(), 3);
        for original in ["McDemo", "zoë", "Łódź"] {
            assert!(!masked.contains(original));
        }
        let baseline = sample(|| {
            let body = decode::parse(black_box(&input)).unwrap();
            black_box(serde_json::to_vec(&body).unwrap());
        });
        let full = sample(|| {
            let (doc, _vault) = engine.process(black_box(&input)).unwrap();
            black_box(serde_json::to_vec(&doc.into_value()).unwrap());
        });
        let guarded = sample(|| {
            let (doc, _vault) = layered.process(black_box(&input)).unwrap();
            black_box(serde_json::to_vec(&doc.into_value()).unwrap());
        });
        println!("{bytes} bytes p50/p95 µs: JSON only {baseline:?}, full inspection {full:?}, plus 1000 protected terms {guarded:?}");
    }
}

#[test]
#[cfg(not(debug_assertions))]
fn successive_record_edits() {
    use egressloom::offline::{Engine, RecordSchema, DEFAULT_POLICY};
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let schema = RecordSchema::new(r#"{"rows":["scan"]}"#).unwrap();
    let mut session = engine.record_session(&schema).unwrap();
    let mut rows: Vec<_> = (0..64)
        .map(|i| format!("{} row {i}: zoë@example.invalid", "test ".repeat(90)))
        .collect();
    let inputs: Vec<_> = (0..105)
        .map(|i| {
            rows[i % 64] = format!("{} edit {i}: qa@example.invalid", "test ".repeat(90));
            serde_json::json!({"rows":rows}).to_string()
        })
        .collect();
    let mut full_inputs = inputs.iter();
    let full = sample(|| {
        let (doc, _vault) = engine
            .process_record(full_inputs.next().unwrap(), &schema)
            .unwrap();
        std::hint::black_box(serde_json::to_vec(&doc.into_value()).unwrap());
    });
    let mut edits = inputs.iter();
    let warm = sample(|| {
        let (doc, _vault) = session.process(edits.next().unwrap()).unwrap();
        std::hint::black_box(serde_json::to_vec(&doc.into_value()).unwrap());
    });
    assert_eq!(session.reused_fields(), 63);
    println!("64 fields, 1 edit p50/p95 µs: full {full:?}, incremental {warm:?}");
}
