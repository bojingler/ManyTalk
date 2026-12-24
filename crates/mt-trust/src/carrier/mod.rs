//! The carrier of a secure channel: TLS 1.3 with one of everything (TESSERA §6.5.4; edition 17's
//! R9.4).
//!
//! A [`Carrier`] is one end of one connection, without the connection: bytes that arrived go in
//! ([`Carrier::read_tls`]), bytes to send come out ([`Carrier::write_tls`]), and whoever has the
//! socket moves them. [`Initiator`] and [`Responder`] make its two ends. Neither takes an option:
//!
//! | R9.4 | Here |
//! |---|---|
//! | TLS 1.3 alone | the library is built without TLS 1.2, and both ends name the one version |
//! | group `X25519MLKEM768`, suite `TLS_AES_256_GCM_SHA384` | the provider holds nothing else, and the responder refuses an initiator that offers anything beside them |
//! | signature scheme `ed25519` | the only one signed with, offered and accepted |
//! | no early data, no pre-shared key, no resumption | the initiator keeps no session; the responder gives no ticket, keeps no session and accepts no early data |
//! | the responder's certificate is self-signed over a key made for the carrier | made with the [`Responder`], from fresh entropy, and in no key directory, so it is no credential's |
//! | the initiator takes nothing in it as evidence | it checks the handshake's signature by the certificate's key and nothing else, and no function answers the certificate |
//! | no client certificate | the responder asks for none |
//! | rekeying by `KeyUpdate`, at least every 2^24 records | the suite's limit; [`Carrier::rekey`] for the hourly one |
//!
//! **The carrier proves nothing about the peer** (§6.5.4 "Carrier"): whoever completes the handshake
//! is anyone. Authority comes from the composite proofs above it, over [`Carrier::binding`], which
//! differs between any two connections.
//!
//! The library's process-wide default provider is never installed nor read.

mod certificate;
mod provider;

use std::fmt;
use std::io::{self, BufRead, Read, Write};
use std::sync::{Arc, Mutex, PoisonError};

use mt_net::{CarrierRole, Held, NetError, NetErrorKind};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::{ClientHello, ResolvesServerCert};
use rustls::sign::CertifiedKey;
use rustls::{
    ClientConfig, ClientConnection, Connection, DigitallySignedStruct, Error, NamedGroup,
    ServerConfig, ServerConnection, SignatureScheme, Tls13CipherSuite,
};

use crate::TrustError;

/// The length of a channel's binding, in bytes.
pub const BINDING_BYTES: usize = 48;

/// The label of the exporter a binding is taken from (R9.4).
const BINDING_LABEL: &[u8] = b"EXPORTER-TESSERA-TS1-channel";

/// The name the library wants of a server: sent to no one, since the initiator sends no name.
const NO_NAME: &str = certificate::NAME;

fn carrier_error(error: Error) -> TrustError {
    TrustError::Carrier(error.to_string())
}

/// The side that connects: the TLS client.
#[derive(Clone)]
pub struct Initiator(Arc<ClientConfig>);

impl Initiator {
    /// The one configuration there is.
    pub fn new() -> Result<Initiator, TrustError> {
        Initiator::with_suite(&provider::SUITE)
    }

    fn with_suite(suite: &'static Tls13CipherSuite) -> Result<Initiator, TrustError> {
        let mut config = ClientConfig::builder_with_provider(provider::provider(suite))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(carrier_error)?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(NoEvidence))
            .with_no_client_auth();
        config.resumption = rustls::client::Resumption::disabled();
        config.enable_early_data = false;
        config.enable_sni = false;
        Ok(Initiator(Arc::new(config)))
    }

    /// The initiator's end of a new connection.
    pub fn connect(&self) -> Result<Carrier, TrustError> {
        let name = ServerName::try_from(NO_NAME).expect("a DNS name");
        ClientConnection::new(Arc::clone(&self.0), name)
            .map(|connection| Carrier(connection.into()))
            .map_err(carrier_error)
    }
}

/// The side that accepts: the TLS server, with the certificate key it made for its connections.
#[derive(Clone)]
pub struct Responder(Arc<ServerConfig>);

impl Responder {
    /// The one configuration there is, over a certificate key made now.
    pub fn new() -> Result<Responder, TrustError> {
        Responder::with(&provider::SUITE, certificate::fresh()?)
    }

