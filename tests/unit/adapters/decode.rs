use super::*;

#[test]
fn rejects_ambiguous_or_incomplete_documents() {
    for input in [
        r#"{"x":1,"x":2}"#,
        r#"[{"x":1,"\u0078":2}]"#,
        r#"{"x":"\ud800"}"#,
        r#"{"x":1"#,
        "{} {}",
        "18446744073709551616",
        "-9223372036854775809",
        "0.1234567890123456789",
        "1e400",
    ] {
        assert_eq!(parse(input).err(), Some(Denial::Unsupported));
    }
}

#[test]
fn bounds_bytes_and_depth() {
    let full = format!("null{}", " ".repeat(MAX_BYTES - 4));
    assert_eq!(parse(&full).unwrap(), Value::Null);
    assert!(parse(&(full + " ")).is_err());
    assert!(parse(&format!("{}{}", "[".repeat(128), "]".repeat(128))).is_err());
}

#[test]
fn preserves_exact_values_and_independent_key_scopes() {
    let input = r#"[{"x":18446744073709551615},{"x":-9223372036854775808},true,null,"Müller"]"#;
    assert_eq!(parse(input).unwrap().to_string(), input);
}
