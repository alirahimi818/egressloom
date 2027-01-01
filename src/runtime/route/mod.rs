//! Shared loopback route. Only the authenticated launch is exposed by the CLI.
mod bridge;
#[cfg(unix)]
mod launch;
mod lifecycle;
#[cfg(unix)]
mod self_test;
mod transport;

use bridge::Bridge;
pub use bridge::Mode;
#[cfg(unix)]
pub use launch::{check, run};
use std::net::Ipv4Addr;
use tiny_http::{Response, Server};

/// Compatibility entry point for the independent fault and tool fixtures.
pub fn rehearse(
    port: u16,
    ca: Option<&std::path::Path>,
    mode: Mode,
    supervised: bool,
) -> Result<(), &'static str> {
    let session = lifecycle::Lifecycle::default();
    let bridge = Bridge::new(port, ca, mode, session.clone())?;
    let server = Server::http((Ipv4Addr::LOCALHOST, 0)).map_err(|_| "listener")?;
    println!("{}", server.server_addr().to_ip().unwrap().port());
    if supervised {
        session.watch_owner();
    }
    serve(server, bridge, session)?;
    Ok(())
}

fn serve(
    server: Server,
    mut bridge: Bridge,
    session: lifecycle::Lifecycle,
) -> Result<usize, &'static str> {
    let mut delivered = 0;
    while !session.cancelled() {
        let Some(mut request) = server
            .recv_timeout(std::time::Duration::from_millis(50))
            .map_err(|_| "listener")?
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
                    if request
                        .respond(Response::from_data(data).with_header(header))
                        .is_ok()
                    {
                        delivered += 1;
                    }
                });
            }
            Err(status) => {
                eprintln!("fixture rejected: {status}");
                // A failed upstream exchange may already have reached its destination.
                // End the installed one-shot run before a client can replay it.
                #[cfg(unix)]
                if status == 502 && bridge.is_bound() && session.stop() {
                    let _ = request.respond(Response::empty(status));
                    return Err("upstream-failed");
                }
                let _ = request.respond(Response::empty(status));
            }
        }
    }
    Ok(delivered)
}

#[cfg(all(test, unix))]
#[path = "../../../tests/unit/client/failure.rs"]
mod failure_tests;
