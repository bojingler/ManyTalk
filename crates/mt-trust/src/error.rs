//! Why an operation of the trust suite failed: one enumeration, whose sentences name no key, no
//! secret and no path (SECURITY.md). A key's *name* is the image's own word and is named.

use std::fmt;
use std::io;

/// Why a key, a signature, a code or a channel was refused or failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrustError {
    /// An argument outside its bound or its exact length, named by the sentence.
    Argument(&'static str),
    /// A key of that name stands already: nothing is overwritten.
    Exists,
    /// No key of that name.
    Missing,
    /// The key of that name is of another kind than the operation needs.
    WrongKind,
    /// The file of that name is no whole key file: another magic, version or length, or a checksum
    /// that does not agree. It is never repaired.
    Damaged(String),
    /// The operating system gave no entropy.
    Entropy,
    /// The scheme found no signature, which FIPS 204's bounds make all but impossible.
    Signing,
    /// The TLS carrier refused the peer or lost the connection, in the library's words.
    Carrier(String),
    /// The system's error for an operation on a key file.
    Io(io::ErrorKind),
}

impl fmt::Display for TrustError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TrustError::Argument(what) => f.write_str(what),
            TrustError::Exists => f.write_str("a key of that name exists and is not overwritten"),
            TrustError::Missing => f.write_str("there is no key of that name"),
            TrustError::WrongKind => f.write_str("the key of that name is of another kind"),
            TrustError::Damaged(name) => {
                write!(
                    f,
                    "the file {name} is damaged or no key file, and is not used"
                )
            }
            TrustError::Entropy => f.write_str("the operating system gave no entropy"),
            TrustError::Signing => f.write_str("the signature scheme found no signature"),
            TrustError::Carrier(why) => write!(f, "the secure carrier failed: {why}"),
            TrustError::Io(kind) => write!(f, "a key file could not be used: {kind}"),
        }
    }
}

impl std::error::Error for TrustError {}

impl From<io::Error> for TrustError {
    fn from(error: io::Error) -> TrustError {
        TrustError::Io(error.kind())
    }
}
