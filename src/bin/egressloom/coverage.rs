use egressloom::{detectors::PackDetector, Detector};
use serde_json::{json, Value};
use std::{collections::BTreeSet, fs, time::Instant};

fn evaluate(pack: &Value) -> Value {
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

pub(super) fn panel(check: bool) -> std::process::ExitCode {
    let start = Instant::now();
    let mut ids = BTreeSet::new();
    let mut results = vec![];
    for entry in egressloom::engine::catalog::PACKS {
        let path = std::path::Path::new(entry.path);
        let pack: Value = serde_json::from_str(entry.source).unwrap();
        let id = pack["id"].as_str().unwrap();
        assert_eq!(path.file_stem().unwrap().to_str().unwrap(), id);
        assert!(ids.insert(id.to_owned()));
        assert!(matches!(
            pack["group"].as_str(),
            Some("base" | "country" | "industry")
        ));
        for lang in ["en", "de"] {
            assert!(!pack[lang].as_str().unwrap().trim().is_empty());
        }
        let mut result = evaluate(&pack);
        result["offline"] = entry.offline.into();
        results.push(result);
    }
    assert!(!results.is_empty());
    let report = format!(
        "const results = {};\n",
        serde_json::to_string_pretty(&results).unwrap()
    );
    let path = "panel/results.js";
    if check {
        if !fs::read_to_string(path).is_ok_and(|current| current == report) {
            eprintln!("Missing or stale panel report. Run make panel in the checkout.");
            return std::process::ExitCode::FAILURE;
        }
    } else if fs::write(path, report).is_err() {
        eprintln!("Cannot write panel report. Run make panel in a writable checkout.");
        return std::process::ExitCode::FAILURE;
    }
    println!(
        "{} packs, including compilation and report I/O: {:?}",
        results.len(),
        start.elapsed()
    );
    std::process::ExitCode::SUCCESS
}
