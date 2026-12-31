//! Loopback-only OpenCode and Codex acceptance fixture. Not a general proxy.
mod bridge;
mod lifecycle;
mod transport;
use bridge::{Bridge, Mode};
use std::net::Ipv4Addr;
use tiny_http::{Response, Server};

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
    let session = lifecycle::Lifecycle::default();
    let mut bridge = Bridge::new(port, ca, mode, session.clone());
    let server = Server::http((Ipv4Addr::LOCALHOST, 0)).unwrap();
    println!("{}", server.server_addr().to_ip().unwrap().port());
    if supervised {
        session.watch_owner();
    }
    while !session.cancelled() {
        let Some(mut request) = server
            .recv_timeout(std::time::Duration::from_millis(50))
            .expect("fixture listener")
        else {
            continue;
        };
        if session.cancelled() {
            break;
        }
        match bridge.exchange(&mut request) {
            Ok(data) => {
                let header = "Content-Type: text/event-stream"
                    .parse::<tiny_http::Header>()
                    .unwrap();
                session.release(|| {
                    let _ = request.respond(Response::from_data(data).with_header(header));
                });
            }
            Err(status) => {
                eprintln!("fixture rejected: {status}");
                let _ = request.respond(Response::empty(status));
            }
        }
    }
}
