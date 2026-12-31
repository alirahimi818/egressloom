//! Test serialized UTF-8 bytes, not character counts or template lengths.
use egressloom::{
    decode::MAX_BYTES,
    offline::{Engine, DEFAULT_POLICY},
    Denial,
};
use serde_json::{json, Value};

const EMAIL: &str = "qa@example.invalid";
const MASK_BYTES: usize = "[EL_00000000000000000000000000000000]".len();

fn wire(sentence: &str, suffix: &str, target: usize) -> String {
    let line = format!("{sentence} 🧪\n\"demo\"\\ ");
    let overhead = json!({"input":suffix}).to_string().len();
    let unit = json!({"input":line}).to_string().len() - json!({"input":""}).to_string().len();
    let spare = target - overhead;
    let text = format!(
        "{}{}{suffix}",
        line.repeat(spare / unit),
        " ".repeat(spare % unit)
    );
    let input = json!({"input":text}).to_string();
    assert_eq!(input.len(), target);
    input
}

#[test]
fn multilingual_input_and_output_caps() {
    let languages: Value =
        serde_json::from_str(include_str!("generated/profiles/languages.json")).unwrap();
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    for (lang, words) in languages.as_object().unwrap() {
        let sentence = words["text"][0].as_str().unwrap();
        for size in [MAX_BYTES - 1, MAX_BYTES, MAX_BYTES + 1] {
            let id = format!("boundary:v1:{lang}:{size}");
            let clean = wire(sentence, "", size);
            let result = engine.process(&clean);
            if size > MAX_BYTES {
                assert_eq!(result.err(), Some(Denial::Unsupported), "{id}:input");
            } else {
                assert!(
                    serde_json::to_vec(&result.unwrap().0.into_value()).unwrap()
                        == clean.as_bytes(),
                    "{id}:input"
                );
            }

            // The input fits in all three cases. Only the replacement can overflow.
            let request = wire(sentence, EMAIL, size - MASK_BYTES + EMAIL.len());
            let result = engine.process(&request);
            if size > MAX_BYTES {
                assert_eq!(result.err(), Some(Denial::Limit), "{id}:output");
            } else {
                let (doc, vault) = result.unwrap();
                let masked = doc.into_value().to_string();
                assert_eq!(masked.len(), size, "{id}:output");
                assert!(!masked.contains(EMAIL), "{id}:leak");
                let mut display = vault.display();
                let restored =
                    display.push(masked.as_bytes()).unwrap() + &display.finish().unwrap();
                assert!(restored == request, "{id}:restore");
            }
        }
    }
}
