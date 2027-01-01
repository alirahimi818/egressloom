//! Compatibility entry point for the network-free offline distribution.
#[path = "../shared/offline/mod.rs"]
mod offline;

fn main() -> std::process::ExitCode {
    offline::execute()
}
