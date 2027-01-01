use super::{lifecycle::Lifecycle, transport::Transport};
use crate::{
    chat,
    decode::MAX_BYTES,
    offline::{Engine, DEFAULT_POLICY},
    responses, responses_sse, sse,
};
use std::io::Read;
use tiny_http::{Method, Request};

const PATH: &str = "/v1/chat/completions";
const AUTH: &str = "Bearer synthetic";
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Text,
    Codex,
    Claude,
    AwaitCall,
    AwaitResult,
    Closed,
}

impl Mode {
    fn path(self) -> &'static str {
        match self {
            Self::Claude => "/v1/messages?beta=true",
            Self::Codex => "/v1/responses",
            _ => PATH,
        }
    }
}

fn workspace() -> Result<String, u16> {
    std::env::current_dir()
        .ok()
        .and_then(|path| path.into_os_string().into_string().ok())
        .filter(|s| s.len() > 1)
        .ok_or(500)
}

enum Destination {
    Network(Box<Transport>),
    #[cfg(unix)]
    LocalCheck,
}

pub(super) struct Bridge {
    mode: Mode,
    engine: Engine,
    upstream: Destination,
    private: Option<(zeroize::Zeroizing<String>, String)>,
}

impl Bridge {
    pub(super) fn new(
        port: u16,
        ca: Option<&std::path::Path>,
        mode: Mode,
        session: Lifecycle,
    ) -> Result<Self, &'static str> {
        Ok(Self {
            mode,
            private: None,
            engine: Engine::new(DEFAULT_POLICY).map_err(|_| "policy")?,
            upstream: Destination::Network(Box::new(Transport::new(
                session,
                port,
                ca,
                mode.path(),
                (!matches!(mode, Mode::Codex | Mode::Claude)).then_some(AUTH),
            )?)),
        })
    }

    #[cfg(unix)]
    pub(super) fn authenticate(&mut self, input: impl Read) -> Result<(), &'static str> {
        match &mut self.upstream {
            Destination::Network(transport) => transport.authenticate(input),
            Destination::LocalCheck => Err("provider-auth"),
        }
    }

    #[cfg(unix)]
    pub(super) fn local(mode: Mode) -> Result<Self, &'static str> {
        Ok(Self {
            mode,
            private: None,
            engine: Engine::new(DEFAULT_POLICY).map_err(|_| "policy")?,
            upstream: Destination::LocalCheck,
        })
    }

    #[cfg(unix)]
    pub(super) fn bind(&mut self, auth: zeroize::Zeroizing<String>, workspace: String) {
        self.private = Some((auth, workspace));
    }

    #[cfg(unix)]
    pub(super) fn is_bound(&self) -> bool {
        self.private.is_some()
    }

    fn home(&self) -> Result<String, u16> {
        match &self.private {
            Some((_, home)) => Ok(home.clone()),
            None => workspace(),
        }
    }

    fn dispatch(&self, body: &serde_json::Value) -> Result<Vec<u8>, u16> {
        if let Some((auth, home)) = &self.private {
            // Validate the final serialized body as well as rebuilding headers.
            // Neither the private bearer nor the temporary workspace is provider data.
            let key = auth.strip_prefix("Bearer ").ok_or(403u16)?;
            let payload = zeroize::Zeroizing::new(body.to_string());
            let quoted = serde_json::Value::String(home.clone()).to_string();
            if payload.contains(key) || payload.contains(&quoted[1..quoted.len() - 1]) {
                return Err(403);
            }
        }
        match &self.upstream {
            Destination::Network(transport) => transport.send(body),
            #[cfg(unix)]
            Destination::LocalCheck => super::self_test::reply(self.mode, body),
        }
    }

    pub(super) fn exchange(&mut self, request: &mut Request) -> Result<Vec<u8>, u16> {
        if request.method() != &Method::Post || request.url() != self.mode.path() {
            return Err(404);
        }
        let header = |name| {
            let mut values = request.headers().iter().filter(|h| h.field.equiv(name));
            let first = values.next()?.value.as_str();
            values.next().is_none().then_some(first)
        };
        if let Some((auth, _)) = &self.private {
            if header("Authorization") != Some(auth.as_str())
                || request.headers().iter().any(|h| h.field.equiv("x-api-key"))
            {
                return Err(403);
            }
        } else if self.mode == Mode::Codex {
            if request
                .headers()
                .iter()
                .any(|h| h.field.equiv("Authorization"))
            {
                return Err(403);
            }
        } else if header("Authorization") != Some(AUTH) {
            return Err(403);
        }
        if self.mode == Mode::Claude
            && (self.private.is_none() || header("anthropic-version") != Some("2023-06-01"))
        {
            return Err(403);
        }
        if !matches!(
            header("Content-Type"),
            Some("application/json" | "application/json; charset=utf-8")
        ) || request
            .headers()
            .iter()
            .any(|h| h.field.equiv("Content-Encoding"))
        {
            return Err(415);
        }
        let length = request
            .body_length()
            .filter(|len| *len <= MAX_BYTES)
            .ok_or(413u16)?;
        let mut input = String::new();
        request
            .as_reader()
            .take(MAX_BYTES as u64 + 1)
            .read_to_string(&mut input)
            .map_err(|_| 400u16)?;
        if input.len() != length {
            return Err(400);
        }
        if self.mode == Mode::Claude {
            use crate::adapters::claude;
            let (body, vault) = claude::protect(&self.engine, &input).map_err(|_| 422u16)?;
            let data = self.dispatch(&body)?;
            return claude::stream::restore(&vault, &data).map_err(|_| 502);
        }
        if self.mode == Mode::Codex {
            let (mut body, vault) = responses::protect(&self.engine, &input).map_err(|_| 422u16)?;
            // This synthetic provider needs neither cache identity nor client telemetry.
            let fields = body.as_object_mut().ok_or(422u16)?;
            fields.remove("client_metadata");
            fields.remove("prompt_cache_key");
            let home = self.home()?;
            for item in body["input"].as_array_mut().ok_or(422u16)? {
                for part in item["content"].as_array_mut().ok_or(422u16)? {
                    let text = part["text"].as_str().ok_or(422u16)?;
                    part["text"] = text.replace(&home, "[WORKSPACE]").into();
                }
            }
            let data = self.dispatch(&body)?;
            return responses_sse::restore(&vault, &data).map_err(|_| 502);
        }
        let inspect = if self.mode == Mode::Text {
            chat::protect
        } else {
            chat::protect_grep
        };
        let (mut body, vault) = inspect(&self.engine, &input).map_err(|_| 422u16)?;
        let count = body["messages"].as_array().ok_or(422u16)?.len();
        let tool_call = match (self.mode, count) {
            (Mode::Text, _) | (_, 3) => false,
            (Mode::AwaitCall, 2) => true,
            (Mode::AwaitResult, 4) => false,
            _ => return Err(409),
        };
        // One invocation per fixture process. Consume the phase before I/O
        // so a failed exchange cannot be replayed as a new authorization.
        if self.mode != Mode::Text && count != 3 {
            self.mode = Mode::Closed;
        }
        // The auxiliary title is not the final display. Validate its stream
        // with an empty vault so it can never recover user values.
        let vault = if count == 3 {
            crate::vault::Vault::new()
        } else {
            vault
        };
        // OpenCode embeds the absolute temporary workspace in system text
        // and grep results. The lab provider only needs a relative file name.
        if self.mode != Mode::Text || self.private.is_some() {
            let home = self.home()?;
            for message in body["messages"].as_array_mut().ok_or(422u16)? {
                let text = message["content"].as_str().ok_or(422u16)?;
                message["content"] = text.replace(&home, "[WORKSPACE]").into();
            }
        }
        let data = self.dispatch(&body)?;
        if tool_call {
            let frame = sse::grep_call(&data).map_err(|_| 502u16)?;
            self.mode = Mode::AwaitResult;
            Ok(frame)
        } else {
            sse::restore(&vault, &data).map_err(|_| 502)
        }
    }
}

#[cfg(all(test, unix))]
#[path = "../../../tests/unit/client/auth.rs"]
mod auth_tests;
