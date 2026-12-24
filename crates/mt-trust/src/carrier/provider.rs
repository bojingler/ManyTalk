//! The carrier's cryptography, as rustls asks for it: one suite, one group, one signature scheme
//! (edition 16's R9.1, R9.4), over the crates of ADR-007's amendment and the operating system's
//! entropy.
//!
//! - **`TLS_AES_256_GCM_SHA384`** (0x1302; RFC 9846, SP 800-38D): AES-256-GCM for the records,
//!   HKDF over HMAC-SHA-384 for the key schedule. Its confidentiality limit is the profile's 2^24
//!   records (TESSERA Appendix A), at which the library changes its sending keys by itself;
//!   RFC 9846 §5.5 allows about 2^24.5.
//! - **`X25519MLKEM768`** (0x11EC; RFC 10024): the initiator's share is its ML-KEM-768 encapsulation
//!   key and then its X25519 key, the responder's the ciphertext and then its X25519 key, and the
//!   shared secret the ML-KEM one and then the X25519 one, both in the key schedule. A share of
//!   another length, an encapsulation key FIPS 203's check refuses, and an X25519 share of small
//!   order fail the handshake. Every key pair serves one connection.
//! - **`ed25519`** (0x0807; RFC 8032), checked strictly.
//!
//! Private keys are loaded by no one through it: the responder's certificate key is its own.

use std::sync::Arc;

use aes_gcm::aead::AeadInOut;
use aes_gcm::{Aes256Gcm, KeyInit};
use hmac::Mac;
use ml_kem::kem::Decapsulate;
use ml_kem::ml_kem_768::{DecapsulationKey, EncapsulationKey};
use ml_kem::{B32, KeyExport, Seed};
use rustls::crypto::cipher::{
    AeadKey, InboundOpaqueMessage, InboundPlainMessage, Iv, MessageDecrypter, MessageEncrypter,
    Nonce, OutboundOpaqueMessage, OutboundPlainMessage, PrefixedPayload, Tls13AeadAlgorithm,
    UnsupportedOperationError, make_tls13_aad,
};
use rustls::crypto::tls13::HkdfUsingHmac;
use rustls::crypto::{
    ActiveKeyExchange, CipherSuiteCommon, CompletedKeyExchange, CryptoProvider, GetRandomFailed,
    KeyProvider, SecureRandom, SharedSecret, SupportedKxGroup, WebPkiSupportedAlgorithms, hash,
    hmac as tls_hmac,
};
use rustls::pki_types::{
    AlgorithmIdentifier, InvalidSignature, PrivateKeyDer, SignatureVerificationAlgorithm, alg_id,
};
use rustls::{
    CipherSuite, ConnectionTrafficSecrets, ContentType, Error, NamedGroup, PeerMisbehaved,
    ProtocolVersion, SignatureScheme, SupportedCipherSuite, Tls13CipherSuite,
};
use sha2::{Digest, Sha384};
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::{Zeroize as _, Zeroizing};

use crate::composite::verify_ed25519;
use crate::fill;

/// The records one key protects before the library changes it (TESSERA Appendix A).
const RECORD_LIMIT: u64 = 1 << 24;

/// The one suite.
pub(super) static SUITE: Tls13CipherSuite = suite(RECORD_LIMIT);

/// The one suite with its keys changed after `limit` records.
pub(super) const fn suite(limit: u64) -> Tls13CipherSuite {
    Tls13CipherSuite {
        common: CipherSuiteCommon {
            suite: CipherSuite::TLS13_AES_256_GCM_SHA384,
            hash_provider: &Sha384Hash,
            confidentiality_limit: limit,
        },
        hkdf_provider: &HkdfUsingHmac(&HmacSha384),
        aead_alg: &Aes256GcmRecords,
        quic: None,
    }
}

/// The one signature scheme, for the handshake's own signature.
pub(super) static VERIFICATION: WebPkiSupportedAlgorithms = WebPkiSupportedAlgorithms {
    all: &[&Ed25519],
    mapping: &[(SignatureScheme::ED25519, &[&Ed25519])],
};

