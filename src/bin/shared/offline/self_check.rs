//! Explicit user-facing diagnostic, available in release builds.
use egressloom::{
    offline::{Engine, DEFAULT_POLICY},
    Denial,
};
pub(super) fn run() -> Result<(), Denial> {
    let engine = Engine::new(DEFAULT_POLICY)?;
    let samples = [
        "qa@example.invalid",
        "B-AB 1234",
        "4111111111111111",
        "TESTABC12DE345678",
        "DE00-0000-0000-0000-0000-00",
        "NL00TEST0000000042",
        "Alex Sample",
        "Testweg 8",
    ];
    let original = format!(
        "Grüße: {}\nFull name: {}\nAnschrift: {}",
        samples[..6].join(" / "),
        samples[6],
        samples[7]
    );
    let input = serde_json::json!({"input":original}).to_string();
    let (doc, vault) = engine.process(&input)?;
    let value = doc.into_value();
    let masked = value["input"].as_str().ok_or(Denial::Incomplete)?;
    if samples.iter().any(|value| masked.contains(value))
        || masked.matches("[EL_").count() != samples.len()
    {
        return Err(Denial::Incomplete);
    }
    let mut display = vault.display();
    let mut restored = String::new();
    for byte in masked.as_bytes().chunks(1) {
        restored.push_str(&display.push(byte)?);
    }
    restored.push_str(&display.finish()?);
    if restored != original
        || !matches!(
            engine.process(r#"{"log":"unknown"}"#),
            Err(Denial::Unsupported)
        )
    {
        return Err(Denial::Incomplete);
    }
    Ok(())
}
