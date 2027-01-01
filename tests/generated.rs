#[path = "generated/entities.rs"]
mod entities;
#[path = "generated/profiles/mod.rs"]
mod profiles;
#[path = "generated/prompt.rs"]
mod prompt;
#[path = "generated/random.rs"]
mod random;
use egressloom::{
    decode,
    detectors::PackDetector,
    engine::catalog::PACKS,
    offline::{Engine, DEFAULT_POLICY},
    Denial, Detector,
};
use regex::Regex;
use sha2::{Digest, Sha256};
use std::env;

fn derive(id: &str) -> u64 {
    u64::from_le_bytes(Sha256::digest(id.as_bytes())[..8].try_into().unwrap())
}

fn check(id: &str, route: &str, p: prompt::Prompt, engine: &Engine, token: &Regex) {
    let wire = p.request.to_string();
    eprintln!(
        "{id} bytes={} chunk={} sha256={:x}",
        wire.len(),
        p.chunk,
        Sha256::digest(wire.as_bytes())
    );
    assert_eq!(wire.len() > decode::MAX_BYTES, route == "oversize", "{id}");
    let result = engine.process(&wire);
    let denial = match route {
        "image" | "oversize" => Some(Denial::Unsupported),
        "deny" => Some(Denial::Policy),
        "ask" => Some(Denial::ApprovalRequired),
        _ => None,
    };
    if denial.is_some() {
        assert_eq!(result.err(), denial, "{id}");
        return;
    }
    let (doc, vault) = result.unwrap_or_else(|e| panic!("{id}: {e:?}"));
    let v = doc.into_value();
    let output: String = match route {
        "chat" => v["messages"][0]["content"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["text"].as_str().unwrap())
            .collect(),
        "tool" => v["input"][0]["output"].as_str().unwrap().to_owned(),
        _ => v["input"].as_str().unwrap().to_owned(),
    };
    assert!(
        token.replace_all(&output, "<masked>") == p.expected,
        "{id}: incorrect mask boundaries or altered safe text"
    );
    let mut display = vault.display();
    let mut restored = String::new();
    for chunk in output.as_bytes().chunks(p.chunk) {
        restored.push_str(&display.push(chunk).unwrap());
    }
    restored.push_str(&display.finish().unwrap());
    assert!(restored == p.original, "{id}: restoration mismatch");
}

