//! Invoked explicitly: only run with trusted client executables on PATH.
use std::process::ExitCode;

#[cfg(unix)]
fn probe(name: &str) -> ExitCode {
    use serde_json::json;
    let result = egressloom::launcher::discover(name);
    let status = match &result {
        Ok(version) => json!({"status":"version-match","version":version}),
        Err(reason) => json!({"status":reason}),
    };
    println!(
        "{}",
        json!({"client":name,"probe":status,"protected":false})
    );
    if result.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(not(unix))]
fn probe(_: &str) -> ExitCode {
    eprintln!("Client discovery is not available on this platform.");
    ExitCode::FAILURE
}

pub(super) fn execute(args: &[std::ffi::OsString]) -> ExitCode {
    use egressloom::settings::Routes;
    let settings = match args {
        [flag] if flag == "--check-settings" => Some(Routes::current()),
        [flag, path] if flag == "--check-settings" => {
            Some(Routes::load(std::path::Path::new(path)).map(|routes| (routes, "file")))
        }
        _ => None,
    };
    if let Some(result) = settings {
        let Ok((routes, source)) = result else {
            eprintln!("Invalid or unreadable route settings.");
            return ExitCode::from(2);
        };
        let mut report =
            serde_json::json!({"enabled": routes.enabled().collect::<Vec<_>>(), "protected":false});
        if source != "file" {
            report["source"] = source.into();
        }
        println!("{report}");
        return ExitCode::SUCCESS;
    }
    if let [arg] = args {
        match arg.to_str() {
            Some(client @ ("codex" | "opencode" | "claude")) => return probe(client),
            Some("--help") => {
                println!("Usage: egressloom-doctor codex|opencode|claude\n       egressloom-doctor --check-settings [FILE]\nRuns the selected trusted client on PATH with --version. No traffic protection.");
                return ExitCode::SUCCESS;
            }
            _ => {}
        }
    }
    eprintln!("Usage: egressloom-doctor codex|opencode|claude");
    ExitCode::from(2)
}
