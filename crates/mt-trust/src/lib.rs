//! TESSERA's trust suite `TS-1`: its signatures, its codes, the private keys, and the cryptography
//! of its TLS 1.3 carrier (TESSERA §6.5, Appendix A.1 and A.2, edition 17's R9; ADR-T01 F row H8;
//! on the branch TESSERA, slice tessera-hood-trust).
//!
//! # What is here and what is not
//!
//! What must not be in the image is here: the algorithms, the private keys and the secrets, and the
//! TLS carrier. What TESSERA defines above them — the records and their encodings, the openings and
//! their proofs, roles, floors, enrollment and rotation — is Smalltalk's (TM7's design §2.1), and
//! this crate knows none of it but the constants the algorithms take: the composite's label, the
//! salt of an enrollment secret and the label of the channel's binding.
//!
//! | Module | What | Standards |
//! |---|---|---|
//! | [`composite`] | the signatures of machines and issuers, `id-MLDSA65-Ed25519-SHA512` | RFC 10073 over FIPS 204 and RFC 8032 |
//! | [`root`] | the signatures of the trust root, SLH-DSA-SHA2-192s, pure | FIPS 205 |
//! | [`code`] | the code of an enrollment request and the derivation of its secret | FIPS 198-1, RFC 5869, over SHA-384 |
//! | [`keys`] | key pairs and secrets by name, in two directories of their user's alone | — |
//! | [`carrier`] | TLS 1.3 with one group, one suite and one signature scheme | RFC 9846, RFC 10024, FIPS 203, RFC 7748, SP 800-38D |
//!
//! # Invariants
//!
//! - **A key has a name, never a value.** No function outside [`composite`] and [`root`] takes a
//!   private key, none answers one, and no type that holds one has a `Debug` that shows it. What
//!   held one is zeroized when it is dropped.
//! - **One of everything.** No function takes an algorithm from its caller but [`Scheme`], which
//!   names the two of the suite; no option of the carrier weakens it (TESSERA §6.5.2: no fallback).
//! - **Contexts go through.** Every signature is made and checked with its context string, by the
//!   standards' pure signing with a context, and over the message itself, never over a digest the
//!   caller took (R9.1, R9.2).
//! - Entropy is the operating system's (`mt_net::entropy`); a failure of it fails the operation.
//! - No `unsafe`, no C code, nothing printed or logged; an error names no key, secret or path.
//!
//! The crates under these algorithms are third parties' (ADR-007's amendment); their authors say of
//! the post-quantum ones that no independent audit was made. The suite pairs each with a classical
//! half, save the trust root's (§6.5.6 "What the pairing gives").

#![forbid(unsafe_code)]

pub mod carrier;
pub mod code;
pub mod composite;
mod error;
pub mod keys;
#[cfg(test)]
mod known_answers;
pub mod root;

pub use error::TrustError;

/// The longest context string of a signature, in bytes: FIPS 204's, FIPS 205's and RFC 10073's.
pub const MAX_CONTEXT_BYTES: usize = 255;

/// The longest message signed, checked or coded, in bytes: a bound of the primitives, above every
/// record TESSERA signs (an entry is at most 1 MiB; Appendix A).
pub const MAX_MESSAGE_BYTES: usize = 1 << 20;

/// The two signature schemes of the suite.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scheme {
    /// ML-DSA-65 with Ed25519, of machines and issuers ([`composite`]).
    Composite,
    /// SLH-DSA-SHA2-192s, of the trust root ([`root`]).
    Root,
}

impl Scheme {
    /// The length of a public key, in bytes.
    pub const fn public_key_bytes(self) -> usize {
        match self {
            Scheme::Composite => composite::PUBLIC_KEY_BYTES,
            Scheme::Root => root::PUBLIC_KEY_BYTES,
        }
    }

    /// The length of a signature, in bytes.
    pub const fn signature_bytes(self) -> usize {
        match self {
            Scheme::Composite => composite::SIGNATURE_BYTES,
            Scheme::Root => root::SIGNATURE_BYTES,
        }
    }
}

/// Whether `signature` is one of `message` with `context` under `public_key`: `Ok(false)` for a
/// wrong one and for anything malformed, a key and a signature of another length among them; an
/// error only for a context or a message over its bound, which no signature has.
pub fn verify(
    scheme: Scheme,
    public_key: &[u8],
    context: &[u8],
    message: &[u8],
    signature: &[u8],
) -> Result<bool, TrustError> {
    check_bounds(context, message)?;
    Ok(match scheme {
        Scheme::Composite => composite::verify(public_key, context, message, signature),
        Scheme::Root => root::verify(public_key, context, message, signature),
    })
}

/// Refuses a context or a message over its bound.
pub(crate) fn check_bounds(context: &[u8], message: &[u8]) -> Result<(), TrustError> {
    if context.len() > MAX_CONTEXT_BYTES {
        return Err(TrustError::Argument(
            "the context of a signature is at most 255 bytes",
        ));
    }
    if message.len() > MAX_MESSAGE_BYTES {
        return Err(TrustError::Argument(
            "a message signed or coded is at most 1048576 bytes",
        ));
    }
    Ok(())
}

/// Fills `buffer` with the operating system's entropy.
pub(crate) fn fill(buffer: &mut [u8]) -> Result<(), TrustError> {
    mt_net::entropy::fill(buffer).map_err(|_| TrustError::Entropy)
}
