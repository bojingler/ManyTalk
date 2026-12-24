//! R9.4 item by item: what the two ends agree on, and every other offer refused, whichever side
//! makes it. The peers that offer something else are the same library with another provider, or the
//! same bytes changed on their way.

use rustls::client::Resumption;
use rustls::crypto::{ActiveKeyExchange, CryptoProvider, SharedSecret, SupportedKxGroup};
use rustls::server::ServerSessionMemoryCache;
use rustls::{
    AlertDescription, CipherSuite, HandshakeKind, NamedGroup, PeerIncompatible, ProtocolVersion,
    SupportedCipherSuite,
};

use super::*;
use crate::composite::verify_ed25519;
use crate::known_answers::hex;

/// The bytes `from` has to send.
fn sent(from: &mut Carrier) -> Vec<u8> {
    let mut bytes = Vec::new();
    while from.wants_write() {
        from.write_tls(&mut bytes).unwrap();
    }
    bytes
}

/// Gives `bytes` to `to`.
fn give(to: &mut Carrier, mut bytes: &[u8]) -> Result<(), TrustError> {
    while !bytes.is_empty() {
        to.read_tls(&mut bytes).unwrap()?;
    }
    Ok(())
}

/// Moves what each side has to the other until neither has anything.
fn exchange(a: &mut Carrier, b: &mut Carrier) -> Result<(), TrustError> {
    loop {
        let (from_a, from_b) = (sent(a), sent(b));
        if from_a.is_empty() && from_b.is_empty() {
            return Ok(());
        }
        give(b, &from_a)?;
        give(a, &from_b)?;
    }
}

pub(super) fn open(
    initiator: &Initiator,
    responder: &Responder,
) -> Result<(Carrier, Carrier), TrustError> {
    let (mut a, mut b) = (initiator.connect()?, responder.accept()?);
    exchange(&mut a, &mut b)?;
    assert!(!a.is_handshaking() && !b.is_handshaking());
    Ok((a, b))
}

/// Everything plain that arrived.
fn received(at: &mut Carrier) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut part = [0; 4096];
    while let Ok(count @ 1..) = at.reader().read(&mut part) {
        bytes.extend_from_slice(&part[..count]);
    }
    bytes
}

fn pass(from: &mut Carrier, to: &mut Carrier, bytes: &[u8]) {
    // In parts, each taken before the next comes: `to` holds back what no one reads.
    for part in bytes.chunks(10_000) {
        assert_eq!(from.send(part).unwrap(), part.len());
        exchange(from, to).unwrap();
        assert_eq!(received(to), part);
    }
}

#[test]
fn both_ends_agree_on_the_one_version_group_and_suite() {
    let (a, b) = open(&Initiator::new().unwrap(), &Responder::new().unwrap()).unwrap();
    for end in [&a, &b] {
        assert_eq!(end.0.protocol_version(), Some(ProtocolVersion::TLSv1_3));
        let suite = end.0.negotiated_cipher_suite().unwrap().suite();
        assert_eq!(suite, CipherSuite::TLS13_AES_256_GCM_SHA384);
        assert_eq!(u16::from(suite), 0x1302);
        let group = end.0.negotiated_key_exchange_group().unwrap().name();
        assert_eq!(group, NamedGroup::X25519MLKEM768);
        assert_eq!(u16::from(group), 0x11ec);
        assert_eq!(end.0.handshake_kind(), Some(HandshakeKind::Full));
    }
    assert_eq!(u16::from(SignatureScheme::ED25519), 0x0807);
    // The responder asks for no certificate, and learns of none.
    assert!(b.0.peer_certificates().is_none());
    // The library's process-wide provider stays unset.
    assert!(CryptoProvider::get_default().is_none());
}

