//! An instance without a window gives way to a launch on a private screen.
//!
//! The running instance owns the application's saved state, so a second one must
//! never start beside it. Its own window would open on the desktop, not on the
//! screen the launch came from. After [`windowless`], such a launch is
//! refused and [`asked`] completes; the application then finishes its work and
//! exits, and the launch claims the name. The launch asks again until it gives
//! up, and [`wanted`] turns false soon after.
//!
//! Any process that may call the application can ask. It gains only an early
//! idle exit.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::Notify;

/// Set in the environment of a launch on a screen other than the desktop's.
pub const PRIVATE_SCREEN: &str = "ENZUI_PRIVATE_SCREEN";

pub(super) const PLATFORM_KEY: &str = "enzui-private-screen";

/// How long the launch goes on asking a busy instance.
pub(super) const TIMEOUT: Duration = Duration::from_secs(5);
pub(super) const RETRY: Duration = Duration::from_millis(100);
/// A request older than this belongs to a launch that gave up.
pub(super) const LAPSE: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Windowed,
    Windowless,
    Asked(Instant),
}

static STATE: Mutex<State> = Mutex::new(State::Windowed);
static CHANGED: Notify = Notify::const_new();

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether this launch belongs on a screen other than the desktop's.
#[must_use]
pub fn private_screen() -> bool {
    std::env::var_os(PRIVATE_SCREEN).is_some()
}

/// This process has no window: a launch on a private screen may take over.
pub fn windowless() {
    *state() = State::Windowless;
}

/// This process shows a window, which takes every launch. A process that exits
/// must not call this: it would accept a launch and lose it.
pub fn windowed() {
    *state() = State::Windowed;
}

/// Waits for a launch on a private screen that needs this process to exit.
pub async fn asked() {
    while !wanted() {
        CHANGED.notified().await;
    }
}

/// Whether a launch on a private screen still waits for this process to exit.
#[must_use]
pub fn wanted() -> bool {
    matches!(*state(), State::Asked(at) if at.elapsed() < LAPSE)
}

pub(super) fn ask() -> bool {
    let mut state = state();
    if *state == State::Windowed {
        return false;
    }
    *state = State::Asked(Instant::now());
    drop(state);
    CHANGED.notify_one();
    true
}
