//! Fixed loopback destination, optional private trust root, bounded SSE response.
use super::lifecycle::Lifecycle;
use egressloom::decode::MAX_BYTES;
use std::time::Duration;
const RESPONSE_LIMIT: u64 = 1024 * 1024;

pub(super) struct Transport {
    session: Lifecycle,
    http: ureq::Agent,
    destination: String,
    messages: bool,
    auth: Option<&'static str>,
}

impl Transport {
    pub(super) fn new(
        session: Lifecycle,
        port: u16,
        ca: Option<&str>,
        path: &str,
        auth: Option<&'static str>,
    ) -> Self {
        let mut config = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(3)));
        let scheme = if let Some(path) = ca {
            use ureq::tls::{Certificate, RootCerts, TlsConfig};
            let pem = std::fs::read(path).expect("fixture CA file");
            let cert = Certificate::from_pem(&pem).expect("fixture CA certificate");
            let tls = TlsConfig::builder()
                .root_certs(RootCerts::from([cert]))
                .build();
            config = config.tls_config(tls);
            "https"
        } else {
            "http"
        };
        let http = config.build().new_agent();
        Self {
            session,
            auth,
            http,
            messages: path == "/v1/messages?beta=true",
            destination: format!("{scheme}://127.0.0.1:{port}{path}"),
        }
    }

    pub(super) fn send(&self, body: &serde_json::Value) -> Result<Vec<u8>, u16> {
        let payload = body.to_string();
        if payload.len() > MAX_BYTES {
            return Err(413);
        }

        // Rebuild headers, never relay arbitrary client metadata or credentials.
        let mut outgoing = self.http.post(&self.destination);
        if self.messages {
            outgoing = outgoing.header("anthropic-version", "2023-06-01");
        }
        if let Some(auth) = self.auth {
            outgoing = outgoing.header("Authorization", auth);
        }
        if self.session.cancelled() {
            return Err(499);
        }
        let mut reply = outgoing
            .header("Content-Type", "application/json")
            .header("Accept", "text/event-stream")
            .send(payload.as_bytes())
            .map_err(|_| 502u16)?;
        if reply.status() != 200
            || reply.headers().contains_key("content-encoding")
            || reply
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                != Some("text/event-stream")
        {
            return Err(502);
        }
        // Buffer the whole fixture response. Never emit a partial restored stream.
        let data = reply
            .body_mut()
            .with_config()
            .limit(RESPONSE_LIMIT)
            .read_to_vec()
            .map_err(|_| 502u16)?;
        if self.session.cancelled() {
            return Err(499);
        }
        Ok(data)
    }
}
