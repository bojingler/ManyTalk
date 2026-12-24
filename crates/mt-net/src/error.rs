//! Failure representation of the primitives.
//!
//! A [`NetError`] is what the interpreter turns into a primitive failure (the `<primitive:>`
//! method falls through to its Smalltalk body, which signals `NetError` in the corpus). The
//! message never contains addresses, tokens or payload bytes (SECURITY.md).

use std::fmt;
use std::io;

/// Why a primitive failed.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum NetErrorKind {
    /// A listen on, or a connection to, an address other than loopback that the host did not grant
    /// was asked for (ADR-008; [`crate::address`]).
    RemoteBindingRefused,
    /// A connection that goes beyond loopback was read, written or shut down before it was secured
    /// (ADR-008; the branch TESSERA's decision T70); it is closed.
    NotSecured,
    /// The handle is unknown, already closed, or of the wrong kind for the operation.
    InvalidHandle,
    /// An argument was out of range (for instance a byte count above the per-call limit).
    InvalidArgument,
    /// A bounded wait expired where the operation does not have a "timed out" result.
    TimedOut,
    /// The peer closed the connection before the operation could complete.
    ConnectionClosed,
    /// The connection's secure carrier failed (ADR-T01 F row H8, on the branch TESSERA): its
    /// handshake, a record that is not the peer's, or an alert of the peer.
    Carrier,
    /// The pool refused the submission because its pending queue is full (§27.1: bounded).
    QueueFull,
    /// The pool is shutting down; the operation was not or not completely executed.
    PoolShutDown,
    /// The platform offers no implementation (for instance no entropy source).
    Unsupported,
    /// The pool answered an outcome of the wrong kind: a bug in this crate.
    Internal,
    /// Any other operating-system error, by its `std::io` kind.
    Io(io::ErrorKind),
}

/// A failed primitive: its kind and a short, data-free description.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NetError {
    /// The classification.
    pub kind: NetErrorKind,
    /// A description suitable for an exception's `messageText`.
    pub message: String,
}

impl NetError {
    /// Creates an error.
    pub fn new(kind: NetErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// The error for an unknown or wrong-kind handle.
    pub fn invalid_handle(handle: u32) -> Self {
        Self::new(
            NetErrorKind::InvalidHandle,
            format!("handle {handle} is not open or not of the required kind"),
        )
    }
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.message)
    }
}

impl std::error::Error for NetError {}

impl From<io::Error> for NetError {
    fn from(error: io::Error) -> Self {
        let kind = match error.kind() {
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => NetErrorKind::TimedOut,
            io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionAborted
            | io::ErrorKind::BrokenPipe
            | io::ErrorKind::NotConnected
            | io::ErrorKind::UnexpectedEof => NetErrorKind::ConnectionClosed,
            io::ErrorKind::Unsupported => NetErrorKind::Unsupported,
            other => NetErrorKind::Io(other),
        };
        // `io::Error`'s own message is a fixed operating-system phrase (no addresses or data).
        Self::new(kind, error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn io_errors_are_classified() {
        let timeout: NetError = io::Error::new(io::ErrorKind::TimedOut, "t").into();
        assert_eq!(timeout.kind, NetErrorKind::TimedOut);
        let reset: NetError = io::Error::new(io::ErrorKind::ConnectionReset, "r").into();
        assert_eq!(reset.kind, NetErrorKind::ConnectionClosed);
        let other: NetError = io::Error::new(io::ErrorKind::PermissionDenied, "p").into();
        assert_eq!(
            other.kind,
            NetErrorKind::Io(io::ErrorKind::PermissionDenied)
        );
        assert_eq!(
            NetError::invalid_handle(7).to_string(),
            "InvalidHandle: handle 7 is not open or not of the required kind"
        );
    }
}
