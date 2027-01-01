//! Legacy loopback fault tests only. User launches go through the installed CLI.
use egressloom::runtime::route::{rehearse, Mode};

fn main() {
    let port = std::env::args()
        .nth(1)
        .and_then(|p| p.parse::<u16>().ok())
        .filter(|p| *p != 0)
        .expect("expected loopback destination port");
    let args: Vec<_> = std::env::args().skip(2).collect();
    let (mode, rest) = match args.as_slice() {
        [first, rest @ ..] if first == "--grep" => (Mode::AwaitCall, rest),
        [first, rest @ ..] if first == "--codex" => (Mode::Codex, rest),
        rest => (Mode::Text, rest),
    };
    let supervised = rest.last().is_some_and(|s| s == "--supervised");
    let rest = if supervised {
        &rest[..rest.len() - 1]
    } else {
        rest
    };
    let ca = match rest {
        [] => None,
        [flag, path] if flag == "--ca" => Some(path.as_str()),
        _ => panic!("expected [--grep|--codex] [--ca FILE] [--supervised]"),
    };
    rehearse(port, ca.map(std::path::Path::new), mode, supervised).expect("fixture setup");
}
