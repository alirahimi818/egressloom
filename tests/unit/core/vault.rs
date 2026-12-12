use super::*;

#[test]
fn all_byte_boundaries_and_parallel_outputs() {
    let mut vault = Vault::new();
    let original = "Müller";
    let token = vault.issue(original).unwrap();
    assert_eq!(token.len(), TOKEN_LEN);
    // Exercise adjacent tokens, a multibyte scalar and an unfinished prefix.
    let wire = format!("Hello [{token}{token} 🌍[EL_");
    let expected = format!("Hello [{original}{original} 🌍[EL_");
    for split in 0..=wire.len() {
        let mut first = vault.display();
        let mut second = vault.display();
        let mut out = first.push(&wire.as_bytes()[..split]).unwrap();
        assert_eq!(second.push(token.as_bytes()).unwrap(), original);
        out += &first.push(&wire.as_bytes()[split..]).unwrap();
        out += &first.finish().unwrap();
        assert_eq!(out, expected);
    }
}

#[test]
fn no_cross_request_or_recursive_lookup() {
    let mut a = Vault::new();
    let mut b = Vault::new();
    let one = a.issue("secret").unwrap();
    let two = a.issue(&one).unwrap();
    assert_ne!(one, b.issue("secret").unwrap());
    assert_eq!(b.display().push(one.as_bytes()).unwrap(), one);
    assert_eq!(a.display().push(two.as_bytes()).unwrap(), one);
}

#[test]
fn malformed_streams_fail_closed() {
    let vault = Vault::new();
    let mut display = vault.display();
    assert!(display.push(&[0xff]).is_err());
    assert!(display.push(b"continue").is_err());
    assert!(display.finish().is_err());
    let mut display = vault.display();
    assert_eq!(display.push(&[0xe2]).unwrap(), "");
    assert!(display.finish().is_err());
}

#[test]
fn bounds_storage_and_expansion() {
    let mut vault = Vault::new();
    let token = vault.issue(&"a".repeat(MAX_ORIGINAL_BYTES)).unwrap();
    assert_eq!(vault.issue("b"), Err(Denial::Limit));
    let wire = token.repeat(MAX_STREAM_BYTES / MAX_ORIGINAL_BYTES + 1);
    assert_eq!(vault.display().push(wire.as_bytes()), Err(Denial::Limit));
}
