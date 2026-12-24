//! The known answers of the standards (TESSERA §7.10 "Suite conformance"): each algorithm of the
//! suite, as this crate calls it, against the cases in `tests/vectors/`, which name their sources.
//! And the cases that must fail: every part of a signed message with one bit changed, a composite
//! with one component valid and the other not, both ways round, and wrong lengths.

use hmac::{KeyInit as _, Mac as _};
use ml_dsa::{Keypair as _, MlDsa65};
#[allow(deprecated)] // the standard's expanded form, which the cases name
use ml_kem::ExpandedKeyEncoding as _;
use ml_kem::KeyExport as _;
use ml_kem::kem::Decapsulate as _;
use ml_kem::ml_kem_768::{DecapsulationKey, EncapsulationKey};
use sha2::Sha384;
use slh_dsa::Sha2_192s;
use zeroize::Zeroizing;

use crate::{Scheme, TrustError, code, composite, root, verify};

/// A case of a file: its kind and its fields.
pub(crate) struct Case {
    pub(crate) kind: &'static str,
    fields: Vec<(&'static str, &'static str)>,
}

impl Case {
    pub(crate) fn word(&self, name: &str) -> &'static str {
        self.fields
            .iter()
            .find(|(field, _)| *field == name)
            .unwrap_or_else(|| panic!("no {name} in a case [{}]", self.kind))
            .1
    }

    pub(crate) fn bytes(&self, name: &str) -> Vec<u8> {
        hex(self.word(name))
    }
}

pub(crate) fn hex(text: &str) -> Vec<u8> {
    assert!(text.len().is_multiple_of(2) && text.is_ascii());
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap())
        .collect()
}

pub(crate) fn cases(file: &'static str) -> Vec<Case> {
    let mut cases: Vec<Case> = Vec::new();
    for line in file.lines().filter(|line| !line.starts_with('#')) {
        if let Some(kind) = line.strip_prefix('[') {
            cases.push(Case {
                kind: kind.strip_suffix(']').unwrap(),
                fields: Vec::new(),
            });
        } else if let Some((name, value)) = line.split_once('=') {
            let field = (name.trim(), value.trim());
            cases.last_mut().unwrap().fields.push(field);
        }
    }
    assert!(!cases.is_empty());
    cases
}

const CLASSICAL: &str = include_str!("../tests/vectors/classical.txt");
const COMPOSITE: &str = include_str!("../tests/vectors/composite.txt");
const ML_DSA: &str = include_str!("../tests/vectors/ml-dsa-65.txt");
const ML_KEM: &str = include_str!("../tests/vectors/ml-kem-768.txt");
const SLH_DSA: &str = include_str!("../tests/vectors/slh-dsa-sha2-192s.txt");

/// `bytes` with one bit changed at `at`.
fn flipped(bytes: &[u8], at: usize) -> Vec<u8> {
    let mut out = bytes.to_vec();
    out[at] ^= 1;
    out
}

#[test]
fn ml_kem_768_is_fips_203s() {
    let mut seen = [0; 4];
    for case in cases(ML_KEM) {
        match case.kind {
            "keyGen" => {
                seen[0] += 1;
                let seed = [case.bytes("d"), case.bytes("z")].concat();
                let key = DecapsulationKey::from_seed(seed.as_slice().try_into().unwrap());
                assert_eq!(key.encapsulation_key().to_bytes()[..], case.bytes("ek"));
                #[allow(deprecated)] // the standard's expanded form, which the case names
                let expanded = key.to_expanded_bytes();
                assert_eq!(expanded[..], case.bytes("dk"));
            }
            "encapsulation" => {
                seen[1] += 1;
                let key = case.bytes("ek");
                let key = EncapsulationKey::new(key.as_slice().try_into().unwrap()).unwrap();
                let random = case.bytes("m");
                let (ciphertext, secret) =
                    key.encapsulate_deterministic(random.as_slice().try_into().unwrap());
                assert_eq!(ciphertext[..], case.bytes("c"));
                assert_eq!(secret[..], case.bytes("k"));
            }
            "decapsulation" => {
                // A changed ciphertext too has the secret of the implicit rejection.
                seen[2] += 1;
                let key = case.bytes("dk");
                #[allow(deprecated)] // as above
                let key = DecapsulationKey::from_expanded_bytes(key.as_slice().try_into().unwrap())
                    .unwrap();
                let secret = key.decapsulate_slice(&case.bytes("c")).unwrap();
                assert_eq!(secret[..], case.bytes("k"), "{}", case.word("reason"));
            }
            "encapsulationKeyCheck" => {
                seen[3] += 1;
                let key = case.bytes("ek");
                let key = EncapsulationKey::new(key.as_slice().try_into().unwrap());
                assert_eq!(
                    key.is_ok(),
                    case.word("passed") == "true",
                    "{}",
                    case.word("reason")
                );
            }
            other => panic!("a case [{other}]"),
        }
    }
    assert_eq!(seen, [2, 2, 3, 3]);
}

