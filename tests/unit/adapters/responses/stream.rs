use super::*;

fn fixture(text: &str) -> Vec<Value> {
    let mut events = vec![created(), added(), delta(&text[..3]), delta(&text[3..])];
    events.extend(terminal(text));
    events
}

fn encode(events: &[Value]) -> Vec<u8> {
    let mut out = vec![];
    for event in events {
        emit(&mut out, event).unwrap();
    }
    out
}

#[test]
fn split_token_matches_both_snapshots() {
    let mut vault = Vault::new();
    let original = "Müller\n\nevent: fake";
    let token = vault.issue(original).unwrap();
    let body = encode(&fixture(&token));
    let result = restore(&vault, &body).unwrap();
    let mut expected = vec![created(), added(), delta(""), delta(original)];
    expected.extend(terminal(original));
    assert_eq!(result, encode(&expected));
    assert_eq!(
        restore(&Vault::new(), &body).unwrap(),
        encode(&[
            created(),
            added(),
            delta(""),
            delta(&token),
            terminal(&token)[0].clone(),
            terminal(&token)[1].clone()
        ])
    );
}

#[test]
fn rejects_tools_wrong_identity_divergence_and_replay() {
    let vault = Vault::new();
    let valid = fixture("abcdef");
    for (index, key, value) in [
        (0, "response", json!({"id":"other"})),
        (1, "output_index", json!(1)),
        (2, "type", json!("response.function_call_arguments.delta")),
        (2, "item_id", json!("other")),
        (2, "arguments", json!("unsafe")),
        (3, "delta", json!("tampered")),
        (3, "delta", json!("")),
        (4, "item", terminal("wrong")[0]["item"].clone()),
        (5, "response", terminal("wrong")[1]["response"].clone()),
    ] {
        let mut bad = valid.clone();
        bad[index][key] = value;
        assert!(restore(&vault, &encode(&bad)).is_err());
    }
    for i in 0..valid.len() {
        let mut replay = valid.clone();
        replay.insert(i, valid[i].clone());
        assert!(restore(&vault, &encode(&replay)).is_err());
    }
    let body = encode(&valid);
    assert!(restore(&vault, &body[..body.len() - 1]).is_err());
    assert!(restore(&vault, &encode(&valid[..5])).is_err());
    assert!(restore(&vault, &vec![0; MAX_BODY + 1]).is_err());
    let mismatch = String::from_utf8(body).unwrap().replacen(
        "event: response.created",
        "event: response.completed",
        1,
    );
    assert!(restore(&vault, mismatch.as_bytes()).is_err());
}
