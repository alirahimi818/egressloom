//! A private pipe binds the fixture to its owner. No network shutdown endpoint.
use std::{
    io::{self, Read, Write},
    sync::{Arc, Mutex},
};

#[derive(Clone, Default)]
pub(super) struct Lifecycle(Arc<Mutex<bool>>);

impl Lifecycle {
    pub(super) fn watch_owner(&self) {
        let session = self.clone();
        std::thread::spawn(move || {
            // EOF, an explicit byte, and a broken pipe all revoke the session.
            let _ = io::stdin().read_exact(&mut [0]);
            *session.0.lock().unwrap() = true;
            let _ = writeln!(io::stdout(), "cancelled");
        });
    }

    #[cfg(unix)]
    // Only one caller can commit completion before owner revocation.
    pub(super) fn stop(&self) -> bool {
        !std::mem::replace(&mut *self.0.lock().unwrap(), true)
    }

    pub(super) fn cancelled(&self) -> bool {
        *self.0.lock().unwrap()
    }

    // Serialize the final display write with cancellation acknowledgement.
    pub(super) fn release(&self, send: impl FnOnce()) {
        let cancelled = self.0.lock().unwrap();
        if !*cancelled {
            send();
        }
    }
}