/// The provider of `suite`, the one group, the one scheme.
pub(super) fn provider(suite: &'static Tls13CipherSuite) -> Arc<CryptoProvider> {
    Arc::new(CryptoProvider {
        cipher_suites: vec![SupportedCipherSuite::Tls13(suite)],
        kx_groups: vec![&X25519MlKem768],
        signature_verification_algorithms: VERIFICATION,
        secure_random: &Entropy,
        key_provider: &NoKeys,
    })
}

#[derive(Debug)]
struct Entropy;

impl SecureRandom for Entropy {
    fn fill(&self, buffer: &mut [u8]) -> Result<(), GetRandomFailed> {
        fill(buffer).map_err(|_| GetRandomFailed)
    }
}

#[derive(Debug)]
struct NoKeys;

impl KeyProvider for NoKeys {
    fn load_private_key(
        &self,
        _: PrivateKeyDer<'static>,
    ) -> Result<Arc<dyn rustls::sign::SigningKey>, Error> {
        Err(Error::General(
            "the carrier loads no private key".to_string(),
        ))
    }
}

// SHA-384 and HMAC.

struct Sha384Hash;

struct Sha384Running(Sha384);

impl hash::Hash for Sha384Hash {
    fn start(&self) -> Box<dyn hash::Context> {
        Box::new(Sha384Running(Sha384::new()))
    }

    fn hash(&self, data: &[u8]) -> hash::Output {
        hash::Output::new(&Sha384::digest(data))
    }

    fn output_len(&self) -> usize {
        48
    }

    fn algorithm(&self) -> hash::HashAlgorithm {
        hash::HashAlgorithm::SHA384
    }
}

impl hash::Context for Sha384Running {
    fn fork_finish(&self) -> hash::Output {
        hash::Output::new(&self.0.clone().finalize())
    }

    fn fork(&self) -> Box<dyn hash::Context> {
        Box::new(Sha384Running(self.0.clone()))
    }

    fn finish(self: Box<Self>) -> hash::Output {
        hash::Output::new(&self.0.finalize())
    }

    fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }
}

struct HmacSha384;

struct HmacSha384Key(hmac::Hmac<Sha384>);

impl tls_hmac::Hmac for HmacSha384 {
    fn with_key(&self, key: &[u8]) -> Box<dyn tls_hmac::Key> {
        Box::new(HmacSha384Key(
            <hmac::Hmac<Sha384> as hmac::KeyInit>::new_from_slice(key)
                .expect("any length is a key"),
        ))
    }

    fn hash_output_len(&self) -> usize {
        48
    }
}

impl tls_hmac::Key for HmacSha384Key {
    fn sign_concat(&self, first: &[u8], middle: &[&[u8]], last: &[u8]) -> tls_hmac::Tag {
        let mut mac = self.0.clone();
        mac.update(first);
        for part in middle {
            mac.update(part);
        }
        mac.update(last);
        tls_hmac::Tag::new(&mac.finalize().into_bytes())
    }

    fn tag_len(&self) -> usize {
        48
    }
}

// AES-256-GCM over the records (RFC 9846 §5.2: the content's type follows the plain bytes, the
// record's header is the additional data).

const TAG: usize = 16;

struct Aes256GcmRecords;

struct Sealing(Aes256Gcm, Iv);

struct Opening(Aes256Gcm, Iv);

fn cipher(key: &AeadKey) -> Aes256Gcm {
    Aes256Gcm::new_from_slice(key.as_ref()).expect("a key of 32 bytes")
}

impl Tls13AeadAlgorithm for Aes256GcmRecords {
    fn encrypter(&self, key: AeadKey, iv: Iv) -> Box<dyn MessageEncrypter> {
        Box::new(Sealing(cipher(&key), iv))
    }

    fn decrypter(&self, key: AeadKey, iv: Iv) -> Box<dyn MessageDecrypter> {
        Box::new(Opening(cipher(&key), iv))
    }

