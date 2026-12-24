//! The code of an enrollment or rotation request, and the secret under it: HMAC and HKDF over
//! SHA-384 (TESSERA §6.5.3; edition 16's R9.5, R9.6; FIPS 198-1, RFC 5869).
//!
//! ```text
//! PRK    = HKDF-Extract("TESSERA-TS1:enroll-secret", master)
//! secret = HKDF-Expand(PRK, info, 48)        info = TCE(ESEC), made by the image
//! mac    = HMAC-SHA-384(secret, bytes)       48 bytes, never truncated
//! ```

use hmac::{KeyInit as _, Mac as _};
use sha2::Sha384;
use zeroize::Zeroizing;

use crate::TrustError;

/// The length of a master secret, of a derived one and of a code, in bytes.
pub const SECRET_BYTES: usize = 48;

/// The longest `info` of a derivation, in bytes: a bound of the primitives, above every `ESEC`.
pub const MAX_INFO_BYTES: usize = 4096;

/// The salt of an enrollment secret's derivation (R9.5).
const SALT: &[u8; 25] = b"TESSERA-TS1:enroll-secret";

type HmacSha384 = hmac::Hmac<Sha384>;

/// A secret of 48 bytes, zeroized when it is dropped.
pub(crate) type Secret = Zeroizing<[u8; SECRET_BYTES]>;

/// The secret `info` names under `master`.
pub(crate) fn derive(master: &Secret, info: &[u8]) -> Result<Secret, TrustError> {
    if info.is_empty() || info.len() > MAX_INFO_BYTES {
        return Err(TrustError::Argument(
            "the info of a derived secret is 1 to 4096 bytes",
        ));
    }
    let mut secret = Zeroizing::new([0; SECRET_BYTES]);
    hkdf::Hkdf::<Sha384>::new(Some(SALT), master.as_slice())
        .expand(info, secret.as_mut_slice())
        .expect("48 bytes are one block of SHA-384");
    Ok(secret)
}

fn keyed(secret: &Secret, bytes: &[u8]) -> HmacSha384 {
    let mut mac = HmacSha384::new_from_slice(secret.as_slice()).expect("any length is a key");
    mac.update(bytes);
    mac
}

/// The code of `bytes` under `secret`.
pub(crate) fn mac(secret: &Secret, bytes: &[u8]) -> [u8; SECRET_BYTES] {
    keyed(secret, bytes).finalize().into_bytes().into()
}

/// Whether `code` is the code of `bytes` under `secret`, in a time that does not depend on where
/// the two differ (R9.5, check 4). A code of another length is none.
pub(crate) fn matches(secret: &Secret, bytes: &[u8], code: &[u8]) -> bool {
    keyed(secret, bytes).verify_slice(code).is_ok()
}
