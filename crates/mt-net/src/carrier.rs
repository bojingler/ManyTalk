//! What a connection can be made to carry its bytes through (ADR-T01 F row H8, slice
//! tessera-carrier, on the branch TESSERA; TESSERA §6.5.4): the interface between the pool, which
//! has the sockets, and a secure carrier, which has the keys.
//!
//! A [`Carrier`] is one end of one connection without the connection. It does no input or output of
//! its own and never waits: the pool gives it what arrived and sends what it asks to be sent. This
//! crate has no third-party code (ADR-007), so it holds no carrier: the host gives the pool a maker
//! of them ([`Carriers`], [`ServicePool::carry_with`](crate::ServicePool::carry_with)), as
//! `manytalk` gives it `mt-trust`'s TLS 1.3. A pool without one refuses `netSecure`.
//!
//! # What the pool holds to (the module `pool::secured`)
//!
//! - A connection is secured before a byte of it was read or written, once, and for good: from then
//!   on every byte it sends or receives is the carrier's.
//! - No plain byte is taken or given while the handshake runs, whatever the carrier holds, and none
//!   after the carrier failed.
//! - A failure is the connection's: every later operation answers it. What the carrier still wants
//!   sent then — the alert that tells the peer — is sent before the connection closes, as far as
//!   the socket takes it without waiting.
//! - The peer's word that it sends no more ([`Held::Closed`]) is an end of file; a connection that
//!   ends without it is an error, once the bytes that came before are read.

use std::io::{self, Read, Write};

use crate::error::NetError;

/// The length of a connection's binding and of the context it is taken for, in bytes (TESSERA
/// edition 16, R9.4).
pub const BINDING_BYTES: usize = 48;

/// Which end of a connection a carrier is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CarrierRole {
    /// The side that speaks first, normally the one that connected.
    Initiator,
    /// The side that answers, normally the one that accepted.
    Responder,
}

/// The plain bytes a carrier holds for its reader ([`Carrier::held`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held<'a> {
    /// None now.
    Nothing,
    /// These come next, and are not empty; there may be more after them.
    Bytes(&'a [u8]),
    /// None any more: the peer said that it sends no more.
    Closed,
}

/// One end of one connection (the module's documentation).
pub trait Carrier: Send {
    /// Takes carried bytes that arrived, at most what `from` gives in one read, and acts on every
    /// whole record among them: how many it took, `0` when `from` is at its end. The outer error is
    /// `from`'s own ([`io::ErrorKind::WouldBlock`] when it has nothing now), the inner one the
    /// carrier's failure, after which it is over but for [`Carrier::give`]. Called only while
    /// [`Carrier::wants_read`].
    fn take(&mut self, from: &mut dyn Read) -> io::Result<Result<usize, NetError>>;

    /// Gives carried bytes to send, in the order they were sealed: how many `to` took of them. The
    /// rest stay, a record sent in part first. The error is `to`'s own.
    fn give(&mut self, to: &mut dyn Write) -> io::Result<usize>;

    /// Whether bytes from the connection are of use now.
    fn wants_read(&self) -> bool;

    /// Whether there are bytes to send.
    fn wants_write(&self) -> bool;

    /// Whether the handshake is not over.
    fn is_handshaking(&self) -> bool;

    /// The plain bytes that arrived and are next to be read.
    fn held(&mut self) -> Held<'_>;

    /// Forgets the first `count` of the bytes [`Carrier::held`] answered, which were read.
    fn consume(&mut self, count: usize);

    /// Seals plain bytes to send and answers how many it took: fewer than given, or none, while
    /// much waits to be sent. Called only after the handshake.
    fn seal(&mut self, bytes: &[u8]) -> Result<usize, NetError>;

    /// The connection's binding for a context: the same at both ends, at every time, and at no other
    /// connection. Called only after the handshake.
    fn binding(&self, context: &[u8; BINDING_BYTES]) -> Result<[u8; BINDING_BYTES], NetError>;

    /// Changes the keys of both directions. Called only after the handshake.
    fn rekey(&mut self) -> Result<(), NetError>;

    /// Says to the peer that nothing more is sent.
    fn close(&mut self);
}

/// The maker of carriers a host gives its pool.
pub trait Carriers: Send + Sync {
    /// The end `role` of a new connection.
    fn carrier(&self, role: CarrierRole) -> Result<Box<dyn Carrier>, NetError>;
}
