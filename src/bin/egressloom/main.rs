//! Pack evaluation and opt-in supervised synthetic routes.
mod coverage;
#[path = "../shared/doctor.rs"]
mod doctor;
#[path = "../shared/offline/mod.rs"]
mod offline;
use coverage::evaluate;
use serde_json::Value;
use std::{collections::BTreeSet, fs, time::Instant};

fn main() -> std::process::ExitCode {
    use std::process::ExitCode;
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        #[cfg(all(unix, feature = "routes"))]
        [cmd, name] if cmd == "self-test" => {
            let Some(name) = name.to_str() else {
                return ExitCode::from(2);
            };
            eprintln!("Isolated synthetic client, temporary profile, no live provider. No other session is protected.");
            if let Err(reason) = egressloom::runtime::route::check(name) {
                eprintln!("Local self-test stopped: {reason}");
                return ExitCode::FAILURE;
            }
        }
        [cmd, rest @ ..] if cmd == "doctor" => return doctor::execute(rest),
        [cmd, ..]
            if matches!(
                cmd.to_str(),
                Some("self-test" | "inspect" | "inspect-record" | "packs")
            ) =>
        {
            return offline::execute()
        }
        #[cfg(all(unix, feature = "routes"))]
        [cmd, client, flag, port, ca, path]
            if cmd == "launch" && flag == "--port" && ca == "--ca" =>
        {
            let Some(port) = port
                .to_str()
                .and_then(|v| v.parse::<u16>().ok())
                .filter(|v| *v != 0)
            else {
                return ExitCode::from(2);
            };
            let Some(name) = client.to_str() else {
                return ExitCode::from(2);
            };
            if let Err(reason) = egressloom::runtime::route::run(name, port, path.as_ref()) {
                eprintln!("Synthetic launch stopped: {reason}");
                return ExitCode::FAILURE;
            }
        }
        [cmd] if cmd == "--version" => println!("egressloom {}", env!("CARGO_PKG_VERSION")),
        [cmd] if cmd == "--check" => panel(true),
        [cmd] if cmd == "--panel" => panel(false),
        #[cfg(not(feature = "routes"))]
        [] => panel(false),
        _ => {
            eprintln!("Usage: egressloom --version | self-test | packs | inspect [--policy FILE] | inspect-record --schema FILE [--policy FILE]");
            eprintln!("       egressloom doctor CLIENT | doctor --check-settings FILE");
            eprintln!("       egressloom --check | --panel (developer checkout only)");
            #[cfg(all(unix, feature = "routes"))]
            eprintln!("       egressloom self-test CLIENT\n       egressloom launch CLIENT --port PORT --ca FILE\nSynthetic loopback only. Requires a local witness and a one-use nonce on stdin.");
            if args.len() != 1 || args[0] != "--help" {
                return ExitCode::from(2);
            }
        }
    }
    ExitCode::SUCCESS
}

fn panel(check: bool) {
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
    if check {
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
