//! Connections that have sent no request yet (ADR-035 C.5, D.3; slice WS-RJ3): what the browser
//! tools' listener and the supervisor's held port hold back before a connection reaches the image
//! or the hop to it.
//!
//! A local process may connect to a served port and send nothing. Each such connection once held a
//! descriptor — under `serve --project --mcp` two in the supervisor and one in its child — and, in
//! the image, a connection task that polled it for ten seconds on one of the pool's few threads, so
//! that some hundred of them took every descriptor of a process at the macOS default of 256, or
//! starved the image's accept, within seconds. Now a connection is **admitted** — handed to the
//! image, or forwarded by the supervisor — only once it has sent a request: the whole head, through
//! the blank line that ends it ([`MAX_HEAD`] bytes at most; a longer one is admitted too, for the
//! image to refuse as before), or a line of its head that presents one of the server's tokens (the
//! request line's `token=` query parameter, the page's; an `Authorization: Bearer` header, the MCP
//! token's; compared in time that does not depend on where they differ). The image needs nothing
//! more: it refuses every request without a token before it reads a body, and answers every other
//! with `Connection: close`, so a connection that sent its head is served and closed at once, or
//! is a client of the server's — a tab's WebSocket, an MCP exchange's event stream —, which nothing
//! here limits.
//!
//! Until then a connection waits among at most [`AdmissionRule::pending`] others, looked at
//! without blocking at every turn of the accept, its bytes read and kept: they are handed on with
//! it ([`Admitted::prefix`]), so that the image, or the hop, reads them first. It is closed,
//! unanswered, once it waited [`AdmissionRule::first_request`], when it closes or fails, and — when
//! the set is full — as the oldest, but only once it has waited [`EVICT_AFTER`]: a full set of
//! younger connections, a burst of genuine ones, leaves the next connection in the listener's
//! backlog for a moment rather than cut one. FreeBSD's `accf_http` accept filter does the same in
//! the kernel; this is `std` alone.
//!
//! The limit comes from the process's descriptor limit, read at the start
//! ([`AdmissionRule::for_descriptors`]): a quarter of what is left once [`RESERVED_DESCRIPTORS`] are
//! set aside for the process's own files, between [`PENDING_MIN`] (an eighth of a limit below 64)
//! and [`PENDING_MAX`] — so that
//! three quarters stay for the connections that sent their requests, which cost the supervisor
//! four descriptors each (the client's socket and the hop's, each cloned for its second thread) and
//! the image one. When the descriptors run out all the same, the accept looks first
//! ([`descriptor_free`]) — macOS's `accept` drops a connection it finds no descriptor for, which
//! may be a genuine one —, and neither a look that found none nor an accept that failed for lack of
//! one ([`descriptors_exhausted`]) is an error: the oldest waiting connection is closed and the
//! accept backs off, and the server goes on serving.

use std::collections::VecDeque;
use std::fmt;
use std::io::{self, Read};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long a connection may take to send its request: the image's own wait for a fresh
/// connection's head (`HttpRequestHandler class >> headTimeoutMillis`, ten seconds).
pub const FIRST_REQUEST: Duration = Duration::from_secs(10);

/// The longest head kept while a connection waits: the image's own bound
/// (`HttpRequestHandler class >> maxHeadBytes`, 16 KiB). A connection that sent this much without
/// the blank line is admitted, and the image refuses its head as before.
pub const MAX_HEAD: usize = 16 << 10;

/// How long the oldest waiting connection has waited at least before a newer one closes it: a
/// local client's head arrives within a millisecond of its connect, and a full set lets the
/// listener accept at most [`AdmissionRule::pending`] connections in this time, 2 400 a second at
/// 48.
pub const EVICT_AFTER: Duration = Duration::from_millis(20);

/// The descriptors set aside for the process's own files — the standard streams, the image's file,
/// the journal, a sources file being written, the child's pipes, the trace, the listeners — before
/// the waiting connections are counted from the limit.
pub const RESERVED_DESCRIPTORS: u64 = 64;

/// The fewest connections that may wait at once under a limit of 64 or more; below it an eighth of
/// the limit, at least one, so that the waiting connections never take what the process needs for
/// its own files — the entropy a connection's hand-over reads, a sources file written.
pub const PENDING_MIN: usize = 8;

