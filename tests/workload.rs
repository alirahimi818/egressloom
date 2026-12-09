//! Test exact synthetic spans inside common developer and support artifacts.
use regex::Regex;
use std::time::Instant;

fn settings() -> Vec<(String, Regex)> {
    let mut rules = Vec::new();
    for entry in std::fs::read_dir("packs").unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let p: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        rules.push((
            p["id"].as_str().unwrap().into(),
            Regex::new(p["pattern"].as_str().unwrap()).unwrap(),
        ));
    }
    rules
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
    assert!(!cases.is_empty());
    let start = Instant::now();
    for (rule, text, value) in &cases {
        assert_eq!(
            rule.find_iter(text).map(|m| m.as_str()).collect::<Vec<_>>(),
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
        assert_eq!(rule.find_iter(&text).count(), 3);
    }
}
