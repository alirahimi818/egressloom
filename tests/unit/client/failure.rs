use super::*;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

#[test]
fn incomplete_stream_ends_the_bound_run_without_releasing_a_prefix() {
    let timeout = Duration::from_secs(5);
    let upstream = Server::http((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = upstream.server_addr().to_ip().unwrap().port();
    let listener = Server::http((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = listener.server_addr().to_ip().unwrap();
    let session = lifecycle::Lifecycle::default();
    let mut bridge = Bridge::new(port, None, Mode::Text, session.clone()).unwrap();
    bridge.bind(
        "Bearer private-session".to_string().into(),
        "/tmp/synthetic".into(),
    );
    let watch = session.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let _ = tx.send(serve(listener, bridge, watch));
    });

    let mut client = TcpStream::connect(address).unwrap();
    client.set_read_timeout(Some(timeout)).unwrap();
    let body = serde_json::json!({
        "model":"sample","stream":true,"max_tokens":32000,
        "stream_options":{"include_usage":true},
        "messages":[{"role":"system","content":"synthetic"},
                    {"role":"user","content":"qa@example.invalid"}]
    })
    .to_string();
    write!(client, "POST /v1/chat/completions HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer private-session\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();

    let mut request = upstream.recv_timeout(timeout).unwrap().unwrap();
    let mut masked = String::new();
    request.as_reader().read_to_string(&mut masked).unwrap();
    assert!(masked.contains("[EL_") && !masked.contains("qa@example.invalid"));
    request
        .respond(
            Response::from_string("data: private-prefix\n\n").with_header(
                "Content-Type: text/event-stream"
                    .parse::<tiny_http::Header>()
                    .unwrap(),
            ),
        )
        .unwrap();

    let mut response = String::new();
    client.read_to_string(&mut response).unwrap();
    let result = rx.recv_timeout(timeout);
    let stopped = session.cancelled();
    session.stop();
    worker.join().unwrap();
    assert_eq!(result.unwrap(), Err("upstream-failed"));
    assert!(stopped);
    assert!(response.starts_with("HTTP/1.1 502 "));
    assert!(response.ends_with("\r\n\r\n"));
}
