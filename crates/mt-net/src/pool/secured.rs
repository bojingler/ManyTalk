//! A connection that carries its bytes through a [`Carrier`] (ADR-T01 F row H8; slice
//! tessera-carrier): `netSecure`, `netCarrier`, `netExporter`, `netRekey`, and `netRead`,
//! `netWrite`, `netShutdown` and `netClose` on a secured connection.
//!
//! **One lock a connection, never held while waiting.** The carrier's state, both directions of it,
//! is one value behind one lock ([`Secured`]). An operation takes the lock, moves what the socket
//! gives and takes at once ([`State::turn`]; the socket is non-blocking from `netSecure` on),
//! looks at what it came for, and lets the lock go before it waits, outside it, for the socket in
//! slices of [`WAIT_SLICE`]. So a read that waits for the peer holds no write up, and the other way
//! round. The bytes to send go from the carrier straight to the socket: a record sent in part stays
//! the carrier's first, and records leave in the order they were sealed, whichever thread sends.
//!
//! **Any operation moves the connection on.** No thread waits for a handshake alone: each read,
//! write, look (`netCarrier`) and wait (`netReady`) on the connection takes the handshake as far as
//! the bytes that arrived take it, and sends what an earlier operation could not.
//!
//! **Beyond loopback nothing is plain** (TESSERA's decision T70; ADR-008). A line whose
//! connection goes beyond loopback has no plain use at all ([`Line::plain`]): it takes a carrier,
//! or the first plain operation on it closes the connection. Every plain read, write and shutdown
//! asks the line first, so the rule stands in one place.
//!
//! On Windows a secured write needs no send timeout (ADR-024 B.12): a non-blocking send that would
//! block has taken nothing, so what was sent is always known.

use std::sync::OnceLock;

use mt_platform::SocketSet;

use super::*;
use crate::carrier::{Carrier, Held};

/// How often one [`State::turn`] reads the socket at most, so that a peer that sends without end
/// keeps no lock.
const TURNS: usize = 16;

/// How many plain bytes a read gathers at most under one lock.
const GATHER: usize = 1 << 18;

/// How many plain bytes a write seals before it lets the socket take them.
const SEAL: usize = 1 << 16;

/// How many rekeyings may follow each other with nothing written between them; one more is answered
/// without another. A peer takes a longer row of them for an attack (rustls: 32).
const REKEYS_UNUSED: u32 = 16;

/// How far a connection's carrier is (`netCarrier`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carrying {
    /// It has none: its bytes are plain.
    Plain,
    /// Its handshake runs.
    Handshaking,
    /// Its handshake is over.
    Secured,
    /// It was begun ([`Operation::Begin`]) and was refused, or was not made in its time.
    NotMade,
}

/// What a connection's bytes go through: nothing, until `netSecure` gives it a carrier.
pub(super) struct Line {
    /// Whether the connection goes beyond loopback, so that no plain byte may pass over it.
    exposed: bool,
    plain: Mutex<PlainUse>,
    secured: OnceLock<Secured>,
}

/// Why an operation on a connection is no plain one ([`Line::plain`]).
pub(super) enum NotPlain<'a> {
    /// The connection has a carrier, whose side the operation is for.
    Secured(&'a Secured),
    /// It has none and goes beyond loopback: the operation fails, and the connection with it.
    Refused,
}

/// The plain use of a connection, which a carrier must not follow nor meet.
struct PlainUse {
    /// The plain operations that run now.
    running: usize,
    /// Whether a plain byte was, or may have been, read or written.
    used: bool,
}

/// A plain operation on a connection while it runs ([`Line::plain`]).
pub(super) struct Plain<'a>(&'a Line);

impl Plain<'_> {
    /// A plain byte was, or may have been, read or written.
    pub(super) fn used(&self) {
        lock(&self.0.plain).used = true;
    }
}

impl Drop for Plain<'_> {
    fn drop(&mut self) {
        lock(&self.0.plain).running -= 1;
    }
}

impl Line {
    /// A plain line, of which bytes were read already when `used`; one that takes nothing but a
    /// carrier when `exposed`.
    pub(super) fn new(used: bool, exposed: bool) -> Line {
        Line {
            exposed,
            plain: Mutex::new(PlainUse { running: 0, used }),
            secured: OnceLock::new(),
        }
    }

