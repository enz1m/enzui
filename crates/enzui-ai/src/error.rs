//! Typed errors of `org.enzimos.AI1`.
use crate::values::Results;
use std::time::Duration;

/// A failed or refused AI request.
///
/// Matches the `org.enzimos.AI1.Error.*` names one to one. Names added by a
/// later service version arrive as [`Error::Unknown`]; treat them like
/// [`Error::Internal`].
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// No model is installed for the capability.
    NotInstalled {
        /// A signed catalog offer can be installed from Settings.
        installable: bool,
        /// Download size of that offer, when known.
        download_bytes: Option<u64>,
    },
    /// Local AI or this service is turned off.
    Disabled,
    /// The user declined, a grant was revoked, or the caller could not be
    /// identified.
    Denied,
    /// An option, value, format or language is not supported.
    Unsupported(String),
    /// The input descriptor or its content is invalid.
    InvalidInput(String),
    /// The input or result exceeds a limit.
    TooLarge(String),
    /// Quota, queue or memory headroom is exhausted; retry later.
    Busy {
        /// The service's estimate of when a retry may succeed.
        retry_after: Duration,
    },
    /// The request was cancelled.
    Cancelled,
    /// The worker failed or another internal error occurred.
    Internal {
        /// `worker-crashed`, `worker-out-of-memory`, `timeout`,
        /// `model-changed` or `internal`.
        reason: String,
        /// A short, non-localized diagnostic.
        message: String,
    },
    /// An error name this client version does not know.
    Unknown {
        /// The error name without the `org.enzimos.AI1.Error.` prefix.
        name: String,
        /// The diagnostic message.
        message: String,
    },
    /// The AI service is not running or not reachable from this process
    /// (a Flatpak without `--talk-name=org.enzimos.AI1`).
    Unavailable,
    /// The service replied with something this client cannot read.
    Protocol(String),
    /// A D-Bus transport error.
    Bus(zbus::Error),
    /// A local I/O error (creating or reading descriptors).
    Io(std::io::Error),
}

/// The D-Bus error name prefix.
pub const ERROR_PREFIX: &str = "org.enzimos.AI1.Error.";

impl Error {
    /// Builds an error from a name (with or without the prefix), a message
    /// and the response's extra results.
    pub fn from_parts(name: &str, message: &str, results: &Results) -> Self {
        let name = name.strip_prefix(ERROR_PREFIX).unwrap_or(name);
        let message = message.to_owned();
        match name {
            "NotInstalled" => Self::NotInstalled {
                installable: results.bool("installable").unwrap_or(false),
                download_bytes: results.u64("download_bytes"),
            },
            "Disabled" => Self::Disabled,
            "Denied" => Self::Denied,
            "Unsupported" => Self::Unsupported(message),
            "InvalidInput" => Self::InvalidInput(message),
            "TooLarge" => Self::TooLarge(message),
            "Busy" => Self::Busy {
                retry_after: Duration::from_millis(
                    results
                        .u64("retry_after_ms")
                        .or_else(|| retry_from_message(&message))
                        .unwrap_or(1000),
                ),
            },
            "Cancelled" => Self::Cancelled,
            "Internal" => Self::Internal {
                reason: results
                    .string("reason")
                    .unwrap_or_else(|| "internal".into()),
                message,
            },
            other => Self::Unknown {
                name: other.to_owned(),
                message,
            },
        }
    }

    /// The `org.enzimos.AI1.Error.*` short name, if this is a service error.
    pub fn name(&self) -> Option<&str> {
        Some(match self {
            Self::NotInstalled { .. } => "NotInstalled",
            Self::Disabled => "Disabled",
            Self::Denied => "Denied",
            Self::Unsupported(_) => "Unsupported",
            Self::InvalidInput(_) => "InvalidInput",
            Self::TooLarge(_) => "TooLarge",
            Self::Busy { .. } => "Busy",
            Self::Cancelled => "Cancelled",
            Self::Internal { .. } => "Internal",
            Self::Unknown { name, .. } => name,
            _ => return None,
        })
    }
}

fn retry_from_message(message: &str) -> Option<u64> {
    message.strip_prefix("retry_after_ms=")?.parse().ok()
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotInstalled { .. } => f.write_str("no model is installed for this capability"),
            Self::Disabled => f.write_str("local AI is turned off"),
            Self::Denied => f.write_str("access to local AI was denied"),
            Self::Unsupported(m) => write!(f, "unsupported request: {m}"),
            Self::InvalidInput(m) => write!(f, "invalid input: {m}"),
            Self::TooLarge(m) => write!(f, "input too large: {m}"),
            Self::Busy { retry_after } => {
                write!(
                    f,
                    "local AI is busy; retry in {} ms",
                    retry_after.as_millis()
                )
            }
            Self::Cancelled => f.write_str("request cancelled"),
            Self::Internal { reason, message } => write!(f, "internal error ({reason}): {message}"),
            Self::Unknown { name, message } => write!(f, "{name}: {message}"),
            Self::Unavailable => f.write_str("the local AI service is not available"),
            Self::Protocol(m) => write!(f, "unexpected reply from the AI service: {m}"),
            Self::Bus(e) => write!(f, "D-Bus: {e}"),
            Self::Io(e) => write!(f, "I/O: {e}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Bus(e) => Some(e),
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<rustix::io::Errno> for Error {
    fn from(e: rustix::io::Errno) -> Self {
        Self::Io(e.into())
    }
}

impl From<zbus::Error> for Error {
    fn from(e: zbus::Error) -> Self {
        if let zbus::Error::MethodError(name, message, _) = &e {
            let name = name.as_str();
            if let Some(short) = name.strip_prefix(ERROR_PREFIX) {
                return Self::from_parts(
                    short,
                    message.as_deref().unwrap_or(""),
                    &Results::default(),
                );
            }
            if matches!(
                name,
                "org.freedesktop.DBus.Error.ServiceUnknown"
                    | "org.freedesktop.DBus.Error.NameHasNoOwner"
                    | "org.freedesktop.DBus.Error.AccessDenied"
            ) {
                return Self::Unavailable;
            }
        }
        Self::Bus(e)
    }
}

impl From<zbus::fdo::Error> for Error {
    fn from(e: zbus::fdo::Error) -> Self {
        Self::from(zbus::Error::from(e))
    }
}

/// `Result` with [`Error`].
pub type Result<T> = std::result::Result<T, Error>;
