//! Native supervised fixture. Its only destination is a loopback TLS witness.
use super::{lifecycle::Lifecycle, serve, Bridge, Mode, Server};
use crate::launcher::Demo;
use std::{
    io::{self, IsTerminal, Read},
    net::Ipv4Addr,
    sync::mpsc,
    time::Duration,
};
use zeroize::Zeroizing;

// The witness owns this one-shot process. A separate reader bounds startup
// even when the owner sends an incomplete frame and keeps the pipe open.
fn owner(session: Lifecycle) -> Result<Zeroizing<[u8; 65]>, &'static str> {
    if io::stdin().is_terminal() {
        return Err("provider-auth");
    }
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut frame = Zeroizing::new([0; 65]);
        let mut input = io::stdin().lock();
        if input.read_exact(&mut *frame).is_err() || frame[64] != b'\n' || tx.send(frame).is_err() {
            return;
        }
        // Revocation is one-way: any further byte, EOF or error cancels.
        let _ = input.read_exact(&mut [0]);
        session.stop();
    });
    rx.recv_timeout(Duration::from_secs(3))
        .map_err(|_| "provider-auth")
}

pub fn run(client: &str, port: u16, ca: &std::path::Path) -> Result<(), &'static str> {
    execute(client, Some((port, ca)))
}

pub fn check(client: &str) -> Result<(), &'static str> {
    execute(client, None)
}

fn execute(client: &str, witness: Option<(u16, &std::path::Path)>) -> Result<(), &'static str> {
    use crate::settings::Routes;
    let routes = match std::env::var_os("EGRESSLOOM_SETTINGS") {
        Some(file) => Routes::load(std::path::Path::new(&file)),
        None => Routes::demo_defaults(),
    }
    .map_err(|_| "invalid-settings")?;
    let timeout = routes.resolve(client).map_err(|_| "route-disabled")?;
    let mode = match client {
        "claude" => Mode::Claude,
        "codex" => Mode::Codex,
        "opencode" => Mode::Text,
        _ => return Err("unsupported-client"),
    };
    let server = Server::http((Ipv4Addr::LOCALHOST, 0)).map_err(|_| "listener")?;
    let local = server.server_addr().to_ip().ok_or("listener")?.port();
    let session = Lifecycle::default();
    let mut bridge = if let Some((port, ca)) = witness {
        if local == port || port == 0 {
            return Err("destination");
        }
        let mut bridge = Bridge::new(port, Some(ca), mode, session.clone())?;
        let frame = owner(session.clone())?;
        bridge.authenticate(&frame[..64])?;
        if session.cancelled() {
            return Err("cancelled");
        }
        bridge
    } else {
        Bridge::local(mode)?
    };
    let demo = Demo::prepare(client, local)?;
    bridge.bind(demo.authorization(), demo.workspace()?);
    let watch = session.clone();
    let (done, listener) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = done.send(serve(server, bridge, watch));
    });
    let result = demo.run_until(timeout, || session.cancelled());
    let completed = session.stop();
    // A stalled local request must not keep this one-shot CLI alive forever.
    let delivered = listener
        .recv_timeout(Duration::from_secs(4))
        .map_err(|_| "listener")??;
    if !completed {
        return Err("cancelled");
    }
    result?;
    let expected = if mode == Mode::Text { 2 } else { 1 };
    if delivered != expected {
        return Err("unverified-route");
    }
    if witness.is_some() {
        println!("Synthetic display verified");
    } else {
        println!(
            "{}",
            serde_json::json!({"client":client,"status":"local-display-verified","requests":delivered,"provider_tested":false,"protected":false})
        );
    }
    Ok(())
}
