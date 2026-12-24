//! The signatures of machines and issuers: `id-MLDSA65-Ed25519-SHA512` of RFC 10073, ML-DSA-65
//! (FIPS 204) with Ed25519 (RFC 8032) (TESSERA Appendix A.2; edition 17's R9.1, R9.2).
//!
//! Both components sign one representative of the message, which hashes it once with SHA-512
//! inside the scheme (RFC 10073 §2.2, §3.2):
//!
//! ```text
//! M' = "CompositeAlgorithmSignatures2025" || Label || len(ctx) as one byte || ctx || SHA-512(M)
//! ```
//!
//! ML-DSA signs `M'` by its pure signing, with the label as its own context, so that its signature
//! is none of a plain ML-DSA key; Ed25519 signs `M'`. A signature is valid only if both components
//! are (§3.3). A public key is `mldsaPK || edPK`, a private key the two seeds, a signature
//! `mldsaSig || edSig` (§4).
//!
//! ML-DSA's signing is hedged, with 32 fresh bytes for each signature. Ed25519 is checked strictly
//! (`verify_strict`: no key and no commitment of small order), which refuses nothing an honest
//! signer makes.

use ed25519_dalek::Signer as _;
use ml_dsa::signature::rand_core::{TryCryptoRng, TryRng};
use ml_dsa::{Keypair as _, MlDsa65};
use sha2::{Digest, Sha512};
use zeroize::Zeroizing;

use crate::{TrustError, check_bounds, fill};

/// The length of a public key: ML-DSA-65's 1952 bytes and Ed25519's 32.
pub const PUBLIC_KEY_BYTES: usize = MLDSA_PUBLIC + ED_PUBLIC;
/// The length of a signature: ML-DSA-65's 3309 bytes and Ed25519's 64.
pub const SIGNATURE_BYTES: usize = MLDSA_SIGNATURE + ED_SIGNATURE;
/// The length of a private key: the two seeds, 32 bytes each.
pub const PRIVATE_KEY_BYTES: usize = 2 * SEED;

const SEED: usize = 32;
const MLDSA_PUBLIC: usize = 1952;
const MLDSA_SIGNATURE: usize = 3309;
const ED_PUBLIC: usize = 32;
const ED_SIGNATURE: usize = 64;

/// RFC 10073 §2.2.
const PREFIX: &[u8; 32] = b"CompositeAlgorithmSignatures2025";
/// RFC 10073 §6, the label of `id-MLDSA65-Ed25519-SHA512`.
const LABEL: &[u8; 30] = b"COMPSIG-MLDSA65-Ed25519-SHA512";

/// `M'` of RFC 10073 §2.2; the caller has refused a context over 255 bytes.
fn representative(context: &[u8], message: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(PREFIX.len() + LABEL.len() + 1 + context.len() + 64);
    out.extend_from_slice(PREFIX);
    out.extend_from_slice(LABEL);
    out.push(u8::try_from(context.len()).expect("a context of at most 255 bytes"));
    out.extend_from_slice(context);
    out.extend_from_slice(&Sha512::digest(message));
    out
}

/// A composite key pair, zeroized when it is dropped; it has no `Debug`.
pub struct KeyPair {
    mldsa: ml_dsa::SigningKey<MlDsa65>,
    ed25519: ed25519_dalek::SigningKey,
}

impl KeyPair {
    /// The pair of a private key, `mldsaSeed || edSeed`.
    pub fn from_private(private: &[u8; PRIVATE_KEY_BYTES]) -> KeyPair {
        let (mldsa, ed25519) = private.split_at(SEED);
        let mldsa: Zeroizing<ml_dsa::Seed> =
            Zeroizing::new(mldsa.try_into().expect("a seed of 32 bytes"));
        let ed25519: Zeroizing<[u8; SEED]> =
            Zeroizing::new(ed25519.try_into().expect("a seed of 32 bytes"));
        KeyPair {
            mldsa: ml_dsa::SigningKey::from_seed(&mldsa),
            ed25519: ed25519_dalek::SigningKey::from_bytes(&ed25519),
        }
    }

