//! The signatures of the trust root: SLH-DSA-SHA2-192s (FIPS 205), pure, with a context (TESSERA
//! Appendix A.2; edition 18's R9.1).
//!
//! The scheme has no second half and rests on SHA-2 alone. Its signing is slow — it is measured in
//! `docs/maintain/adr/ADR-T01-tessera-remote-objects.md`, slice tessera-hood-trust — and a root signs an
//! issuer or a change of suite, rarely (§6.5.3); its verification is a machine's work at every
//! opening. Signing is hedged with 24 fresh bytes (`opt_rand`).

use slh_dsa::Sha2_192s;
use zeroize::{Zeroize as _, Zeroizing};

use crate::{TrustError, check_bounds, fill};

/// The length of a public key.
pub const PUBLIC_KEY_BYTES: usize = 2 * N;
/// The length of a signature.
pub const SIGNATURE_BYTES: usize = 16_224;
/// The length of a private key, which ends with the public key (FIPS 205 §9.1).
pub const PRIVATE_KEY_BYTES: usize = 4 * N;

/// The security parameter `n` of the 192-bit sets, in bytes.
const N: usize = 24;

/// A root key pair, zeroized when it is dropped; it has no `Debug`.
pub struct KeyPair(slh_dsa::SigningKey<Sha2_192s>);

impl KeyPair {
    /// A new pair (FIPS 205, Algorithm 21: three seeds, then the internal generation).
    pub fn generate() -> Result<KeyPair, TrustError> {
        let mut seeds = Zeroizing::new([0u8; 3 * N]);
        fill(seeds.as_mut_slice())?;
        Ok(KeyPair(slh_dsa::SigningKey::slh_keygen_internal(
            &seeds[..N],
            &seeds[N..2 * N],
            &seeds[2 * N..],
        )))
    }

    /// The pair of a private key, `SK.seed || SK.prf || PK.seed || PK.root`.
    pub fn from_private(private: &[u8; PRIVATE_KEY_BYTES]) -> KeyPair {
        KeyPair(
            slh_dsa::SigningKey::try_from(private.as_slice()).expect("a private key of its length"),
        )
    }

    /// The private key's bytes.
    pub(crate) fn to_private(&self) -> Zeroizing<[u8; PRIVATE_KEY_BYTES]> {
        let mut bytes = self.0.to_bytes();
        let mut out = Zeroizing::new([0; PRIVATE_KEY_BYTES]);
        out.copy_from_slice(&bytes);
        bytes.zeroize();
        out
    }

    /// The public key, `PK.seed || PK.root`.
    pub fn public_key(&self) -> Vec<u8> {
        let public: &slh_dsa::VerifyingKey<Sha2_192s> = self.0.as_ref();
        public.to_bytes().to_vec()
    }

    /// Signs `message` with `context`.
    pub fn sign(&self, context: &[u8], message: &[u8]) -> Result<Vec<u8>, TrustError> {
        check_bounds(context, message)?;
        let mut hedge = Zeroizing::new([0u8; N]);
        fill(hedge.as_mut_slice())?;
        let signature = self
            .0
            .try_sign_with_context(message, context, Some(hedge.as_slice()))
            .map_err(|_| TrustError::Signing)?;
        Ok(signature.to_bytes().to_vec())
    }
}

/// Whether `signature` is valid; `false` for anything malformed.
pub(crate) fn verify(public_key: &[u8], context: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let (Ok(public_key), Ok(signature)) = (
        slh_dsa::VerifyingKey::<Sha2_192s>::try_from(public_key),
        slh_dsa::Signature::<Sha2_192s>::try_from(signature),
    ) else {
        return false;
    };
    public_key
        .try_verify_with_context(message, context, &signature)
        .is_ok()
}
