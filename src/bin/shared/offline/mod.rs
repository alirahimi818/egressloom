//! Single-document offline CLI. No real provider, network or persistent vault.
use egressloom::{decode::MAX_BYTES, Denial};
use std::{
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

mod inspect;
mod inventory;
mod self_check;

fn run() -> Result<String, Denial> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "--version" => Ok(format!("egressloom-offline {}", env!("CARGO_PKG_VERSION"))),
        [cmd] if cmd == "packs" => inventory::list(),
        [cmd] if cmd == "self-test" => {
            self_check::run()?;
            Ok("Offline self-test passed: mask, display, denial. No network tested.".into())
        }
        [cmd] if cmd == "--help" => Ok(concat!(
            "Synthetic JSON only. No network protection.\n",
            "egressloom-offline --version\negressloom-offline packs\negressloom-offline self-test\n",
            "egressloom-offline inspect [--policy FILE] < request.json\n",
            "egressloom-offline inspect-record --schema FILE [--policy FILE] < record.json\n",
            "Default: mask labelled names and addresses, email, German plates and EU IBANs, supported card and VIN candidates. Explicit allow can release originals."
        ).into()),
        _=>inspect::run(&args),
    }
}

pub(super) fn execute() -> ExitCode {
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
