use super::*;

fn frames() -> Vec<Value> {
    start()
        .into_iter()
        .chain([delta("ok")])
        .chain(end())
        .collect()
}

fn encode(events: &[Value]) -> Vec<u8> {
    let mut out = Vec::new();
    for event in events {
        emit(&mut out, event).unwrap();
    }
    out
}

#[test]
fn restores_across_every_token_boundary_and_escapes_control_text() {
    let mut vault = Vault::new();
    let original = "Müller\n\nevent: message_stop";
    let token = vault.issue(original).unwrap();
    for split in 1..token.len() {
        let mut events = frames();
        events.splice(2..3, [delta(&token[..split]), delta(&token[split..])]);
        let wire = String::from_utf8(encode(&events))
            .unwrap()
            .replace('\n', "\r\n");
        let mut expected = frames();
        expected[2] = delta(original);
        assert_eq!(restore(&vault, wire.as_bytes()).unwrap(), encode(&expected));
    }
}

#[test]
fn rejects_missing_repeated_reordered_and_executable_frames() {
    let vault = Vault::new();
    let events = frames();
    for i in 0..events.len() {
        let mut missing = events.clone();
        missing.remove(i);
        assert!(restore(&vault, &encode(&missing)).is_err());
        if i != 2 {
            let mut repeated = events.clone();
            repeated.insert(i, events[i].clone());
            assert!(restore(&vault, &encode(&repeated)).is_err());
        }
        if i > 0 {
            let mut swapped = events.clone();
            swapped.swap(i - 1, i);
            assert!(restore(&vault, &encode(&swapped)).is_err());
        }
    }
    for (index, path, value) in [
        (1, "/content_block/type", json!("tool_use")),
        (2, "/delta/type", json!("input_json_delta")),
        (2, "/delta/text", json!("")),
        (3, "/index", json!(1)),
        (4, "/delta/stop_reason", json!("max_tokens")),
    ] {
        let mut bad = events.clone();
        *bad[index].pointer_mut(path).unwrap() = value;
        assert!(restore(&vault, &encode(&bad)).is_err());
    }
}

#[test]
fn rejects_duplicate_keys_mismatched_names_truncation_and_oversize() {
    let vault = Vault::new();
    let wire = String::from_utf8(encode(&frames())).unwrap();
    for bad in [
        wire.replace("event: message_stop", "event: ping"),
        wire.replace("\"index\":0", "\"index\":0,\"index\":0"),
        wire[..wire.len() - 1].to_owned(),
        format!("{wire}data: [DONE]\n\n"),
    ] {
        assert!(restore(&vault, bad.as_bytes()).is_err());
    }
    assert_eq!(restore(&vault, &vec![0; MAX_BODY + 1]), Err(Denial::Limit));
    let mut vault = Vault::new();
    let token = vault.issue(&"a".repeat(decode::MAX_BYTES)).unwrap();
    let mut events = frames();
    events[2] = delta(&token);
    assert_eq!(restore(&vault, &encode(&events)), Err(Denial::Limit));
}
