//! Differential check: full inspection is the oracle for each complete revision.
use super::random::Choices;
use egressloom::offline::{Engine, RecordSchema};
use regex::Regex;
use serde_json::{json, Value};

#[test]
fn multilingual_edits_preserve_decisions_and_display() {
    let seed = std::env::var("EL_SEED").map_or_else(
        |_| getrandom::u64().unwrap(),
        |value| u64::from_str_radix(&value, 16).unwrap(),
    );
    eprintln!("EL_SEED={seed:016x}");
    let profiles: Value =
        serde_json::from_str(include_str!("../generated/profiles/languages.json")).unwrap();
    let schema = RecordSchema::new(r#"{"rows":["scan"]}"#).unwrap();
    let engine = Engine::new(r#"{"de-plate":"deny","base-secret-assignment":"ask"}"#).unwrap();
    let token = Regex::new(r"\[EL_[0-9a-f]{32}\]").unwrap();
    let mut rng = Choices::new(seed);
    for (lang, profile) in profiles.as_object().unwrap() {
        let mut session = engine.record_session(&schema).unwrap();
        let mut rows: Vec<_> = (0..4)
            .map(|i| {
                format!(
                    "{} #{i}",
                    profile["text"][i % 2].as_str().unwrap().repeat(4)
                )
            })
            .collect();
        let mut hits = 0;
        for revision in 0..24 {
            let id = format!("revisions:{seed:016x}:{lang}:{revision}");
            let index = rng.below(rows.len());
            match revision % 8 {
                0 => rows[index].push_str(rng.pick(&[
                    " qa@example.invalid",
                    "\nFull name: Mia McDemo",
                    "\nAnschrift: Weg 7\n12-345 Łódź",
                ])),
                1 => rows.rotate_left(index),
                2 => rows.push(rows[index].clone()),
                3 => {
                    rows.remove(index);
                }
                4 => rows[index].push_str(" 🧪"),
                5 => rows[index] = format!("{}é", "a".repeat(61 + rng.below(3))),
                6 | 7 => (),
                _ => unreachable!(),
            }
            let mut input = rows.clone();
            if revision % 8 >= 6 {
                input.push("API_KEY=fixture_only_123456".into());
            }
            if revision % 8 == 7 {
                input.push("B-AB 1234".into());
            }
            let wire = json!({"rows":input}).to_string();
            let reference = engine.process_record(&wire, &schema);
            let actual = session.process(&wire);
            if revision % 8 >= 6 {
                let reason = if revision % 8 == 6 {
                    egressloom::Denial::ApprovalRequired
                } else {
                    egressloom::Denial::Policy
                };
                assert_eq!(reference.err().as_ref(), Some(&reason), "{id}");
                assert_eq!(actual.err(), Some(reason), "{id}");
                assert_eq!(session.reused_fields(), 0, "{id}");
                continue;
            }
            let expected = reference.unwrap().0.into_value();
            let (doc, vault) = actual.unwrap();
            let value = doc.into_value();
            hits += session.reused_fields();
            assert_eq!(
                token.replace_all(&expected.to_string(), "#"),
                token.replace_all(&value.to_string(), "#"),
                "{id}"
            );
            for (i, original) in input.iter().enumerate() {
                let mut stream = vault.display();
                let mut restored = String::new();
                for chunk in value["rows"][i]
                    .as_str()
                    .unwrap()
                    .as_bytes()
                    .chunks(1 + rng.below(13))
                {
                    restored.push_str(&stream.push(chunk).unwrap());
                }
                restored.push_str(&stream.finish().unwrap());
                assert_eq!(&restored, original, "{id}");
            }
        }
        assert!(hits > 0, "{lang}: no warm comparisons");
    }
}
