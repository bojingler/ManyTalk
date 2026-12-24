//! A connection that is begun and answered at once: `netConnectBegin` (ADR-T01 F row H4's
//! amendment; slice tessera-network, on the branch TESSERA).
//!
//! `netConnect` waits for the connection. Over loopback it has it at once; over a network it takes a
//! round trip, and where nobody answers its whole time. A loop that keeps connections to several
//! machines can wait for none of them. So an **attempt** gets its handle before it is made: the
//! handle takes a carrier (`netSecure`), is waited for with others (`netReady`), and is closed, as
//! a connection's is. The connection goes on by itself once it is made: any operation on the handle,
//! `netReady` among them, finds the attempt done, puts the connection in its place and starts the
//! handshake that was asked for. An attempt that was refused or not made in its time is a
//! connection that failed: every operation answers why, and `netReady` reports it. Two operations
//! are apart. `netSecure` answers as it does while the attempt is under way, so that whoever begins
//! and secures a connection meets a refusal in one place and not in either of two. `netCarrier`
//! says that the connection was not made ([`Carrying::NotMade`]), which is normal of a peer that is
//! down, and is told by it from a handshake that failed.
//!
//! **A thread each, and few of them.** `std` has no connect that does not block, and a thread of the
//! pool would be missed by the pool's other operations for as long as nobody answers. So an attempt
//! has a thread of its own for its time, at most [`MAX_ATTEMPTS`] at once. Their number is this
//! side's own doing — no peer can raise it —, and small: one for each machine a process keeps a
//! connection to. The thread waits in one system call that nothing ends early; it holds nothing of
//! the pool, whose shutdown does not wait for it, and drops a connection that nobody has a handle
//! for any more.

use super::*;

/// How many attempts may be under way at once; one more is refused with
/// [`NetErrorKind::QueueFull`].
pub const MAX_ATTEMPTS: usize = 64;

/// An attempt whose handle stands in the table.
pub(super) struct Attempt {
    addr: SocketAddr,
    made: Arc<Made>,
    /// The end of the carrier asked for before the connection was made.
    role: Option<CarrierRole>,
    failed: Option<Failed>,
}

/// Why there will be no connection.
#[derive(Clone)]
enum Failed {
    /// It was refused, or not made in its time, or the system could not try.
    NotMade(NetError),
    /// It was made, and the host had no carrier for it.
    NotCarried(NetError),
}

impl Failed {
    fn error(&self) -> &NetError {
        match self {
            Failed::NotMade(error) | Failed::NotCarried(error) => error,
        }
    }
}

/// What an attempt's thread leaves for whoever looks.
#[derive(Default)]
struct Made {
    result: Mutex<Option<io::Result<TcpStream>>>,
    done: Condvar,
}

/// One of the attempts under way, given back when its thread ends.
struct Under(Arc<AtomicUsize>);

impl Under {
    fn begin(count: &Arc<AtomicUsize>) -> Option<Under> {
        let under = Under(Arc::clone(count));
        // Counted before it is judged, so that two at once do not both take the last.
        (count.fetch_add(1, Ordering::AcqRel) < MAX_ATTEMPTS).then_some(under)
    }
}

impl Drop for Under {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// How far the attempt at a handle is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    /// It is under way, a carrier asked for or not.
    Under { secured: bool },
    /// The connection was made and is in the attempt's place since now.
    Made,
    /// There is no attempt at the handle: a connection, a listener, or nothing.
    None,
}

fn not_made(error: io::Error) -> NetError {
    if is_refusal(&error) {
        NetError::new(
            NetErrorKind::ConnectionClosed,
            "the connection was refused: nothing listens there",
        )
    } else if is_retry(&error) {
        NetError::new(
            NetErrorKind::TimedOut,
            "the connection was not made in its time",
        )
    } else {
        error.into()
    }
}

/// The connection to `addr`, within `timeout` or the operating system's own limit; `far` is how long
/// a test wants it to take.
fn make(addr: SocketAddr, timeout: Option<Duration>, far: Duration) -> io::Result<TcpStream> {
    let Some(timeout) = timeout else {
        thread::sleep(far);
        return TcpStream::connect(addr);
    };
    thread::sleep(far.min(timeout));
    if !far.is_zero() && far >= timeout {
        return Err(io::ErrorKind::TimedOut.into());
    }
    TcpStream::connect_timeout(&addr, (timeout - far).max(Duration::from_millis(1)))
}