/// The most connections that may wait at once, whatever the limit; also the number where no limit
/// is known (Windows, whose sockets no descriptor limit counts; a limit that cannot be read).
pub const PENDING_MAX: usize = 64;

/// How many connections may wait for their request at once under the descriptor limit `limit`
/// (`None`: none known): a quarter of what is left once [`RESERVED_DESCRIPTORS`] are set aside,
/// between [`PENDING_MIN`] — an eighth of a limit below 64, at least one — and [`PENDING_MAX`]: 48
/// at the macOS default of 256, 64 from 320 on.
pub fn pending_for(limit: Option<u64>) -> usize {
    match limit {
        None => PENDING_MAX,
        Some(limit) => {
            let floor = usize::try_from(limit / 8)
                .unwrap_or(PENDING_MIN)
                .clamp(1, PENDING_MIN);
            let quarter = limit.saturating_sub(RESERVED_DESCRIPTORS) / 4;
            usize::try_from(quarter)
                .unwrap_or(PENDING_MAX)
                .clamp(floor, PENDING_MAX)
        }
    }
}

/// Whether `error`, an accept's or a socket's, says that no descriptor (or no socket buffer) was
/// free: `EMFILE`, `ENFILE`, `ENOBUFS` or `ENOMEM` on POSIX, `WSAEMFILE` or `WSAENOBUFS` on
/// Windows. Linux leaves the connection in the listener's backlog, so an accept retried at once
/// fails again; macOS closes it (its `accept` drops the connection it found no descriptor for):
/// the caller looks first ([`descriptor_free`]) and frees a descriptor or waits.
pub fn descriptors_exhausted(error: &io::Error) -> bool {
    #[cfg(windows)]
    const CODES: &[i32] = &[10024, 10055];
    #[cfg(all(not(windows), target_os = "linux"))]
    const CODES: &[i32] = &[24, 23, 105, 12];
    #[cfg(all(not(windows), not(target_os = "linux")))]
    const CODES: &[i32] = &[24, 23, 55, 12];
    error
        .raw_os_error()
        .is_some_and(|code| CODES.contains(&code))
}

/// Whether a descriptor is free for `listener`'s next connection, looked at before the accept: a
/// copy of the listener's descriptor made and closed at once. An accept that found none would fail
/// — and on macOS drop the connection at the head of the backlog, which may be a genuine one —, so
/// the caller closes a waiting connection first, or waits ([`descriptors_exhausted`]). Another
/// thread may take the descriptor between the look and the accept; the accept's own failure is
/// handled as before.
pub fn descriptor_free(listener: &TcpListener) -> bool {
    match listener.try_clone() {
        Ok(copy) => {
            drop(copy);
            true
        }
        Err(error) => !descriptors_exhausted(&error),
    }
}

/// What a listener holds a connection to before it is admitted: how many may wait, how long, and
/// the server's tokens, any of which a head may present.
#[derive(Clone)]
pub struct AdmissionRule {
    pending: usize,
    first_request: Duration,
    limit: Option<u64>,
    tokens: Vec<Vec<u8>>,
}

impl fmt::Debug for AdmissionRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdmissionRule")
            .field("pending", &self.pending)
            .field("first_request", &self.first_request)
            .field("limit", &self.limit)
            .field("tokens", &self.tokens.len())
            .finish()
    }
}

impl AdmissionRule {
    /// The rule for a process whose descriptor limit is `limit` (`None`: none known):
    /// [`pending_for`] connections, each for [`FIRST_REQUEST`], no token.
    pub fn for_descriptors(limit: Option<u64>) -> AdmissionRule {
        AdmissionRule {
            pending: pending_for(limit),
            first_request: FIRST_REQUEST,
            limit,
            tokens: Vec::new(),
        }
    }

    /// The rule with the server's tokens: a head that presents one is admitted at once. Empty
    /// texts are left out.
    pub fn with_tokens<T: AsRef<str>>(mut self, tokens: impl IntoIterator<Item = T>) -> Self {
        self.tokens = tokens
            .into_iter()
            .map(|token| token.as_ref().as_bytes().to_vec())
            .filter(|token| !token.is_empty())
            .collect();
        self
    }

