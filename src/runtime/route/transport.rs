//! Fixed loopback destination, optional private trust root, bounded SSE response.
use super::lifecycle::Lifecycle;
use crate::decode::MAX_BYTES;
use std::time::Duration;
use zeroize::Zeroizing;
const RESPONSE_LIMIT: u64 = 1024 * 1024;

enum Auth {
    Legacy(Option<&'static str>),
    #[cfg(unix)]
    Witness(Zeroizing<String>),
    #[cfg(unix)]
    Rejected,
}

pub(super) struct Transport {
    session: Lifecycle,
    http: ureq::Agent,
    destination: String,
    messages: bool,
    auth: Auth,
}

impl Transport {
    pub(super) fn new(
        session: Lifecycle,
        port: u16,
        ca: Option<&std::path::Path>,
        path: &str,
        auth: Option<&'static str>,
    ) -> Result<Self, &'static str> {
        let mut config = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(3)));
        let scheme = if let Some(path) = ca {
            use std::io::Read;
            use ureq::tls::{Certificate, RootCerts, TlsConfig};
            if !path.is_file() {
                return Err("trust-root");
            }
            let file = std::fs::File::open(path).map_err(|_| "trust-root")?;
            if !file.metadata().is_ok_and(|m| m.is_file()) {
                return Err("trust-root");
            }
            let mut pem = Vec::new();
            file.take(16385)
                .read_to_end(&mut pem)
                .map_err(|_| "trust-root")?;
            if pem.len() > 16384 {
                return Err("trust-root");
            }
            let cert = Certificate::from_pem(&pem).map_err(|_| "trust-root")?;
            let tls = TlsConfig::builder()
                .root_certs(RootCerts::from([cert]))
                .build();
            config = config.tls_config(tls);
            "https"
        } else {
            "http"
        };
        let http = config.build().new_agent();
        Ok(Self {
            session,
            auth: Auth::Legacy(auth),
            http,
            messages: path == "/v1/messages?beta=true",
            destination: format!("{scheme}://127.0.0.1:{port}{path}"),
        })
    }

    // Only the supervised TLS fixture accepts a fresh witness credential.
    // The local client bearer is never an input to this method.
    #[cfg(unix)]
    pub(super) fn authenticate(&mut self, input: impl std::io::Read) -> Result<(), &'static str> {
        use std::io::Read;
        self.auth = Auth::Rejected;
        let mut nonce = Zeroizing::new(String::with_capacity(65));
        input
            .take(65)
            .read_to_string(&mut nonce)
            .map_err(|_| "provider-auth")?;
        if !self.destination.starts_with("https://127.0.0.1:")
            || nonce.len() != 64
            || !nonce.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("provider-auth");
        }
        self.auth = Auth::Witness(nonce);
        Ok(())
    }

    pub(super) fn send(&self, body: &serde_json::Value) -> Result<Vec<u8>, u16> {
        let payload = Zeroizing::new(body.to_string());
        if payload.len() > MAX_BYTES {
            return Err(413);
        }

        // Rebuild headers, never relay arbitrary client metadata or credentials.
        let mut outgoing = self.http.post(&self.destination);
        if self.messages {
            outgoing = outgoing.header("anthropic-version", "2023-06-01");
        }
        outgoing = match &self.auth {
            Auth::Legacy(None) => outgoing,
            Auth::Legacy(Some(value)) => outgoing.header("Authorization", *value),
            #[cfg(unix)]
            Auth::Rejected => return Err(403),
            #[cfg(unix)]
            Auth::Witness(nonce) => {
                if payload.contains(nonce.as_str()) {
                    return Err(403);
                }
                let (name, prefix) = if self.messages {
                    ("x-api-key", "fixture-")
                } else {
                    ("Authorization", "Bearer fixture-")
                };
                let value = Zeroizing::new(format!("{prefix}{}", nonce.as_str()));
                outgoing.header(name, value.as_str())
            }
        };
        if self.session.cancelled() {
            return Err(499);
        }
        let mut reply = outgoing
            .header("Content-Type", "application/json")
            .header("Accept", "text/event-stream")
            .send(payload.as_bytes())
            .map_err(|_| 502u16)?;
        // An ambiguous stream type must never reach a provider adapter.
        let mut types = reply.headers().get_all("content-type").iter();
        if reply.status() != 200
            || reply.headers().contains_key("content-encoding")
            || types.next().and_then(|v| v.to_str().ok()) != Some("text/event-stream")
            || types.next().is_some()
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

#[cfg(all(test, unix))]
#[path = "../../../tests/unit/client/transport.rs"]
mod tests;
