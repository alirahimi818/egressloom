use super::*;
use crate::offline::DEFAULT_POLICY;

#[test]
fn idle_session_expires_before_lookup() {
    let schema = RecordSchema::new(r#"{"text":"scan"}"#).unwrap();
    let engine = Engine::new(DEFAULT_POLICY).unwrap();
    let mut session = engine.record_session(&schema).unwrap();
    let input = serde_json::json!({"text":"test ".repeat(20)}).to_string();
    session.process(&input).unwrap();
    session.process(&input).unwrap();
    assert_eq!(session.reused_fields(), 1);
    session.updated = Some(Instant::now() - Duration::from_secs(61));
    session.process(&input).unwrap();
    assert_eq!(session.reused_fields(), 0);
}
