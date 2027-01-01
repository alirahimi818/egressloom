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

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let [flag, path] = args.as_slice() {
        if flag == "--check-settings" {
            return match egressloom::settings::Routes::load(std::path::Path::new(path)) {
                Ok(routes) => {
                    println!(
                        "{}",
                        serde_json::json!({"enabled": routes.enabled().collect::<Vec<_>>(), "protected":false})
                    );
                    ExitCode::SUCCESS
                }
                Err(_) => {
                    eprintln!("Invalid or unreadable route settings.");
                    ExitCode::from(2)
                }
            };
        }
    }
    if let [arg] = args.as_slice() {
        match arg.to_str() {
            Some(client @ ("codex" | "opencode" | "claude")) => return probe(client),
            Some("--help") => {
                println!("Usage: egressloom-doctor codex|opencode|claude\n       egressloom-doctor --check-settings FILE\nRuns the selected trusted client on PATH with --version. No traffic protection.");
                return ExitCode::SUCCESS;
            }
            _ => {}
        }
    }
    eprintln!("Usage: egressloom-doctor codex|opencode|claude");
    ExitCode::from(2)
}