#[test]
fn bytes_go_both_ways_and_a_close_is_told_from_a_cut() {
    let (mut a, mut b) = open(&Initiator::new().unwrap(), &Responder::new().unwrap()).unwrap();
    let long: Vec<u8> = (0..1_000_000u32).map(|at| at as u8).collect();
    for bytes in [&b"one"[..], &long] {
        pass(&mut a, &mut b, bytes);
        pass(&mut b, &mut a, bytes);
    }
    let empty = b.reader().read(&mut [0; 8]).unwrap_err();
    assert_eq!(empty.kind(), io::ErrorKind::WouldBlock);
    a.close();
    exchange(&mut a, &mut b).unwrap();
    assert_eq!(b.reader().read(&mut [0; 8]).unwrap(), 0);
    // The other way a cut: the connection's end without a close.
    b.read_tls(&mut io::empty()).unwrap().unwrap();
    a.read_tls(&mut io::empty()).unwrap().unwrap();
    let cut = a.reader().read(&mut [0; 8]).unwrap_err();
    assert_eq!(cut.kind(), io::ErrorKind::UnexpectedEof);
}

#[test]
fn a_changed_replayed_or_reordered_record_ends_the_carrier() {
    let pair = || open(&Initiator::new().unwrap(), &Responder::new().unwrap()).unwrap();
    let record = |from: &mut Carrier, text: &[u8]| {
        from.send(text).unwrap();
        sent(from)
    };
    let (mut a, mut b) = pair();
    let mut changed = record(&mut a, b"text");
    *changed.last_mut().unwrap() ^= 1;
    assert!(give(&mut b, &changed).is_err());
    let (mut a, mut b) = pair();
    let once = record(&mut a, b"text");
    give(&mut b, &once).unwrap();
    assert!(give(&mut b, &once).is_err());
    let (mut a, mut b) = pair();
    let (_first, second) = (record(&mut a, b"first"), record(&mut a, b"second"));
    assert!(give(&mut b, &second).is_err());
    assert!(received(&mut b).is_empty());
}

#[test]
fn a_binding_is_the_connections_and_the_contexts() {
    let (initiator, responder) = (Initiator::new().unwrap(), Responder::new().unwrap());
    let (mut a, mut b) = open(&initiator, &responder).unwrap();
    let binding = a.binding(&[1; 48]).unwrap();
    assert_eq!(b.binding(&[1; 48]).unwrap(), binding);
    assert_ne!(a.binding(&[2; 48]).unwrap(), binding);
    // Another connection of the same two has another, so that a middle holds two (§6.5.4).
    let (c, _d) = open(&initiator, &responder).unwrap();
    assert_ne!(c.binding(&[1; 48]).unwrap(), binding);
    // Rekeying changes no binding.
    a.rekey().unwrap();
    exchange(&mut a, &mut b).unwrap();
    assert_eq!(a.binding(&[1; 48]).unwrap(), binding);
    assert_eq!(b.binding(&[1; 48]).unwrap(), binding);
    // The label is R9.4's.
    let exported =
        a.0.export_keying_material([0; 48], b"EXPORTER-TESSERA-TS1-channel", Some(&[1; 48]))
            .unwrap();
    assert_eq!(exported, binding);
    // None before the handshake is over, and nothing is sent.
    let mut early = initiator.connect().unwrap();
    assert!(matches!(
        early.binding(&[1; 48]),
        Err(TrustError::Argument(_))
    ));
    assert!(matches!(early.send(b"early"), Err(TrustError::Argument(_))));
    assert!(early.rekey().is_err());
}

