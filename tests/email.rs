use egressloom::{
    detectors::PackDetector,
    engine::catalog::PACKS,
    offline::{Engine, DEFAULT_POLICY},
    Denial, Detector,
};
use serde_json::{json, Value};

#[path = "generated/random.rs"]
mod random;

#[test]
fn multilingual_email_boundaries_in_generated_text_and_code() {
    let spec = PACKS
        .iter()
        .find(|pack| pack.path == "base/base-email.json")
        .unwrap();
    let detector = PackDetector::compile(&serde_json::from_str(spec.source).unwrap()).unwrap();
    let profiles: Value =
        serde_json::from_str(include_str!("generated/profiles/languages.json")).unwrap();
    for (lang, profile) in profiles.as_object().unwrap() {
        for seed in 0..200 {
            let mut rng = random::Choices::new(seed);
            let name = rng.pick(&[
                "O’Neill",
                "Łucja",
                "Mu\u{308}ller",
                "Δοκιμή",
                "O'Neil",
                "Мария",
            ]);
            let host = rng.pick(&[
                "bücher.invalid",
                "παράδειγμα.δοκιμή",
                "test.xn--p1ai",
                "e\u{301}cole.invalid",
            ]);
            let mail = format!("{name}+{seed}@{host}");
            let (left, right) = match rng.below(4) {
                0 => ("const reply = '", "';"),
                1 => ("<", ">."),
                2 => ("mailto:", "?subject=test"),
                _ => ("+Contact: ", "\r\n"),
            };
            let prefix = format!(
                "{} 🧪 {left}",
                profile["text"][rng.below(2)].as_str().unwrap()
            );
            let text = format!("{prefix}{mail}{right}");
            assert_eq!(
                detector.scan(&text).unwrap().spans,
                vec![prefix.len()..prefix.len() + mail.len()],
                "{lang}:{seed}"
            );
            let decoy = match rng.below(5) {
                0 => format!("@scope/module-{seed}.invalid"),
                1 => format!("build-{seed} @ stage"),
                2 => format!("@TestCase{seed}()"),
                3 => format!("git checkout release-{seed}"),
                _ => format!("release-{seed}.tar.gz"),
            };
            let clean = format!("{prefix}{decoy}{right}");
            assert!(
                detector.scan(&clean).unwrap().spans.is_empty(),
                "{lang}:{seed}"
            );
        }
    }
}

#[test]
fn split_unicode_email_is_masked_or_denied_and_restores_byte_for_byte() {
    let mask = Engine::new(DEFAULT_POLICY).unwrap();
    let deny = Engine::new(r#"{"base-email":"deny"}"#).unwrap();
    let mail = "Mu\u{308}ller+qa@bücher.invalid";
    for (i, _) in mail.char_indices().skip(1) {
        let wire = json!({"messages":[{"role":"user","content":[
            {"type":"text","text":format!("+Contact: {}",&mail[..i])},
            {"type":"text","text":format!("{}.",&mail[i..])}
        ]}]})
        .to_string();
        assert_eq!(deny.process(&wire).err(), Some(Denial::Policy));
        let (doc, vault) = mask.process(&wire).unwrap();
        let body = doc.into_value();
        let parts = &body["messages"][0]["content"];
        let masked = format!(
            "{}{}",
            parts[0]["text"].as_str().unwrap(),
            parts[1]["text"].as_str().unwrap()
        );
        assert!(masked.starts_with("+Contact: [EL_") && masked.ends_with("]."));
        let mut display = vault.display();
        let mut restored = String::new();
        for byte in masked.as_bytes().chunks(1) {
            restored.push_str(&display.push(byte).unwrap());
        }
        restored.push_str(&display.finish().unwrap());
        assert_eq!(restored, format!("+Contact: {mail}."));
    }
}
