use egressloom::{detectors::PackDetector, Detector};
use serde_json::{json, Value};
pub(super) fn evaluate(pack: &Value) -> Value {
    let detector = PackDetector::compile(pack).expect("invalid pack");
    let mut hits = 0;
    let mut positives = 0;
    let mut false_alarms = 0;
    let mut misses = Vec::new();
    let cases = pack["cases"].as_array().expect("cases");
    for (i, case) in cases.iter().enumerate() {
        let text = case[0].as_str().expect("input");
        assert_eq!(case.as_array().unwrap().len(), 2);
        let matches: Vec<_> = detector
            .scan(text)
            .unwrap()
            .spans
            .into_iter()
            .map(|r| &text[r])
            .collect();
        if case[1].is_null() {
            if !matches.is_empty() {
                false_alarms += 1;
            }
        } else {
            let expected: Vec<_> = case[1]
                .as_array()
                .expect("expected spans")
                .iter()
                .map(|x| x.as_str().unwrap())
                .collect();
            assert!(
                !expected.is_empty() && expected.iter().all(|s| !s.is_empty() && text.contains(s))
            );
            positives += 1;
            if matches == expected {
                hits += 1;
            } else {
                misses.push(i + 1);
            }
        }
    }
    assert!(positives > 0 && positives < cases.len());
    json!({"id":pack["id"],"group":pack["group"],"en":pack["en"],"de":pack["de"],"hits":hits,"total":positives,"negative":cases.len()-positives,"alarms":false_alarms,"misses":misses})
}
#[cfg(test)]
#[path = "../../../tests/unit/coverage.rs"]
mod tests;