#[test]
fn keys_are_changed_by_either_side_and_by_the_record_limit() {
    let (mut a, mut b) = open(&Initiator::new().unwrap(), &Responder::new().unwrap()).unwrap();
    for _ in 0..3 {
        a.rekey().unwrap();
        pass(&mut a, &mut b, b"after the initiator's");
        pass(&mut b, &mut a, b"answered");
        b.rekey().unwrap();
        pass(&mut b, &mut a, b"after the responder's");
        pass(&mut a, &mut b, b"answered");
    }
    assert_eq!(provider::SUITE.common.confidentiality_limit, 1 << 24);
    // With a limit of 8 the library changes the keys by itself: without it the ninth record would
    // be refused by the sender.
    static SMALL: Tls13CipherSuite = provider::suite(8);
    let initiator = Initiator::with_suite(&SMALL).unwrap();
    let responder = Responder::with(&SMALL, certificate::fresh().unwrap()).unwrap();
    let (mut a, mut b) = open(&initiator, &responder).unwrap();
    let mut updates = 0;
    for at in 0..100u8 {
        a.send(&[at]).unwrap();
        let bytes = sent(&mut a);
        // A key update is a record of its own beside the data's.
        updates += usize::from(bytes.len() > 5 + 1 + 1 + 16);
        give(&mut b, &bytes).unwrap();
        exchange(&mut a, &mut b).unwrap();
        assert_eq!(received(&mut b), [at]);
    }
    assert!((10..=20).contains(&updates), "{updates}");
}

// A responder's certificate.

#[test]
fn whatever_the_certificate_says_the_channel_opens_and_nothing_is_learnt() {
    // TESSERA §7.10 "The carrier grants nothing": another key, another name, an expired one.
    let initiator = Initiator::new().unwrap();
    let key = ed25519_dalek::SigningKey::from_bytes(&[9; 32]);
    let plain = certificate::certified(key.clone());
    let der = plain.cert[0].to_vec();
    let edited = |from: &[u8], to: &[u8]| {
        let at = der
            .windows(from.len())
            .position(|part| part == from)
            .unwrap();
        let mut der = der.clone();
        der[at..at + from.len()].copy_from_slice(to);
        CertifiedKey::new(vec![CertificateDer::from(der)], Arc::clone(&plain.key))
    };
    for certified in [
        plain.clone(),
        certificate::fresh().unwrap(),
        edited(b"tessera.invalid", b"example.invalid"),
        edited(b"99991231235959Z", b"20260102000000Z"),
        // Its own signature broken: no one asks who vouches for it.
        edited(&der[der.len() - 8..], &[0; 8]),
    ] {
        let responder = Responder::with(&provider::SUITE, certified).unwrap();
        open(&initiator, &responder).unwrap();
    }
    // Two responders have two keys.
    let of = |certified: CertifiedKey| certified.cert[0].to_vec();
    assert_ne!(
        of(certificate::fresh().unwrap()),
        of(certificate::fresh().unwrap())
    );
}

#[test]
fn the_certificate_is_der_the_library_reads() {
    let certified = certificate::certified(ed25519_dalek::SigningKey::from_bytes(&[9; 32]));
    let der = &certified.cert[0];
    // The library's parser takes it, and its key is the carrier's.
    let parsed = rustls::server::ParsedCertificate::try_from(der).unwrap();
    assert_eq!(
        parsed.subject_public_key_info().as_ref()[12..],
        *ed25519_dalek::SigningKey::from_bytes(&[9; 32])
            .verifying_key()
            .as_bytes()
    );
    // Self-signed: the signature is the key's, over the first element of the outer sequence.
    let sequence = |from: &[u8]| {
        assert_eq!(from[0], 0x30);
        match from[1] {
            0x81 => (3, usize::from(from[2])),
            0x82 => (4, usize::from(u16::from_be_bytes([from[2], from[3]]))),
            other => panic!("a length {other:#x}"),
        }
    };
    let (head, length) = sequence(der);
    assert_eq!(head + length, der.len());
    let (inner, length) = sequence(&der[head..]);
    let signed = &der[head..head + inner + length];
    let signature = &der[der.len() - 64..];
    let key = &parsed.subject_public_key_info()[12..];
    assert!(verify_ed25519(key, signed, signature));
}

/// Signs with another key than the certificate's.
#[derive(Debug)]
struct Impostor(Arc<dyn rustls::sign::SigningKey>);

impl rustls::sign::SigningKey for Impostor {
    fn choose_scheme(&self, offered: &[SignatureScheme]) -> Option<Box<dyn rustls::sign::Signer>> {
        self.0.choose_scheme(offered)
    }
    fn algorithm(&self) -> rustls::SignatureAlgorithm {
        self.0.algorithm()
    }
}

