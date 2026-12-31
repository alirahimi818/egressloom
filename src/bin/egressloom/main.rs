//! Offline fixture evaluation. No customer data or network access.
mod coverage;
use coverage::evaluate;
use serde_json::Value;
use std::{collections::BTreeSet, fs, time::Instant};

fn main() {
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
