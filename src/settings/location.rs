//! User preferences are independent of the installation and working directories.
use super::{Denial, Routes};
use std::{env, fs, io::ErrorKind, path::PathBuf};

fn user_file() -> Result<Option<PathBuf>, Denial> {
    #[cfg(target_os = "macos")]
    let location = env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("Library/Application Support/EgressLoom/routes.json"));
    #[cfg(windows)]
    let location =
        env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("EgressLoom/routes.json"));
    #[cfg(not(any(windows, target_os = "macos")))]
    let location = env::var_os("XDG_CONFIG_HOME")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .map(|dir| dir.join("egressloom/routes.json"));

    if location.as_ref().is_some_and(|path| !path.is_absolute()) {
        return Err(Denial::Configuration);
    }
    Ok(location)
}

impl Routes {
    /// Explicit overrides are mandatory. Never fall back after a failed read.
    pub fn current() -> Result<(Self, &'static str), Denial> {
        if let Some(path) = env::var_os("EGRESSLOOM_SETTINGS") {
            return Ok((Self::load(path.as_ref())?, "override"));
        }
        if let Some(path) = user_file()? {
            match fs::symlink_metadata(&path) {
                Ok(_) => return Ok((Self::load(&path)?, "user")),
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(_) => return Err(Denial::Configuration),
            }
        }
        Ok((Self::demo_defaults()?, "defaults"))
    }
}
