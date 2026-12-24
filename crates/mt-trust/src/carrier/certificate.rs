//! The responder's certificate: an X.509 v3 one over an Ed25519 key made for the carrier, signed by
//! that key (edition 17's R9.4; RFC 5280, RFC 8410), written out here in DER.
//!
//! TLS asks for it, and nothing is read from it but the key. So it says as little as RFC 5280 lets
//! it: one name that names no one, as its issuer, its subject and its host, and a validity without
//! an end (RFC 5280 §4.1.2.5: 99991231235959Z), from a fixed day, so that no clock is read.

use std::sync::Arc;

use ed25519_dalek::Signer as _;
use rustls::pki_types::CertificateDer;
use rustls::sign::{CertifiedKey, Signer, SigningKey};
use rustls::{Error, SignatureAlgorithm, SignatureScheme};
use zeroize::Zeroizing;

use crate::{TrustError, fill};

/// The name the certificate holds, of a domain that can never exist (RFC 6761).
pub(super) const NAME: &str = "tessera.invalid";

/// A new key and its certificate.
pub(super) fn fresh() -> Result<CertifiedKey, TrustError> {
    let mut seed = Zeroizing::new([0; 32]);
    fill(seed.as_mut_slice())?;
    Ok(certified(ed25519_dalek::SigningKey::from_bytes(&seed)))
}

/// `key` with its certificate.
pub(super) fn certified(key: ed25519_dalek::SigningKey) -> CertifiedKey {
    let certificate = CertificateDer::from(certificate(&key));
    CertifiedKey::new(vec![certificate], Arc::new(CarrierKey(Arc::new(key))))
}

/// The carrier's key as the library asks for it. The key itself has a `Debug` that shows its public
/// half alone, and is zeroized when the last connection of the responder is gone.
#[derive(Debug)]
struct CarrierKey(Arc<ed25519_dalek::SigningKey>);

impl SigningKey for CarrierKey {
    fn choose_scheme(&self, offered: &[SignatureScheme]) -> Option<Box<dyn Signer>> {
        offered
            .contains(&SignatureScheme::ED25519)
            .then(|| Box::new(CarrierKey(Arc::clone(&self.0))) as Box<dyn Signer>)
    }

    fn algorithm(&self) -> SignatureAlgorithm {
        SignatureAlgorithm::ED25519
    }
}

impl Signer for CarrierKey {
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, Error> {
        Ok(self.0.sign(message).to_bytes().to_vec())
    }

    fn scheme(&self) -> SignatureScheme {
        SignatureScheme::ED25519
    }
}

const INTEGER: u8 = 0x02;
const BIT_STRING: u8 = 0x03;
const OCTET_STRING: u8 = 0x04;
const OBJECT_IDENTIFIER: u8 = 0x06;
const UTF8_STRING: u8 = 0x0c;
const UTC_TIME: u8 = 0x17;
const GENERALIZED_TIME: u8 = 0x18;
const SEQUENCE: u8 = 0x30;
const SET: u8 = 0x31;
/// `[0]` and `[3]` of a `TBSCertificate`: its version and its extensions.
const VERSION: u8 = 0xa0;
const EXTENSIONS: u8 = 0xa3;
/// `dNSName [2]` of a `GeneralName`.
const DNS_NAME: u8 = 0x82;

/// 1.3.101.112, RFC 8410's `id-Ed25519`.
const ED25519: &[u8] = &[0x2b, 0x65, 0x70];
/// 2.5.4.3, `id-at-commonName`.
const COMMON_NAME: &[u8] = &[0x55, 0x04, 0x03];
/// 2.5.29.17, `id-ce-subjectAltName`.
const SUBJECT_ALT_NAME: &[u8] = &[0x55, 0x1d, 0x11];

/// One DER element of `parts`; none here is longer than 65535 bytes.
fn der(tag: u8, parts: &[&[u8]]) -> Vec<u8> {
    let body = parts.concat();
    let length = u16::try_from(body.len()).expect("a short element");
    let mut out = vec![tag];
    match (length, length.to_be_bytes()) {
        (0..128, [_, low]) => out.push(low),
        (128..256, [_, low]) => out.extend([0x81, low]),
        (_, [high, low]) => out.extend([0x82, high, low]),
    }
    out.extend(body);
    out
}

fn certificate(key: &ed25519_dalek::SigningKey) -> Vec<u8> {
    let algorithm = der(SEQUENCE, &[&der(OBJECT_IDENTIFIER, &[ED25519])]);
    let public_key = der(BIT_STRING, &[&[0], key.verifying_key().as_bytes()]);
    let common_name = der(
        SEQUENCE,
        &[
            &der(OBJECT_IDENTIFIER, &[COMMON_NAME]),
            &der(UTF8_STRING, &[NAME.as_bytes()]),
        ],
    );
    let name = der(SEQUENCE, &[&der(SET, &[&common_name])]);
    let validity = der(
        SEQUENCE,
        &[
            &der(UTC_TIME, &[b"260101000000Z"]),
            &der(GENERALIZED_TIME, &[b"99991231235959Z"]),
        ],
    );
    let alternative = der(SEQUENCE, &[&der(DNS_NAME, &[NAME.as_bytes()])]);
    let extension = der(
        SEQUENCE,
        &[
            &der(OBJECT_IDENTIFIER, &[SUBJECT_ALT_NAME]),
            &der(OCTET_STRING, &[&alternative]),
        ],
    );
    let signed = der(
        SEQUENCE,
        &[
            &der(VERSION, &[&der(INTEGER, &[&[2]])]),
            &der(INTEGER, &[&[1]]),
            &algorithm,
            &name,
            &validity,
            &name,
            &der(SEQUENCE, &[&algorithm, &public_key]),
            &der(EXTENSIONS, &[&der(SEQUENCE, &[&extension])]),
        ],
    );
    let signature = key.sign(&signed).to_bytes();
    der(
        SEQUENCE,
        &[&signed, &algorithm, &der(BIT_STRING, &[&[0], &signature])],
    )
}