#[test]
fn ml_dsa_65_is_fips_204s() {
    let mut seen = [0; 3];
    for case in cases(ML_DSA) {
        match case.kind {
            "keyGen" => {
                seen[0] += 1;
                let seed = case.bytes("seed");
                let key =
                    ml_dsa::SigningKey::<MlDsa65>::from_seed(seed.as_slice().try_into().unwrap());
                assert_eq!(key.verifying_key().encode()[..], case.bytes("pk"));
                #[allow(deprecated)] // the standard's expanded form, which the case names
                let expanded = key.expanded_key().to_expanded();
                assert_eq!(expanded[..], case.bytes("sk"));
            }
            "sigGen" => {
                seen[1] += 1;
                let key = case.bytes("sk");
                #[allow(deprecated)] // as above
                let key = ml_dsa::ExpandedSigningKey::<MlDsa65>::from_expanded(
                    key.as_slice().try_into().unwrap(),
                );
                let (message, context) = (case.bytes("message"), case.bytes("context"));
                let signature = if case.word("deterministic") == "true" {
                    key.sign_deterministic(&message, &context).unwrap()
                } else {
                    key.sign_randomized(&message, &context, &mut Fixed(case.bytes("rnd")))
                        .unwrap()
                };
                assert_eq!(signature.encode()[..], case.bytes("signature"));
                let signature = case.bytes("signature");
                let public = case.bytes("pk");
                assert!(composite::verify_mldsa65(
                    &public, &context, &message, &signature
                ));
                // No signature of the pure signing is one of the internal one, or of another
                // context.
                assert!(!composite::verify_mldsa65(
                    &public, b"other", &message, &signature
                ));
            }
            "sigVer" => {
                seen[2] += 1;
                let valid = composite::verify_mldsa65(
                    &case.bytes("pk"),
                    &case.bytes("context"),
                    &case.bytes("message"),
                    &case.bytes("signature"),
                );
                assert_eq!(
                    valid,
                    case.word("passed") == "true",
                    "{}",
                    case.word("reason")
                );
            }
            other => panic!("a case [{other}]"),
        }
    }
    assert_eq!(seen, [2, 4, 5]);
}

/// The random bytes of a case, given once.
struct Fixed(Vec<u8>);

impl ml_dsa::signature::rand_core::TryRng for Fixed {
    type Error = std::convert::Infallible;

    fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
        unreachable!("the scheme asks for its 32 bytes at once")
    }

    fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
        unreachable!("the scheme asks for its 32 bytes at once")
    }

    fn try_fill_bytes(&mut self, buffer: &mut [u8]) -> Result<(), Self::Error> {
        buffer.copy_from_slice(&std::mem::take(&mut self.0));
        Ok(())
    }
}

impl ml_dsa::signature::rand_core::TryCryptoRng for Fixed {}