    /// The rule with another wait for the request (for tests).
    pub fn with_first_request(mut self, first_request: Duration) -> Self {
        self.first_request = first_request;
        self
    }

    /// The rule with another number of waiting connections, at least one (for tests).
    pub fn with_pending(mut self, pending: usize) -> Self {
        self.pending = pending.max(1);
        self
    }

    /// How many connections may wait for their request at once.
    pub fn pending(&self) -> usize {
        self.pending
    }

    /// How long one may wait.
    pub fn first_request(&self) -> Duration {
        self.first_request
    }

    /// The descriptor limit the rule was made for, if one was known.
    pub fn descriptor_limit(&self) -> Option<u64> {
        self.limit
    }
}

/// A connection that sent its request, with the bytes read of it while it waited, which come
/// before anything still unread on the stream. The stream is in blocking mode.
#[derive(Debug)]
pub struct Admitted {
    /// The connection.
    pub stream: TcpStream,
    /// The peer's address.
    pub peer: SocketAddr,
    /// What was read of the connection before it was admitted.
    pub prefix: Vec<u8>,
}

/// The connections of one listener that have sent no request yet (the module documentation).
pub struct Admission {
    rule: AdmissionRule,
    waiting: Mutex<VecDeque<Waiting>>,
    closed: AtomicU64,
}

impl fmt::Debug for Admission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Admission")
            .field("rule", &self.rule)
            .field("waiting", &self.waiting())
            .field("closed", &self.closed())
            .finish()
    }
}

/// A connection waiting for its request.
struct Waiting {
    stream: TcpStream,
    peer: SocketAddr,
    seen: Vec<u8>,
    since: Instant,
}

/// What one look at a waiting connection found.
enum Look {
    /// Its request is there: admit it.
    Passed,
    /// Not yet.
    Waits,
    /// It closed, or failed.
    Failed,
}

impl Admission {
    /// An empty set under `rule`.
    pub fn new(rule: AdmissionRule) -> Admission {
        Admission {
            rule,
            waiting: Mutex::new(VecDeque::new()),
            closed: AtomicU64::new(0),
        }
    }

    /// The rule.
    pub fn rule(&self) -> &AdmissionRule {
        &self.rule
    }

    fn lock(&self) -> MutexGuard<'_, VecDeque<Waiting>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many connections wait for their request now.
    pub fn waiting(&self) -> usize {
        self.lock().len()
    }

    /// How many connections were closed before they sent a request: their wait over, the set
    /// full, descriptors short, or closed or failed by their peer.
    pub fn closed(&self) -> u64 {
        self.closed.load(Ordering::Relaxed)
    }

    /// Whether the listener should accept another connection now: the set has room, or its
    /// oldest has waited [`EVICT_AFTER`] and goes for the new one.
    pub fn has_room(&self) -> bool {
        let waiting = self.lock();
        waiting.len() < self.rule.pending
            || waiting
                .front()
                .is_some_and(|oldest| oldest.since.elapsed() >= EVICT_AFTER)
    }

    /// A connection the listener just accepted: admitted at once when its request is there, else
    /// kept waiting — the oldest closed when the set is full — or closed when it failed already.
    pub fn admit(&self, stream: TcpStream, peer: SocketAddr) -> Option<Admitted> {
        if stream.set_nonblocking(true).is_err() {
            self.closed.fetch_add(1, Ordering::Relaxed);
            return None;
        }
        let mut waiting = Waiting {
            stream,
            peer,
            seen: Vec::new(),
            since: Instant::now(),
        };
        match look(&self.rule, &mut waiting) {
            Look::Passed => self.admitted(waiting),
            Look::Failed => {
                self.closed.fetch_add(1, Ordering::Relaxed);
                None
            }
            Look::Waits => {
                let mut set = self.lock();
                while set.len() >= self.rule.pending {
                    set.pop_front();
                    self.closed.fetch_add(1, Ordering::Relaxed);
                }
                set.push_back(waiting);
                None
            }
        }
    }

