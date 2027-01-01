use super::*;
use serde_json::json;

#[test]
fn witness_authentication_is_tls_only_and_never_falls_back() {
    let nonce = "ab".repeat(32);
    let mut transport = Transport::new(
        Lifecycle::default(),
        1,
        None,
        "/v1/responses",
        Some("Bearer synthetic"),
    )
    .unwrap();
    assert!(transport.authenticate(nonce.as_bytes()).is_err());
    assert_eq!(transport.send(&json!({})), Err(403));
    // Exercise local validation only. No sockets or trust roots are needed.
    transport.destination = "https://127.0.0.1:1/v1/responses".into();
    for invalid in [
        String::new(),
        "a".repeat(63),
        "G".repeat(64),
        format!("{nonce}\n"),
    ] {
        transport.authenticate(nonce.as_bytes()).unwrap();
        assert_eq!(
            transport.send(&json!({"input":format!("prefix fixture-{nonce}")})),
            Err(403)
        );
        assert_eq!(
            transport.authenticate(invalid.as_bytes()),
            Err("provider-auth")
        );
        assert!(matches!(transport.auth, Auth::Rejected));
        assert_eq!(transport.send(&json!({})), Err(403));
    }
}