#[test]
fn slh_dsa_sha2_192s_is_fips_205s() {
    let mut seen = [0; 3];
    for case in cases(SLH_DSA) {
        match case.kind {
            "keyGen" => {
                seen[0] += 1;
                let key = slh_dsa::SigningKey::<Sha2_192s>::slh_keygen_internal(
                    &case.bytes("skSeed"),
                    &case.bytes("skPrf"),
                    &case.bytes("pkSeed"),
                );
                assert_eq!(key.to_bytes()[..], case.bytes("sk"));
                let private: [u8; root::PRIVATE_KEY_BYTES] = case.bytes("sk").try_into().unwrap();
                assert_eq!(
                    root::KeyPair::from_private(&private).public_key(),
                    case.bytes("pk")
                );
            }
            "sigGen" => {
                seen[1] += 1;
                let key = case.bytes("sk");
                let key = slh_dsa::SigningKey::<Sha2_192s>::try_from(key.as_slice()).unwrap();
                let (message, context) = (case.bytes("message"), case.bytes("context"));
                let hedge = (case.word("deterministic") == "false")
                    .then(|| case.bytes("additionalRandomness"));
                let signature = key
                    .try_sign_with_context(&message, &context, hedge.as_deref())
                    .unwrap();
                assert_eq!(signature.to_bytes()[..], case.bytes("signature"));
                let valid = verify(
                    Scheme::Root,
                    &case.bytes("pk"),
                    &context,
                    &message,
                    &case.bytes("signature"),
                );
                assert_eq!(valid, Ok(true));
            }
            "sigVer" => {
                seen[2] += 1;
                let valid = verify(
                    Scheme::Root,
                    &case.bytes("pk"),
                    &case.bytes("context"),
                    &case.bytes("message"),
                    &case.bytes("signature"),
                );
                assert_eq!(
                    valid,
                    Ok(case.word("passed") == "true"),
                    "{}",
                    case.word("reason")
                );
            }
            other => panic!("a case [{other}]"),
        }
    }
    assert_eq!(seen, [2, 2, 5]);
}

#[test]
fn the_composite_is_rfc_10073s() {
    let [case] = &cases(COMPOSITE)[..] else {
        panic!("one case")
    };
    assert_eq!(case.kind, "id-MLDSA65-Ed25519-SHA512");
    let (message, context) = (case.bytes("message"), case.bytes("context"));
    let private: [u8; composite::PRIVATE_KEY_BYTES] = case.bytes("sk").try_into().unwrap();
    let pair = composite::KeyPair::from_private(&private);
    let public = case.bytes("pk");
    assert_eq!(pair.public_key(), public);
    for (context, given) in [
        (&b""[..], case.bytes("signature")),
        (&context[..], case.bytes("signatureWithContext")),
    ] {
        let valid = |signature: &[u8]| {
            verify(Scheme::Composite, &public, context, &message, signature).unwrap()
        };
        assert!(valid(&given));
        // Ours differs in its first half, which is hedged; Ed25519's is deterministic, and is the
        // RFC's to the byte, which shows that both sign the same M'.
        let own = pair.sign(context, &message).unwrap();
        assert!(valid(&own));
        assert_ne!(own[..3309], given[..3309]);
        assert_eq!(own[3309..], given[3309..]);
    }
    // The two are not each other's.
    let mixed = [
        &case.bytes("signature")[..3309],
        &case.bytes("signatureWithContext")[3309..],
    ]
    .concat();
    assert_eq!(
        verify(Scheme::Composite, &public, &context, &message, &mixed),
        Ok(false)
    );
}

/// A pair, its public key, and its signature of `MESSAGE` with `CONTEXT`.
fn signed() -> (composite::KeyPair, Vec<u8>, Vec<u8>) {
    let pair = composite::KeyPair::from_private(&[7; composite::PRIVATE_KEY_BYTES]);
    let public = pair.public_key();
    let signature = pair.sign(CONTEXT, MESSAGE).unwrap();
    (pair, public, signature)
}

const CONTEXT: &[u8] = b"TESSERA-TS1:machine";
const MESSAGE: &[u8] = b"the canonical bytes of a record";