    /// One look at every waiting connection, without blocking: the first whose request is there,
    /// admitted; those that failed or waited past the rule's wait, closed.
    pub fn ready(&self) -> Option<Admitted> {
        let mut set = self.lock();
        let mut index = 0;
        while index < set.len() {
            match look(&self.rule, &mut set[index]) {
                Look::Passed => {
                    let passed = set.remove(index).expect("an index within the set");
                    drop(set);
                    return self.admitted(passed);
                }
                Look::Waits if set[index].since.elapsed() < self.rule.first_request => index += 1,
                Look::Waits | Look::Failed => {
                    set.remove(index);
                    self.closed.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        None
    }

    /// Closes the oldest waiting connection, a descriptor freed for the accept: whether there was
    /// one.
    pub fn shed_oldest(&self) -> bool {
        let shed = self.lock().pop_front().is_some();
        if shed {
            self.closed.fetch_add(1, Ordering::Relaxed);
        }
        shed
    }

    fn admitted(&self, waiting: Waiting) -> Option<Admitted> {
        if waiting.stream.set_nonblocking(false).is_err() {
            self.closed.fetch_add(1, Ordering::Relaxed);
            return None;
        }
        Some(Admitted {
            stream: waiting.stream,
            peer: waiting.peer,
            prefix: waiting.seen,
        })
    }
}

/// Reads what arrived of `waiting`'s request, without blocking, at most [`MAX_HEAD`] bytes in
/// all, and says whether it may pass.
fn look(rule: &AdmissionRule, waiting: &mut Waiting) -> Look {
    let mut buffer = [0u8; 4096];
    loop {
        if waiting.seen.len() >= MAX_HEAD || requested(&waiting.seen, &rule.tokens) {
            return Look::Passed;
        }
        let want = (MAX_HEAD - waiting.seen.len()).min(buffer.len());
        match (&waiting.stream).read(&mut buffer[..want]) {
            Ok(0) => return Look::Failed,
            Ok(n) => waiting.seen.extend_from_slice(&buffer[..n]),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Look::Waits,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return Look::Failed,
        }
    }
}

/// Whether `seen` holds a request: a whole head, or a whole line of its head that presents one of
/// `tokens`.
pub(crate) fn requested(seen: &[u8], tokens: &[Vec<u8>]) -> bool {
    if seen.windows(4).any(|window| window == b"\r\n\r\n") {
        return true;
    }
    if tokens.is_empty() {
        return false;
    }
    // The whole lines: every piece but the last, which no line end closed yet.
    let mut lines = seen.split(|byte| *byte == b'\n').collect::<Vec<_>>();
    lines.pop();
    lines.iter().enumerate().any(|(index, line)| {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if index == 0 {
            query_token(line).is_some_and(|value| presents(value, tokens))
        } else {
            bearer(line).is_some_and(|value| presents(value, tokens))
        }
    })
}

/// The `token` query parameter of a request line (`GET /ws?token=…&session=… HTTP/1.1`).
fn query_token(line: &[u8]) -> Option<&[u8]> {
    let target = line.split(|byte| *byte == b' ').nth(1)?;
    let query = target.splitn(2, |byte| *byte == b'?').nth(1)?;
    query
        .split(|byte| *byte == b'&')
        .find_map(|pair| pair.strip_prefix(b"token="))
}

/// The credential of an `Authorization: Bearer …` header line, the name in any case.
fn bearer(line: &[u8]) -> Option<&[u8]> {
    let colon = line.iter().position(|byte| *byte == b':')?;
    let (name, value) = (line[..colon].trim_ascii(), line[colon + 1..].trim_ascii());
    if !name.eq_ignore_ascii_case(b"authorization") {
        return None;
    }
    let scheme = value.get(..7)?;
    scheme
        .eq_ignore_ascii_case(b"bearer ")
        .then(|| value[7..].trim_ascii())
}

/// Whether `value` is one of `tokens`, each compared in time that does not depend on where they
/// differ.
fn presents(value: &[u8], tokens: &[Vec<u8>]) -> bool {
    tokens.iter().fold(false, |found, token| {
        let same = value.len() == token.len()
            && value
                .iter()
                .zip(token)
                .fold(0u8, |acc, (a, b)| acc | (a ^ b))
                == 0;
        found | same
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::{Ipv4Addr, TcpListener};

    fn pair(listener: &TcpListener) -> (TcpStream, TcpStream, SocketAddr) {
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, peer) = listener.accept().unwrap();
        (client, server, peer)
    }

    /// Looks again until `admission` admits a connection or `limit` passes.
    fn ready_within(admission: &Admission, limit: Duration) -> Option<Admitted> {
        let deadline = Instant::now() + limit;
        loop {
            if let Some(admitted) = admission.ready() {
                return Some(admitted);
            }
            if Instant::now() > deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn the_limits_follow_the_descriptor_limit() {
        assert_eq!(pending_for(None), PENDING_MAX);
        assert_eq!(pending_for(Some(256)), 48);
        assert_eq!(pending_for(Some(128)), 16);
        assert_eq!(pending_for(Some(96)), PENDING_MIN);
        assert_eq!(pending_for(Some(64)), PENDING_MIN);
        assert_eq!(pending_for(Some(32)), 4);
        assert_eq!(pending_for(Some(12)), 1);
        assert_eq!(pending_for(Some(0)), 1);
        assert_eq!(pending_for(Some(320)), PENDING_MAX);
        assert_eq!(pending_for(Some(1024)), PENDING_MAX);
        assert_eq!(pending_for(Some(u64::MAX)), PENDING_MAX);
        let rule = AdmissionRule::for_descriptors(Some(256)).with_tokens(["a", ""]);
        assert_eq!(
            (
                rule.pending(),
                rule.first_request(),
                rule.descriptor_limit()
            ),
            (48, FIRST_REQUEST, Some(256))
        );
        assert_eq!(rule.tokens.len(), 1);
        // No token in its debug form.
        assert!(!format!("{rule:?}").contains("\"a\""));
    }

    #[test]
    fn a_request_is_a_whole_head_or_a_line_that_presents_a_token() {
        let tokens = vec![b"page0".to_vec(), b"mcp00".to_vec()];
        assert!(requested(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n", &[]));
        assert!(!requested(b"GET / HTTP/1.1\r\nHost: x\r\n", &tokens));
        assert!(requested(
            b"GET /ws?token=page0&session=1 HTTP/1.1\r\n",
            &tokens
        ));
        assert!(requested(b"GET /?token=page0 HTTP/1.1\r\nHo", &tokens));
        // The line not yet whole, a wrong token, a token elsewhere: no.
        assert!(!requested(b"GET /?token=page0 HTTP/1.1", &tokens));
        assert!(!requested(b"GET /?token=page1 HTTP/1.1\r\n", &tokens));
        assert!(!requested(b"GET /?token=page HTTP/1.1\r\n", &tokens));
        assert!(!requested(b"GET /page0 HTTP/1.1\r\nX: page0\r\n", &tokens));
        assert!(requested(
            b"POST /mcp HTTP/1.1\r\nauthorization:  bearer mcp00 \r\nContent-",
            &tokens
        ));
        assert!(!requested(
            b"POST /mcp HTTP/1.1\r\nAuthorization: Bearer mcp01\r\n",
            &tokens
        ));
        assert!(!requested(
            b"POST /mcp HTTP/1.1\r\nX-Authorization: Bearer mcp00\r\n",
            &tokens
        ));
        // The request line's token is the page's place; a header's query is not.
        assert!(!requested(
            b"GET / HTTP/1.1\r\nRef: /?token=page0 x\r\n",
            &tokens
        ));
    }

    #[test]
    fn a_whole_head_passes_at_once_with_the_bytes_read() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let admission = Admission::new(AdmissionRule::for_descriptors(None));
        let (mut client, server, peer) = pair(&listener);
        let message = b"GET / HTTP/1.1\r\nHost: h\r\n\r\nrest";
        client.write_all(message).unwrap();
        // The bytes may take a moment to arrive: the first look keeps it, a later one admits it.
        let admitted = admission
            .admit(server, peer)
            .or_else(|| ready_within(&admission, Duration::from_secs(5)))
            .expect("admitted");
        assert!(admitted.prefix.windows(4).any(|w| w == b"\r\n\r\n"));
        // What was not read of it is still on the stream, which blocks again: the prefix and the
        // rest are the message.
        let mut all = admitted.prefix.clone();
        client.shutdown(std::net::Shutdown::Write).unwrap();
        let mut stream = admitted.stream;
        stream.read_to_end(&mut all).unwrap();
        assert_eq!(all, message);
        assert_eq!(admission.waiting(), 0);
        assert_eq!(admission.closed(), 0);
    }

    #[test]
    fn a_silent_connection_waits_then_is_closed_unanswered() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let admission = Admission::new(
            AdmissionRule::for_descriptors(None).with_first_request(Duration::from_millis(200)),
        );
        let (mut client, server, peer) = pair(&listener);
        assert!(admission.admit(server, peer).is_none());
        assert_eq!(admission.waiting(), 1);
        // A part of a head is no request.
        client.write_all(b"GET / HTTP/1.1\r\n").unwrap();
        assert!(ready_within(&admission, Duration::from_millis(400)).is_none());
        assert_eq!((admission.waiting(), admission.closed()), (0, 1));
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut sent = Vec::new();
        let _ = client.read_to_end(&mut sent);
        assert!(sent.is_empty(), "{sent:?}");
    }

    #[test]
    fn a_full_set_closes_its_oldest_once_it_waited_and_never_a_younger_one_first() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let admission = Admission::new(AdmissionRule::for_descriptors(None).with_pending(3));
        let mut clients = Vec::new();
        let started = Instant::now();
        for _ in 0..3 {
            let (client, server, peer) = pair(&listener);
            assert!(admission.admit(server, peer).is_none());
            clients.push(client);
        }
        // Full, and the oldest younger than EVICT_AFTER: no room yet.
        let full = admission.has_room();
        assert!(!full || started.elapsed() >= EVICT_AFTER);
        std::thread::sleep(EVICT_AFTER + Duration::from_millis(20));
        assert!(admission.has_room());
        let (client, server, peer) = pair(&listener);
        assert!(admission.admit(server, peer).is_none());
        clients.push(client);
        assert_eq!((admission.waiting(), admission.closed()), (3, 1));
        // The oldest was closed: its client reads the end.
        clients[0]
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        assert_eq!(clients[0].read(&mut [0u8; 8]).unwrap(), 0);
        // The newest sends its request and passes; the next look finds the two silent ones.
        clients[3].write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
        assert!(ready_within(&admission, Duration::from_secs(5)).is_some());
        assert_eq!(admission.waiting(), 2);
        assert!(admission.shed_oldest());
        assert!(admission.shed_oldest());
        assert!(!admission.shed_oldest());
        assert_eq!(admission.closed(), 3);
    }

    #[test]
    fn a_token_passes_a_head_not_yet_whole_and_a_long_head_passes_for_the_image() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let admission = Admission::new(AdmissionRule::for_descriptors(None).with_tokens(["t0k3n"]));
        let (mut client, server, peer) = pair(&listener);
        client
            .write_all(b"GET /ws?token=t0k3n HTTP/1.1\r\nHost:")
            .unwrap();
        assert!(
            admission
                .admit(server, peer)
                .or_else(|| ready_within(&admission, Duration::from_secs(5)))
                .is_some()
        );
        let (mut client, server, peer) = pair(&listener);
        client.write_all(&vec![b'a'; MAX_HEAD + 10]).unwrap();
        let admitted = admission
            .admit(server, peer)
            .or_else(|| ready_within(&admission, Duration::from_secs(5)))
            .expect("admitted");
        assert_eq!(admitted.prefix.len(), MAX_HEAD);
        // A peer that closes before its request is closed too.
        let (client, server, peer) = pair(&listener);
        drop(client);
        let before = admission.closed();
        let _ = admission.admit(server, peer);
        assert!(ready_within(&admission, Duration::from_millis(300)).is_none());
        assert_eq!(admission.closed(), before + 1);
    }

    #[test]
    fn an_exhausted_accept_is_told_from_other_errors() {
        #[cfg(windows)]
        let (emfile, enobufs) = (10024, 10055);
        #[cfg(not(windows))]
        let (emfile, enobufs) = (24, if cfg!(target_os = "linux") { 105 } else { 55 });
        assert!(descriptors_exhausted(&io::Error::from_raw_os_error(emfile)));
        assert!(descriptors_exhausted(&io::Error::from_raw_os_error(
            enobufs
        )));
        assert!(!descriptors_exhausted(&io::Error::from_raw_os_error(1)));
        assert!(!descriptors_exhausted(&io::Error::new(
            io::ErrorKind::WouldBlock,
            "would block"
        )));
    }
}
