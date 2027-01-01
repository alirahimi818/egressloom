use super::random::Choices;

// Synthetic card-shaped numbers only. Generate the check digit independently
// from the production validator, with fixed even-length parity.
fn card(rng: &mut Choices) -> String {
    let mut digits = String::from("0000001");
    while digits.len() < 15 {
        digits.push(char::from(b'0' + rng.below(10) as u8));
    }
    let doubled = [0, 2, 4, 6, 8, 1, 3, 5, 7, 9];
    let sum: usize = digits
        .bytes()
        .enumerate()
        .map(|(i, b)| {
            let n = usize::from(b - b'0');
            if i % 2 == 0 {
                doubled[n]
            } else {
                n
            }
        })
        .sum();
    digits.push_str(&((10 - sum % 10) % 10).to_string());
    digits
        .as_bytes()
        .chunks(4)
        .map(|s| std::str::from_utf8(s).unwrap())
        .collect::<Vec<_>>()
        .join(rng.pick(&["", " ", "-"]))
}

pub fn sample(id: &str, rng: &mut Choices) -> String {
    let n = rng.below(999_999) + 1;
    match id {
        "base-git-identity" => format!(
            "{}: {} Sample <fixture-{n}@example.invalid>",
            rng.pick(&["Author", "Commit", "Co-authored-by", "Signed-off-by"]),
            rng.pick(&["Zoë", "Łucja", "Jules", "Johann"])
        ),
        "base-secret-assignment" => format!(
            "{}fixture-{n:06}-only",
            rng.pick(&[
                "API_KEY=",
                "Authorization: Bearer ",
                "client_secret = ",
                "AUTH_TOKEN="
            ])
        ),
        "base-person-label" => {
            format!("{} Example-{n}", rng.pick(&["Léa", "João", "Zoë", "Łucja"]))
        }
        "base-address-label" => format!("Sample Lane {}, Testville", n % 1000),
        "base-email" => format!("demo+{n}@{}.invalid", rng.pick(&["lab", "sample", "test"])),
        "de-plate" => format!("{}-XY {}", rng.pick(&["B", "K", "M", "HH"]), n % 9999 + 1),
        "automotive-vin" => format!("TESTABC12DE{n:06}"),
        "finance-card" => card(rng),
        "finance-iban-eu" => format!("NL00 TEST 0000 {:04} {:02}", n / 100, n % 100),
        "finance-iban" => format!("DE00 0000 0000 0000 {:04} {:02}", n / 100, n % 100),
        "insurance-claim" => format!("CLM-2026-{n:06}"),
        "health-mrn" => format!("MRN-{n:06}"),
        "us-ssn" => format!("000-{:02}-{:04}", n / 10000, n % 10000),
        "de-postal" => format!(
            "{:05} {}",
            n % 100000,
            rng.pick(&["Berlin", "Hamburg", "München"])
        ),
        "gb-postcode" => format!("SW{}A {}AA", n % 9 + 1, n % 10),
        _ => panic!("missing synthetic generator for {id}"),
    }
}

// Keep v1's compact sample generator unchanged for historical replay.
pub fn german_iban(rng: &mut Choices) -> String {
    let sep = rng.pick(&["", " ", "-", "\u{a0}", "\u{202f}", "\t"]);
    let mut value = rng.pick(&["DE00", "de00", "De00"]).to_owned();
    for _ in 0..4 {
        value.push_str(sep);
        value.push_str(&format!("{:04}", rng.below(10000)));
    }
    value.push_str(sep);
    value.push_str(&format!("{:02}", rng.below(100)));
    value
}