    /// The public key, `mldsaPK || edPK`.
    pub fn public_key(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(PUBLIC_KEY_BYTES);
        out.extend_from_slice(&self.mldsa.verifying_key().encode());
        out.extend_from_slice(self.ed25519.verifying_key().as_bytes());
        out
    }

    /// Signs `message` with `context`.
    pub fn sign(&self, context: &[u8], message: &[u8]) -> Result<Vec<u8>, TrustError> {
        check_bounds(context, message)?;
        let representative = representative(context, message);
        let mut entropy = Entropy(None);
        let mldsa = self
            .mldsa
            .expanded_key()
            .sign_randomized(&representative, LABEL, &mut entropy)
            .map_err(|_| entropy.0.take().unwrap_or(TrustError::Signing))?;
        let mut out = Vec::with_capacity(SIGNATURE_BYTES);
        out.extend_from_slice(&mldsa.encode());
        out.extend_from_slice(&self.ed25519.sign(&representative).to_bytes());
        Ok(out)
    }
}

/// Whether both components of `signature` are valid; `false` for anything malformed.
pub(crate) fn verify(public_key: &[u8], context: &[u8], message: &[u8], signature: &[u8]) -> bool {
    if public_key.len() != PUBLIC_KEY_BYTES || signature.len() != SIGNATURE_BYTES {
        return false;
    }
    let (mldsa_key, ed_key) = public_key.split_at(MLDSA_PUBLIC);
    let (mldsa_signature, ed_signature) = signature.split_at(MLDSA_SIGNATURE);
    let representative = representative(context, message);
    // Everything here is public, so the cheaper half may answer first.
    verify_ed25519(ed_key, &representative, ed_signature)
        && verify_mldsa65(mldsa_key, LABEL, &representative, mldsa_signature)
}

/// Ed25519 (RFC 8032), strictly.
pub(crate) fn verify_ed25519(public_key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let (Ok(public_key), Ok(signature)) = (public_key.try_into(), signature.try_into()) else {
        return false;
    };
    ed25519_dalek::VerifyingKey::from_bytes(public_key)
        .and_then(|key| {
            key.verify_strict(message, &ed25519_dalek::Signature::from_bytes(signature))
        })
        .is_ok()
}

/// ML-DSA-65 (FIPS 204, Algorithm 3), pure, with `context`.
pub(crate) fn verify_mldsa65(
    public_key: &[u8],
    context: &[u8],
    message: &[u8],
    signature: &[u8],
) -> bool {
    let (Ok(public_key), Ok(signature)) = (
        ml_dsa::EncodedVerifyingKey::<MlDsa65>::try_from(public_key),
        ml_dsa::Signature::<MlDsa65>::try_from(signature),
    ) else {
        return false;
    };
    ml_dsa::VerifyingKey::<MlDsa65>::decode(&public_key)
        .verify_with_context(message, context, &signature)
}

/// The operating system's entropy for a library that asks a generator; it keeps why it failed.
struct Entropy(Option<TrustError>);

impl TryRng for Entropy {
    type Error = TrustError;

    fn try_next_u32(&mut self) -> Result<u32, TrustError> {
        let mut bytes = [0; 4];
        self.try_fill_bytes(&mut bytes)?;
        Ok(u32::from_ne_bytes(bytes))
    }

    fn try_next_u64(&mut self) -> Result<u64, TrustError> {
        let mut bytes = [0; 8];
        self.try_fill_bytes(&mut bytes)?;
        Ok(u64::from_ne_bytes(bytes))
    }

    fn try_fill_bytes(&mut self, buffer: &mut [u8]) -> Result<(), TrustError> {
        fill(buffer).inspect_err(|error| self.0 = Some(error.clone()))
    }
}

impl TryCryptoRng for Entropy {}
