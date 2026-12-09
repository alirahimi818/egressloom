use super::*;
#[test]
fn exact_spans_and_false_alarms() {
    let p = json!({"pattern":"[0-9]+","cases":[["x=12",["12"]],["12 34",["12"]],["42",null],["abc",null]]});
    let r = evaluate(&p);
    assert_eq!(r["hits"], 1);
    assert_eq!(r["alarms"], 1);
    assert_eq!(r["misses"], json!([2]));
}
