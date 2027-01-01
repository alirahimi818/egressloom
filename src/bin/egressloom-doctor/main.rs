//! Compatibility entry point for isolated client discovery.
#[path = "../shared/doctor.rs"]
mod doctor;

fn main() -> std::process::ExitCode {
    doctor::execute(&std::env::args_os().skip(1).collect::<Vec<_>>())
}