/// Signs well and says another scheme, whatever was offered.
#[derive(Debug)]
struct Scheming(Arc<dyn rustls::sign::SigningKey>, SignatureScheme);

impl rustls::sign::SigningKey for Scheming {
    fn choose_scheme(&self, _: &[SignatureScheme]) -> Option<Box<dyn rustls::sign::Signer>> {
        Some(Box::new(SchemingSigner(
            self.0.choose_scheme(&[SignatureScheme::ED25519]).unwrap(),
            self.1,
        )))
    }
    fn algorithm(&self) -> rustls::SignatureAlgorithm {
        self.0.algorithm()
    }
}

#[derive(Debug)]
struct SchemingSigner(Box<dyn rustls::sign::Signer>, SignatureScheme);

impl rustls::sign::Signer for SchemingSigner {
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, Error> {
        self.0.sign(message)
    }
    fn scheme(&self) -> SignatureScheme {
        self.1
    }
}

fn refused(result: Result<(Carrier, Carrier), TrustError>) -> String {
    match result {
        Ok(_) => panic!("the carrier opened"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn a_handshake_signature_by_another_key_or_scheme_is_refused() {
    let initiator = Initiator::new().unwrap();
    let certified = certificate::fresh().unwrap();
    let other = certificate::fresh().unwrap();
    let with = |key: Arc<dyn rustls::sign::SigningKey>| {
        let certified = CertifiedKey::new(certified.cert.clone(), key);
        Responder::with(&provider::SUITE, certified).unwrap()
    };
    refused(open(
        &initiator,
        &with(Arc::new(Impostor(Arc::clone(&other.key)))),
    ));
    // §7.10: another scheme, and a composite one (no number is assigned, so a private one).
    for scheme in [
        SignatureScheme::ECDSA_NISTP256_SHA256,
        SignatureScheme::ED448,
        SignatureScheme::Unknown(0x0905),
        SignatureScheme::Unknown(0xfe00),
    ] {
        let responder = with(Arc::new(Scheming(Arc::clone(&certified.key), scheme)));
        refused(open(&initiator, &responder));
    }
    open(&initiator, &with(Arc::clone(&certified.key))).unwrap();
}

// A peer that offers something else. The initiator's side of each is the library's, over a
// provider that names the other thing.

/// The crate's group under another name, or X25519 alone.
#[derive(Debug)]
struct Renamed(NamedGroup);

impl SupportedKxGroup for Renamed {
    fn start(&self) -> Result<Box<dyn ActiveKeyExchange>, Error> {
        let started = provider::X25519MlKem768.start()?;
        let share = match self.0 {
            // The classical half of the hybrid share, a real X25519 share.
            NamedGroup::X25519 => started.pub_key()[1184..].to_vec(),
            _ => started.pub_key().to_vec(),
        };
        Ok(Box::new(RenamedStarted(self.0, share)))
    }
    fn name(&self) -> NamedGroup {
        self.0
    }
}

struct RenamedStarted(NamedGroup, Vec<u8>);

impl ActiveKeyExchange for RenamedStarted {
    fn complete(self: Box<Self>, _: &[u8]) -> Result<SharedSecret, Error> {
        unreachable!("no peer agrees to the group")
    }
    fn pub_key(&self) -> &[u8] {
        &self.1
    }
    fn group(&self) -> NamedGroup {
        self.0
    }
}

static X25519_ALONE: Renamed = Renamed(NamedGroup::X25519);
static P256_HYBRID: Renamed = Renamed(NamedGroup::secp256r1MLKEM768);

/// The one suite under the number of another.
static OTHER_SUITE: Tls13CipherSuite = {
    let mut suite = provider::suite(1 << 24);
    suite.common.suite = CipherSuite::TLS13_CHACHA20_POLY1305_SHA256;
    suite
};

pub(super) fn initiator_of(change: impl FnOnce(&mut CryptoProvider)) -> Initiator {
    let mut provider = Arc::unwrap_or_clone(provider::provider(&provider::SUITE));
    change(&mut provider);
    let schemes = provider
        .signature_verification_algorithms
        .supported_schemes();
    let mut config = ClientConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Offering(schemes)))
        .with_no_client_auth();
    config.enable_sni = false;
    Initiator(Arc::new(config))
}

/// [`NoEvidence`], offering these schemes.
#[derive(Debug)]
struct Offering(Vec<SignatureScheme>);

impl ServerCertVerifier for Offering {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        name: &ServerName<'_>,
        ocsp: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        NoEvidence.verify_server_cert(end_entity, intermediates, name, ocsp, now)
    }
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        NoEvidence.verify_tls12_signature(message, certificate, signed)
    }
    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        NoEvidence.verify_tls13_signature(message, certificate, signed)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.clone()
    }
}