    fn key_len(&self) -> usize {
        32
    }

    fn extract_keys(
        &self,
        _: AeadKey,
        _: Iv,
    ) -> Result<ConnectionTrafficSecrets, UnsupportedOperationError> {
        // A channel's keys leave by no way.
        Err(UnsupportedOperationError)
    }
}

impl MessageEncrypter for Sealing {
    fn encrypt(
        &mut self,
        message: OutboundPlainMessage<'_>,
        sequence: u64,
    ) -> Result<OutboundOpaqueMessage, Error> {
        let total = self.encrypted_payload_len(message.payload.len());
        let mut payload = PrefixedPayload::with_capacity(total);
        payload.extend_from_chunks(&message.payload);
        payload.extend_from_slice(&[u8::from(message.typ)]);
        let nonce = Nonce::new(&self.1, sequence).0;
        let tag = self
            .0
            .encrypt_inout_detached(
                &nonce.into(),
                &make_tls13_aad(total),
                payload.as_mut().into(),
            )
            .map_err(|_| Error::EncryptError)?;
        payload.extend_from_slice(&tag);
        Ok(OutboundOpaqueMessage::new(
            ContentType::ApplicationData,
            ProtocolVersion::TLSv1_2,
            payload,
        ))
    }

    fn encrypted_payload_len(&self, payload_len: usize) -> usize {
        payload_len + 1 + TAG
    }
}

impl MessageDecrypter for Opening {
    fn decrypt<'a>(
        &mut self,
        mut message: InboundOpaqueMessage<'a>,
        sequence: u64,
    ) -> Result<InboundPlainMessage<'a>, Error> {
        let payload = &mut message.payload;
        let total = payload.len();
        let plain = total.checked_sub(TAG).ok_or(Error::DecryptError)?;
        let (text, tag) = payload.split_at_mut(plain);
        let tag: [u8; TAG] = (&*tag).try_into().expect("a tag of 16 bytes");
        let nonce = Nonce::new(&self.1, sequence).0;
        self.0
            .decrypt_inout_detached(
                &nonce.into(),
                &make_tls13_aad(total),
                text.into(),
                &tag.into(),
            )
            .map_err(|_| Error::DecryptError)?;
        payload.truncate(plain);
        message.into_tls13_unpadded_message()
    }
}

// X25519MLKEM768.

const ENCAPSULATION_KEY: usize = 1184;
const CIPHERTEXT: usize = 1088;
const X25519: usize = 32;

/// The one group.
#[derive(Debug)]
pub(super) struct X25519MlKem768;

/// The initiator's half of an exchange. ML-KEM's and X25519's keys zeroize themselves.
struct Started {
    kem: DecapsulationKey,
    x25519: StaticSecret,
    share: Vec<u8>,
}

fn no_entropy() -> Error {
    Error::General("the operating system gave no entropy".to_string())
}

fn bad_share() -> Error {
    Error::PeerMisbehaved(PeerMisbehaved::InvalidKeyShare)
}

fn x25519_key() -> Result<StaticSecret, Error> {
    let mut bytes = Zeroizing::new([0; X25519]);
    fill(bytes.as_mut_slice()).map_err(|_| no_entropy())?;
    Ok(StaticSecret::from(*bytes))
}

/// X25519 of the own key and the peer's share; one of small order, whose secret everyone knows, is
/// refused (RFC 7748 §6.1).
fn x25519(own: &StaticSecret, share: &[u8]) -> Result<x25519_dalek::SharedSecret, Error> {
    let share: [u8; X25519] = share.try_into().map_err(|_| bad_share())?;
    let shared = own.diffie_hellman(&PublicKey::from(share));
    if shared.was_contributory() {
        Ok(shared)
    } else {
        Err(bad_share())
    }
}