    fn with(suite: &'static Tls13CipherSuite, key: CertifiedKey) -> Result<Responder, TrustError> {
        let mut config = ServerConfig::builder_with_provider(provider::provider(suite))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(carrier_error)?
            .with_no_client_auth()
            .with_cert_resolver(Arc::new(One(Arc::new(key))));
        config.send_tls13_tickets = 0;
        config.session_storage = Arc::new(rustls::server::NoServerSessionStorage {});
        config.max_early_data_size = 0;
        Ok(Responder(Arc::new(config)))
    }

    /// The responder's end of a new connection.
    pub fn accept(&self) -> Result<Carrier, TrustError> {
        ServerConnection::new(Arc::clone(&self.0))
            .map(|connection| Carrier(connection.into()))
            .map_err(carrier_error)
    }
}

/// One end of one connection (the module's documentation). After an error it is over: what
/// [`Carrier::write_tls`] still gives is the alert that tells the peer.
pub struct Carrier(Connection);

impl Carrier {
    /// Takes TLS bytes that arrived, at most what `from` gives in one read, and acts on every whole
    /// record among them; `Ok(0)` when `from` is at its end. The plain bytes they held are
    /// [`Carrier::reader`]'s, and are to be taken before more is read: while
    /// [`Carrier::wants_read`] is false this is an error of the outer kind.
    pub fn read_tls(&mut self, from: &mut dyn Read) -> io::Result<Result<usize, TrustError>> {
        let count = self.0.read_tls(from)?;
        Ok(self
            .0
            .process_new_packets()
            .map(|_| count)
            .map_err(carrier_error))
    }

    /// Gives TLS bytes to send, as much as `to` takes in one write.
    pub fn write_tls(&mut self, to: &mut dyn Write) -> io::Result<usize> {
        self.0.write_tls(to)
    }

    /// Whether there are TLS bytes to send.
    pub fn wants_write(&self) -> bool {
        self.0.wants_write()
    }

    /// Whether TLS bytes are to be read: not while plain bytes wait to be taken.
    pub fn wants_read(&self) -> bool {
        self.0.wants_read()
    }

    /// Whether the handshake is not over. Nothing is written before it is.
    pub fn is_handshaking(&self) -> bool {
        self.0.is_handshaking()
    }

    /// The plain bytes that arrived: [`io::ErrorKind::WouldBlock`] while there are none, `Ok(0)`
    /// once the peer closed the channel, and [`io::ErrorKind::UnexpectedEof`] when its connection
    /// ended without a word.
    pub fn reader(&mut self) -> impl BufRead + '_ {
        self.0.reader()
    }

    /// Takes plain bytes to send, once the handshake is over; the count taken may be less than the
    /// bytes given while [`Carrier::write_tls`] has much to give.
    pub fn send(&mut self, bytes: &[u8]) -> Result<usize, TrustError> {
        if self.is_handshaking() {
            return Err(TrustError::Argument(
                "nothing is sent on a carrier before its handshake is over",
            ));
        }
        self.0
            .writer()
            .write(bytes)
            .map_err(|error| TrustError::Carrier(error.to_string()))
    }

    /// The binding of this connection for a context, `H(TCE(CHCTX))` (R9.4): the same at both
    /// ends, at every time, and at no other connection. Only once the handshake is over.
    pub fn binding(&self, context: &[u8; 48]) -> Result<[u8; BINDING_BYTES], TrustError> {
        if self.is_handshaking() {
            return Err(TrustError::Argument(
                "a carrier has no binding before its handshake is over",
            ));
        }
        self.0
            .export_keying_material([0; BINDING_BYTES], BINDING_LABEL, Some(context))
            .map_err(carrier_error)
    }

    /// Changes the keys of both directions (`KeyUpdate`, the peer's asked for), without a word on
    /// who the peer is (§6.5.4 "Rekeying is not renewal").
    pub fn rekey(&mut self) -> Result<(), TrustError> {
        self.0.refresh_traffic_keys().map_err(carrier_error)
    }

    /// Tells the peer that nothing more is sent.
    pub fn close(&mut self) {
        self.0.send_close_notify();
    }
}

impl fmt::Debug for Carrier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Carrier")
    }
}

fn net_error(error: TrustError) -> NetError {
    NetError::new(NetErrorKind::Carrier, error.to_string())
}

/// A connection of `mt-net` carries its bytes through this (`netSecure`; ADR-T01 F row H8). What the
/// pool holds to around it is `mt_net::carrier`'s.
impl mt_net::Carrier for Carrier {
    fn take(&mut self, from: &mut dyn Read) -> io::Result<Result<usize, NetError>> {
        Ok(self.read_tls(from)?.map_err(net_error))
    }