impl Shared {
    /// `netConnectBegin`: a handle for a connection to `addr` that a thread of its own makes, within
    /// `timeout` or the operating system's own limit. An address that a connect would be refused is
    /// refused before the thread begins.
    pub(super) fn begin(
        &self,
        addr: SocketAddr,
        timeout: Option<Duration>,
    ) -> Result<Outcome, NetError> {
        self.may_connect(addr)?;
        let Some(under) = Under::begin(&self.attempting) else {
            return Err(NetError::new(
                NetErrorKind::QueueFull,
                format!("{MAX_ATTEMPTS} connections are being made already"),
            ));
        };
        let far = lock(&self.distances).get(&addr.ip()).copied();
        let made = Arc::new(Made::default());
        let theirs = Arc::clone(&made);
        thread::Builder::new()
            .name("mt-net-connect".to_string())
            .spawn(move || {
                let result = make(addr, timeout, far.unwrap_or_default());
                *lock(&theirs.result) = Some(result);
                theirs.done.notify_all();
                drop(under);
            })?;
        let mut handles = lock(&self.handles);
        let handle = handles.allocate();
        handles.attempts.insert(
            handle.0,
            Attempt {
                addr,
                made,
                role: None,
                failed: None,
            },
        );
        Ok(Outcome::Connected { connection: handle })
    }

    /// Looks at the attempt at `handle`: once it is done its connection takes its place, the
    /// handshake that was asked for begun. The failure of one that is done and has none, or of its
    /// carrier, stands until the handle is closed.
    pub(super) fn settle(&self, handle: Handle) -> Result<Stage, NetError> {
        let mut handles = lock(&self.handles);
        let Some(attempt) = handles.attempts.get_mut(&handle.0) else {
            return Ok(Stage::None);
        };
        if let Some(error) = &attempt.failed {
            return Err(error.error().clone());
        }
        let result = lock(&attempt.made.result).take();
        let stream = match result {
            None => {
                let secured = attempt.role.is_some();
                return Ok(Stage::Under { secured });
            }
            Some(Ok(stream)) => stream,
            Some(Err(error)) => {
                let error = not_made(error);
                attempt.failed = Some(Failed::NotMade(error.clone()));
                return Err(error);
            }
        };
        let (addr, role) = (attempt.addr, attempt.role);
        let _ = stream.set_nodelay(true);
        let exposed = self.goes_beyond(&stream, addr);
        let entry = ConnectionEntry::new(stream, Vec::new(), exposed);
        if let Some(role) = role
            && let Err(error) = self.give_carrier(&entry.stream, &entry.line, role)
        {
            attempt.failed = Some(Failed::NotCarried(error.clone()));
            return Err(error);
        }
        handles.attempts.remove(&handle.0);
        handles.connections.insert(handle.0, entry);
        Ok(Stage::Made)
    }

    /// Whether the attempt at `handle` is over and made no connection.
    pub(super) fn was_not_made(&self, handle: Handle) -> bool {
        // What it came to, looked at first.
        let _ = self.settle(handle);
        matches!(
            lock(&self.handles).attempts.get(&handle.0),
            Some(Attempt {
                failed: Some(Failed::NotMade(_)),
                ..
            })
        )
    }

    /// Asks for the end `role` of a carrier for the connection that the attempt at `handle` makes;
    /// whether there is such an attempt, under way or failed.
    pub(super) fn secure_attempt(
        &self,
        handle: Handle,
        role: CarrierRole,
    ) -> Result<bool, NetError> {
        if matches!(self.settle(handle), Ok(Stage::Made | Stage::None)) {
            return Ok(false);
        }
        self.maker()?;
        let mut handles = lock(&self.handles);
        match handles.attempts.get_mut(&handle.0) {
            Some(attempt) if attempt.role.is_some() => Err(NetError::new(
                NetErrorKind::InvalidArgument,
                "the connection is secured already",
            )),
            Some(attempt) => {
                attempt.role = Some(role);
                Ok(true)
            }
            // Another operation found it done since.
            None => Ok(false),
        }
    }

    /// Refuses what an attempt still under way at `handle` has nothing for.
    pub(super) fn is_made(&self, handle: Handle) -> Result<(), NetError> {
        match self.settle(handle)? {
            Stage::Under { .. } => Err(NetError::new(
                NetErrorKind::InvalidArgument,
                "the connection is not made yet",
            )),
            Stage::Made | Stage::None => Ok(()),
        }
    }

    /// Waits until the connection at `handle` is made, at most `timeout`: what is left of the time,
    /// `None` when it passed first. A connection that is there costs no wait and no time.
    pub(super) fn made_within(
        &self,
        handle: Handle,
        timeout: Option<Duration>,
    ) -> Result<Option<Option<Duration>>, NetError> {
        if lock(&self.handles).attempts.is_empty()
            || !matches!(self.settle(handle)?, Stage::Under { .. })
        {
            return Ok(Some(timeout));
        }
        let deadline = timeout.map(|timeout| Instant::now() + timeout);
        loop {
            let Some(left) = remaining(deadline) else {
                return Ok(None);
            };
            if self.stopping.load(Ordering::Acquire) {
                return Err(pool_shut_down());
            }
            let made = lock(&self.handles)
                .attempts
                .get(&handle.0)
                .map(|attempt| Arc::clone(&attempt.made));
            if let Some(made) = made {
                let result = lock(&made.result);
                if result.is_none() {
                    drop(made.done.wait_timeout(result, slice(left, WAIT_SLICE)));
                }
            }
            if !matches!(self.settle(handle)?, Stage::Under { .. }) {
                // Closed meanwhile where there is nothing: the operation's own look says so.
                return Ok(remaining(deadline));
            }
        }
    }
}
