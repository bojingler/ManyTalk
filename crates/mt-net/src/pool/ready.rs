//! `netReady`: one wait for the first of many handles (ADR-T01 F row H7; slice tessera-carrier).
//!
//! An image that serves a thousand connections cannot give each a pool thread to wait in. It gives
//! one operation all of them, and gets the places of those that can be read now. The operation asks
//! what each connection holds already — bytes an admission or a carrier has, an end, a failure —,
//! then the system about all sockets at once ([`SocketSet`]), in slices of
//! [`WAIT_SLICE`], so that a handle another thread closes and the pool's stop are seen. A secured
//! connection the system reports is taken as far as it goes, which may be no plain byte yet: part of
//! a record, or of the handshake. The wait goes on then, and the image never hears of it.

use mt_platform::SocketSet;

use super::secured::Interest;
use super::*;

/// The most handles one `netReady` takes: TESSERA's 1,024 open channels and 64 pending ones
/// (§6.5.4), and listeners beside them.
pub const MAX_READY_HANDLES: usize = 1_200;

/// A handle of the wait.
enum Waited {
    /// Ready by what the handle table knows: the handle is not open, which is an end as a
    /// connection's end of file is, or an admission read bytes of it that are there to read.
    Ready,
    Connection {
        stream: Arc<TcpStream>,
        closed: Arc<AtomicBool>,
        line: Arc<Line>,
    },
    Listener {
        listener: Arc<TcpListener>,
        closed: Arc<AtomicBool>,
        /// Whether it accepts only while a pending place is free.
        pending: bool,
    },
    /// A connection that is being made (the module `attempt`), which says nothing by a socket.
    Attempt(Handle),
}

impl HandleTable {
    /// What `netReady` waits for at `handle`. A listener under a handshake or an admission is
    /// refused: a connection in its backlog says nothing of what its accept will answer.
    fn waited(&self, handle: Handle) -> Result<Waited, NetError> {
        if let Some(entry) = self.listeners.get(&handle.0) {
            let pending = match &entry.gate {
                None => false,
                Some(Gate::Pending(_)) => true,
                Some(Gate::Handshake(_) | Gate::Admission(_)) => {
                    return Err(NetError::new(
                        NetErrorKind::InvalidArgument,
                        "a listener that holds its connections until they have sent something is \
                         waited for by its accept alone",
                    ));
                }
            };
            return Ok(Waited::Listener {
                listener: Arc::clone(&entry.listener),
                closed: Arc::clone(&entry.closed),
                pending,
            });
        }
        if self.attempts.contains_key(&handle.0) {
            return Ok(Waited::Attempt(handle));
        }
        Ok(match self.connections.get(&handle.0) {
            Some(entry) if lock(&entry.prefix).is_empty() => Waited::Connection {
                stream: Arc::clone(&entry.stream),
                closed: Arc::clone(&entry.closed),
                line: Arc::clone(&entry.line),
            },
            _ => Waited::Ready,
        })
    }
}

impl Waited {
    /// `None` when the handle is ready by what the pool knows, else what to ask the system; a
    /// connection the system `reported` is taken further first. A plain connection it reported can
    /// be read, and a listener has a connection to accept.
    fn look(&self, reported: bool, places: &Pending) -> Option<Interest> {
        let read = |read| Interest { read, write: false };
        match self {
            Waited::Ready => None,
            Waited::Connection {
                stream,
                closed,
                line,
            } => {
                if closed.load(Ordering::Acquire) {
                    return None;
                }
                match line.secured() {
                    Some(secured) => secured.look(stream, reported),
                    None => (!reported).then(|| read(true)),
                }
            }
            Waited::Listener {
                closed, pending, ..
            } => {
                if closed.load(Ordering::Acquire) {
                    return None;
                }
                let free = !pending || places.has_place();
                (!(reported && free)).then(|| read(free))
            }
            Waited::Attempt(_) => Some(read(false)),
        }
    }

    /// Adds the handle to `set` for `interest` and answers its place there, `None` when there is
    /// nothing to ask.
    fn ask<'a>(&'a self, set: &mut SocketSet<'a>, interest: Interest) -> Option<usize> {
        let Interest { read, write } = interest;
        match self {
            Waited::Connection { stream, .. } if read || write => {
                Some(set.add_stream(stream, read, write))
            }
            Waited::Listener { listener, .. } if read => Some(set.add_listener(listener)),
            _ => None,
        }
    }
}

impl Shared {
    /// What `handle`, whose connection was being made, is waited for as now: ready when that failed,
    /// and when it is made and nothing was asked of it yet; a connection when it has a carrier, whose
    /// handshake `netReady` waits for.
    fn attempted(&self, handle: Handle) -> Result<Waited, NetError> {
        let stage = match self.settle(handle) {
            Err(_) => return Ok(Waited::Ready),
            Ok(Stage::Under { .. }) => return Ok(Waited::Attempt(handle)),
            Ok(stage) => stage,
        };
        let waited = lock(&self.handles).waited(handle)?;
        Ok(match &waited {
            Waited::Connection { line, .. } if stage == Stage::Made && line.secured().is_none() => {
                Waited::Ready
            }
            _ => waited,
        })
    }

    /// The places, from 0, of the `handles` that are ready, waiting at most `timeout` for the first:
    /// none when the time passed.
    pub(super) fn ready(
        &self,
        handles: &[Handle],
        timeout: Option<Duration>,
    ) -> Result<Outcome, NetError> {
        if handles.len() > MAX_READY_HANDLES {
            return Err(NetError::new(
                NetErrorKind::InvalidArgument,
                format!("a wait takes at most {MAX_READY_HANDLES} connections and listeners"),
            ));
        }
        let mut waited = {
            let table = lock(&self.handles);
            handles
                .iter()
                .map(|handle| table.waited(*handle))
                .collect::<Result<Vec<_>, _>>()?
        };
        let deadline = timeout.map(|timeout| Instant::now() + timeout);
        loop {
            if self.stopping.load(Ordering::Acquire) {
                return Err(pool_shut_down());
            }
            let mut making = false;
            for waited in &mut waited {
                if let Waited::Attempt(handle) = *waited {
                    *waited = self.attempted(handle)?;
                    making |= matches!(waited, Waited::Attempt(_));
                }
            }
            // No socket tells of a connection being made: it is looked at as often as an accept is.
            let turn = if making { ACCEPT_POLL } else { WAIT_SLICE };
            let looks: Vec<Option<Interest>> = waited
                .iter()
                .map(|waited| waited.look(false, &self.places))
                .collect();
            // With one ready the system is only asked about the others, so that a busy connection
            // hides none.
            let wait = match remaining(deadline) {
                Some(left) if looks.iter().all(Option::is_some) => slice(left, turn),
                _ => Duration::ZERO,
            };
            let mut set = SocketSet::new();
            let asked: Vec<Option<usize>> = waited
                .iter()
                .zip(&looks)
                .map(|(waited, look)| waited.ask(&mut set, (*look)?))
                .collect();
            set.wait(wait)?;
            let ready: Vec<u16> = (0..)
                .zip(waited.iter().zip(looks.iter().zip(&asked)))
                .filter(|(_, (waited, (look, asked)))| {
                    look.is_none()
                        || (asked.is_some_and(|place| set.is_ready(place))
                            && waited.look(true, &self.places).is_none())
                })
                .map(|(place, _)| place)
                .collect();
            if !ready.is_empty() || wait.is_zero() {
                return Ok(Outcome::Ready(ready));
            }
        }
    }
}