#[test]
fn a_composite_needs_every_part_as_it_was_signed() {
    let (_, public, signature) = signed();
    assert_eq!((public.len(), signature.len()), (1984, 3373));
    let valid = |public: &[u8], context: &[u8], message: &[u8], signature: &[u8]| {
        verify(Scheme::Composite, public, context, message, signature).unwrap()
    };
    assert!(valid(&public, CONTEXT, MESSAGE, &signature));
    assert!(!valid(&public, CONTEXT, &flipped(MESSAGE, 3), &signature));
    assert!(!valid(&public, &flipped(CONTEXT, 5), MESSAGE, &signature));
    assert!(!valid(&public, b"", MESSAGE, &signature));
    // A byte moved between the context and the message is another signed text.
    assert!(!valid(
        &public,
        &CONTEXT[..18],
        &[b"e", MESSAGE].concat(),
        &signature
    ));
    // Each half of the key and of the signature, at both of its ends.
    for at in [0, 31, 32, 1951, 1952, 1983] {
        assert!(
            !valid(&flipped(&public, at), CONTEXT, MESSAGE, &signature),
            "key {at}"
        );
    }
    for at in [0, 47, 48, 3247, 3308, 3309, 3340, 3341, 3372] {
        assert!(
            !valid(&public, CONTEXT, MESSAGE, &flipped(&signature, at)),
            "signature {at}"
        );
    }
    // Wrong lengths are no signatures.
    for length in [0, 64, 3309, 3372] {
        assert!(!valid(&public, CONTEXT, MESSAGE, &signature[..length]));
    }
    assert!(!valid(
        &public,
        CONTEXT,
        MESSAGE,
        &[&signature[..], &[0]].concat()
    ));
    for length in [0, 32, 1952, 1983] {
        assert!(!valid(&public[..length], CONTEXT, MESSAGE, &signature));
    }
    assert!(!valid(
        &[&public[..], &[0]].concat(),
        CONTEXT,
        MESSAGE,
        &signature
    ));
}

#[test]
fn one_valid_component_is_no_signature() {
    // TESSERA §7.10: "a composite signature accepted on one valid component" is a broken variant.
    let (_, public, signature) = signed();
    let other = composite::KeyPair::from_private(&[8; composite::PRIVATE_KEY_BYTES]);
    let others = other.sign(CONTEXT, MESSAGE).unwrap();
    let valid = |public: &[u8], signature: &[u8]| {
        verify(Scheme::Composite, public, CONTEXT, MESSAGE, signature).unwrap()
    };
    let ml_dsa_alone = [&signature[..3309], &others[3309..]].concat();
    let ed25519_alone = [&others[..3309], &signature[3309..]].concat();
    assert!(!valid(&public, &ml_dsa_alone));
    assert!(!valid(&public, &ed25519_alone));
    // Each is the signature of the key that is mixed as it is, so the halves are good ones.
    let theirs = other.public_key();
    assert!(valid(
        &[&public[..1952], &theirs[1952..]].concat(),
        &ml_dsa_alone
    ));
    assert!(valid(
        &[&theirs[..1952], &public[1952..]].concat(),
        &ed25519_alone
    ));
    // Absent halves.
    assert!(!valid(&public, &[&signature[..3309], &[0; 64]].concat()));
    assert!(!valid(&public, &[&[0; 3309], &signature[3309..]].concat()));
}

#[test]
fn the_components_sign_the_representative_and_no_plain_message() {
    // RFC 10073 §2.2, §3.2, §9: ML-DSA's own context is the label, so a component's signature is
    // none of the bare algorithm's, and the message is hashed with SHA-512 inside the scheme.
    use sha2::{Digest as _, Sha512};
    let (pair, public, signature) = signed();
    let representative = [
        &b"CompositeAlgorithmSignatures2025COMPSIG-MLDSA65-Ed25519-SHA512"[..],
        &[19],
        CONTEXT,
        &Sha512::digest(MESSAGE),
    ]
    .concat();
    let (ml_dsa, ed25519) = signature.split_at(3309);
    let (ml_dsa_key, ed25519_key) = public.split_at(1952);
    let label = b"COMPSIG-MLDSA65-Ed25519-SHA512";
    assert!(composite::verify_mldsa65(
        ml_dsa_key,
        label,
        &representative,
        ml_dsa
    ));
    assert!(!composite::verify_mldsa65(
        ml_dsa_key,
        b"",
        &representative,
        ml_dsa
    ));
    assert!(!composite::verify_mldsa65(
        ml_dsa_key, CONTEXT, MESSAGE, ml_dsa
    ));
    assert!(composite::verify_ed25519(
        ed25519_key,
        &representative,
        ed25519
    ));
    assert!(!composite::verify_ed25519(ed25519_key, MESSAGE, ed25519));
    // Signing is hedged: two signatures of one message differ, in ML-DSA's half alone.
    let again = pair.sign(CONTEXT, MESSAGE).unwrap();
    assert_ne!(again[..3309], signature[..3309]);
    assert_eq!(again[3309..], signature[3309..]);
}

