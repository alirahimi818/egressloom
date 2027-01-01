//! Native supervised fixture. Its only destination is a loopback TLS witness.
use super::{lifecycle::Lifecycle, serve, Bridge, Mode, Server};
use egressloom::launcher::Demo;
use std::net::Ipv4Addr;

pub(super) fn run(client: &str, port: u16, ca: &str) -> Result<(), &'static str> {
    use egressloom::settings::Routes;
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
    if local == port {
        return Err("destination");
    }
    let session = Lifecycle::default();
    let mut bridge = Bridge::new(port, Some(ca), mode, session.clone());
    bridge.authenticate(std::io::stdin().lock())?;
    let demo = Demo::prepare(client, local)?;
    bridge.bind(demo.authorization(), demo.workspace()?);
    let watch = session.clone();
    let worker = std::thread::spawn(move || serve(server, bridge, watch));
    let result = demo.run(timeout);
    session.stop();
    let delivered = worker.join().map_err(|_| "listener")?;
    result?;
    let expected = if mode == Mode::Text { 2 } else { 1 };
    if delivered != expected {
        return Err("unverified-route");
    }
    println!("Synthetic display verified");
    Ok(())
}