    /// The carrier's side, once there is one.
    pub(super) fn secured(&self) -> Option<&Secured> {
        self.secured.get()
    }

    /// Begins a plain operation, or answers why it is none: the carrier's side, which the operation
    /// is for then, or the refusal of a connection that goes beyond loopback.
    pub(super) fn plain(&self) -> Result<Plain<'_>, NotPlain<'_>> {
        let mut plain = lock(&self.plain);
        if let Some(secured) = self.secured.get() {
            return Err(NotPlain::Secured(secured));
        }
        if self.exposed {
            return Err(NotPlain::Refused);
        }
        plain.running += 1;
        Ok(Plain(self))
    }

    /// Gives the line a carrier, which speaks first over `stream` if it is the initiator's. Refused
    /// when the line has one, and when a plain byte went over it or may be about to: what either
    /// side said before the handshake was said to anyone.
    fn secure(
        &self,
        stream: &TcpStream,
        make: impl FnOnce() -> Result<Box<dyn Carrier>, NetError>,
    ) -> Result<(), NetError> {
        let refused = |why| Err(NetError::new(NetErrorKind::InvalidArgument, why));
        let plain = lock(&self.plain);
        if self.secured.get().is_some() {
            return refused("the connection is secured already");
        }
        if plain.used {
            return refused("a connection is secured before a byte of it is read or written");
        }
        if plain.running > 0 {
            return refused("a connection is not secured while it is read or written");
        }
        let carrier = make()?;
        stream.set_nonblocking(true)?;
        let secured = self.secured.get_or_init(|| Secured::new(carrier));
        drop(plain);
        lock(&secured.state).turn(stream);
        Ok(())
    }
}

/// A secured connection's state, both directions of it.
pub(super) struct Secured {
    state: Mutex<State>,
}

struct State {
    carrier: Box<dyn Carrier>,
    /// Why the carrier failed, the handshake among it: every later operation's answer.
    failed: Option<NetError>,
    /// Why the connection ended without the peer's word: a later operation's answer, a read's only
    /// once the bytes that came before are read.
    cut: Option<NetError>,
    /// Whether this side said that it sends no more.
    closed: bool,
    /// Whether the socket's sending direction is to be closed once all is sent (`netShutdown`).
    half_close: bool,
    /// Whether an operation has seen that the handshake is over; until then `netReady` reports it.
    seen: bool,
    /// How often the keys were changed since a byte was last sealed.
    unused_rekeys: u32,
}

/// What an operation waits for of the socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Interest {
    pub(super) read: bool,
    pub(super) write: bool,
}

fn sending_closed() -> NetError {
    NetError::new(
        NetErrorKind::ConnectionClosed,
        "the connection's sending direction is closed",
    )
}

impl State {
    /// Sends what waits to be sent and takes what arrived, as far as the socket goes at once.
    fn turn(&mut self, stream: &TcpStream) {
        self.flush(stream);
        for _ in 0..TURNS {
            if self.failed.is_some() || self.cut.is_some() || !self.carrier.wants_read() {
                break;
            }
            let mut from = stream;
            match self.carrier.take(&mut from) {
                Ok(Ok(0)) => {
                    self.cut = Some(NetError::new(
                        NetErrorKind::ConnectionClosed,
                        "the connection ended without the peer's word that it sends no more",
                    ));
                }
                Ok(Ok(_)) => self.flush(stream),
                Ok(Err(error)) => {
                    self.failed = Some(error);
                    // The alert that tells the peer.
                    self.flush(stream);
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) => self.cut = Some(error.into()),
            }
        }
        // A handshake that is cut off has failed.
        if self.failed.is_none() && self.carrier.is_handshaking() {
            self.failed.clone_from(&self.cut);
        }
    }

    /// Sends what waits to be sent, as far as the socket takes it at once.
    fn flush(&mut self, stream: &TcpStream) {
        if self.cut.is_some() {
            return;
        }
        let mut to = stream;
        while self.carrier.wants_write() {
            match self.carrier.give(&mut to) {
                Ok(0) => return,
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return,
                Err(error) => {
                    // The peer is gone; what it said before it went may still be there to read.
                    self.lost(stream, error.into());
                    return;
                }
            }
        }
        if self.half_close {
            self.half_close = false;
            // A connection the peer closed already refuses it, which is of no consequence.
            let _ = stream.shutdown(net::Shutdown::Write);
        }
    }

