//! Version probes for explicitly selected, trusted PATH installations.
//! A version match is not proof of executable provenance or route coverage.
use std::{
    env,
    ffi::{OsStr, OsString},
    fs::{self, File},
    io::{Read, Seek},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const FAILED: &str = "probe-failed";
const VERSION_LIMIT: u64 = 128;

pub(super) struct Profile(pub(super) PathBuf);

impl Profile {
    pub(super) fn new() -> Result<Self, &'static str> {
        let nonce = getrandom::u64().map_err(|_| FAILED)?;
        let dir = env::temp_dir().join(format!("egressloom-probe-{nonce:016x}"));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&dir).map_err(|_| FAILED)?;
        Ok(Self(dir))
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn executable(path: &Path) -> bool {
    let Ok(meta) = path.metadata() else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o111 == 0 {
            return false;
        }
    }
    true
}

fn locate(name: &str, path: &OsStr) -> Result<(PathBuf, OsString), &'static str> {
    // Drop relative entries for both the target and its shebang interpreter.
    let dirs: Vec<_> = env::split_paths(path)
        .filter(|dir| dir.is_absolute())
        .collect();
    let filename = format!("{name}{}", env::consts::EXE_SUFFIX);
    let program = dirs
        .iter()
        .map(|dir| dir.join(&filename))
        .find(|path| executable(path))
        .ok_or("not-found")?;
    Ok((program, env::join_paths(dirs).map_err(|_| FAILED)?))
}

fn probe(mut cmd: Command, path: &OsStr, timeout: Duration) -> Result<String, &'static str> {
    let profile = Profile::new()?;
    let home = &profile.0;
    cmd.current_dir(home)
        .env_clear()
        .env("PATH", path)
        .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
        .env("DISABLE_AUTOUPDATER", "1")
        .env("OPENCODE_DISABLE_AUTOUPDATE", "true")
        .env("OPENCODE_DISABLE_MODELS_FETCH", "true");
    for key in [
        "HOME",
        "USERPROFILE",
        "CODEX_HOME",
        "CLAUDE_CONFIG_DIR",
        "APPDATA",
        "LOCALAPPDATA",
        "TMPDIR",
        "TMP",
        "TEMP",
    ] {
        cmd.env(key, home);
    }
    #[cfg(windows)]
    if let Some(root) = env::var_os("SystemRoot") {
        cmd.env("SystemRoot", root);
    }

    // A regular file avoids blocking on a full pipe or waiting for EOF from
    // inherited handles. Only read the bounded version line, never stderr.
    let mut output = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(home.join("version"))
        .map_err(|_| FAILED)?;
    let stdout = output.try_clone().map_err(|_| FAILED)?;
    let mut child = super::process::spawn(
        cmd.stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(stdout),
    )
    .map_err(|_| FAILED)?;
    let deadline = Instant::now() + timeout;
    let failure = loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break None,
            Ok(Some(_)) => return Err(FAILED),
            Err(_) => break Some(FAILED),
            Ok(None) => {}
        }
        if Instant::now() >= deadline {
            break Some("timeout");
        }
        if !matches!(output.metadata(), Ok(meta) if meta.len() <= VERSION_LIMIT) {
            break Some(FAILED);
        }
        thread::sleep(Duration::from_millis(10));
    };
    if let Some(error) = failure {
        super::process::terminate(&mut child);
        return Err(error);
    }
    output.rewind().map_err(|_| FAILED)?;
    let mut line = String::new();
    output
        .take(VERSION_LIMIT + 1)
        .read_to_string(&mut line)
        .map_err(|_| FAILED)?;
    if line.len() as u64 > VERSION_LIMIT {
        return Err(FAILED);
    }
    Ok(line)
}

fn supported(name: &str, output: &str) -> Result<String, &'static str> {
    let line = output
        .strip_suffix("\r\n")
        .or_else(|| output.strip_suffix('\n'))
        .unwrap_or(output);
    match (name, line) {
        ("claude", "2.1.190 (Claude Code)") => Ok("2.1.190".into()),
        ("codex", "codex-cli 0.180.0") => Ok("0.180.0".into()),
        ("opencode", "1.19.6") => Ok("1.19.6".into()),
        _ => Err("unsupported-version"),
    }
}

pub fn discover(name: &str) -> Result<String, &'static str> {
    verified(name).map(|(_, version)| version)
}

pub(super) fn verified(name: &str) -> Result<(Command, String), &'static str> {
    if !matches!(name, "codex" | "opencode" | "claude") {
        return Err("unsupported-client");
    }
    let path = env::var_os("PATH").ok_or("not-found")?;
    let (program, path) = locate(name, &path)?;
    let mut command = Command::new(&program);
    command.arg("--version");
    let output = probe(command, &path, Duration::from_secs(5))?;
    let version = supported(name, &output)?;
    let mut launch = Command::new(program);
    launch.env_clear().env("PATH", path);
    Ok((launch, version))
}

#[cfg(test)]
#[path = "../../tests/unit/launcher/discovery.rs"]
mod tests;
