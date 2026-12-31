use crate::{offline::Engine, vault::Vault, Denial, ReleasedDocument};
use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Scope {
    pub tenant: u64,
    pub principal: u64,
    pub destination: u64,
}

/// Internal only. Never serialize into model input or logs.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Handle([u8; 16]);

struct Entry {
    scope: Scope,
    expires: Instant,
    vault: Vault,
}

pub struct Sessions {
    engine: Engine,
    capacity: usize,
    ttl: Duration,
    entries: Mutex<HashMap<Handle, Entry>>,
}

impl Sessions {
    pub fn new(engine: Engine, capacity: usize, ttl: Duration) -> Result<Self, Denial> {
        if capacity == 0 || ttl.is_zero() || Instant::now().checked_add(ttl).is_none() {
            return Err(Denial::Configuration);
        }
        Ok(Self {
            engine,
            capacity,
            ttl,
            entries: Mutex::new(HashMap::new()),
        })
    }

    fn live(&self) -> Result<MutexGuard<'_, HashMap<Handle, Entry>>, Denial> {
        let mut entries = self.entries.lock().map_err(|_| Denial::Policy)?;
        let now = Instant::now();
        entries.retain(|_, entry| entry.expires > now);
        Ok(entries)
    }

    /// Call periodically during idle periods to discard expired mappings.
    pub fn sweep(&self) -> Result<(), Denial> {
        drop(self.live()?);
        Ok(())
    }

    /// No document leaves this boundary unless its vault was registered.
    pub fn begin(&self, scope: Scope, input: &str) -> Result<(Handle, ReleasedDocument), Denial> {
        let (document, vault) = self.engine.process(input)?;
        let mut handle = Handle([0; 16]);
        getrandom::fill(&mut handle.0).map_err(|_| Denial::Unsupported)?;
        let mut entries = self.live()?;
        if entries.len() >= self.capacity || entries.contains_key(&handle) {
            return Err(Denial::Limit);
        }
        let expires = Instant::now().checked_add(self.ttl).ok_or(Denial::Limit)?;
        entries.insert(
            handle,
            Entry {
                scope,
                expires,
                vault,
            },
        );
        Ok((handle, document))
    }

    // Cancellation and completion compete for a single claim. Mismatched
    // callers cannot consume an entry or distinguish it from an expired one.
    fn claim(&self, scope: Scope, handle: Handle) -> Result<Vault, Denial> {
        let mut entries = self.live()?;
        if entries.get(&handle).map(|entry| entry.scope) != Some(scope) {
            return Err(Denial::Policy);
        }
        entries
            .remove(&handle)
            .map(|entry| entry.vault)
            .ok_or(Denial::Policy)
    }

    pub fn cancel(&self, scope: Scope, handle: Handle) -> Result<(), Denial> {
        self.claim(scope, handle).map(drop)
    }

    /// Only for a validated complete, non-executable display, never tool data.
    /// Even a malformed reply consumes the claim. No partial output on error.
    pub fn finish_display(
        &self,
        scope: Scope,
        handle: Handle,
        reply: &[u8],
    ) -> Result<String, Denial> {
        let vault = self.claim(scope, handle)?;
        let mut display = vault.display();
        let mut text = Zeroizing::new(display.push(reply)?);
        text.push_str(&display.finish()?);
        Ok(std::mem::take(&mut *text))
    }
}
