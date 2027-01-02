use egressloom::{
    detectors::PackDetector,
    engine::catalog::PACKS,
    offline::{Engine, DEFAULT_POLICY},
    Denial, Detector,
};
use serde_json::json;

#[path = "generated/random.rs"]
mod random;

fn detector(path: &str) -> PackDetector {
    let spec = PACKS.iter().find(|pack| pack.path == path).unwrap();
    PackDetector::compile(&serde_json::from_str(spec.source).unwrap()).unwrap()
}

#[test]
fn generated_english_and_german_context_has_exact_byte_boundaries() {
    let person = detector("base/base-person-label.json");
    let address = detector("base/base-address-label.json");
    for (lang, cues, labels) in [
        (
            "en",
            ["Please contact", "My name is"],
            ["Home address", "Shipping address"],
        ),
        (
            "de",
            ["Bitte kontaktieren Sie", "Mein Name ist"],
            ["Anschrift", "Lieferadresse"],
        ),
    ] {
        for seed in 0..200 {
            let mut rng = random::Choices::new(seed);
            let cue = rng.pick(&cues);
            let title = rng.pick(&["", "Dr. ", "Prof. "]);
            let first = rng.pick(&["Zoë", "João", "Léa", "Jean-Luc", "Mu\u{308}ller"]);
            let middle = rng.pick(&["van der", "von", "de la", "A.", "B. C.", "J. de"]);
            let last = rng.pick(&["O’Neill", "D'Arcy", "Beispiel", "Éxample-Test"]);
            let name = format!("{first} {middle} {last}");
            let prefix = format!("🧪 #{seed}: {cue}\u{a0}{title}");
            let text = format!("{prefix}{name}. | OK");
            let id = format!("context:{lang}:{seed}");
            assert_eq!(
                person.scan(&text).unwrap().spans,
                vec![prefix.len()..prefix.len() + name.len()],
                "{id}"
            );
            let negative = format!(
                "{cue} {} #{seed}",
                rng.pick(&["the team", "den Support", "Support", "service desk"])
            );
            assert!(person.scan(&negative).unwrap().spans.is_empty(), "{id}");

            let prefix = format!("{}: ", rng.pick(&labels));
            let newline = rng.pick(&["\n", "\r\n"]);
            let city = rng.pick(&[
                "12-345 Łódź",
                "1234-567 Vila Nova",
                "1234 AB Den Haag",
                "123 45 Brno",
                "London SW1A 1AA",
                "12345 Teststadt",
            ]);
            let value = format!("Demo {seed}{newline}Unit 4{newline}{city}");
            let text = format!("{prefix}{value}{newline}Status: OK");
            assert_eq!(
                address.scan(&text).unwrap().spans,
                vec![prefix.len()..prefix.len() + value.len()],
                "{id}"
            );
            let negative = format!("Build #{seed}{newline}{city}");
            assert!(address.scan(&negative).unwrap().spans.is_empty(), "{id}");
        }
    }
}

