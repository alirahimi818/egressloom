use egressloom::{
    detectors::PackDetector,
    engine::catalog::PACKS,
    offline::{Engine, DEFAULT_POLICY},
    Denial,
};
use serde_json::{json, Value};
use std::{collections::BTreeSet, path::Path};

fn collect(dir: &Path, files: &mut BTreeSet<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|s| s == "json") {
            files.insert(
                path.strip_prefix("packs")
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/"),
            );
        }
    }
}

#[test]
fn catalog_matches_files_scopes_and_default_policy() {
    let mut files = BTreeSet::new();
    collect(Path::new("packs"), &mut files);
    let mut ids = BTreeSet::new();
    let mut policy: Value = serde_json::from_str(DEFAULT_POLICY).unwrap();
    for pack in PACKS {
        assert!(files.remove(pack.path), "{}", pack.path);
        let spec = egressloom::decode::parse(pack.source).unwrap();
        let id = spec["id"].as_str().unwrap();
        assert!(ids.insert(id.to_owned()));
        assert!(!spec["entity"].as_str().unwrap().is_empty());
        let countries = spec["countries"].as_array().unwrap();
        let industries = spec["industries"].as_array().unwrap();
        let parts: Vec<_> = pack.path.split('/').collect();
        assert_eq!(spec["group"], parts[0]);
        assert_eq!(*parts.last().unwrap(), format!("{id}.json"));
        match parts.as_slice() {
            ["base", _] => assert!(countries.is_empty() && industries.is_empty()),
            ["country", code, _] => assert!(countries.contains(&json!(code.to_uppercase()))),
            ["industry", name, _] => assert!(industries.contains(&json!(name))),
            _ => panic!("invalid pack location"),
        }
        if pack.offline {
            assert_eq!(
                policy.as_object_mut().unwrap().remove(id),
                Some(json!("mask"))
            );
        } else {
            assert_eq!(
                Engine::new(&json!({(id):"allow"}).to_string()).err(),
                Some(Denial::Configuration)
            );
        }
    }
    assert!(files.is_empty() && policy.as_object().unwrap().is_empty());
}

#[test]
fn mixed_entities_are_masked_in_partial_policies_and_restored_exactly() {
    let text = "qa@example.invalid / B-AB 1234 / 4111-1111-1111-1111 / TESTABC12DE345678";
    let engine = Engine::new(r#"{"base-email":"mask"}"#).unwrap();
    let (doc, vault) = engine.process(&json!({"input":text}).to_string()).unwrap();
    let body = doc.into_value();
    let output = body["input"].as_str().unwrap();
    assert_eq!(output.matches("[EL_").count(), 4);
    for value in text.split(" / ") {
        assert!(!output.contains(value));
    }
    let mut display = vault.display();
    let mut restored = display.push(output.as_bytes()).unwrap();
    restored.push_str(&display.finish().unwrap());
    assert_eq!(restored, text);
}

#[test]
fn validation_and_split_fields_respect_policy() {
    assert_eq!(
        PackDetector::compile(&json!({"pattern":"x","validator":"typo"})).err(),
        Some(Denial::Configuration)
    );
    let engine = Engine::new(r#"{"finance-card":"deny","automotive-vin":"ask"}"#).unwrap();
    for (left, right, error) in [
        ("4111 1111 ", "1111 1111", Denial::Policy),
        ("testabc12", "de345678", Denial::ApprovalRequired),
    ] {
        let request = json!({"messages":[{"role":"user","content":[{"type":"text","text":left},{"type":"text","text":right}]}]});
        assert_eq!(engine.process(&request.to_string()).err(), Some(error));
    }
}

#[test]
fn every_pack_has_a_documented_entity() {
    let inventory =
        egressloom::decode::parse(include_str!("../docs/coverage/entities.json")).unwrap();
    let mut entities = BTreeSet::new();
    for family in inventory.as_object().unwrap().values() {
        let names = family.as_array().unwrap();
        assert!(!names.is_empty());
        for name in names {
            let id = name.as_str().unwrap();
            assert!(
                !id.is_empty() && entities.insert(id),
                "duplicate or empty entity: {id}"
            );
        }
    }
    for pack in PACKS {
        let spec = egressloom::decode::parse(pack.source).unwrap();
        let id = spec["entity"].as_str().unwrap();
        assert!(entities.contains(id), "undocumented entity: {id}");
    }
}