    fn give(&mut self, to: &mut dyn Write) -> io::Result<usize> {
        self.write_tls(to)
    }

    fn wants_read(&self) -> bool {
        Carrier::wants_read(self)
    }

    fn wants_write(&self) -> bool {
        Carrier::wants_write(self)
    }

    fn is_handshaking(&self) -> bool {
        Carrier::is_handshaking(self)
    }

    fn held(&mut self) -> Held<'_> {
        // An end without the peer's word is an error here and nothing there: the pool, which has
        // the socket, sees that end itself.
        match self.0.reader().into_first_chunk() {
            Ok([]) => Held::Closed,
            Ok(bytes) => Held::Bytes(bytes),
            Err(_) => Held::Nothing,
        }
    }

    fn consume(&mut self, count: usize) {
        self.reader().consume(count);
    }

    fn seal(&mut self, bytes: &[u8]) -> Result<usize, NetError> {
        self.send(bytes).map_err(net_error)
    }

    fn binding(&self, context: &[u8; BINDING_BYTES]) -> Result<[u8; BINDING_BYTES], NetError> {
        Carrier::binding(self, context).map_err(net_error)
    }

    fn rekey(&mut self) -> Result<(), NetError> {
        Carrier::rekey(self).map_err(net_error)
    }

    fn close(&mut self) {
        Carrier::close(self);
    }
}

/// The two ends of a process's secured connections, as its pool's maker of carriers
/// (`mt_net::ServicePool::carry_with`): one [`Initiator`] and one [`Responder`], each made with the
/// first connection that needs it, so that a process that secures none makes no certificate key.
#[derive(Default)]
pub struct Pair {
    initiator: Mutex<Option<Initiator>>,
    responder: Mutex<Option<Responder>>,
}

/// The value in `cell`, made and kept there when it is the first asked for; a failure is not kept.
fn once<T: Clone>(
    cell: &Mutex<Option<T>>,
    make: impl FnOnce() -> Result<T, TrustError>,
) -> Result<T, TrustError> {
    let mut kept = cell.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(value) = &*kept {
        return Ok(value.clone());
    }
    Ok(kept.insert(make()?).clone())
}

impl mt_net::Carriers for Pair {
    fn carrier(&self, role: CarrierRole) -> Result<Box<dyn mt_net::Carrier>, NetError> {
        match role {
            CarrierRole::Initiator => {
                once(&self.initiator, Initiator::new).and_then(|initiator| initiator.connect())
            }
            CarrierRole::Responder => {
                once(&self.responder, Responder::new).and_then(|responder| responder.accept())
            }
        }
        .map(|carrier| Box::new(carrier) as Box<dyn mt_net::Carrier>)
        .map_err(net_error)
    }
}

/// The initiator's judgement of a certificate: none. The handshake's own signature is checked by the
/// key the certificate holds, which shows that the responder has that key, and who that is remains
/// open (R9.4: "MUST NOT take anything in it as evidence of identity").
#[derive(Debug)]
struct NoEvidence;

impl ServerCertVerifier for NoEvidence {
    fn verify_server_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Err(Error::General("the carrier is TLS 1.3 alone".to_string()))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            certificate,
            signed,
            &provider::VERIFICATION,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ED25519]
    }
}

/// The responder's one certificate, for an initiator that offers nothing beside the suite.
///
/// The library refuses one that offers no algorithm of the suite, and would serve one that offers
/// another beside it. That one is refused here: §7.10 ("Suite conformance") wants a peer refused
/// that offers an algorithm outside the suite, and R9.4 has both sides offer the one group and the
/// one cipher suite only.
#[derive(Debug)]
struct One(Arc<CertifiedKey>);

impl ResolvesServerCert for One {
    fn resolve(&self, hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        let groups = hello.named_groups().unwrap_or_default();
        let more = offers_beside(groups, &NamedGroup::X25519MLKEM768)
            || offers_beside(hello.cipher_suites(), &provider::SUITE.common.suite)
            || offers_beside(hello.signature_schemes(), &SignatureScheme::ED25519);
        (!more).then(|| Arc::clone(&self.0))
    }
}

/// Whether `offered` holds `ours` and something beside it.
fn offers_beside<T: PartialEq>(offered: &[T], ours: &T) -> bool {
    offered.len() > 1 && offered.contains(ours)
}

#[cfg(test)]
mod sockets;
#[cfg(test)]
mod tests;
