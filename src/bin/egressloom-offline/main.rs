//! Single-document offline CLI. No real provider, network or persistent vault.
use egressloom::{
    decode::MAX_BYTES,
    offline::{Engine, DEFAULT_POLICY},
    Denial,
};
use std::{
    fs::File,
    io::{self, Read, Write},
    process::ExitCode,
};

fn bounded(reader: impl Read) -> Result<String, Denial> {
    let mut text = String::new();
    reader
        .take(MAX_BYTES as u64 + 1)
        .read_to_string(&mut text)
        .map_err(|_| Denial::Unsupported)?;
    if text.len() > MAX_BYTES {
        return Err(Denial::Limit);
    }
    Ok(text)
}

mod inventory;
mod self_check;

fn run() -> Result<String, Denial> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let config = match args.as_slice() {
        [cmd] if cmd == "--version" => return Ok(format!("egressloom-offline {}", env!("CARGO_PKG_VERSION"))),
        [cmd] if cmd == "packs" => return inventory::list(),
        [cmd] if cmd == "self-test" => {
            self_check::run()?;
            return Ok("Offline self-test passed: mask, display, denial. No network tested.".into());
        }
        [cmd] if cmd == "--help" => return Ok("Synthetic JSON only. No network protection.\negressloom-offline --version\negressloom-offline packs\negressloom-offline self-test\negressloom-offline inspect [--policy FILE] < request.json\nDefault: mask email, German plates and EU IBANs, supported card and VIN candidates. Explicit allow can release originals.".into()),
        [cmd] if cmd == "inspect" => DEFAULT_POLICY.to_owned(),
        [cmd, flag, path] if cmd == "inspect" && flag == "--policy" =>
            bounded(File::open(path).map_err(|_| Denial::Configuration)?).map_err(|_| Denial::Configuration)?,
        _ => return Err(Denial::Configuration),
    };
    let engine = Engine::new(&config)?;
    let (doc, _vault) = engine.process(&bounded(io::stdin().lock())?)?;
    Ok(doc.into_value().to_string())
}

fn main() -> ExitCode {
    match run() {
        Ok(output) => {
            if writeln!(io::stdout().lock(), "{output}").is_ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(reason) => {
            eprintln!("No document released: {reason:?}");
            ExitCode::from(match reason {
                Denial::Configuration => 2,
                Denial::Policy => 3,
                Denial::ApprovalRequired => 4,
                _ => 5,
            })
        }
    }
}