#[test]
fn an_ed25519_key_of_small_order_signs_nothing() {
    // The neutral element as the key, with R the neutral element and s = 0, satisfies the plain
    // equation for every message; the strict check refuses it.
    let mut identity = [0; 32];
    identity[0] = 1;
    let signature = [&identity[..], &[0; 32]].concat();
    let plain = ed25519_dalek::VerifyingKey::from_bytes(&identity).unwrap();
    use ed25519_dalek::Verifier as _;
    let as_signature = ed25519_dalek::Signature::from_slice(&signature).unwrap();
    assert!(plain.verify(b"any", &as_signature).is_ok());
    assert!(!composite::verify_ed25519(&identity, b"any", &signature));
}

#[test]
fn a_root_signature_needs_every_part_as_it_was_signed() {
    let pair = root::KeyPair::generate().unwrap();
    let public = pair.public_key();
    let context = b"TESSERA-TS1:issuer";
    let signature = pair.sign(context, MESSAGE).unwrap();
    assert_eq!((public.len(), signature.len()), (48, 16_224));
    let valid = |public: &[u8], context: &[u8], message: &[u8], signature: &[u8]| {
        verify(Scheme::Root, public, context, message, signature).unwrap()
    };
    assert!(valid(&public, context, MESSAGE, &signature));
    assert!(!valid(&public, context, &flipped(MESSAGE, 0), &signature));
    assert!(!valid(&public, &flipped(context, 0), MESSAGE, &signature));
    assert!(!valid(&public, b"", MESSAGE, &signature));
    for at in [0, 47] {
        assert!(!valid(&flipped(&public, at), context, MESSAGE, &signature));
    }
    for at in [0, 24, 8_000, 16_223] {
        assert!(!valid(&public, context, MESSAGE, &flipped(&signature, at)));
    }
    assert!(!valid(&public, context, MESSAGE, &signature[..16_223]));
    assert!(!valid(
        &public,
        context,
        MESSAGE,
        &[&signature[..], &[0]].concat()
    ));
    assert!(!valid(&public[..47], context, MESSAGE, &signature));
    // A composite's key or signature is none of the root's, and the other way round.
    assert_eq!(
        verify(Scheme::Composite, &public, context, MESSAGE, &signature),
        Ok(false)
    );
}

#[test]
fn contexts_and_messages_are_bounded() {
    let (pair, public, _) = signed();
    let longest = vec![b'c'; 255];
    let signature = pair.sign(&longest, MESSAGE).unwrap();
    assert_eq!(
        verify(Scheme::Composite, &public, &longest, MESSAGE, &signature),
        Ok(true)
    );
    let long = vec![b'c'; 256];
    let message = vec![0; crate::MAX_MESSAGE_BYTES + 1];
    for scheme in [Scheme::Composite, Scheme::Root] {
        for (context, message) in [(&long[..], MESSAGE), (&b""[..], &message[..])] {
            assert!(matches!(
                verify(scheme, &public, context, message, &signature),
                Err(TrustError::Argument(_))
            ));
        }
    }
    assert!(matches!(
        pair.sign(&long, MESSAGE),
        Err(TrustError::Argument(_))
    ));
    assert!(matches!(
        pair.sign(b"", &message),
        Err(TrustError::Argument(_))
    ));
}

#[test]
fn hmac_and_hkdf_over_sha_384_are_the_rfcs() {
    let mut seen = [0; 2];
    for case in cases(CLASSICAL) {
        match case.kind {
            "hmac" => {
                seen[0] += 1;
                let mut mac = hmac::Hmac::<Sha384>::new_from_slice(&case.bytes("key")).unwrap();
                mac.update(&case.bytes("message"));
                assert_eq!(mac.finalize().into_bytes()[..], case.bytes("tag"));
            }
            "hkdf" => {
                seen[1] += 1;
                let mut okm = [0; 48];
                hkdf::Hkdf::<Sha384>::new(Some(&case.bytes("salt")), &case.bytes("ikm"))
                    .expand(&case.bytes("info"), &mut okm)
                    .unwrap();
                assert_eq!(okm[..], case.bytes("okm"));
            }
            _ => {}
        }
    }
    assert_eq!(seen, [7, 1]);
}

