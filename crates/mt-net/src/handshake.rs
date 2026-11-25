//! An adopted listener's handshake (ADR-035 J.6; slice WS-RJ2, its re-check's M): the secrets a
//! supervised child's private listener exchanges with every connection before the image sees it,
//! kept off the serial accept.
//!
//! A connection must first send the supervisor's secret (`expect`), and is sent the child's
//! greeting only then; any other connection is closed unanswered, so that no process but the
//! supervisor learns the greeting. The check never holds the accept up: a connection whose secret
//! is there when it is accepted — the supervisor writes it as soon as it connects — passes at
//! once; any other waits among at most [`PENDING_HANDSHAKES`] pending ones, looked at without
//! blocking at every turn of the accept, and is dropped when its secret is wrong, when it closes,
//! when it waited [`HANDSHAKE_READ`], or, the set full, as the oldest. So a process that connects
//! and sends nothing delays no other connection, and its connections never reach the image.

use std::collections::VecDeque;
use std::fmt;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long a connection may take to send its secret before it is dropped.
pub const HANDSHAKE_READ: Duration = Duration::from_secs(1);

/// How many connections may wait for their secret at once; one more drops the oldest.
pub const PENDING_HANDSHAKES: usize = 64;

/// The secrets an adopted listener exchanges with every connection before the image sees it
/// ([`crate::ServicePool::adopt_listener`]): `expect` read from the connection first, `greeting`
/// written to it then (the module documentation).
pub struct Handshake {
    expect: Vec<u8>,
    greeting: Vec<u8>,
    pending: Mutex<VecDeque<Pending>>,
}

/// A connection that has not sent its whole secret yet.
struct Pending {
    stream: TcpStream,
    peer: SocketAddr,
    seen: Vec<u8>,
    since: Instant,
}

/// What one look at a pending connection found.
enum Look {
    /// Its secret is whole and right, and it was greeted.
    Passed,
    /// Its secret is not whole yet.
    Waits,
    /// It failed: a wrong secret, closed, or an error.
    Failed,
}

impl fmt::Debug for Handshake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Handshake { .. }")
    }
}

impl Handshake {
    /// A handshake that reads `expect` from every connection and then writes `greeting` to it.
    pub fn new(expect: Vec<u8>, greeting: Vec<u8>) -> Handshake {
        Handshake {
            expect,
            greeting,
            pending: Mutex::new(VecDeque::new()),
        }
    }

    fn pending(&self) -> MutexGuard<'_, VecDeque<Pending>> {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A connection the listener just accepted: answered at once when its secret is there and
    /// right (it was greeted), else kept among the pending — the oldest dropped when the set is
    /// full — or dropped when it failed already.
    pub(crate) fn admit(
        &self,
        stream: TcpStream,
        peer: SocketAddr,
    ) -> Option<(TcpStream, SocketAddr)> {
        if stream.set_nonblocking(true).is_err() {
            return None;
        }
        let mut pending = Pending {
            stream,
            peer,
            seen: Vec::with_capacity(self.expect.len()),
            since: Instant::now(),
        };
        match self.look(&mut pending) {
            Look::Passed => Some((pending.stream, pending.peer)),
            Look::Failed => None,
            Look::Waits => {
                let mut waiting = self.pending();
                if waiting.len() >= PENDING_HANDSHAKES {
                    waiting.pop_front();
                }
                waiting.push_back(pending);
                None
            }
        }
    }

    /// One look at every pending connection, without blocking: the first that passed, greeted;
    /// those that failed or waited past [`HANDSHAKE_READ`] dropped.
    pub(crate) fn ready(&self) -> Option<(TcpStream, SocketAddr)> {
        let mut waiting = self.pending();
        let mut index = 0;
        while index < waiting.len() {
            let look = self.look(&mut waiting[index]);
            match look {
                Look::Passed => {
                    let passed = waiting.remove(index).expect("an index within the set");
                    return Some((passed.stream, passed.peer));
                }
                Look::Waits if waiting[index].since.elapsed() < HANDSHAKE_READ => index += 1,
                Look::Waits | Look::Failed => {
                    waiting.remove(index);
                }
            }
        }
        None
    }

    /// Closes the oldest pending connection, a descriptor freed for an accept that found none
    /// (slice WS-RJ3): whether there was one.
    pub(crate) fn shed_oldest(&self) -> bool {
        self.pending().pop_front().is_some()
    }

    /// Reads what of the secret arrived, without blocking, and greets the connection once the
    /// secret is whole and right (compared in time that does not depend on where it differs).
    fn look(&self, pending: &mut Pending) -> Look {
        let mut buffer = [0u8; 64];
        while pending.seen.len() < self.expect.len() {
            let want = (self.expect.len() - pending.seen.len()).min(buffer.len());
            match (&pending.stream).read(&mut buffer[..want]) {
                Ok(0) => return Look::Failed,
                Ok(n) => pending.seen.extend_from_slice(&buffer[..n]),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Look::Waits,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return Look::Failed,
            }
        }
        let same = pending
            .seen
            .iter()
            .zip(&self.expect)
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0;
        if !same {
            return Look::Failed;
        }
        // A fresh connection's send buffer takes the greeting at once.
        let greeted = pending
            .stream
            .set_nonblocking(false)
            .and_then(|()| (&pending.stream).write_all(&self.greeting));
        if greeted.is_ok() {
            Look::Passed
        } else {
            Look::Failed
        }
    }
}
