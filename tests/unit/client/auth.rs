use super::*;
use tiny_http::TestRequest;

fn post(mode: Mode, credentials: &[&str]) -> Request {
    let mut request = TestRequest::new()
        .with_path(mode.path())
        .with_method(Method::Post)
        .with_header("Content-Type: application/json".parse().unwrap())
        .with_header("anthropic-version: 2023-06-01".parse().unwrap())
        .with_body("{}");
    for credential in credentials {
        request = request.with_header(format!("Authorization: {credential}").parse().unwrap());
    }
    request.into()
}

#[test]
fn private_routes_reject_missing_duplicate_public_and_previous_credentials() {
    for mode in [Mode::Codex, Mode::Text, Mode::Claude] {
        let mut bridge = Bridge::new(1, None, mode, Lifecycle::default()).unwrap();
        let previous = "Bearer previous";
        let current = "Bearer current";
        for key in [previous, current] {
            bridge.bind(zeroize::Zeroizing::new(key.into()), "/tmp/fixture".into());
            // Only the active credential reaches JSON validation. Nothing is sent.
            assert_eq!(bridge.exchange(&mut post(mode, &[key])), Err(422));
        }
        for headers in [
            &[][..],
            &[AUTH],
            &[previous],
            &[current, current],
            &[previous, current],
            &[current, previous],
        ] {
            assert_eq!(bridge.exchange(&mut post(mode, headers)), Err(403));
        }
    }
}

#[test]
fn private_fields_cannot_be_forwarded_as_content() {
    let mut bridge = Bridge::new(1, None, Mode::Text, Lifecycle::default()).unwrap();
    bridge.bind(
        zeroize::Zeroizing::new("Bearer local-session-value".into()),
        "/tmp/quoted\"home".into(),
    );
    for text in [
        "prefix local-session-value",
        "path: /tmp/quoted\"home/config",
    ] {
        let body = serde_json::json!({"messages":[{"content":text}]});
        assert_eq!(bridge.dispatch(&body), Err(403));
    }
}

#[test]
fn authenticated_clients_cannot_supply_a_provider_key() {
    for mode in [Mode::Claude, Mode::Codex, Mode::Text] {
        let mut bridge = Bridge::new(1, None, mode, Lifecycle::default()).unwrap();
        bridge.bind(
            zeroize::Zeroizing::new("Bearer local".into()),
            "/tmp/fixture".into(),
        );
        let mut request = TestRequest::new()
            .with_method(Method::Post)
            .with_path(mode.path())
            .with_header("Authorization: Bearer local".parse().unwrap())
            .with_header("X-Api-Key: fixture-client-supplied".parse().unwrap())
            .with_header("anthropic-version: 2023-06-01".parse().unwrap())
            .with_header("Content-Type: application/json".parse().unwrap())
            .with_body("{}")
            .into();
        assert_eq!(bridge.exchange(&mut request), Err(403));
    }
}