#[test]
fn an_enrollment_secret_and_its_code_are_edition_17s() {
    // TS-ESEC-01, TS-ESEC-02 and TS-ENROLL-01 of TESSERA-A1-edition-17-vectors.json.
    let master = Zeroizing::new(std::array::from_fn(|at| 0x40 + at as u8));
    let esec = |number| {
        [
            &hex("861830014c6465706c6f796d656e742d3101466e6f64652d33")[..],
            &[number],
        ]
        .concat()
    };
    let secret = code::derive(&master, &esec(1)).unwrap();
    assert_eq!(
        secret[..],
        hex(
            "2d9ffdffbb8a03c006b8e280cf1cee271b2c7e3e3878f1f6fbf5521fdec050f57b6475c7109521ea03c60f816b769b48"
        )
    );
    assert_eq!(
        code::derive(&master, &esec(2)).unwrap()[..],
        hex(
            "26ddff42302e7440d53e6f0e70df757a712b559fb1718350ad655c938fa96bb1bffc8de935573dcf5121d6acdbdf24fe"
        )
    );
    let request = [
        &hex("88182f014c6465706c6f796d656e742d3101466e6f64652d33015820")[..],
        &[0x3c; 32],
        &[0x58, 0x30],
        &std::array::from_fn::<u8, 48, _>(|at| 0x30 + at as u8),
    ]
    .concat();
    let mac = code::mac(&secret, &request);
    assert_eq!(
        mac[..],
        hex(
            "8b41b40c52354b7ea8b3a85c512772efafa1477db6e5cdac13ac68cd0e09b1c52d8a430b53e8260a2d9f7058b031a69f"
        )
    );
    assert!(code::matches(&secret, &request, &mac));
    assert!(!code::matches(&secret, &flipped(&request, 9), &mac));
    for at in [0, 47] {
        assert!(!code::matches(&secret, &request, &flipped(&mac, at)));
    }
    // A code is never truncated, nor longer.
    for code in [&mac[..47], &mac[..0], &[&mac[..], &[0]].concat()] {
        assert!(!code::matches(&secret, &request, code));
    }
    for info in [&[][..], &[0; code::MAX_INFO_BYTES + 1]] {
        assert!(matches!(
            code::derive(&master, info),
            Err(TrustError::Argument(_))
        ));
    }
}

#[test]
fn x25519_and_aes_256_gcm_are_the_standards() {
    use aes_gcm::aead::AeadInOut as _;
    use x25519_dalek::{PublicKey, StaticSecret};
    let mut seen = [0; 2];
    for case in cases(CLASSICAL) {
        let key = |name: &str| <[u8; 32]>::try_from(case.bytes(name)).unwrap();
        match case.kind {
            "x25519" => {
                seen[0] += 1;
                for (own, public, theirs) in [
                    ("alice_private_key", "alice_public_key", "bob_public_key"),
                    ("bob_private_key", "bob_public_key", "alice_public_key"),
                ] {
                    let own = StaticSecret::from(key(own));
                    assert_eq!(PublicKey::from(&own).as_bytes(), &key(public));
                    let shared = own.diffie_hellman(&PublicKey::from(key(theirs)));
                    assert_eq!(shared.as_bytes(), &key("shared_secret"));
                }
            }
            "aes-256-gcm" => {
                seen[1] += 1;
                let cipher = aes_gcm::Aes256Gcm::new_from_slice(&key("key")).unwrap();
                let nonce = <[u8; 12]>::try_from(case.bytes("nonce")).unwrap();
                let mut text = case.bytes("plaintext");
                let tag = cipher
                    .encrypt_inout_detached(
                        &nonce.into(),
                        &case.bytes("aad"),
                        text.as_mut_slice().into(),
                    )
                    .unwrap();
                assert_eq!(text, case.bytes("ciphertext"));
                assert_eq!(tag[..], case.bytes("tag"));
                let mut bad = tag;
                bad[0] ^= 1;
                let mut copy = text.clone();
                assert!(
                    cipher
                        .decrypt_inout_detached(
                            &nonce.into(),
                            &case.bytes("aad"),
                            copy.as_mut_slice().into(),
                            &bad,
                        )
                        .is_err()
                );
                cipher
                    .decrypt_inout_detached(
                        &nonce.into(),
                        &case.bytes("aad"),
                        text.as_mut_slice().into(),
                        &tag,
                    )
                    .unwrap();
                assert_eq!(text, case.bytes("plaintext"));
            }
            _ => {}
        }
    }
    assert_eq!(seen, [1, 4]);
}