/// The group's secret: ML-KEM's and then X25519's (RFC 10024).
pub(super) fn combine(kem: &[u8], x25519: &[u8]) -> SharedSecret {
    let mut both = Vec::with_capacity(kem.len() + x25519.len());
    both.extend_from_slice(kem);
    both.extend_from_slice(x25519);
    // Zeroized by the library when it is dropped.
    SharedSecret::from(both)
}

impl SupportedKxGroup for X25519MlKem768 {
    fn start(&self) -> Result<Box<dyn ActiveKeyExchange>, Error> {
        let mut seed = Zeroizing::new(Seed::default());
        fill(seed.as_mut_slice()).map_err(|_| no_entropy())?;
        let kem = DecapsulationKey::from_seed(*seed);
        let x25519 = x25519_key()?;
        let mut share = Vec::with_capacity(ENCAPSULATION_KEY + X25519);
        share.extend_from_slice(&kem.encapsulation_key().to_bytes());
        share.extend_from_slice(PublicKey::from(&x25519).as_bytes());
        Ok(Box::new(Started { kem, x25519, share }))
    }

    fn start_and_complete(&self, peer: &[u8]) -> Result<CompletedKeyExchange, Error> {
        if peer.len() != ENCAPSULATION_KEY + X25519 {
            return Err(bad_share());
        }
        let (kem, share) = peer.split_at(ENCAPSULATION_KEY);
        let kem = EncapsulationKey::new(kem.try_into().map_err(|_| bad_share())?)
            .map_err(|_| bad_share())?;
        let own = x25519_key()?;
        let dh = x25519(&own, share)?;
        let mut random = Zeroizing::new(B32::default());
        fill(random.as_mut_slice()).map_err(|_| no_entropy())?;
        let (ciphertext, mut encapsulated) = kem.encapsulate_deterministic(&random);
        let mut pub_key = Vec::with_capacity(CIPHERTEXT + X25519);
        pub_key.extend_from_slice(&ciphertext);
        pub_key.extend_from_slice(PublicKey::from(&own).as_bytes());
        let secret = combine(&encapsulated, dh.as_bytes());
        encapsulated.zeroize();
        Ok(CompletedKeyExchange {
            group: NamedGroup::X25519MLKEM768,
            pub_key,
            secret,
        })
    }

    fn name(&self) -> NamedGroup {
        NamedGroup::X25519MLKEM768
    }

    fn usable_for_version(&self, version: ProtocolVersion) -> bool {
        version == ProtocolVersion::TLSv1_3
    }
}

impl ActiveKeyExchange for Started {
    fn complete(self: Box<Self>, peer: &[u8]) -> Result<SharedSecret, Error> {
        if peer.len() != CIPHERTEXT + X25519 {
            return Err(bad_share());
        }
        let (ciphertext, share) = peer.split_at(CIPHERTEXT);
        let dh = x25519(&self.x25519, share)?;
        // A wrong ciphertext gives a secret no one else has, and so a handshake that fails
        // (FIPS 203 §6.3, implicit rejection).
        let mut encapsulated = self
            .kem
            .decapsulate_slice(ciphertext)
            .map_err(|_| bad_share())?;
        let secret = combine(&encapsulated, dh.as_bytes());
        encapsulated.zeroize();
        Ok(secret)
    }

    fn pub_key(&self) -> &[u8] {
        &self.share
    }

    fn group(&self) -> NamedGroup {
        NamedGroup::X25519MLKEM768
    }
}

// Ed25519.

#[derive(Debug)]
struct Ed25519;

impl SignatureVerificationAlgorithm for Ed25519 {
    fn verify_signature(
        &self,
        public_key: &[u8],
        message: &[u8],
        signature: &[u8],
    ) -> Result<(), InvalidSignature> {
        if verify_ed25519(public_key, message, signature) {
            Ok(())
        } else {
            Err(InvalidSignature)
        }
    }

    fn public_key_alg_id(&self) -> AlgorithmIdentifier {
        alg_id::ED25519
    }

    fn signature_alg_id(&self) -> AlgorithmIdentifier {
        alg_id::ED25519
    }
}