#[test]
fn generated_matrix() {
    let replay = env::var("EL_CASE").ok();
    let (seed, rounds) = if let Some(id) = &replay {
        let mut parts = id.split(':').skip(1);
        let seed = u64::from_str_radix(parts.next().unwrap(), 16).unwrap();
        let i = parts.next().unwrap().parse::<usize>().unwrap();
        (seed, i..i.checked_add(1).unwrap())
    } else {
        let seed = if let Ok(seed) = env::var("EL_SEED") {
            u64::from_str_radix(&seed, 16).unwrap()
        } else {
            let mut bytes = [0; 8];
            getrandom::fill(&mut bytes).unwrap();
            u64::from_le_bytes(bytes)
        };
        let n = env::var("EL_ROUNDS")
            .unwrap_or_else(|_| "2".into())
            .parse()
            .unwrap();
        assert!((1..=1000).contains(&n));
        (seed, 0..n)
    };
    let token = Regex::new(r"\[EL_[0-9a-f]{32}\]").unwrap();
    let default = Engine::new(DEFAULT_POLICY).unwrap();
    let deny = Engine::new(r#"{"finance-card":"deny"}"#).unwrap();
    let ask = Engine::new(r#"{"automotive-vin":"ask"}"#).unwrap();
    let profiles = profiles::Profiles::load();
    let mut total = 0;
    for round in rounds {
        let cases = match &replay {
            Some(id) if id.starts_with("v2:") || id.starts_with("v3:") => vec![id.clone()],
            Some(_) => vec![],
            None => profiles.cases(seed, round),
        };
        for id in cases {
            let route = id.rsplit_once(':').unwrap().1;
            let engine = match route {
                "ask" => &ask,
                "deny" => &deny,
                _ => &default,
            };
            check(&id, route, profiles.build(&id), engine, &token);
            total += 1;
        }
        if replay
            .as_ref()
            .is_some_and(|s| s.starts_with("v2:") || s.starts_with("v3:"))
        {
            continue;
        }
        let prefix = format!("v1:{seed:016x}:{round}");
        for route in prompt::ROUTES {
            for size in prompt::SIZES {
                let id = format!("{prefix}:{route}:{size}");
                if replay.as_ref().is_some_and(|s| s != &id) {
                    continue;
                }
                let engine = match *route {
                    "ask" => &ask,
                    "deny" => &deny,
                    _ => &default,
                };
                let p = prompt::build(derive(&format!("{prefix}:{size}")), route, *size);
                check(&id, route, p, engine, &token);
                total += 1;
            }
        }
        for pack in PACKS {
            let spec: serde_json::Value = serde_json::from_str(pack.source).unwrap();
            let name = spec["id"].as_str().unwrap();
            let id = format!("{prefix}:pack:{name}");
            if replay.as_ref().is_some_and(|s| s != &id) {
                continue;
            }
            eprintln!("{id}");
            let mut rng = random::Choices::new(derive(&id));
            let value = entities::sample(name, &mut rng);
            let input = match name {
                "base-git-identity" => format!("commit {:08x}\n{value}\n", rng.below(999999)),
                "base-secret-assignment" => format!("@@ -1 +1 @@\n-{value}\n+removed"),
                "base-person-label" => format!("Full name: {value} | verified"),
                "base-address-label" => format!("Anschrift: {value}\r\nOK"),
                _ => serde_json::json!({"note":format!("demo {}: <{value}>",rng.below(10000))})
                    .to_string(),
            };
            let start = input.find(&value).unwrap();
            let hits = PackDetector::compile(&spec).unwrap().scan(&input).unwrap();
            assert_eq!(hits.spans, vec![start..start + value.len()], "{id}");
            total += 1;
        }
    }
    assert!(total > 0, "unknown EL_CASE");
    eprintln!("seed={seed:016x} cases={total}");
}

#[test]
fn same_prompt_across_routes_and_fresh_rounds() {
    let seed = derive("v1:00000000000000ab:0:1024");
    let plain = prompt::build(seed, "input", 1024);
    for route in ["chat", "tool", "image", "ask", "deny"] {
        let p = prompt::build(seed, route, 1024);
        assert!(p.original == plain.original && p.expected == plain.expected);
        assert!(p.request == prompt::build(seed, route, 1024).request);
    }
    assert!(
        prompt::build(derive("v1:00000000000000ab:1:1024"), "input", 1024).original
            != plain.original
    );
}

#[test]
fn language_country_and_domain_are_independent() {
    let profiles = profiles::Profiles::load();
    let prefix = "v2:00000000000000ab:0:pl+de:DE:insurance:1024";
    let p = profiles.build(&format!("{prefix}:input"));
    assert!(
        p.original.contains("Köln")
            && p.original.contains("Szkoda")
            && p.original.contains("Schadensfall")
    );
    for route in ["chat", "tool", "image", "ask", "deny"] {
        let other = profiles.build(&format!("{prefix}:{route}"));
        assert!(p.original == other.original && p.expected == other.expected);
    }
    let cases = profiles.cases(123, 0);
    let inputs: Vec<_> = cases.iter().filter(|s| s.ends_with(":input")).collect();
    let unique = |idx| {
        inputs
            .iter()
            .map(|s| s.split(':').nth(idx).unwrap().split('+').next().unwrap())
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    };
    assert!(unique(3) >= 24 && unique(4) >= 27 && unique(5) >= 4);
    assert_eq!(cases, profiles.cases(123, 0));
}

#[test]
fn archived_v1_request_still_replays() {
    let p = prompt::build(derive("v1:48594d2eb351e9cb:0:8192"), "chat", 8192);
    assert_eq!(
        format!("{:x}", Sha256::digest(p.request.to_string().as_bytes())),
        "195695ae03f43653f7ea42720485925855979db9ae8ea53e052721fc60bd81cb"
    );
}

#[test]
fn legacy_profiles_replay_without_iban_and_v3_adds_one_mask() {
    let profiles = profiles::Profiles::load();
    let key = "00000000000000ab:0:pl+de:DE:finance:1024";
    let legacy = profiles.build(&format!("v2:{key}:input"));
    assert_eq!(legacy.expected.matches("<masked>").count(), 5);
    let current = profiles.build(&format!("v3:{key}:input"));
    assert_eq!(current.expected.matches("<masked>").count(), 6);
    assert!(current.original.to_ascii_uppercase().contains("DE00"));
    assert!(current.original == profiles.build(&format!("v3:{key}:chat")).original);
}

#[test]
fn archived_v2_request_still_replays() {
    let p = profiles::Profiles::load().build("v2:97456c8ea1c5f3ce:0:fr+fr:FI:finance:8192:chat");
    assert_eq!(
        format!("{:x}", Sha256::digest(p.request.to_string().as_bytes())),
        "ba8da087723d264b9ddeb5bfee1043160efa32699a1c1b589288528ca2585a98"
    );
}
