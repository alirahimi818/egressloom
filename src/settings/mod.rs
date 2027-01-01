//! Synthetic route preferences, not a way to supply credentials or external URLs.
mod location;

use crate::{decode, Denial};
use serde_json::Value;
use std::{collections::BTreeMap, fs::File, io::Read, path::Path, time::Duration};

const CATALOG: &str = include_str!("../../packs/clients/catalog.js");

fn catalog() -> Result<Value, Denial> {
    // Shared with the file:// panel. Parse only the JSON literal, never run JS.
    let json = CATALOG
        .trim()
        .strip_prefix("window.EGRESSLOOM_CATALOG = ")
        .and_then(|s| s.strip_suffix(';'))
        .ok_or(Denial::Configuration)?;
    decode::parse(json).map_err(|_| Denial::Configuration)
}

pub struct Routes(BTreeMap<String, Duration>);

impl Routes {
    /// Only explicit synthetic demos may use built-in defaults.
    pub fn demo_defaults() -> Result<Self, Denial> {
        let catalog = catalog()?;
        let specs = catalog.as_object().ok_or(Denial::Configuration)?;
        Ok(Self(
            specs
                .iter()
                .filter(|(_, s)| s["available"] == true)
                .map(|(name, _)| (name.clone(), Duration::from_secs(30)))
                .collect(),
        ))
    }

    pub fn load(path: &Path) -> Result<Self, Denial> {
        let mut options = File::options();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
        }
        if !path.symlink_metadata().is_ok_and(|meta| meta.is_file()) {
            return Err(Denial::Configuration);
        }
        let file = options.open(path).map_err(|_| Denial::Configuration)?;
        if !file.metadata().is_ok_and(|meta| meta.is_file()) {
            return Err(Denial::Configuration);
        }
        let mut input = String::new();
        file.take(decode::MAX_BYTES as u64 + 1)
            .read_to_string(&mut input)
            .map_err(|_| Denial::Configuration)?;
        Self::parse(&input)
    }

    pub fn parse(input: &str) -> Result<Self, Denial> {
        let invalid = Denial::Configuration;
        let config = decode::parse(input).map_err(|_| Denial::Configuration)?;
        if config["schema"] != 1 || config.as_object().map(|o| o.len()) != Some(2) {
            return Err(invalid);
        }
        let entries = config["routes"]
            .as_object()
            .filter(|o| !o.is_empty())
            .ok_or(Denial::Configuration)?;
        let known = catalog()?;
        let mut active = BTreeMap::new();
        for (client, route) in entries {
            let spec = known.get(client).ok_or(Denial::Configuration)?;
            let enabled = route["enabled"].as_bool().ok_or(Denial::Configuration)?;
            let timeout = route["timeout_seconds"]
                .as_u64()
                .filter(|t| (5..=45).contains(t))
                .ok_or(Denial::Configuration)?;
            if route.as_object().map(|o| o.len()) != Some(4)
                || route["provider"] != spec["provider"]
                || route["model"] != spec["model"]
                || (enabled && spec["available"] != true)
            {
                return Err(invalid);
            }
            if enabled {
                active.insert(client.clone(), Duration::from_secs(timeout));
            }
        }
        Ok(Self(active))
    }

    pub fn resolve(&self, client: &str) -> Result<Duration, Denial> {
        self.0.get(client).copied().ok_or(Denial::Policy)
    }

    pub fn enabled(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }
}