#[test]
fn split_context_enforces_policy_and_restores_without_normalization() {
    let parts = [
        "Please contact Dr. Léa van ",
        "der O’Neill.\nAnschrift: Testweg 1\r",
        "\n12-345 Łó",
        "dź\r\nStatus: OK",
    ];
    let content: Vec<_> = parts
        .iter()
        .map(|text| json!({"type":"text","text":text}))
        .collect();
    let wire = json!({"messages":[{"role":"user","content":content}]}).to_string();
    for (policy, expected) in [
        (r#"{"base-person-label":"deny"}"#, Denial::Policy),
        (r#"{"base-address-label":"ask"}"#, Denial::ApprovalRequired),
    ] {
        assert_eq!(
            Engine::new(policy).unwrap().process(&wire).err(),
            Some(expected)
        );
    }
    let (doc, vault) = Engine::new(DEFAULT_POLICY).unwrap().process(&wire).unwrap();
    let value = doc.into_value();
    let output: String = value["messages"][0]["content"]
        .as_array()
        .unwrap()
        .iter()
        .map(|part| part["text"].as_str().unwrap())
        .collect();
    let tokens = regex::Regex::new(r"\[EL_[0-9a-f]{32}\]").unwrap();
    assert_eq!(
        tokens.replace_all(&output, "#"),
        "Please contact Dr. #.\nAnschrift: #\r\nStatus: OK"
    );
    let mut display = vault.display();
    let mut restored = String::new();
    for byte in output.as_bytes().chunks(1) {
        restored.push_str(&display.push(byte).unwrap());
    }
    restored.push_str(&display.finish().unwrap());
    assert_eq!(restored, parts.concat());
}

#[test]
fn mixed_case_plate_requires_an_explicit_field_and_only_masks_the_value() {
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let text =
        r#"build b-ab 987 | Kennzeichen: b-ab 987 | {"plate":"M-xy 12e"} | vehicle=K-XY 37H"#;
    let wire = json!({"input":text}).to_string();
    let (doc, vault) = engine.process(&wire).unwrap();
    let body = doc.into_value();
    let out = body["input"].as_str().unwrap();
    let tokens = regex::Regex::new(r"\[EL_[0-9a-f]{32}\]").unwrap();
    assert_eq!(
        tokens.replace_all(out, "#"),
        r##"build b-ab 987 | Kennzeichen: # | {"plate":"#"} | vehicle=#"##
    );
    let mut display = vault.display();
    assert_eq!(
        display.push(out.as_bytes()).unwrap() + &display.finish().unwrap(),
        text
    );
    let deny = Engine::new(r#"{"de-plate":"deny"}"#).unwrap();
    assert_eq!(
        deny.process(r#"{"input":"Kennzeichen: b-ab 987"}"#).err(),
        Some(Denial::Policy)
    );
    assert!(deny.process(r#"{"input":"template: b-ab 987"}"#).is_ok());
}

#[test]
fn callback_names_and_city_state_zip_keep_neighboring_fields() {
    let person = detector("base/base-person-label.json");
    let address = detector("base/base-address-label.json");
    for cue in ["Callback for", "Rückruf für"] {
        let text = format!("{cue} Aline McTest at noon.");
        let matches = person.scan(&text).unwrap().spans;
        assert_eq!(matches.len(), 1);
        assert_eq!(&text[matches[0].clone()], "Aline McTest");
    }
    for city in ["Sample Bay, NY 10001", "St. Example, OR 97000-1234"] {
        let text = format!("Home address: 55 Example Road\n{city}\nBuild: 12345");
        let matches = address.scan(&text).unwrap().spans;
        assert_eq!(matches.len(), 1);
        assert_eq!(
            &text[matches[0].clone()],
            format!("55 Example Road\n{city}")
        );
        assert!(address.scan(city).unwrap().spans.is_empty());
    }
}

#[test]
fn department_exception_is_limited_to_bare_contact_instructions() {
    let person = detector("base/base-person-label.json");
    for text in [
        "Please contact Technical Support.",
        "Bitte kontaktieren Sie Customer\u{a0}Support.",
        "Contact Help Desk today.",
        "Contact Human Resources.",
    ] {
        assert!(person.scan(text).unwrap().spans.is_empty());
    }
    for (text, expected) in [
        ("My name is Technical Support.", "Technical Support"),
        ("Full name: Customer Support", "Customer Support"),
        ("Contact Dr. Customer Support.", "Customer Support"),
        (
            "Contact Technical Support Smith.",
            "Technical Support Smith",
        ),
        ("Contact Help Desk; contact Alex Example.", "Alex Example"),
        (
            "Full name: Contact Customer Support",
            "Contact Customer Support",
        ),
    ] {
        let spans = person.scan(text).unwrap().spans;
        assert_eq!(spans.len(), 1);
        assert_eq!(&text[spans[0].clone()], expected);
    }
    let deny = Engine::new(r#"{"base-person-label":"deny","base-email":"deny"}"#).unwrap();
    let wire = json!({"input":"Please contact Technical Support: help@example.invalid"});
    assert_eq!(deny.process(&wire.to_string()).err(), Some(Denial::Policy));
}
