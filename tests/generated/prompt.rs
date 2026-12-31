use super::{entities::sample, random::Choices};
use serde_json::{json, Value};

pub const ROUTES: &[&str] = &[
    "input", "chat", "tool", "clean", "image", "oversize", "deny", "ask",
];
pub const SIZES: &[usize] = &[128, 1024, 8192, 40000];

pub struct Prompt {
    pub request: Value,
    pub original: String,
    pub expected: String,
    pub chunk: usize,
}

fn context(rng: &mut Choices, bytes: usize) -> String {
    let mut text = String::new();
    while text.len() < bytes {
        let n = rng.below(10000);
        let subject = rng.pick(&["invoice", "record", "patch", "ticket", "dataset", "release"]);
        let action = rng.pick(&["review", "explain", "summarize", "compare", "check"]);
        let line = match rng.below(7) {
            0 => format!("Please {action} the {subject} before step {n}."),
            1 => format!("Prüfe den Eintrag {n} und ergänze die Notiz. 🧪"),
            2 => format!("let {subject} = load({n}); // {action}"),
            3 => format!(r#"{{"kind":"{subject}","index":{n}}}"#),
            4 => format!("SELECT note FROM {subject} WHERE id = {n};"),
            5 => format!("+ if ({subject}.ready) return {n};"),
            _ => format!("| {n} | {subject} | {action} |"),
        };
        text.push_str(&line);
        text.push_str(rng.pick(&["\n", "\r\n", " — ", " "]));
    }
    text
}

fn image(rng: &mut Choices) -> Value {
    // A standalone synthetic vector receipt. No external resource references.
    let width = 300 + rng.below(400);
    let value = sample("base-email", rng);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="80"><text x="8" y="40">{value}</text></svg>"#
    );
    let encoded: String = svg.bytes().map(|b| format!("%{b:02X}")).collect();
    json!({"type":"image_url","image_url":{"url":format!("data:image/svg+xml,{encoded}")}})
}

pub fn build(seed: u64, route: &str, size: usize) -> Prompt {
    let mut rng = Choices::new(seed);
    let target = size + rng.below(size / 4);
    let mut original = String::new();
    let mut expected = String::new();
    let mut ids = ["base-email", "de-plate", "automotive-vin", "finance-card"];
    for i in (1..ids.len()).rev() {
        ids.swap(i, rng.below(i + 1));
    }
    let count = if route == "clean" {
        0
    } else {
        4 + rng.below(5)
    };
    let mut remaining = target;
    let mut split = 0;
    for i in 0..count {
        let bytes = rng.below(remaining + 1);
        remaining -= bytes;
        let prefix = format!(
            "{}{} ",
            context(&mut rng, bytes),
            rng.pick(&["note:", "// sample:", "value =", "Kontakt:", "-"])
        );
        original.push_str(&prefix);
        expected.push_str(&prefix);
        let value = sample(ids[i % ids.len()], &mut rng);
        if i == 0 {
            split = original.len() + 1 + rng.below(value.len() - 1);
        }
        original.push_str(&value);
        original.push('\n');
        expected.push_str("<masked>\n");
    }
    let tail = context(&mut rng, remaining);
    original.push_str(&tail);
    expected.push_str(&tail);
    wrap(original, expected, split, route, &mut rng)
}

pub fn wrap(
    original: String,
    expected: String,
    split: usize,
    route: &str,
    rng: &mut Choices,
) -> Prompt {
    let request = match route {
        "chat" | "image" => {
            let mut parts = vec![
                json!({"type":"text","text":&original[..split]}),
                json!({"type":"text","text":&original[split..]}),
            ];
            if route == "image" {
                parts.insert(rng.below(3), image(rng));
            }
            json!({"messages":[{"role":"user","content":parts}]})
        }
        "tool" => {
            json!({"input":[{"type":"function_call_output","call_id":"call_demo","output":original}]})
        }
        "oversize" => {
            json!({"input":format!("{}{}",original,"x".repeat(egressloom::decode::MAX_BYTES))})
        }
        _ => json!({"input":original}),
    };
    Prompt {
        request,
        original,
        expected,
        chunk: 1 + rng.below(79),
    }
}
