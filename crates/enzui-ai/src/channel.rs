//! Trusted channels to the broker.
use crate::error::{Error, Result};
use std::os::fd::{FromRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, Ordering};

static TAKEN: AtomicBool = AtomicBool::new(false);

/// Takes the launcher-issued channel named by `ENZIMOS_AI_CHANNEL_FD`, at
/// most once per process.
#[allow(
    unsafe_code,
    reason = "adopting an inherited descriptor needs from_raw_fd"
)]
pub(crate) fn take_launcher_channel() -> Result<Option<tokio::net::UnixStream>> {
    let Some(raw) = std::env::var(crate::client::CHANNEL_FD_ENV)
        .ok()
        .and_then(|v| v.parse::<i32>().ok())
        .filter(|fd| *fd > 2)
    else {
        return Ok(None);
    };
    if TAKEN.swap(true, Ordering::SeqCst) {
        return Ok(None);
    }
    // SAFETY: only inspects flags; fails with EBADF for a closed number.
    if rustix::io::fcntl_getfd(unsafe { std::os::fd::BorrowedFd::borrow_raw(raw) }).is_err() {
        return Ok(None);
    }
    // SAFETY: the launcher passed this descriptor for this process to own;
    // TAKEN guarantees it is adopted at most once.
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };
    rustix::io::fcntl_setfd(&fd, rustix::io::FdFlags::CLOEXEC)?;
    let stat = rustix::fs::fstat(&fd)?;
    if rustix::fs::FileType::from_raw_mode(stat.st_mode) != rustix::fs::FileType::Socket {
        return Err(Error::Denied);
    }
    let stream = std::os::unix::net::UnixStream::from(fd);
    stream.set_nonblocking(true)?;
    Ok(Some(tokio::net::UnixStream::from_std(stream)?))
}

/// Connects to the broker's verified trusted socket.
pub(crate) async fn connect_verified() -> Result<tokio::net::UnixStream> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").ok_or(Error::Unavailable)?;
    let path = std::path::Path::new(&runtime).join("enzimos-ai/trusted.sock");
    tokio::net::UnixStream::connect(path)
        .await
        .map_err(|_| Error::Unavailable)
}
