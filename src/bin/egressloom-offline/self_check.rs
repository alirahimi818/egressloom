//! Explicit user-facing diagnostic, available in release builds.
use egressloom::{
    offline::{Engine, DEFAULT_POLICY},
    Denial,
};
pub(super) fn run() -> Result<(), Denial> {
    let engine = Engine::new(DEFAULT_POLICY)?;
    let input = r#"{"input":"Grüße: qa@example.invalid / B-AB 1234 / 4111111111111111 / TESTABC12DE345678 / DE00-0000-0000-0000-0000-00 / NL00TEST0000000042"}"#;
    let (doc, vault) = engine.process(input)?;
    let value = doc.into_value();
    let masked = value["input"].as_str().ok_or(Denial::Incomplete)?;
    if masked.contains("qa@example.invalid")
        || masked.contains("B-AB 1234")
        || masked.contains("4111111111111111")
        || masked.contains("TESTABC12DE345678")
        || masked.contains("DE00-0000-0000-0000-0000-00")
        || masked.contains("NL00TEST0000000042")
        || masked.matches("[EL_").count() != 6
    {
        return Err(Denial::Incomplete);
    }
    let mut display = vault.display();
    let mut restored = String::new();
    for byte in masked.as_bytes().chunks(1) {
        restored.push_str(&display.push(byte)?);
    }
    restored.push_str(&display.finish()?);
    if restored != "Grüße: qa@example.invalid / B-AB 1234 / 4111111111111111 / TESTABC12DE345678 / DE00-0000-0000-0000-0000-00 / NL00TEST0000000042"
        || !matches!(
            engine.process(r#"{"log":"unknown"}"#),
            Err(Denial::Unsupported)
        )
    {
        return Err(Denial::Incomplete);
    }
    Ok(())
}
