use super::*;
use serde_json::json;

#[test]
fn rejects_changed_links_and_incomplete_rewrites() {
    let tool = json!({"messages":[{"role":"tool","content":"safe","tool_call_id":"t"}]});
    assert_eq!(
        transform(tool, &mut |_, structural| {
            assert!(structural);
            Ok(vec!["other".into()])
        }),
        Err(Denial::Policy)
    );
    let parts = json!({"input":[{"role":"user","content":[
        {"type":"input_text","text":"a"},{"type":"input_text","text":"b"}
    ]}]});
    assert_eq!(
        transform(parts, &mut |segments, structural| {
            assert!(!structural);
            assert_eq!(segments, ["a", "b"]);
            Ok(vec!["a".into()])
        }),
        Err(Denial::Incomplete)
    );
}
