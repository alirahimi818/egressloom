//! Offline fixture evaluation. No customer data or network access.
mod coverage;
use coverage::evaluate;
use serde_json::Value;
use std::{collections::BTreeSet, fs, time::Instant};

fn main() {
    let start = Instant::now();
    let mut paths: Vec<_> = fs::read_dir("packs")
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|s| s == "json"))
        .collect();
    paths.sort();
    let mut ids = BTreeSet::new();
    let mut results = vec![];
    for path in paths {
        let pack: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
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
        results.push(evaluate(&pack));
    }
    assert!(!results.is_empty());
    let report = format!(
        "const results = {};\n",
        serde_json::to_string_pretty(&results).unwrap()
    );
    if std::env::args().nth(1).as_deref() == Some("--check") {
        assert_eq!(
            fs::read_to_string("panel/results.js").unwrap(),
            report,
            "stale baseline: review differences before regeneration"
        );
    } else {
        fs::write("panel/results.js", report).unwrap();
    }
    println!(
        "{} packs, including compilation and report I/O: {:?}",
        results.len(),
        start.elapsed()
    );
}
