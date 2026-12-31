use egressloom::{
    detectors::PackDetector,
    offline::{Engine, DEFAULT_POLICY},
    Denial,
};
use serde_json::json;

// Independent synthetic sample shapes, not derived from the production packs.
const CASES: &[(&str, usize)] = &[
    ("AT00", 20),
    ("BE00", 16),
    ("BG00TEST", 22),
    ("CY00", 28),
    ("CZ00", 24),
    ("DE00", 22),
    ("DK00", 18),
    ("EE00", 20),
    ("ES00", 24),
    ("FI00", 18),
    ("FR000000000000DEMO", 27),
    ("GR000000000TEST", 27),
    ("HR00", 21),
    ("HU00", 28),
    ("IE00TEST", 22),
    ("IT00X0000000000DEMO", 27),
    ("LT00", 20),
    ("LU00000DEMO", 20),
    ("LV00TESTDEMO", 21),
    ("MT00TEST00000DEMO", 31),
    ("NL00TEST", 18),
    ("PL00", 28),
    ("PT00", 25),
    ("RO00TESTDEMO", 24),
    ("SE00", 24),
    ("SI00", 19),
    ("SK00", 24),
];

#[test]
fn eu_formats_mask_once_and_restore_exactly() {
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let countries: serde_json::Value =
        serde_json::from_str(include_str!("generated/profiles/countries.json")).unwrap();
    assert_eq!(countries.as_object().unwrap().len(), CASES.len());
    for code in countries.as_object().unwrap().keys() {
        assert!(CASES.iter().any(|(s, _)| s.starts_with(code)));
    }
    for &(prefix, length) in CASES {
        let compact = format!("{prefix}{}", "3".repeat(length - prefix.len()));
        for sep in ["", "-", " ", "\u{202f}"] {
            let value = compact
                .as_bytes()
                .chunks(4)
                .map(|s| std::str::from_utf8(s).unwrap())
                .collect::<Vec<_>>()
                .join(sep)
                .to_ascii_lowercase();
            let text = format!("Account: {value}.");
            let (doc, vault) = engine.process(&json!({"input":text}).to_string()).unwrap();
            let body = doc.into_value();
            let masked = body["input"].as_str().unwrap();
            assert!(
                masked.starts_with("Account: [EL_") && masked.ends_with("].") && masked.len() == 47,
                "{prefix}"
            );
            let mut display = vault.display();
            assert_eq!(
                display.push(masked.as_bytes()).unwrap() + &display.finish().unwrap(),
                text
            );
        }
    }
}

#[test]
fn german_override_never_relaxes_other_countries() {
    let engine = Engine::new(r#"{"finance-iban":"allow","finance-iban-eu":"deny"}"#).unwrap();
    let german = r#"{"input":"DE00000000000000000000"}"#;
    assert_eq!(
        engine.process(german).unwrap().0.into_value()["input"],
        "DE00000000000000000000"
    );
    assert_eq!(
        engine
            .process(r#"{"input":"DE00000000000000000000; NL00TEST0000000042"}"#)
            .err(),
        Some(Denial::Policy)
    );
}

#[test]
fn inconsistent_iban_metadata_is_rejected() {
    let base = json!({"entity":"iban","countries":["NL"],"iban":{"NL":"aaaannnnnnnnnn"}});
    assert!(PackDetector::compile(&base).is_ok());
    for (field, invalid) in [
        ("countries", json!(["BE"])),
        ("iban", json!({"NL":"aaaannnnnnnnnx"})),
        ("pattern", json!(".*")),
        ("validator", json!("luhn")),
    ] {
        let mut spec = base.clone();
        spec[field] = invalid;
        assert!(matches!(
            PackDetector::compile(&spec),
            Err(Denial::Configuration)
        ));
    }
}
