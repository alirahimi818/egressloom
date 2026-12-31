use super::{lifecycle::Lifecycle, transport::Transport};
use egressloom::{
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
pub(super) enum Mode {
    Text,
    Codex,
    AwaitCall,
    AwaitResult,
    Closed,
}

impl Mode {
    fn path(self) -> &'static str {
        match self {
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

pub(super) struct Bridge {
    mode: Mode,
    engine: Engine,
    upstream: Transport,
}

impl Bridge {
    pub(super) fn new(port: u16, ca: Option<&str>, mode: Mode, session: Lifecycle) -> Self {
        Self {
            mode,
            engine: Engine::new(DEFAULT_POLICY).expect("built-in fixture policy"),
            upstream: Transport::new(
                session,
                port,
                ca,
                mode.path(),
                (mode != Mode::Codex).then_some(AUTH),
            ),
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
        if self.mode == Mode::Codex {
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
        if self.mode == Mode::Codex {
            let (mut body, vault) = responses::protect(&self.engine, &input).map_err(|_| 422u16)?;
            // This synthetic provider needs neither cache identity nor client telemetry.
            let fields = body.as_object_mut().ok_or(422u16)?;
            fields.remove("client_metadata");
            fields.remove("prompt_cache_key");
            let home = workspace()?;
            for item in body["input"].as_array_mut().ok_or(422u16)? {
                for part in item["content"].as_array_mut().ok_or(422u16)? {
                    let text = part["text"].as_str().ok_or(422u16)?;
                    part["text"] = text.replace(&home, "[WORKSPACE]").into();
                }
            }
            let data = self.upstream.send(&body)?;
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
            egressloom::vault::Vault::new()
        } else {
            vault
        };
        // OpenCode embeds the absolute temporary workspace in system text
        // and grep results. The lab provider only needs a relative file name.
        if self.mode != Mode::Text {
            let home = workspace()?;
            for message in body["messages"].as_array_mut().ok_or(422u16)? {
                let text = message["content"].as_str().ok_or(422u16)?;
                message["content"] = text.replace(&home, "[WORKSPACE]").into();
            }
        }
        let data = self.upstream.send(&body)?;
        if tool_call {
            let frame = sse::grep_call(&data).map_err(|_| 502u16)?;
            self.mode = Mode::AwaitResult;
            Ok(frame)
        } else {
            sse::restore(&vault, &data).map_err(|_| 502)
        }
    }
}