#[test]
fn an_initiator_that_offers_another_group_suite_or_scheme_is_refused() {
    let responder = Responder::new().unwrap();
    for group in [&X25519_ALONE, &P256_HYBRID] {
        // Classical key agreement alone among them (§7.10, "Suite conformance").
        let initiator = initiator_of(|provider| provider.kx_groups = vec![group]);
        let why = refused(open(&initiator, &responder));
        assert!(why.contains("NoKxGroupsInCommon"), "{why}");
    }
    let initiator = initiator_of(|provider| {
        provider.cipher_suites = vec![SupportedCipherSuite::Tls13(&OTHER_SUITE)];
    });
    let why = refused(open(&initiator, &responder));
    assert!(why.contains("NoCipherSuitesInCommon"), "{why}");
    let initiator = initiator_of(|provider| {
        let scheme = SignatureScheme::ECDSA_NISTP256_SHA256;
        let algorithms = &mut provider.signature_verification_algorithms;
        algorithms.mapping = Box::leak(Box::new([(scheme, algorithms.all)]));
    });
    let why = refused(open(&initiator, &responder));
    assert!(why.contains("NoSignatureSchemesInCommon"), "{why}");
    // One that offers the right ones and another beside them is refused too.
    let beside: [fn(&mut CryptoProvider); 3] = [
        |provider| provider.kx_groups = vec![&provider::X25519MlKem768, &X25519_ALONE],
        |provider| {
            provider.cipher_suites = vec![
                SupportedCipherSuite::Tls13(&provider::SUITE),
                SupportedCipherSuite::Tls13(&OTHER_SUITE),
            ];
        },
        |provider| {
            let algorithms = &mut provider.signature_verification_algorithms;
            algorithms.mapping = Box::leak(Box::new([
                (SignatureScheme::ED25519, algorithms.all),
                (SignatureScheme::ECDSA_NISTP256_SHA256, algorithms.all),
            ]));
        },
    ];
    for more in beside {
        let why = refused(open(&initiator_of(more), &responder));
        assert!(
            why.contains("no server certificate chain resolved"),
            "{why}"
        );
    }
}

pub(super) fn responder_of(change: impl FnOnce(&mut CryptoProvider)) -> Responder {
    let mut provider = Arc::unwrap_or_clone(provider::provider(&provider::SUITE));
    change(&mut provider);
    let mut config = ServerConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(One(Arc::new(certificate::fresh().unwrap()))));
    config.send_tls13_tickets = 4;
    config.session_storage = ServerSessionMemoryCache::new(8);
    Responder(Arc::new(config))
}

#[test]
fn a_responder_of_another_group_or_suite_finds_nothing_in_common() {
    let initiator = Initiator::new().unwrap();
    for responder in [
        responder_of(|provider| provider.kx_groups = vec![&X25519_ALONE]),
        responder_of(|provider| {
            provider.cipher_suites = vec![SupportedCipherSuite::Tls13(&OTHER_SUITE)];
        }),
    ] {
        refused(open(&initiator, &responder));
    }
}

