//! The keep-alive share that holds a borrowed foreign display open.
//!
//! [`WaylandClipboard::adopt_foreign_display`] borrows a `wl_display` the
//! toolkit owns, and dispatches on it from a worker thread that teardown is
//! allowed to detach rather than wait for. A lease is the toolkit handle whose
//! liveness keeps that display connected, held as a share so the display is
//! released only once every thread that dispatches on it has finished.
//!
//! # Hazards
//!
//! * A lease keeps the display open; it never closes one. Dropping the last
//!   share only lets the toolkit's own teardown proceed.
//! * A worker that never exits keeps its share forever, which trades a held
//!   connection for the undefined behaviour of using a closed display.
//!
//! [`WaylandClipboard::adopt_foreign_display`]: crate::WaylandClipboard::adopt_foreign_display

use std::any::Any;
use std::sync::Arc;

/// A share of the handle that keeps an adopted foreign display alive.
///
/// Cloning takes another share; the display's owner is released when the last
/// share is dropped. The payload type is erased because this crate must not
/// know which windowing library the display came from.
#[derive(Clone)]
pub struct DisplayLease {
    holder: Arc<dyn Any + Send + Sync>,
}

impl DisplayLease {
    /// Takes a lease on the display `holder` keeps alive.
    ///
    /// `holder` is never read, borrowed or downcast: a lease is a lifetime
    /// token, not a type-erased value store. No display identity is verified:
    /// the caller must supply the owner of the display being adopted.
    pub fn new<H>(holder: H) -> Self
    where
        H: Send + Sync + 'static,
    {
        Self {
            holder: Arc::new(holder),
        }
    }

    fn shares(&self) -> usize {
        Arc::strong_count(&self.holder)
    }
}

impl std::fmt::Debug for DisplayLease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DisplayLease")
            .field("shares", &self.shares())
            .finish_non_exhaustive()
    }
}
