//! External entropy (§30.4).
//!
//! "External entropy is an external-effect interface" distinct from any process-local
//! pseudorandom generator. On Unix the source is `/dev/urandom`, on Windows `ProcessPrng` through
//! the platform crate's safe wrapper (`mt_platform::fill_random`; ADR-024 B.1, the owner's
//! decision D52); on other platforms the functions fail with [`NetErrorKind::Unsupported`] rather
//! than degrading to a weak source, because the session token that guards the web tools (ADR-008,
//! SECURITY.md) is made of it.

use crate::error::{NetError, NetErrorKind};

/// Largest number of bytes a single `entropyBytes` call may request.
pub const MAX_ENTROPY_BYTES: usize = 65_536;

/// Bytes of entropy in a session token (128 bits).
pub const SESSION_TOKEN_BYTES: usize = 16;

/// Fills `buffer` with operating-system entropy.
#[cfg(unix)]
pub fn fill(buffer: &mut [u8]) -> Result<(), NetError> {
    use std::io::Read;
    let mut source = std::fs::File::open("/dev/urandom")?;
    source.read_exact(buffer)?;
    Ok(())
}

/// Fills `buffer` with operating-system entropy: `ProcessPrng`, which Windows documents as never
/// failing; should it fail, the error is returned, never a weaker source (ADR-024 B.1).
#[cfg(windows)]
pub fn fill(buffer: &mut [u8]) -> Result<(), NetError> {
    mt_platform::fill_random(buffer)?;
    Ok(())
}

/// Fills `buffer` with operating-system entropy.
#[cfg(not(any(unix, windows)))]
pub fn fill(buffer: &mut [u8]) -> Result<(), NetError> {
    let _ = buffer;
    Err(NetError::new(
        NetErrorKind::Unsupported,
        "no entropy source is implemented for this platform",
    ))
}

/// `count` bytes of entropy; `count` must not exceed [`MAX_ENTROPY_BYTES`].
pub fn bytes(count: usize) -> Result<Vec<u8>, NetError> {
    if count > MAX_ENTROPY_BYTES {
        return Err(NetError::new(
            NetErrorKind::InvalidArgument,
            format!("at most {MAX_ENTROPY_BYTES} bytes of entropy per call"),
        ));
    }
    let mut buffer = vec![0u8; count];
    fill(&mut buffer)?;
    Ok(buffer)
}

/// `byte_count` bytes of entropy as lowercase hexadecimal (`2 * byte_count` characters).
pub fn hex_token(byte_count: usize) -> Result<String, NetError> {
    Ok(hex(&bytes(byte_count)?))
}

/// A fresh per-launch session token: [`SESSION_TOKEN_BYTES`] bytes as lowercase hexadecimal.
///
/// The corpus generates its own token through the `entropyBytes` primitive; this helper is
/// for the Rust-side CLI and tests. Callers must not log it (SECURITY.md).
pub fn session_token() -> Result<String, NetError> {
    hex_token(SESSION_TOKEN_BYTES)
}

/// Lowercase hexadecimal rendering of `bytes`.
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(DIGITS[usize::from(byte >> 4)] as char);
        text.push(DIGITS[usize::from(byte & 0x0f)] as char);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_renders_every_nibble() {
        assert_eq!(hex(&[0x00, 0x0f, 0xf0, 0xff, 0xa5]), "000ff0ffa5");
        assert_eq!(hex(&[]), "");
    }

    #[test]
    fn oversized_requests_are_refused() {
        let error = bytes(MAX_ENTROPY_BYTES + 1).unwrap_err();
        assert_eq!(error.kind, NetErrorKind::InvalidArgument);
    }
}