/// `bytes` with every `from` made `to`, of the same length; there is at least one.
fn edited(bytes: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let mut out = bytes.to_vec();
    let mut count = 0;
    for at in 0..=out.len() - from.len() {
        if out[at..].starts_with(from) {
            out[at..at + from.len()].copy_from_slice(to);
            count += 1;
        }
    }
    assert!(count > 0, "nothing to change");
    out
}

#[test]
fn another_version_is_refused_by_both_sides() {
    let (initiator, responder) = (Initiator::new().unwrap(), Responder::new().unwrap());
    // `supported_versions` of a ClientHello (RFC 9846 §4.3.1): TLS 1.3 made TLS 1.2.
    let (mut a, mut b) = (initiator.connect().unwrap(), responder.accept().unwrap());
    let hello = sent(&mut a);
    let older = edited(&hello, &hex("002b0003020304"), &hex("002b0003020303"));
    let why = give(&mut b, &older).unwrap_err().to_string();
    assert!(
        why.contains("Tls12NotOffered") || why.contains("Tls13"),
        "{why}"
    );
    // The same in a ServerHello.
    let (mut a, mut b) = (initiator.connect().unwrap(), responder.accept().unwrap());
    give(&mut b, &sent(&mut a)).unwrap();
    let older = edited(&sent(&mut b), &hex("002b00020304"), &hex("002b00020303"));
    assert!(give(&mut a, &older).is_err());
    // And without the extension at all, which is how TLS 1.2 offers itself: its type made one that
    // means nothing.
    let (mut a, mut b) = (initiator.connect().unwrap(), responder.accept().unwrap());
    let hello = sent(&mut a);
    let without = edited(&hello, &hex("002b0003020304"), &hex("fafa0003020304"));
    assert!(give(&mut b, &without).is_err());
    // The offers as they are open.
    open(&initiator, &responder).unwrap();
}

#[test]
fn no_session_is_kept_offered_or_resumed_and_no_early_data_taken() {
    // The responder: no ticket for an initiator that would keep one.
    let responder = Responder::new().unwrap();
    assert_eq!(responder.0.send_tls13_tickets, 0);
    assert_eq!(responder.0.max_early_data_size, 0);
    assert!(!responder.0.session_storage.can_cache());
    let mut keeping = initiator_of(|_| {});
    let config = Arc::get_mut(&mut keeping.0).unwrap();
    config.resumption = Resumption::in_memory_sessions(8);
    config.enable_early_data = true;
    for _ in 0..2 {
        let (mut a, _) = open(&keeping, &responder).unwrap();
        assert_eq!(a.0.handshake_kind(), Some(HandshakeKind::Full));
        let Connection::Client(client) = &mut a.0 else {
            panic!("the client")
        };
        assert_eq!(client.tls13_tickets_received(), 0);
        assert!(client.early_data().is_none());
    }
    // The initiator: tickets from a responder that gives them are not kept, so that its next
    // handshake offers none. The other initiator does resume there, which shows that they are good.
    let giving = responder_of(|_| {});
    let initiator = Initiator::new().unwrap();
    assert!(!initiator.0.enable_early_data);
    for (initiator, second) in [
        (&initiator, HandshakeKind::Full),
        (&keeping, HandshakeKind::Resumed),
    ] {
        for expected in [HandshakeKind::Full, second] {
            let (a, b) = open(initiator, &giving).unwrap();
            assert_eq!(a.0.handshake_kind(), Some(expected));
            assert_eq!(b.0.handshake_kind(), Some(expected));
        }
    }
    // The pre-shared key and the early data that initiator offers now are refused by the
    // responder: a full handshake, and nothing of the early data is taken.
    let mut a = keeping.connect().unwrap();
    let mut b = responder.accept().unwrap();
    exchange(&mut a, &mut b).unwrap();
    assert_eq!(b.0.handshake_kind(), Some(HandshakeKind::Full));
    assert!(received(&mut b).is_empty());
}

// The group.

