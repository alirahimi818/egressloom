//! Versioned, independent language, country, domain and transport dimensions.
use super::{derive, entities::sample, prompt, random::Choices};
use serde_json::Value;
use std::collections::BTreeMap;

const DOMAINS: [&str; 4] = ["finance", "automotive", "insurance", "health"];

pub struct Profiles {
    languages: BTreeMap<String, Value>,
    countries: BTreeMap<String, String>,
}

impl Profiles {
    pub fn load() -> Self {
        let languages = serde_json::from_value::<BTreeMap<String, Value>>(
            egressloom::decode::parse(include_str!("languages.json")).unwrap(),
        )
        .unwrap();
        let countries = serde_json::from_value::<BTreeMap<String, String>>(
            egressloom::decode::parse(include_str!("countries.json")).unwrap(),
        )
        .unwrap();
        assert!(languages.len() >= 24 && countries.len() >= 27);
        for words in languages.values() {
            assert!(words["text"].as_array().unwrap().len() >= 2);
            for domain in DOMAINS {
                assert!(!words[domain].as_str().unwrap().is_empty());
            }
        }
        Self {
            languages,
            countries,
        }
    }

    pub fn cases(&self, seed: u64, round: usize) -> Vec<String> {
        let prefix = format!("v3:{seed:016x}:{round}");
        let mut rng = Choices::new(derive(&prefix));
        let mut languages: Vec<_> = self.languages.keys().collect();
        let mut countries: Vec<_> = self.countries.keys().collect();
        for list in [&mut languages, &mut countries] {
            for i in (1..list.len()).rev() {
                list.swap(i, rng.below(i + 1));
            }
        }
        let mut ids = Vec::new();
        for i in 0..countries.len().max(languages.len()) {
            let primary = languages[i % languages.len()];
            let second = if i % 2 == 0 {
                primary
            } else {
                languages[(i + 1 + rng.below(languages.len() - 1)) % languages.len()]
            };
            let country = countries[i % countries.len()];
            let domain = DOMAINS[(i + round % DOMAINS.len()) % DOMAINS.len()];
            let size = prompt::SIZES[rng.below(prompt::SIZES.len())];
            let variants = &prompt::ROUTES[1..];
            let route = variants[(i + round % variants.len()) % variants.len()];
            ids.push(format!(
                "{prefix}:{primary}+{second}:{country}:{domain}:{size}:input"
            ));
            ids.push(format!(
                "{prefix}:{primary}+{second}:{country}:{domain}:{size}:{route}"
            ));
        }
        ids
    }

    pub fn build(&self, id: &str) -> prompt::Prompt {
        let (key, route) = id.rsplit_once(':').unwrap();
        let fields: Vec<_> = key.split(':').collect();
        let [version @ ("v2" | "v3"), _, _, pair, country, domain, bytes] = fields.as_slice()
        else {
            panic!("invalid profile ID")
        };
        let size = bytes.parse::<usize>().unwrap();
        assert!(
            prompt::SIZES.contains(&size)
                && prompt::ROUTES.contains(&route)
                && DOMAINS.contains(domain)
        );
        let (a, b) = pair.split_once('+').unwrap();
        let languages = [&self.languages[a], &self.languages[b]];
        let city = &self.countries[*country];
        let mut rng = Choices::new(derive(key));
        let target = size + rng.below(size / 4);
        let mut original = format!("[{country} / {city}]\n");
        let mut expected = original.clone();
        let mut split = 0;
        let mut row = 0;
        let focus = match *domain {
            "finance" => "finance-card",
            "automotive" => "automotive-vin",
            "insurance" => "de-plate",
            "health" => "base-email",
            _ => unreachable!(),
        };
        let mut ids = vec![
            focus,
            "base-email",
            "finance-card",
            "automotive-vin",
            "de-plate",
        ];
        if *version == "v3" {
            ids.insert(if *domain == "finance" { 0 } else { 1 }, "finance-iban");
        }
        let mut pending = 0;
        while original.len() < target || row < 2 || (route != "clean" && pending < ids.len()) {
            let words = languages[row % 2];
            let lines = words["text"].as_array().unwrap();
            let text = lines[rng.below(lines.len())].as_str().unwrap();
            let label = words[*domain].as_str().unwrap();
            let n = rng.below(9999);
            let line = match rng.below(5) {
                0 => format!("// {text}\nlet {domain} = lookup({n}); // {label}: "),
                1 => format!("| {city} | {label} | {text} | "),
                2 => format!("{text}\nSELECT id FROM {domain} WHERE id={n}; -- {label}: "),
                3 => format!("[{country}/{city}] {text} — {label}: "),
                _ => format!(r#"{{"area":"{city}","note":"{text}"}} {label}: "#),
            };
            original.push_str(&line);
            expected.push_str(&line);
            if route != "clean"
                && pending < ids.len()
                && original.len() >= target * pending / ids.len()
            {
                let secret = if ids[pending] == "finance-iban" {
                    super::entities::german_iban(&mut rng)
                } else {
                    sample(ids[pending], &mut rng)
                };
                if pending == 0 {
                    let cut = 1 + rng.below(secret.chars().count() - 1);
                    split = original.len() + secret.char_indices().nth(cut).unwrap().0;
                }
                original.push_str(&secret);
                expected.push_str("<masked>");
                pending += 1;
            }
            original.push('\n');
            expected.push('\n');
            row += 1;
        }
        prompt::wrap(original, expected, split, route, &mut rng)
    }
}
