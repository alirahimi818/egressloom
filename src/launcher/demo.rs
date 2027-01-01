//! Closed, synthetic client profiles. Never accepts arbitrary prompts or endpoints.
use super::discovery::{verified, Profile};
use std::{
    fs,
    io::Read,
    os::{fd::OwnedFd, unix::net::UnixStream},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

pub struct Demo {
    home: Profile,
    command: Command,
    key: Zeroizing<String>,
    expected: &'static str,
}

impl Demo {
    pub fn prepare(client: &str, port: u16) -> Result<Self, &'static str> {
        if port == 0 {
            return Err("invalid-port");
        }
        let (mut command, _) = verified(client)?;
        let home = Profile::new()?;
        let mut bytes = Zeroizing::new([0u8; 32]);
        getrandom::fill(&mut *bytes).map_err(|_| "entropy")?;
        let key = Zeroizing::new(bytes.iter().map(|b| format!("{b:02x}")).collect::<String>());
        let url = format!("http://127.0.0.1:{port}/v1");
        command
            .current_dir(&home.0)
            .env("HOME", &home.0)
            .env("TMPDIR", &home.0)
            .env("HTTP_PROXY", "http://127.0.0.1:1")
            .env("HTTPS_PROXY", "http://127.0.0.1:1")
            .env("NO_PROXY", "localhost,127.0.0.1")
            .stdin(Stdio::null())
            .stderr(Stdio::null());
        let expected = match client {
            "claude" => super::claude::configure(&mut command, &home.0, port, &key),
            "codex" => {
                let config = format!(
                    r#"model_provider = "lab"
model = "gpt-5"
[model_providers.lab]
name = "lab"
base_url = "{url}"
env_key = "EGRESSLOOM_SESSION"
wire_api = "responses"
request_max_retries = 0
stream_max_retries = 0
"#
                );
                fs::write(home.0.join("config.toml"), config).map_err(|_| "profile")?;
                let prompt = "qa@example.invalid / B-AB 1234";
                command
                    .env("CODEX_HOME", &home.0)
                    .env("EGRESSLOOM_SESSION", key.as_str())
                    .args([
                        "exec",
                        "--ephemeral",
                        "--skip-git-repo-check",
                        "--sandbox",
                        "read-only",
                        prompt,
                    ]);
                prompt
            }
            "opencode" => {
                let config = serde_json::json!({
                    "provider":{"lab":{"npm":"@ai-sdk/openai-compatible","name":"Lab",
                        "options":{"baseURL":url,"apiKey":key.as_str()},
                        "models":{"sample":{"name":"Sample"}}}},
                    "permission":{"*":"deny"},"enabled_providers":["lab"]
                });
                command
                    .env("OPENCODE_CONFIG_CONTENT", config.to_string())
                    .env("OPENCODE_DISABLE_AUTOUPDATE", "true")
                    .env("OPENCODE_DISABLE_MODELS_FETCH", "true")
                    .args([
                        "run",
                        "--pure",
                        "-m",
                        "lab/sample",
                        "Check qa@example.invalid and B-AB 1234",
                    ]);
                "OK qa@example.invalid / B-AB 1234!"
            }
            _ => return Err("unsupported-client"),
        };
        Ok(Self {
            home,
            command,
            key,
            expected,
        })
    }

    pub fn workspace(&self) -> Result<String, &'static str> {
        self.home
            .0
            .canonicalize()
            .ok()
            .and_then(|p| p.into_os_string().into_string().ok())
            .ok_or("profile")
    }

    pub fn authorization(&self) -> Zeroizing<String> {
        Zeroizing::new(format!("Bearer {}", self.key.as_str()))
    }

    pub fn run(self, timeout: Duration) -> Result<(), &'static str> {
        self.run_until(timeout, || false)
    }

    pub(crate) fn run_until(
        mut self,
        timeout: Duration,
        cancelled: impl Fn() -> bool,
    ) -> Result<(), &'static str> {
        if cancelled() {
            return Err("cancelled");
        }
        if !(Duration::from_secs(5)..=Duration::from_secs(45)).contains(&timeout) {
            return Err("invalid-timeout");
        }
        // Only a short fixed reply is expected. A descendant retaining stdout
        // must not hold the launcher open after the direct child exits.
        let (reader, writer) = UnixStream::pair().map_err(|_| "display")?;
        reader.set_nonblocking(true).map_err(|_| "display")?;
        let mut child = self
            .command
            .stdout(OwnedFd::from(writer))
            .spawn()
            .map_err(|_| "launch")?;
        drop(self.command);
        let deadline = Instant::now() + timeout;
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break,
                Ok(Some(_)) => return Err("client-failed"),
                Ok(None) if !cancelled() && Instant::now() < deadline => {
                    thread::sleep(Duration::from_millis(20))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(if cancelled() { "cancelled" } else { "timeout" });
                }
            }
        }
        let mut output = String::new();
        reader
            .take(256)
            .read_to_string(&mut output)
            .map_err(|_| "display")?;
        if output.len() == 256 || output.trim() != self.expected {
            return Err("unexpected-display");
        }
        Ok(())
    }
}