#[test]
fn a_bad_share_fails_the_exchange() {
    let group = &provider::X25519MlKem768;
    let started = group.start().unwrap();
    let share = started.pub_key().to_vec();
    assert_eq!(share.len(), 1184 + 32);
    let answer = group.start_and_complete(&share).unwrap();
    assert_eq!(answer.pub_key.len(), 1088 + 32);
    let secret = started.complete(&answer.pub_key).unwrap();
    assert_eq!(secret.secret_bytes().len(), 64);
    assert_eq!(secret.secret_bytes(), answer.secret.secret_bytes());
    // Shares of small order (RFC 7748 §6.1), whose secret is zero whatever the other side's key:
    // 0, 1, p - 1, p, p + 1, and the two of order 8.
    for low in [
        "0000000000000000000000000000000000000000000000000000000000000000",
        "0100000000000000000000000000000000000000000000000000000000000000",
        "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
        "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
        "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
        "e0eb7a7c3b41b8ae1656e3faf19fc46ada098deb9c32b1fd866205165f49b800",
        "5f9c95bca3508c24b1d0b1559c83ef5b04445cc4581c8e86d8224eddd09f1157",
    ] {
        let low = hex(low);
        let responders = [&share[..1184], &low].concat();
        assert!(group.start_and_complete(&responders).is_err());
        let initiators = [&answer.pub_key[..1088], &low].concat();
        assert!(group.start().unwrap().complete(&initiators).is_err());
    }
    // Wrong lengths, and an encapsulation key whose first coefficient is above the modulus.
    for length in [0, 32, 1184, 1215] {
        assert!(group.start_and_complete(&share[..length]).is_err());
    }
    assert!(
        group
            .start_and_complete(&[&share[..], &[0]].concat())
            .is_err()
    );
    for length in [0, 32, 1088, 1119] {
        assert!(
            group
                .start()
                .unwrap()
                .complete(&answer.pub_key[..length])
                .is_err()
        );
    }
    let noisy = [&[0xff, 0xff], &share[2..]].concat();
    assert!(group.start_and_complete(&noisy).is_err());
    // A changed ciphertext gives another secret, and no error (FIPS 203's implicit rejection).
    let started = group.start().unwrap();
    let answer = group.start_and_complete(started.pub_key()).unwrap();
    let mut changed = answer.pub_key.clone();
    changed[0] ^= 1;
    let secret = started.complete(&changed).unwrap();
    assert_ne!(secret.secret_bytes(), answer.secret.secret_bytes());
}

#[test]
fn the_groups_secret_is_both_components() {
    // §7.10 "Both components are used": the combiner is the concatenation of RFC 10024, ML-KEM's
    // first, and a change of either changes it.
    let of = |kem: u8, x25519: u8| {
        provider::combine(&[kem; 32], &[x25519; 32])
            .secret_bytes()
            .to_vec()
    };
    assert_eq!(of(1, 2), [[1; 32], [2; 32]].concat());
    assert_ne!(of(1, 2), of(3, 2));
    assert_ne!(of(1, 2), of(1, 3));
}

#[test]
fn a_classical_share_in_the_hybrids_place_is_refused_on_the_wire() {
    // The ClientHello's group made the classical one, its share left as it is.
    let (initiator, responder) = (Initiator::new().unwrap(), Responder::new().unwrap());
    let (mut a, mut b) = (initiator.connect().unwrap(), responder.accept().unwrap());
    let classical = edited(&sent(&mut a), &hex("11ec"), &hex("001d"));
    let why = give(&mut b, &classical).unwrap_err().to_string();
    assert!(
        why.contains(&format!("{:?}", PeerIncompatible::NoKxGroupsInCommon)),
        "{why}"
    );
    // The peer is told, in the alert the responder still has to send.
    let why = give(&mut a, &sent(&mut b)).unwrap_err().to_string();
    assert!(
        why.contains(&format!("{:?}", AlertDescription::HandshakeFailure)),
        "{why}"
    );
}