    /// A send failed with `error`: what arrived before is taken, then the connection has ended.
    fn lost(&mut self, stream: &TcpStream, error: NetError) {
        for _ in 0..TURNS {
            if self.failed.is_some() || !self.carrier.wants_read() {
                break;
            }
            let mut from = stream;
            match self.carrier.take(&mut from) {
                Ok(Ok(0)) => break,
                Ok(Ok(_)) => {}
                Ok(Err(refused)) => self.failed = Some(refused),
                Err(again) if again.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        self.cut = Some(error);
    }

    /// Whether the handshake is over; the carrier's failure when it failed. An operation asks it,
    /// and has seen the handshake's end then.
    fn is_open(&mut self) -> Result<bool, NetError> {
        if let Some(error) = &self.failed {
            return Err(error.clone());
        }
        let open = !self.carrier.is_handshaking();
        self.seen |= open;
        Ok(open)
    }

    /// As [`State::is_open`], for an operation that sends: also the failure of a connection cut off.
    fn is_sending(&mut self) -> Result<bool, NetError> {
        let open = self.is_open()?;
        if let Some(error) = &self.cut {
            return Err(error.clone());
        }
        if self.closed {
            return Err(sending_closed());
        }
        Ok(open)
    }

    /// Up to `max` plain bytes that arrived, `None` when there are none yet, empty at the peer's
    /// end of file. Refused after a failure, and when the connection was cut off once what came
    /// before is read.
    fn read(&mut self, stream: &TcpStream, max: usize) -> Result<Option<Vec<u8>>, NetError> {
        let max = max.min(GATHER);
        let mut read = Vec::new();
        loop {
            self.turn(stream);
            let open = match self.is_open() {
                Ok(open) => open,
                // Bytes read under this very lock came before the failure and are answered; the
                // next operation answers it.
                Err(_) if !read.is_empty() => return Ok(Some(read)),
                Err(error) => return Err(error),
            };
            if !open {
                return Ok(None);
            }
            let before = read.len();
            loop {
                match self.carrier.held() {
                    Held::Bytes(bytes) if read.len() < max => {
                        let count = bytes.len().min(max - read.len());
                        read.extend_from_slice(&bytes[..count]);
                        self.carrier.consume(count);
                    }
                    Held::Closed if read.is_empty() => return Ok(Some(read)),
                    _ => break,
                }
            }
            if read.len() == max || (read.len() == before && !read.is_empty()) {
                return Ok(Some(read));
            }
            if read.len() == before {
                return match &self.cut {
                    Some(error) => Err(error.clone()),
                    None => Ok(None),
                };
            }
        }
    }

    /// What the socket has to do for the connection to go on.
    fn interest(&self) -> Interest {
        Interest {
            read: self.carrier.wants_read(),
            write: self.carrier.wants_write(),
        }
    }

    /// Whether `netReady` reports the connection: bytes to read, an end, a failure, or a handshake
    /// that is over and that no operation has seen yet.
    fn is_ready(&mut self) -> bool {
        self.failed.is_some()
            || self.cut.is_some()
            || (!self.carrier.is_handshaking()
                && (!self.seen || self.carrier.held() != Held::Nothing))
    }
}

impl Secured {
    fn new(carrier: Box<dyn Carrier>) -> Secured {
        Secured {
            state: Mutex::new(State {
                carrier,
                failed: None,
                cut: None,
                closed: false,
                half_close: false,
                seen: false,
                unused_rekeys: 0,
            }),
        }
    }

    /// For `netReady`: `None` when the connection is ready, else what to ask the socket for. With
    /// `moved`, the socket was reported and is taken as far as it goes first. What waits to be sent
    /// goes out in either case: a connection that is ready is asked nothing of its socket, and as
    /// long as nobody reads what stands on it no other operation may come, while the peer waits for
    /// the end of what was sealed.
    pub(super) fn look(&self, stream: &TcpStream, moved: bool) -> Option<Interest> {
        let mut state = lock(&self.state);
        if moved {
            state.turn(stream);
        } else {
            state.flush(stream);
        }
        (!state.is_ready()).then(|| state.interest())
    }

    /// The end of the connection by this side: its last word, as far as the socket takes it at once.
    pub(super) fn end(&self, stream: &TcpStream) {
        let mut state = lock(&self.state);
        if state.failed.is_none() && !state.closed {
            state.closed = true;
            state.carrier.close();
        }
        state.flush(stream);
    }

    fn shut_down(&self, stream: &TcpStream) -> Result<(), NetError> {
        let mut state = lock(&self.state);
        if let Some(error) = state.failed.as_ref().or(state.cut.as_ref()) {
            return Err(error.clone());
        }
        if !state.closed {
            state.closed = true;
            state.half_close = true;
            state.carrier.close();
        }
        state.flush(stream);
        Ok(())
    }
}

/// Waits at most `slice` for what `interest` asks of `stream`.
fn wait_for(stream: &TcpStream, interest: Interest, slice: Duration) -> Result<(), NetError> {
    let mut set = SocketSet::new();
    if interest.read || interest.write {
        set.add_stream(stream, interest.read, interest.write);
    }
    set.wait(slice)?;
    Ok(())
}

impl Shared {
    /// `netSecure`: gives the connection a carrier and starts its handshake.
    pub(super) fn secure(&self, handle: Handle, role: CarrierRole) -> Result<Outcome, NetError> {
        if !self.secure_attempt(handle, role)? {
            let (stream, _, line) = lock(&self.handles).connection(handle)?;
            self.give_carrier(&stream, &line, role)?;
        }
        Ok(Outcome::Secured)
    }

    /// Gives the connection over `stream` the end `role` of a carrier.
    pub(super) fn give_carrier(
        &self,
        stream: &TcpStream,
        line: &Line,
        role: CarrierRole,
    ) -> Result<(), NetError> {
        line.secure(stream, || self.maker()?.carrier(role))
    }

    /// The host's maker of carriers.
    pub(super) fn maker(&self) -> Result<Arc<dyn Carriers>, NetError> {
        lock(&self.carriers).clone().ok_or_else(|| {
            NetError::new(
                NetErrorKind::Unsupported,
                "this host carries no secured connection",
            )
        })
    }

    /// `netCarrier`: how far the connection's carrier is, taken further by what arrived.
    pub(super) fn carrying(&self, handle: Handle) -> Result<Outcome, NetError> {
        if self.was_not_made(handle) {
            return Ok(Outcome::Carrying(Carrying::NotMade));
        }
        if let Stage::Under { secured } = self.settle(handle)? {
            return Ok(Outcome::Carrying(if secured {
                Carrying::Handshaking
            } else {
                Carrying::Plain
            }));
        }
        let (stream, _, line) = lock(&self.handles).connection(handle)?;
        let Some(secured) = line.secured() else {
            return Ok(Outcome::Carrying(Carrying::Plain));
        };
        let mut state = lock(&secured.state);
        state.turn(&stream);
        Ok(Outcome::Carrying(if state.is_open()? {
            Carrying::Secured
        } else {
            Carrying::Handshaking
        }))
    }

    /// Runs `act` on the carrier of a connection whose handshake is over, and sends what it left to
    /// be sent.
    fn on_carrier<T>(
        &self,
        handle: Handle,
        act: impl FnOnce(&mut State) -> Result<T, NetError>,
    ) -> Result<T, NetError> {
        self.is_made(handle)?;
        let (stream, _, line) = lock(&self.handles).connection(handle)?;
        let secured = line.secured().ok_or_else(|| {
            NetError::new(
                NetErrorKind::InvalidArgument,
                "the connection is not secured",
            )
        })?;
        let mut state = lock(&secured.state);
        state.turn(&stream);
        if !state.is_sending()? {
            return Err(NetError::new(
                NetErrorKind::InvalidArgument,
                "the connection's handshake is not over",
            ));
        }
        let answer = act(&mut state)?;
        state.flush(&stream);
        Ok(answer)
    }

    /// `netExporter`: the connection's binding for `context`.
    pub(super) fn binding(
        &self,
        handle: Handle,
        context: &[u8; BINDING_BYTES],
    ) -> Result<Outcome, NetError> {
        self.on_carrier(handle, |state| state.carrier.binding(context))
            .map(Outcome::Binding)
    }

    /// `netRekey`: changes the connection's keys in both directions, unless they were changed often
    /// since a byte was last written ([`REKEYS_UNUSED`]).
    pub(super) fn rekey(&self, handle: Handle) -> Result<Outcome, NetError> {
        self.on_carrier(handle, |state| {
            if state.unused_rekeys < REKEYS_UNUSED {
                state.carrier.rekey()?;
                state.unused_rekeys += 1;
            }
            Ok(Outcome::Rekeyed)
        })
    }

    /// `netRead` on a secured connection: as on a plain one, except that it looks once even when its
    /// time is zero.
    pub(super) fn read_secured(
        &self,
        secured: &Secured,
        (handle, stream, closed): (Handle, &TcpStream, &AtomicBool),
        max: usize,
        timeout: Option<Duration>,
    ) -> Result<Outcome, NetError> {
        let deadline = timeout.map(|timeout| Instant::now() + timeout);
        loop {
            self.still_open(handle, closed)?;
            let interest = {
                let mut state = lock(&secured.state);
                if let Some(bytes) = state.read(stream, max)? {
                    return Ok(Outcome::Data(bytes));
                }
                state.interest()
            };
            let Some(left) = remaining(deadline) else {
                return Ok(Outcome::ReadTimedOut);
            };
            wait_for(stream, interest, slice(left, WAIT_SLICE))?;
        }
    }

    /// `netWrite` on a secured connection: waits for the handshake's end within its time, seals
    /// `bytes` a part at a time, each once the socket has taken what was sealed before, and answers
    /// how many it sealed once the socket has taken them all. At its deadline it answers the count
    /// sealed: they are the peer's, and what the socket has not taken of them goes out with the next
    /// operation on the connection.
    pub(super) fn write_secured(
        &self,
        secured: &Secured,
        (handle, stream, closed): (Handle, &TcpStream, &AtomicBool),
        bytes: &[u8],
        timeout: Option<Duration>,
    ) -> Result<Outcome, NetError> {
        let deadline = timeout.map(|timeout| Instant::now() + timeout);
        let mut written = 0;
        loop {
            self.still_open(handle, closed)?;
            let interest = {
                let mut state = lock(&secured.state);
                state.turn(stream);
                while state.is_sending()? && !state.carrier.wants_write() {
                    if written == bytes.len() {
                        return Ok(Outcome::Written(written));
                    }
                    let end = bytes.len().min(written + SEAL);
                    let count = state.carrier.seal(&bytes[written..end])?;
                    if count == 0 {
                        break;
                    }
                    written += count;
                    state.unused_rekeys = 0;
                    state.flush(stream);
                }
                state.interest()
            };
            let Some(left) = remaining(deadline) else {
                return Ok(Outcome::Written(written));
            };
            wait_for(stream, interest, slice(left, WAIT_SLICE))?;
        }
    }

    /// Fails when `closed` says that the handle was closed, or when the pool stops.
    fn still_open(&self, handle: Handle, closed: &AtomicBool) -> Result<(), NetError> {
        if closed.load(Ordering::Acquire) {
            return Err(NetError::invalid_handle(handle.0));
        }
        if self.stopping.load(Ordering::Acquire) {
            return Err(pool_shut_down());
        }
        Ok(())
    }

    /// `netShutdown`: closes the sending direction, a secured connection's after its last word.
    pub(super) fn shut_down(&self, handle: Handle) -> Result<Outcome, NetError> {
        self.is_made(handle)?;
        let (stream, _, line) = lock(&self.handles).connection(handle)?;
        match line.plain() {
            Ok(plain) => {
                plain.used();
                stream.shutdown(net::Shutdown::Write)?;
            }
            Err(NotPlain::Refused) => return Err(self.refuse_plain(handle)),
            Err(NotPlain::Secured(secured)) => secured.shut_down(&stream)?,
        }
        Ok(Outcome::ShutDown)
    }
}
