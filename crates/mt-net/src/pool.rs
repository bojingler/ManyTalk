//! The bounded blocking-service pool (§27.1).
//!
//! Interpreter workers never block in the operating system: they [`submit`](ServicePool::submit)
//! an [`Operation`] and continue with other logical work; one of the pool's `max_threads` OS
//! threads executes it and pushes a [`Completion`] onto the pool's [`CompletionQueue`], whose
//! [`Waker`] tells the scheduler to resume the parked logical process (ADR-011 B.3). An
//! operation its submitting thread waits for itself — every [`SyncNet`](crate::SyncNet)
//! operation, among them a host's synchronous externals — goes through
//! [`submit_without_waker`](ServicePool::submit_without_waker): its completion joins the same
//! queue in the same order and wakes the queue's waiters, but never the waker, since no process
//! waits for it (ADR-011 notes "WS-K6").
//!
//! Handles ([`Handle`]) are small integers in one namespace for listeners and connections so the
//! image can hold them as `SmallInteger`s. A handle is valid from the completion that
//! announces it until the completion of the `Close` operation on it; the table refuses every
//! other use with [`NetErrorKind::InvalidHandle`].
//!
//! Every wait inside a worker is bounded by [`WAIT_SLICE`] (reads, writes, sleeps, the attempts of
//! a connect with a timeout — on Windows one attempt for the whole time, see `connect_attempt`)
//! or [`ACCEPT_POLL`] (accepts, because `std` offers no accept with timeout), after which the
//! worker re-checks the deadline, the handle's closed flag and the pool's stop flag. This is what
//! makes [`ServicePool::shutdown`] terminate; replacing the polling with `poll(2)`/kqueue would
//! need a dependency and an ADR-007 amendment. A connect without a timeout
//! ([`Operation::Connect`]) is one blocking attempt under the operating system's own limit (on
//! macOS `net.inet.tcp.keepinit`, 75 s by default), which on loopback answers at once —
//! connected, or refused (on Windows after about two seconds of its own retries) — unless the
//! attempt is dropped unanswered; `shutdown` may wait for that limit then.
//!
//! Connections (ADR-T01 F row H4): [`Operation::Connect`] (`netConnect`) connects to a loopback
//! address, or to one beyond that the host granted ([`ServicePool::grant`]) — any other is refused,
//! as a listen is (ADR-008) — and enters the connection in the handle table as an accepted one is,
//! so that every operation on a connection serves it alike.
//! A refusal — nothing listens on the port, or the attempt is reset, as macOS resets some attempts
//! on a listener whose backlog is full — and an attempt not made in time are outcomes, not errors:
//! a peer that is down is normal, and the caller tries again. Which ports a connect may reach is
//! the host's policy, as which files a read may is: the CLI's grant (the branch TESSERA's decision
//! T32) admits the ports the pool's own open listeners are bound to, which
//! [`ServicePool::listens_on`] answers, and the ports granted when the process started.
//!
//! A connection that is begun and answered at once ([`Operation::Begin`], `netConnectBegin`; the
//! module `attempt`) is for a loop that keeps connections to several machines and can wait for none
//! of them: its handle is waited for with the others (`netReady`).
//!
//! Beyond loopback (the branch TESSERA's decision T70; ADR-008): a connection whose own or peer
//! address is not a loopback address is one that strangers may read, so it carries no plain byte. It
//! is secured first, or the first plain operation on it fails and closes it. What reads a
//! connection before its accept answers it — an admission, an adopted listener's handshake — is
//! never given one: a listener under either is on loopback.
//!
//! On Windows (ADR-024 B.12) a socket's read and write timeouts are not used as on Unix: Windows
//! documents that a blocking receive or send that times out leaves the connection "in an
//! indeterminate state". A read there waits for readability with `WSAPoll` (the platform crate's
//! `wait_readable`) for at most a slice and reads only once the socket is reported, which then
//! completes without blocking, so the slices and the bound stay. A write takes one send timeout,
//! the operation's remaining time capped at 30 s (the corpus's `NetSocket class >>
//! writeTimeoutMillis`), also for a write the image gives no timeout; a send that times out fails
//! the operation with [`NetErrorKind::TimedOut`] and shuts the connection down, and is never
//! retried. So a Windows write's wait is bounded by that send timeout, not by a slice, and
//! `shutdown` may wait up to 30 s for one: slice WS-N2.1 found on Windows 11 that a close — the
//! shutdown of both directions — does not wake a send blocked in another thread, which ends at its
//! timeout (the test `a_close_during_a_blocked_write`). Windows' loopback buffers 128 MiB and more
//! before a send blocks, so only a peer that stops reading with that much unread meets it.
//!
//! Files: [`Operation::ReadFile`] (`fileRead`) reads one whole file of at most
//! [`MAX_FILE_BYTES`]; it exists for `manytalk serve --assets-dir`, which serves the browser
//! tool assets from disk during development (ADR-008). [`Operation::WriteFile`] (`fileWrite`,
//! ADR-021 D.6) replaces one whole file of at most [`MAX_FILE_BYTES`] through a temporary file in
//! the same directory and a rename, so a reader never sees a part-written file and a failed write
//! leaves the old one; it exists for `manytalk serve --sources-dir`, under which the browser's
//! edits rewrite the Tonel files. The pool reads and writes any path it is given; the policy of
//! which paths an image may read or write belongs to the host that forwards the primitive (the CLI
//! limits reads to the assets directory and to the Tonel files of the sources directory, writes to
//! those files: [`crate::sources`]).
//!
//! The data directory (ADR-T01 F row H5; slice tessera-hood-data, on the branch TESSERA):
//! [`Operation::Data`] appends to, reads a range of, sizes, lists, deletes, atomically replaces or
//! truncates a file or a directory inside the one directory the host granted, under the rules of
//! [`crate::data`] — the path checked before submission, each component looked at without
//! following it during the operation. TESSERA's file store keeps its log and checkpoints there.
//!
//! Operations of a crate above this one ([`Operation::Hosted`]; ADR-T01 F row H8, slice
//! tessera-hood-trust, on the branch TESSERA): the trust suite's signing and its keys by name need
//! a pool thread — a root signature takes a quarter of a second — and third-party code, which this
//! crate has none of (ADR-007). The host hands them in as a function to run.
//!
//! Secured connections, one wait for many, and pending places (ADR-T01 F rows H7 and H8, slice
//! tessera-carrier, on the branch TESSERA; TESSERA §6.5.4): a connection can carry its bytes through
//! a [`Carrier`](crate::Carrier) the host's maker gives ([`Operation::Secure`]; the module
//! `secured`); one operation waits for the first of up to [`MAX_READY_HANDLES`] connections and
//! listeners ([`Operation::Ready`]; the module `ready`), where the system tells which without a
//! turn over each; and a listener's connections that have not opened yet hold a bounded number of
//! places, each until a deadline the pool keeps itself ([`Operation::Pending`];
//! [`crate::pending`]).

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::net::{self, IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::address::Reach;
use crate::admission::{
    Admission, AdmissionRule, Admitted, descriptor_free, descriptors_exhausted,
};
use crate::carrier::{BINDING_BYTES, CarrierRole, Carriers};
use crate::data::DataOperation;
use crate::effect::{PrimitiveEffect, primitive_effect, primitive_may_suspend};
use crate::error::{NetError, NetErrorKind};
use crate::handshake::Handshake;
use crate::pending::{Pending, PendingRule, Place};
use crate::{clock, entropy};

mod attempt;
mod ready;
mod secured;

pub use attempt::MAX_ATTEMPTS;
use attempt::{Attempt, Stage};
pub use ready::MAX_READY_HANDLES;
pub use secured::Carrying;
use secured::{Line, NotPlain};

/// Longest uninterruptible wait inside a worker for reads, writes and sleeps.
pub const WAIT_SLICE: Duration = Duration::from_millis(25);

/// Period at which a worker re-tries a non-blocking accept.
pub const ACCEPT_POLL: Duration = Duration::from_millis(5);

/// The longest an accept waits before it tries again once no descriptor was free for a
/// connection (slice WS-RJ3): the wait doubles from [`ACCEPT_POLL`] up to this while the accepts
/// keep failing so, and a connection accepted ends it.
pub const EXHAUSTED_BACKOFF: Duration = Duration::from_millis(250);

/// The longest a write waits on Windows, where it takes one send timeout instead of slices
/// (ADR-024 B.12): the corpus's own write timeout, `NetSocket class >> writeTimeoutMillis`, which
/// also bounds a write the image gives no timeout.
#[cfg(windows)]
pub const WINDOWS_WRITE_LIMIT: Duration = Duration::from_secs(30);

/// Largest single read (bounds the buffer the image must hold).
pub const MAX_READ_BYTES: usize = 1 << 20;

/// Largest file [`Operation::ReadFile`] reads whole (the browser tool assets are a few
/// kilobytes each; the bound keeps a mistaken path from filling the heap).
pub const MAX_FILE_BYTES: usize = 16 << 20;

/// A listener or connection handle; `0` is never valid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Handle(pub u32);

impl fmt::Display for Handle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// Identifies a submitted operation; its completion carries the same id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OperationId(pub u64);

/// A blocking operation the pool executes. Each variant corresponds to one primitive of
/// [`PRIMITIVES`](crate::PRIMITIVES); see `corpus/Web-Server/PRIMITIVES.md` for the contract
/// as the image sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operation {
    /// `netListen` — bind a listening socket, on a loopback address or on one beyond that the host
    /// granted with its port ([`ServicePool::grant`]); any other is refused (ADR-008, SECURITY.md).
    Listen {
        /// The address to bind; port `0` asks for an ephemeral port, on loopback alone.
        addr: SocketAddr,
    },
    /// `netLocalPort` — the port a listener is bound to.
    LocalPort {
        /// The listener.
        listener: Handle,
    },
    /// `netAccept` — wait for a connection; `None` waits indefinitely.
    Accept {
        /// The listener.
        listener: Handle,
        /// How long to wait before answering [`Outcome::AcceptTimedOut`].
        timeout: Option<Duration>,
    },
    /// `netConnect` — connect to a loopback address, or to one beyond that the host granted with its
    /// port (ADR-T01 F row H4; [`ServicePool::grant`]); any other is refused with
    /// [`NetErrorKind::RemoteBindingRefused`] before anything is sent, as a listen is (ADR-008,
    /// SECURITY.md). The connection is held in the handle table as an accepted one is.
    Connect {
        /// The address, with a port from 1 to 65535.
        addr: SocketAddr,
        /// How long to try before answering [`Outcome::ConnectTimedOut`]: attempts of at most
        /// [`WAIT_SLICE`] each, the first made even for a timeout of zero; `None` makes one
        /// blocking attempt under the operating system's own limit.
        timeout: Option<Duration>,
    },
    /// `netConnectBegin` — begin a connection to an address that [`Operation::Connect`] may reach, and
    /// answer its handle at once (ADR-T01 F row H4's amendment, slice tessera-network). The handle is
    /// a connection's from then on: it is secured, waited for, read and written, and closed, and
    /// [`Operation::Ready`] reports it when it has failed, and when it is made if no carrier was
    /// asked for (the module `attempt`). At most [`MAX_ATTEMPTS`] are under way at once.
    Begin {
        /// The address, with a port from 1 to 65535.
        addr: SocketAddr,
        /// How long to try; `None` leaves it to the operating system's own limit.
        timeout: Option<Duration>,
    },
    /// `netRead` — read up to `max` bytes; `None` waits indefinitely.
    Read {
        /// The connection.
        connection: Handle,
        /// Upper bound on the bytes returned (`1..=MAX_READ_BYTES`).
        max: usize,
        /// How long to wait for the first byte before answering [`Outcome::ReadTimedOut`].
        timeout: Option<Duration>,
    },
    /// `netWrite` — write all of `bytes`, or as many as the deadline allows.
    Write {
        /// The connection.
        connection: Handle,
        /// The bytes to send.
        bytes: Vec<u8>,
        /// How long to keep trying before answering a short [`Outcome::Written`].
        timeout: Option<Duration>,
    },
    /// `netShutdown` — close the sending direction (the peer reads end of file).
    Shutdown {
        /// The connection.
        connection: Handle,
    },
    /// `netClose` — release a listener or connection handle.
    Close {
        /// The handle.
        handle: Handle,
    },
    /// `clockMonotonicMillis`.
    MonotonicMillis,
    /// `clockContinuousMicros` — microseconds since the machine's boot on a clock that counts
    /// while the machine sleeps (ADR-T01 F row H13, on the branch TESSERA;
    /// [`clock::continuous_micros`]).
    ContinuousMicros,
    /// `clockWallMillis`.
    WallMillis,
    /// `clockSleepMillis` — suspend for a duration (no external effect).
    Sleep {
        /// How long.
        duration: Duration,
    },
    /// `entropyBytes` — operating-system entropy (§30.4).
    Entropy {
        /// How many bytes (`0..=MAX_ENTROPY_BYTES`).
        count: usize,
    },
    /// `fileRead` — the whole contents of one file of at most [`MAX_FILE_BYTES`] (an external
    /// input, §30.1); for serving the tool assets from disk during development.
    ReadFile {
        /// The file, as the host resolved it.
        path: PathBuf,
    },
    /// `fileWrite` — replace one whole file with at most [`MAX_FILE_BYTES`] bytes (an external
    /// effect, §30.1; ADR-021 D.6): the bytes go to a temporary file in the same directory, which
    /// a rename then puts in place, so the file is either the old one or the new one; a missing
    /// parent directory is created, one level only. For the Tonel files `manytalk serve
    /// --sources-dir` lets the image rewrite.
    WriteFile {
        /// The file, as the host resolved it ([`crate::sources::source_file`]).
        path: PathBuf,
        /// The new contents.
        bytes: Vec<u8>,
    },
    /// `dataAppend`, `dataRead`, `dataSize`, `dataList`, `dataDelete`, `dataReplace` and
    /// `dataTruncate` — a file or a directory of the data directory the host granted (an external
    /// effect, §30.1; ADR-T01 F row H5, slice tessera-hood-data, on the branch TESSERA), under the
    /// rules of [`crate::data`]: a path relative to the granted directory, no symbolic link
    /// followed.
    Data(DataOperation),
    /// An operation of a crate above this one, which the pool runs and does not know:
    /// `trustKeyGenerate` to `trustSecretDerive`, `mt-trust`'s (ADR-T01 F row H8, slice
    /// tessera-hood-trust, on the branch TESSERA).
    Hosted(HostedOperation),
    /// `netSecure` — carry every byte of the connection from now on through a carrier of the host's
    /// maker ([`ServicePool::carry_with`]; ADR-T01 F row H8, slice tessera-carrier, on the branch
    /// TESSERA). It answers at once: the handshake goes on with every later operation on the
    /// connection. Refused once a byte of the connection was read or written, and a second time.
    Secure {
        /// The connection.
        connection: Handle,
        /// Which end of it this is.
        role: CarrierRole,
    },
    /// `netCarrier` — how far the connection's carrier is ([`Carrying`]); the failure of a
    /// handshake that failed.
    Carrier {
        /// The connection.
        connection: Handle,
    },
    /// `netExporter` — the binding of a secured connection for a context, once its handshake is
    /// over: the same at both its ends and at no other connection.
    Exporter {
        /// The connection.
        connection: Handle,
        /// What the binding is for.
        context: [u8; BINDING_BYTES],
    },
    /// `netRekey` — change the keys of a secured connection, in both directions.
    Rekey {
        /// The connection.
        connection: Handle,
    },
    /// `netReady` — wait for the first of many connections and listeners that can be read or
    /// accepted from, and answer all that can (ADR-T01 F row H7).
    Ready {
        /// The connections and listeners, at most [`MAX_READY_HANDLES`]; one that is not open is
        /// ready, as a connection at its end is.
        handles: Vec<Handle>,
        /// How long to wait before answering none; zero only looks.
        timeout: Option<Duration>,
    },
    /// `netPending` — hold the connections a listener accepts from now on to a rule: a bounded
    /// number of them pending, each until [`Operation::Opened`] or [`Operation::Close`], or until a
    /// deadline at which the pool closes it (ADR-T01 F row H7; [`crate::pending`]).
    Pending {
        /// The listener.
        listener: Handle,
        /// The rule, one for all listeners of the pool.
        rule: PendingRule,
    },
    /// `netOpened` — the connection has opened, and gives back its pending place if it holds one.
    Opened {
        /// The connection.
        connection: Handle,
    },
}

/// What an [`Operation::Hosted`] runs, under the name of its primitive. Two are equal when they are
/// the same one.
#[derive(Clone)]
pub struct HostedOperation {
    name: &'static str,
    run: Arc<HostedFunction>,
}

type HostedFunction = dyn Fn() -> Result<Outcome, NetError> + Send + Sync;

impl HostedOperation {
    /// `run` as the primitive `name`, one of [`PRIMITIVES`](crate::PRIMITIVES). It blocks a pool
    /// thread for as long as it runs, so it must end by itself.
    pub fn new(
        name: &'static str,
        run: impl Fn() -> Result<Outcome, NetError> + Send + Sync + 'static,
    ) -> Self {
        Self {
            name,
            run: Arc::new(run),
        }
    }
}

impl fmt::Debug for HostedOperation {
    /// The name alone: what the function holds is its crate's to show or not.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("HostedOperation").field(&self.name).finish()
    }
}

impl PartialEq for HostedOperation {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && Arc::ptr_eq(&self.run, &other.run)
    }
}

impl Eq for HostedOperation {}

impl Operation {
    /// The selector of the primitive this operation implements.
    pub const fn primitive_name(&self) -> &'static str {
        match self {
            Self::Listen { .. } => "netListen",
            Self::LocalPort { .. } => "netLocalPort",
            Self::Accept { .. } => "netAccept",
            Self::Connect { .. } => "netConnect",
            Self::Begin { .. } => "netConnectBegin",
            Self::Read { .. } => "netRead",
            Self::Write { .. } => "netWrite",
            Self::Shutdown { .. } => "netShutdown",
            Self::Close { .. } => "netClose",
            Self::MonotonicMillis => "clockMonotonicMillis",
            Self::ContinuousMicros => "clockContinuousMicros",
            Self::WallMillis => "clockWallMillis",
            Self::Sleep { .. } => "clockSleepMillis",
            Self::Entropy { .. } => "entropyBytes",
            Self::ReadFile { .. } => "fileRead",
            Self::WriteFile { .. } => "fileWrite",
            Self::Data(operation) => operation.primitive_name(),
            Self::Hosted(operation) => operation.name,
            Self::Secure { .. } => "netSecure",
            Self::Carrier { .. } => "netCarrier",
            Self::Exporter { .. } => "netExporter",
            Self::Rekey { .. } => "netRekey",
            Self::Ready { .. } => "netReady",
            Self::Pending { .. } => "netPending",
            Self::Opened { .. } => "netOpened",
        }
    }

    /// The §30.1 effect category, as recorded in [`PRIMITIVES`](crate::PRIMITIVES).
    pub fn effect(&self) -> PrimitiveEffect {
        primitive_effect(self.primitive_name()).unwrap_or(PrimitiveEffect::ExternalEffect)
    }

    /// Whether the operation may park the invoking logical process for an unbounded time.
    pub fn may_suspend(&self) -> bool {
        primitive_may_suspend(self.primitive_name())
    }
}

/// The successful result of an [`Operation`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A listener is bound.
    Listening {
        /// Its handle.
        listener: Handle,
        /// The actual port (meaningful when `0` was requested).
        port: u16,
    },
    /// The listener's port.
    LocalPort(u16),
    /// A connection was accepted.
    Accepted {
        /// Its handle.
        connection: Handle,
        /// The peer's address.
        peer: SocketAddr,
    },
    /// No connection arrived before the deadline.
    AcceptTimedOut,
    /// A connection was made (`netConnect`), or begun (`netConnectBegin`).
    Connected {
        /// Its handle, which every operation on a connection takes as an accepted one's.
        connection: Handle,
    },
    /// The connection was refused: nothing listens on the port, or the attempt was reset (macOS
    /// resets some attempts on a listener whose backlog is full).
    ConnectRefused,
    /// The connection was not made before the deadline (or, without one, within the operating
    /// system's own limit).
    ConnectTimedOut,
    /// Bytes were read; an empty vector is end of file.
    Data(Vec<u8>),
    /// No byte arrived before the deadline.
    ReadTimedOut,
    /// Bytes were written; fewer than requested only when the deadline passed.
    Written(usize),
    /// The sending direction is closed.
    ShutDown,
    /// The handle is released.
    Closed,
    /// Milliseconds on the monotonic clock.
    MonotonicMillis(u64),
    /// Microseconds since the machine's boot on the clock that counts through sleep
    /// (`clockContinuousMicros`; ADR-T01 F row H13).
    ContinuousMicros(u64),
    /// Milliseconds since the Unix epoch.
    WallMillis(u64),
    /// The sleep is over.
    Slept,
    /// Entropy bytes.
    Entropy(Vec<u8>),
    /// The contents of the file.
    FileContents(Vec<u8>),
    /// The file was replaced by this many bytes.
    FileWritten(usize),
    /// A data file's size after an append, a replace or a truncate (ADR-T01 F row H5).
    DataWritten(u64),
    /// A data file's size, `None` when it does not exist (`dataSize`).
    DataSize(Option<u64>),
    /// A data directory's entries, each name with whether it is a directory, sorted bytewise
    /// (`dataList`).
    DataEntries(Vec<(String, bool)>),
    /// Whether a data file was there to delete (`dataDelete`).
    DataDeleted(bool),
    /// A hosted operation's bytes, or that it found none ([`Operation::Hosted`]; ADR-T01 F row H8).
    HostedBytes(Option<Vec<u8>>),
    /// A hosted operation's yes or no.
    HostedTruth(bool),
    /// A hosted operation is done and has nothing to answer.
    HostedDone,
    /// The connection has a carrier, whose handshake began (`netSecure`).
    Secured,
    /// How far the connection's carrier is (`netCarrier`).
    Carrying(Carrying),
    /// The connection's binding (`netExporter`).
    Binding([u8; BINDING_BYTES]),
    /// The keys are changed (`netRekey`).
    Rekeyed,
    /// The places, from 0, of the handles that are ready, in their order; none when the time passed
    /// (`netReady`).
    Ready(Vec<u16>),
    /// The listener is held to the rule (`netPending`).
    Held,
    /// The connection holds no pending place any more (`netOpened`).
    Opened,
}

/// A finished operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completion {
    /// The id [`ServicePool::submit`] answered.
    pub id: OperationId,
    /// What happened.
    pub result: Result<Outcome, NetError>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn pool_shut_down() -> NetError {
    NetError::new(
        NetErrorKind::PoolShutDown,
        "the blocking-service pool is shutting down",
    )
}

/// What the scheduler installs to be told of the completion of every operation a logical
/// process parks on (ADR-011 B.3): called on the pool thread that produced the completion, after
/// it is in the queue.
pub type Waker = Box<dyn Fn(OperationId) + Send + Sync>;

/// Who is told that a completion is in the [`CompletionQueue`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Notify {
    /// The queue's waiters and its [`Waker`]: an operation a logical process parks on
    /// ([`ServicePool::submit`]).
    Waker,
    /// The queue's waiters alone: an operation its submitting thread waits for itself
    /// ([`ServicePool::submit_without_waker`]; ADR-011 notes "WS-K6").
    Waiters,
}

/// Completions waiting to be collected — by the re-executed primitive of a parked process, or
/// by the thread that waits for its own operation ([`SyncNet`](crate::SyncNet)) — both kinds in
/// one queue, in completion order.
#[derive(Default)]
pub struct CompletionQueue {
    queue: Mutex<VecDeque<Completion>>,
    ready: Condvar,
    waker: Mutex<Option<Waker>>,
}

impl CompletionQueue {
    /// An empty queue.
    pub fn new() -> Self {
        Self::default()
    }

    /// Installs (or replaces) the waker [`push`](Self::push) calls with the id of every
    /// completion once it is queued: the scheduler's `service_completed`, which wakes the parked
    /// process (ADR-011 B.3). The completion itself stays in the queue for the re-executed
    /// primitive to [`take`](Self::take). The pool calls it for the operations
    /// [`ServicePool::submit`] queues, never for those of
    /// [`ServicePool::submit_without_waker`].
    pub fn set_waker(&self, waker: Waker) {
        *lock(&self.waker) = Some(waker);
    }

    /// Removes the waker.
    pub fn clear_waker(&self) {
        *lock(&self.waker) = None;
    }

    /// Appends a completion, wakes every waiter and calls the waker.
    pub fn push(&self, completion: Completion) {
        self.deliver(completion, Notify::Waker);
    }

    /// Appends a completion and wakes every waiter, and calls the waker only when `notify` is
    /// [`Notify::Waker`]: both kinds take their place in the one order of the queue.
    fn deliver(&self, completion: Completion, notify: Notify) {
        let id = completion.id;
        lock(&self.queue).push_back(completion);
        self.ready.notify_all();
        if notify == Notify::Waker
            && let Some(waker) = lock(&self.waker).as_ref()
        {
            waker(id);
        }
    }

    /// The oldest completion, if any, without waiting.
    pub fn try_pop(&self) -> Option<Completion> {
        lock(&self.queue).pop_front()
    }

    /// The oldest completion, waiting at most `timeout` for one to arrive.
    pub fn pop_timeout(&self, timeout: Duration) -> Option<Completion> {
        let deadline = Instant::now() + timeout;
        let mut queue = lock(&self.queue);
        loop {
            if let Some(completion) = queue.pop_front() {
                return Some(completion);
            }
            let now = Instant::now();
            if now >= deadline {
                return None;
            }
            queue = self
                .ready
                .wait_timeout(queue, deadline - now)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// Removes the completion of `id` if it has arrived, leaving the others in order.
    pub fn take(&self, id: OperationId) -> Option<Completion> {
        let mut queue = lock(&self.queue);
        let position = queue.iter().position(|completion| completion.id == id)?;
        queue.remove(position)
    }

    /// Waits for the completion of `id` (at most `timeout`, or indefinitely for `None`) and
    /// removes it, leaving other completions in order.
    pub fn wait_for(&self, id: OperationId, timeout: Option<Duration>) -> Option<Completion> {
        let deadline = timeout.map(|timeout| Instant::now() + timeout);
        let mut queue = lock(&self.queue);
        loop {
            if let Some(position) = queue.iter().position(|completion| completion.id == id) {
                return queue.remove(position);
            }
            queue = match deadline {
                None => self
                    .ready
                    .wait(queue)
                    .unwrap_or_else(PoisonError::into_inner),
                Some(deadline) => {
                    let now = Instant::now();
                    if now >= deadline {
                        return None;
                    }
                    self.ready
                        .wait_timeout(queue, deadline - now)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                }
            };
        }
    }

    /// Number of completions waiting.
    pub fn len(&self) -> usize {
        lock(&self.queue).len()
    }

    /// Whether no completion is waiting.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

struct ListenerEntry {
    listener: Arc<TcpListener>,
    /// The address it is bound to, which [`ServicePool::listens_on`] compares (the branch
    /// TESSERA's decision T32).
    local: SocketAddr,
    closed: Arc<AtomicBool>,
    /// What a connection passes before its accept answers it, if anything.
    gate: Option<Gate>,
}

/// What a listener holds a connection to before its accept answers it.
#[derive(Clone)]
enum Gate {
    /// An adopted listener's handshake ([`ServicePool::adopt_listener`]; ADR-035 J.6, slice
    /// WS-RJ2).
    Handshake(Arc<Handshake>),
    /// A listener `netListen` bound under an admission rule
    /// ([`ServicePool::admit_listens`]; slice WS-RJ3): its connections admitted once they sent a
    /// request.
    Admission(Arc<Admission>),
    /// A listener whose connections hold a pending place from their acceptance on
    /// ([`Operation::Pending`]; ADR-T01 F row H7, slice tessera-carrier): the accept takes the place
    /// before it accepts, and passes every connection at once.
    Pending(Arc<Pending>),
}

impl Gate {
    /// A connection just accepted: passed at once, or kept, or closed.
    fn admit(&self, stream: TcpStream, peer: SocketAddr) -> Option<Admitted> {
        match self {
            Gate::Pending(_) => Some(Admitted {
                stream,
                peer,
                prefix: Vec::new(),
            }),
            Gate::Handshake(handshake) => {
                handshake
                    .admit(stream, peer)
                    .map(|(stream, peer)| Admitted {
                        stream,
                        peer,
                        prefix: Vec::new(),
                    })
            }
            Gate::Admission(admission) => admission.admit(stream, peer),
        }
    }

    /// The first kept connection that passed by now, if any.
    fn ready(&self) -> Option<Admitted> {
        match self {
            Gate::Pending(_) => None,
            Gate::Handshake(handshake) => handshake.ready().map(|(stream, peer)| Admitted {
                stream,
                peer,
                prefix: Vec::new(),
            }),
            Gate::Admission(admission) => admission.ready(),
        }
    }

    /// The place the next connection of a listener under the pending rule takes, if one is free.
    fn place(&self) -> Option<Place<'_>> {
        match self {
            Gate::Pending(pending) => pending.place(),
            _ => None,
        }
    }

    /// Whether the listener takes another connection now ([`Admission::has_room`]), `place` taken
    /// for it under the pending rule.
    fn has_room(&self, place: Option<&Place<'_>>) -> bool {
        match self {
            Gate::Pending(_) => place.is_some(),
            Gate::Handshake(_) => true,
            Gate::Admission(admission) => admission.has_room(),
        }
    }

    /// Closes the oldest kept connection, a descriptor freed: whether there was one.
    fn shed_oldest(&self) -> bool {
        match self {
            // A pending connection has its whole deadline (TESSERA §6.5.4).
            Gate::Pending(_) => false,
            Gate::Handshake(handshake) => handshake.shed_oldest(),
            Gate::Admission(admission) => admission.shed_oldest(),
        }
    }
}

struct ConnectionEntry {
    stream: Arc<TcpStream>,
    closed: Arc<AtomicBool>,
    /// What an admission read of the connection before its accept answered it, which its first
    /// reads answer before the stream's bytes (slice WS-RJ3); empty otherwise.
    prefix: Mutex<Vec<u8>>,
    /// What its bytes go through ([`Operation::Secure`]).
    line: Arc<Line>,
}

impl ConnectionEntry {
    /// A connection over `stream`, of which an admission read `prefix`; `exposed` says that it goes
    /// beyond loopback, so that no plain byte may pass.
    fn new(stream: TcpStream, prefix: Vec<u8>, exposed: bool) -> ConnectionEntry {
        ConnectionEntry {
            stream: Arc::new(stream),
            closed: Arc::new(AtomicBool::new(false)),
            line: Arc::new(Line::new(!prefix.is_empty(), exposed)),
            prefix: Mutex::new(prefix),
        }
    }
}

/// What an operation on a connection works with: its stream, its closed flag, its line.
type OpenConnection = (Arc<TcpStream>, Arc<AtomicBool>, Arc<Line>);

#[derive(Default)]
struct HandleTable {
    next: u32,
    listeners: HashMap<u32, ListenerEntry>,
    connections: HashMap<u32, ConnectionEntry>,
    /// Connections begun and not found made yet ([`Operation::Begin`]).
    attempts: HashMap<u32, Attempt>,
}

impl HandleTable {
    fn allocate(&mut self) -> Handle {
        self.next += 1;
        Handle(self.next)
    }

    fn insert_listener(
        &mut self,
        listener: TcpListener,
        local: SocketAddr,
        gate: Option<Gate>,
    ) -> Handle {
        let handle = self.allocate();
        self.listeners.insert(
            handle.0,
            ListenerEntry {
                listener: Arc::new(listener),
                local,
                closed: Arc::new(AtomicBool::new(false)),
                gate,
            },
        );
        handle
    }

    /// Enters `stream` as [`ConnectionEntry::new`] takes it.
    fn insert_connection(&mut self, stream: TcpStream, prefix: Vec<u8>, exposed: bool) -> Handle {
        let handle = self.allocate();
        self.connections
            .insert(handle.0, ConnectionEntry::new(stream, prefix, exposed));
        handle
    }

    fn listener(&self, handle: Handle) -> Result<(Arc<TcpListener>, Arc<AtomicBool>), NetError> {
        self.listeners
            .get(&handle.0)
            .map(|entry| (Arc::clone(&entry.listener), Arc::clone(&entry.closed)))
            .ok_or_else(|| NetError::invalid_handle(handle.0))
    }

    /// Whether an open listener of the table is bound to `addr`.
    fn listens_on(&self, addr: SocketAddr) -> bool {
        self.listeners.values().any(|entry| entry.local == addr)
    }

    fn gate(&self, handle: Handle) -> Option<Gate> {
        self.listeners
            .get(&handle.0)
            .and_then(|entry| entry.gate.clone())
    }

    /// Up to `max` bytes of what an admission read of `handle` before its accept, taken: `None`
    /// once there is nothing left of it (or no such connection).
    fn take_prefix(&self, handle: Handle, max: usize) -> Option<Vec<u8>> {
        let entry = self.connections.get(&handle.0)?;
        let mut prefix = lock(&entry.prefix);
        if prefix.is_empty() {
            return None;
        }
        let count = max.min(prefix.len());
        Some(prefix.drain(..count).collect())
    }

    fn connection(&self, handle: Handle) -> Result<OpenConnection, NetError> {
        self.connections
            .get(&handle.0)
            .map(|entry| {
                (
                    Arc::clone(&entry.stream),
                    Arc::clone(&entry.closed),
                    Arc::clone(&entry.line),
                )
            })
            .ok_or_else(|| NetError::invalid_handle(handle.0))
    }

    fn close(&mut self, handle: Handle) -> Result<(), NetError> {
        if let Some(entry) = self.listeners.remove(&handle.0) {
            entry.closed.store(true, Ordering::Release);
            return Ok(());
        }
        if let Some(entry) = self.connections.remove(&handle.0) {
            entry.closed.store(true, Ordering::Release);
            // A secured connection's last word: what tells the peer an end from a cut.
            if let Some(secured) = entry.line.secured() {
                secured.end(&entry.stream);
            }
            // Wakes a worker blocked in a read or write on a clone of the stream; a socket that
            // is already closed by the peer makes `shutdown` fail, which is of no consequence.
            let _ = entry.stream.shutdown(net::Shutdown::Both);
            return Ok(());
        }
        // Its thread drops what it makes, which nobody has a handle for any more.
        if self.attempts.remove(&handle.0).is_some() {
            return Ok(());
        }
        Err(NetError::invalid_handle(handle.0))
    }

    fn close_all(&mut self) {
        let handles: Vec<u32> = self
            .listeners
            .keys()
            .chain(self.connections.keys())
            .chain(self.attempts.keys())
            .copied()
            .collect();
        for handle in handles {
            let _ = self.close(Handle(handle));
        }
    }
}

struct Shared {
    /// Operations waiting for a thread, each with who is told of its completion.
    pending: Mutex<VecDeque<(OperationId, Operation, Notify)>>,
    available: Condvar,
    handles: Mutex<HandleTable>,
    completions: Arc<CompletionQueue>,
    stopping: AtomicBool,
    next_id: AtomicU64,
    in_flight: AtomicUsize,
    max_pending: usize,
    /// The rule every listener `netListen` binds is held to while one is set
    /// ([`ServicePool::admit_listens`]; slice WS-RJ3).
    listen_rule: Mutex<Option<AdmissionRule>>,
    /// The host's maker of carriers ([`ServicePool::carry_with`]).
    carriers: Mutex<Option<Arc<dyn Carriers>>>,
    /// What the host granted ([`ServicePool::grant`]).
    reach: Mutex<Reach>,
    /// Loopback addresses held to what holds beyond loopback ([`ServicePool::expose`]).
    exposed: Mutex<BTreeSet<IpAddr>>,
    /// Addresses that are far off, and how long a connection there takes ([`ServicePool::distance`]).
    distances: Mutex<HashMap<IpAddr, Duration>>,
    /// How many connections are being made ([`Operation::Begin`]).
    attempting: Arc<AtomicUsize>,
    /// The pending connections ([`Operation::Pending`]).
    places: Arc<Pending>,
    /// The thread that closes them at their deadlines, there since the first rule.
    deadlines: Mutex<Option<JoinHandle<()>>>,
}

/// A bounded set of OS threads executing blocking operations (§27.1 "a separately bounded
/// facility"), delivering their completions to a [`CompletionQueue`].
///
/// Dropping the pool shuts it down: pending operations fail with
/// [`NetErrorKind::PoolShutDown`], open handles are closed and the threads are joined.
pub struct ServicePool {
    shared: Arc<Shared>,
    workers: Mutex<Vec<JoinHandle<()>>>,
}

impl ServicePool {
    /// A pool of `max_threads` threads (at least one) with an unbounded pending queue.
    pub fn new(max_threads: usize) -> Self {
        Self::with_limits(max_threads, usize::MAX)
    }

    /// A pool of `max_threads` threads (at least one) that refuses submissions with
    /// [`NetErrorKind::QueueFull`] once `max_pending` operations wait for a thread.
    pub fn with_limits(max_threads: usize, max_pending: usize) -> Self {
        let shared = Arc::new(Shared {
            pending: Mutex::new(VecDeque::new()),
            available: Condvar::new(),
            handles: Mutex::new(HandleTable::default()),
            completions: Arc::new(CompletionQueue::new()),
            stopping: AtomicBool::new(false),
            next_id: AtomicU64::new(0),
            in_flight: AtomicUsize::new(0),
            max_pending,
            listen_rule: Mutex::new(None),
            carriers: Mutex::new(None),
            reach: Mutex::new(Reach::default()),
            exposed: Mutex::new(BTreeSet::new()),
            distances: Mutex::new(HashMap::new()),
            attempting: Arc::new(AtomicUsize::new(0)),
            places: Arc::new(Pending::default()),
            deadlines: Mutex::new(None),
        });
        let workers = (0..max_threads.max(1))
            .map(|index| {
                let shared = Arc::clone(&shared);
                thread::Builder::new()
                    .name(format!("mt-net-service-{index}"))
                    .spawn(move || worker_loop(&shared))
                    .expect("spawning a blocking-service thread")
            })
            .collect();
        Self {
            shared,
            workers: Mutex::new(workers),
        }
    }

    /// Queues an operation a logical process parks on (ADR-011 B.3); the completion carrying
    /// the answered id arrives on [`completions`](Self::completions), and the queue's
    /// [`Waker`] is called with the id, which wakes the process registered for it.
    pub fn submit(&self, operation: Operation) -> Result<OperationId, NetError> {
        self.enqueue(operation, Notify::Waker)
    }

    /// Queues an operation the calling thread then waits for itself
    /// ([`CompletionQueue::wait_for`]), as every [`SyncNet`](crate::SyncNet) operation does: a
    /// host's synchronous externals (ADR-011 B.3), and the fallback of a process outside the
    /// scheduler. The completion arrives on [`completions`](Self::completions) in the same
    /// order as any other and wakes the same waiters, but it bypasses the [`Waker`]: no process
    /// registers for it, and the scheduler, told of it, would keep its id among its early
    /// completions for the session's lifetime (ADR-011 notes "WS-K5", owner question 1, and
    /// "WS-K6"; §27.1).
    pub fn submit_without_waker(&self, operation: Operation) -> Result<OperationId, NetError> {
        self.enqueue(operation, Notify::Waiters)
    }

    /// Queues `operation` for a thread, with who is told of its completion.
    fn enqueue(&self, operation: Operation, notify: Notify) -> Result<OperationId, NetError> {
        let mut pending = lock(&self.shared.pending);
        if self.shared.stopping.load(Ordering::Acquire) {
            return Err(pool_shut_down());
        }
        if pending.len() >= self.shared.max_pending {
            return Err(NetError::new(
                NetErrorKind::QueueFull,
                format!(
                    "the blocking-service pool already has {} pending operations",
                    pending.len()
                ),
            ));
        }
        let id = OperationId(self.shared.next_id.fetch_add(1, Ordering::Relaxed) + 1);
        pending.push_back((id, operation, notify));
        drop(pending);
        self.shared.available.notify_one();
        Ok(id)
    }

    /// Adopts a listener the host bound (ADR-035 J.6; slice WS-RJ2): a supervised child's private
    /// listener, which the image serves through the answered handle as if `netListen` had bound
    /// it. With a [`Handshake`], every connection it accepts must first send the supervisor's
    /// secret — read within [`crate::HANDSHAKE_READ`], off the serial accept, and compared in time
    /// that does not depend on where it differs (`crate::handshake`) — before it is sent the
    /// child's greeting, and only then is its handle answered; any other connection is closed
    /// unanswered, so that no
    /// process but the supervisor learns the greeting, and the supervisor, which forwards nothing
    /// before the greeting, never forwards to another listener that took the port. Only a loopback
    /// listener is adopted, whatever the host granted ([`NetErrorKind::RemoteBindingRefused`]
    /// otherwise, ADR-008): the secret and the greeting are plain. Answers the handle and the bound
    /// port.
    pub fn adopt_listener(
        &self,
        listener: TcpListener,
        handshake: Option<Handshake>,
    ) -> Result<(Handle, u16), NetError> {
        let addr = listener.local_addr()?;
        if self.shared.is_exposed(addr.ip()) {
            return Err(NetError::new(
                NetErrorKind::RemoteBindingRefused,
                "adopting a listener on an address other than loopback is refused (ADR-008)",
            ));
        }
        listener.set_nonblocking(true)?;
        let gate = handshake.map(|handshake| Gate::Handshake(Arc::new(handshake)));
        let handle = lock(&self.shared.handles).insert_listener(listener, addr, gate);
        Ok((handle, addr.port()))
    }

    /// Holds every listener `netListen` binds from now on to `rule` (slice WS-RJ3; the
    /// [`crate::admission`] module): its accept answers a connection only once it has sent a
    /// request, and the connections that have not wait under the rule's bounds; `None` binds
    /// plain listeners again. A host sets it around the doit that binds a server's port —
    /// `manytalk serve`'s, `manytalk mcp --web-port`'s — and clears it after, so that a listener
    /// the image binds later, for a protocol whose server speaks first, is left as it was.
    /// Listeners already bound keep what they had.
    pub fn admit_listens(&self, rule: Option<AdmissionRule>) {
        *lock(&self.shared.listen_rule) = rule;
    }

    /// Makes `carriers` the maker of the carriers `netSecure` gives a connection (ADR-T01 F row H8,
    /// slice tessera-carrier, on the branch TESSERA; [`crate::carrier`]). A pool without one
    /// secures nothing ([`NetErrorKind::Unsupported`]).
    pub fn carry_with(&self, carriers: Arc<dyn Carriers>) {
        *lock(&self.shared.carriers) = Some(carriers);
    }

    /// Grants the image the addresses of `reach`, in place of what was granted before (the branch
    /// TESSERA's decision T70; ADR-008): beyond loopback it listens on those of `reach.listen` and
    /// connects to those of `reach.connect`, each with its port, and to no other. Until a host
    /// grants some there is none. Loopback needs no grant here: which of its ports a connect may
    /// reach is the host's to decide ([`listens_on`](Self::listens_on),
    /// [`grants_connect`](Self::grants_connect)).
    pub fn grant(&self, reach: Reach) {
        *lock(&self.shared.reach) = reach;
    }

    /// Whether `addr` is among the addresses granted for a connect ([`grant`](Self::grant)),
    /// loopback or not.
    pub fn grants_connect(&self, addr: SocketAddr) -> bool {
        lock(&self.shared.reach).connect.contains(&addr)
    }

    /// Holds the loopback address `address` from now on to what holds beyond loopback: it is
    /// listened on and connected to only where granted, and its connections carry no plain byte.
    /// There is no way back and no way to relax the rule for another address, so whoever calls this
    /// can only forbid more. It is for tests, which open no listener on the network.
    pub fn expose(&self, address: IpAddr) {
        lock(&self.shared.exposed).insert(address);
    }

    /// Makes a connection begun to `address` ([`Operation::Begin`]) take `round_trip` before it is
    /// made or refused, as one to a distant machine does. It is for tests, whose machines are all
    /// this one.
    pub fn distance(&self, address: IpAddr, round_trip: Duration) {
        lock(&self.shared.distances).insert(address, round_trip);
    }

    /// Whether a listener of this pool is bound to `addr` now: one `netListen` bound or the host
    /// adopted ([`adopt_listener`](Self::adopt_listener)), from the completion that announced it
    /// until the `Close` of it or the pool's [`shutdown`](Self::shutdown), whichever process of
    /// the image holds it. The whole address is compared, so a listener on `::1` is not one on
    /// `127.0.0.1` at the same port. A host's grant of `netConnect` asks it (the branch TESSERA's
    /// decision T32: a process connects to the ports its own listeners are bound to and to those
    /// granted when it starts); the pool itself refuses no port.
    pub fn listens_on(&self, addr: SocketAddr) -> bool {
        lock(&self.shared.handles).listens_on(addr)
    }

    /// The queue completions are delivered to; the scheduler keeps a clone of the `Arc`.
    pub fn completions(&self) -> &Arc<CompletionQueue> {
        &self.shared.completions
    }

    /// Number of service threads.
    pub fn thread_count(&self) -> usize {
        lock(&self.workers).len()
    }

    /// Operations submitted but not yet picked up by a thread.
    pub fn pending(&self) -> usize {
        lock(&self.shared.pending).len()
    }

    /// Operations currently executing on a thread.
    pub fn in_flight(&self) -> usize {
        self.shared.in_flight.load(Ordering::Acquire)
    }

    /// Whether [`shutdown`](Self::shutdown) has been called.
    pub fn is_shut_down(&self) -> bool {
        self.shared.stopping.load(Ordering::Acquire)
    }

    /// Stops the pool: refuses further submissions, fails the pending operations with
    /// [`NetErrorKind::PoolShutDown`] (each completion told as its submission asked: one of
    /// [`submit_without_waker`](Self::submit_without_waker) to the queue's waiters alone),
    /// closes every open handle (which wakes blocked reads and writes), and joins the threads,
    /// each once it has delivered the completion of the operation it was executing. Idempotent.
    pub fn shutdown(&self) {
        self.shared.stopping.store(true, Ordering::Release);
        let drained: Vec<(OperationId, Operation, Notify)> =
            lock(&self.shared.pending).drain(..).collect();
        for (id, _, notify) in drained {
            self.shared.completions.deliver(
                Completion {
                    id,
                    result: Err(pool_shut_down()),
                },
                notify,
            );
        }
        self.shared.available.notify_all();
        lock(&self.shared.handles).close_all();
        let workers = std::mem::take(&mut *lock(&self.workers));
        for worker in workers {
            let _ = worker.join();
        }
        // After the workers, one of which may have begun it.
        self.shared.places.stop();
        if let Some(deadlines) = lock(&self.shared.deadlines).take() {
            let _ = deadlines.join();
        }
    }
}

impl Drop for ServicePool {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn worker_loop(shared: &Arc<Shared>) {
    loop {
        let job = {
            let mut pending = lock(&shared.pending);
            loop {
                if let Some(job) = pending.pop_front() {
                    break Some(job);
                }
                if shared.stopping.load(Ordering::Acquire) {
                    break None;
                }
                pending = shared
                    .available
                    .wait(pending)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        };
        let Some((id, operation, notify)) = job else {
            return;
        };
        shared.in_flight.fetch_add(1, Ordering::AcqRel);
        let result = shared.execute(operation);
        shared.in_flight.fetch_sub(1, Ordering::AcqRel);
        shared
            .completions
            .deliver(Completion { id, result }, notify);
    }
}

/// Reads one whole file of at most [`MAX_FILE_BYTES`]; a directory, a missing or unreadable
/// file is the operating system's error, a larger file [`NetErrorKind::InvalidArgument`]. The
/// message names no path (SECURITY.md: no data in error messages).
fn read_file(path: &Path) -> Result<Outcome, NetError> {
    let length = fs::metadata(path)?.len();
    if length > MAX_FILE_BYTES as u64 {
        return Err(NetError::new(
            NetErrorKind::InvalidArgument,
            format!("the file is larger than the {MAX_FILE_BYTES}-byte limit of fileRead"),
        ));
    }
    Ok(Outcome::FileContents(fs::read(path)?))
}

/// Distinguishes the temporary files of concurrent writes in one process.
static WRITE_SERIAL: AtomicU64 = AtomicU64::new(0);

/// Replaces the file at `path` with `bytes` (at most [`MAX_FILE_BYTES`]): a missing parent
/// directory is created (one level: its own parent must exist), the bytes are written to a
/// temporary file beside the target (`.<name>.writing-<pid>-<n>`, a name no Tonel reader takes for
/// a source file), created exclusively — an entry already under that name, a symbolic link
/// among them, fails the write instead of being followed — and renamed over the target, so a
/// reader sees the old file or the new one and a failure leaves the old file as it was; the
/// temporary file is removed on failure. The operating system's
/// error, or [`NetErrorKind::InvalidArgument`] for a file too large or a path without a file
/// name; the message names no path (SECURITY.md).
fn write_file(path: &Path, bytes: &[u8]) -> Result<Outcome, NetError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(NetError::new(
            NetErrorKind::InvalidArgument,
            format!("the contents are larger than the {MAX_FILE_BYTES}-byte limit of fileWrite"),
        ));
    }
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(NetError::new(
            NetErrorKind::InvalidArgument,
            "fileWrite needs the path of a file",
        ));
    };
    if !parent.is_dir() {
        match fs::create_dir(parent) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
    }
    let serial = WRITE_SERIAL.fetch_add(1, Ordering::Relaxed);
    let mut temporary_name = std::ffi::OsString::from(".");
    temporary_name.push(name);
    temporary_name.push(format!(".writing-{}-{serial}", std::process::id()));
    let temporary = parent.join(temporary_name);
    let written = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .and_then(|()| rename_over(&temporary, path));
    match written {
        Ok(()) => Ok(Outcome::FileWritten(bytes.len())),
        Err(error) => {
            let _ = fs::remove_file(&temporary);
            Err(error.into())
        }
    }
}

/// Renames the written temporary file over the target ([`retry_held`]).
pub(crate) fn rename_over(from: &Path, to: &Path) -> io::Result<()> {
    retry_held(|| fs::rename(from, to))
}

/// The answer of `rename`, a rename of a freshly written file over its target.
#[cfg(not(windows))]
pub(crate) fn retry_held(rename: impl Fn() -> io::Result<()>) -> io::Result<()> {
    rename()
}

/// The answer of `rename`, a rename of a freshly written file over its target, retried for up to a
/// second while Windows refuses because another process holds either file open — the operating
/// system's code 5 (`ERROR_ACCESS_DENIED`, the standard library's `PermissionDenied`) or 32
/// (`ERROR_SHARING_VIOLATION`, which it leaves unmapped): a scanner or a sync client holds a
/// freshly written file for a moment (ADR-024 B.5).
#[cfg(windows)]
pub(crate) fn retry_held(rename: impl Fn() -> io::Result<()>) -> io::Result<()> {
    const TRIES: u32 = 10;
    let mut tries = 1;
    loop {
        match rename() {
            Err(error) if tries < TRIES && matches!(error.raw_os_error(), Some(5 | 32)) => {
                tries += 1;
                thread::sleep(Duration::from_millis(100));
            }
            done => return done,
        }
    }
}

/// The time left until `deadline`, or `None` when it has passed; `Some(None)` means no
/// deadline.
fn remaining(deadline: Option<Instant>) -> Option<Option<Duration>> {
    match deadline {
        None => Some(None),
        Some(deadline) => {
            let now = Instant::now();
            (now < deadline).then(|| Some(deadline - now))
        }
    }
}

fn slice(remaining: Option<Duration>, slice: Duration) -> Duration {
    remaining
        .map_or(slice, |remaining| remaining.min(slice))
        .max(Duration::from_millis(1))
}

/// How long one attempt of a connect with a timeout takes, `left` of the timeout remaining: a
/// slice ([`WAIT_SLICE`]), so that the deadline and the pool's stop are looked at between them.
#[cfg(not(windows))]
fn connect_attempt(left: Duration) -> Duration {
    slice(Some(left), WAIT_SLICE)
}

/// How long one attempt of a connect with a timeout takes on Windows: all of `left`. Windows
/// answers a loopback connect to a port nothing listens on only after its own retries of the
/// attempt, about two seconds, and every new attempt starts them over, so attempts of a slice
/// would never see the refusal and would end every such connect at its deadline instead (found on
/// Windows 11, 2026-12-01). One attempt is answered by the refusal as soon as Windows gives it;
/// the pool's `shutdown` may wait for it, as it waits for a connect without a timeout.
#[cfg(windows)]
fn connect_attempt(left: Duration) -> Duration {
    left.max(Duration::from_millis(1))
}

fn is_retry(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
    )
}

/// Whether a connect's error is the listener's refusal, which `netConnect` answers as `nil`
/// ([`Outcome::ConnectRefused`]): nothing listens on the port, or a reset — macOS's answer to some
/// attempts on a listener whose backlog is full (slice tessera-hood-connect's probe: the 134th
/// attempt on a backlog of 128 was reset at once, and a later one was taken).
fn is_refusal(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::ConnectionRefused | io::ErrorKind::ConnectionReset
    )
}

impl Shared {
    fn execute(self: &Arc<Self>, operation: Operation) -> Result<Outcome, NetError> {
        match operation {
            Operation::Listen { addr } => self.listen(addr),
            Operation::LocalPort { listener } => {
                let (listener, _) = lock(&self.handles).listener(listener)?;
                Ok(Outcome::LocalPort(listener.local_addr()?.port()))
            }
            Operation::Accept { listener, timeout } => self.accept(listener, timeout),
            Operation::Connect { addr, timeout } => self.connect(addr, timeout),
            Operation::Begin { addr, timeout } => self.begin(addr, timeout),
            Operation::Read {
                connection,
                max,
                timeout,
            } => self.read(connection, max, timeout),
            Operation::Write {
                connection,
                bytes,
                timeout,
            } => self.write(connection, &bytes, timeout),
            Operation::Shutdown { connection } => self.shut_down(connection),
            Operation::Close { handle } => {
                let closed = lock(&self.handles).close(handle);
                self.places.closed(handle);
                closed.map(|()| Outcome::Closed)
            }
            Operation::MonotonicMillis => Ok(Outcome::MonotonicMillis(clock::monotonic_millis())),
            Operation::ContinuousMicros => {
                clock::continuous_micros().map(Outcome::ContinuousMicros)
            }
            Operation::WallMillis => Ok(Outcome::WallMillis(clock::wall_millis())),
            Operation::Sleep { duration } => self.sleep(duration),
            Operation::Entropy { count } => entropy::bytes(count).map(Outcome::Entropy),
            Operation::ReadFile { path } => read_file(&path),
            Operation::WriteFile { path, bytes } => write_file(&path, &bytes),
            Operation::Data(operation) => crate::data::execute(&operation),
            Operation::Hosted(operation) => (operation.run)(),
            Operation::Secure { connection, role } => self.secure(connection, role),
            Operation::Carrier { connection } => self.carrying(connection),
            Operation::Exporter {
                connection,
                context,
            } => self.binding(connection, &context),
            Operation::Rekey { connection } => self.rekey(connection),
            Operation::Ready { handles, timeout } => self.ready(&handles, timeout),
            Operation::Pending { listener, rule } => self.hold_to(listener, rule),
            Operation::Opened { connection } => {
                self.places.opened(connection);
                if self.settle(connection)? == Stage::None {
                    lock(&self.handles).connection(connection)?;
                }
                Ok(Outcome::Opened)
            }
        }
    }

    /// `netPending`: holds the connections `listener` accepts from now on to `rule` (the
    /// [`crate::pending`] module), and starts the thread that keeps the deadlines with the first
    /// rule. An accept that runs already is not held to it, so an image sets the rule before its
    /// first accept.
    fn hold_to(self: &Arc<Self>, listener: Handle, rule: PendingRule) -> Result<Outcome, NetError> {
        let mut deadlines = lock(&self.deadlines);
        if self.stopping.load(Ordering::Acquire) {
            return Err(pool_shut_down());
        }
        if deadlines.is_none() {
            let shared = Arc::clone(self);
            let thread = thread::Builder::new().name("mt-net-deadlines".to_string());
            *deadlines = Some(thread.spawn(move || {
                shared.places.run(|connection| {
                    // Closed already when the image was quicker.
                    let _ = lock(&shared.handles).close(connection);
                });
            })?);
        }
        drop(deadlines);
        match lock(&self.handles).gate(listener) {
            None | Some(Gate::Pending(_)) => {}
            Some(Gate::Handshake(_) | Gate::Admission(_)) => {
                return Err(NetError::new(
                    NetErrorKind::InvalidArgument,
                    "the listener is held to another rule",
                ));
            }
        }
        self.places.join(listener, rule)?;
        let mut handles = lock(&self.handles);
        match handles.listeners.get_mut(&listener.0) {
            Some(entry) => {
                entry.gate = Some(Gate::Pending(Arc::clone(&self.places)));
                Ok(Outcome::Held)
            }
            None => {
                drop(handles);
                self.places.closed(listener);
                Err(NetError::invalid_handle(listener.0))
            }
        }
    }

    /// Whether what goes to or comes from `address` leaves loopback, or is held to be so
    /// ([`ServicePool::expose`]).
    fn is_exposed(&self, address: IpAddr) -> bool {
        !address.is_loopback() || lock(&self.exposed).contains(&address)
    }

    /// Whether a connection between `peer` and this end of `stream` goes beyond loopback; so it does
    /// where the system does not say what this end's address is.
    fn goes_beyond(&self, stream: &TcpStream, peer: SocketAddr) -> bool {
        self.is_exposed(peer.ip())
            || stream
                .local_addr()
                .map_or(true, |own| self.is_exposed(own.ip()))
    }

    /// Closes the connection, on which a plain operation was asked for though it goes beyond
    /// loopback: the operation's failure.
    fn refuse_plain(&self, handle: Handle) -> NetError {
        // Closed already when another operation was refused first.
        let _ = lock(&self.handles).close(handle);
        self.places.closed(handle);
        NetError::new(
            NetErrorKind::NotSecured,
            "a connection beyond loopback carries nothing before it is secured (ADR-008); it is \
             closed",
        )
    }

    fn listen(&self, addr: SocketAddr) -> Result<Outcome, NetError> {
        let exposed = self.is_exposed(addr.ip());
        if exposed && !lock(&self.reach).listen.contains(&addr) {
            return Err(NetError::new(
                NetErrorKind::RemoteBindingRefused,
                "listening on an address other than loopback is refused unless it is granted \
                 (ADR-008)",
            ));
        }
        if exposed && lock(&self.listen_rule).is_some() {
            return Err(NetError::new(
                NetErrorKind::RemoteBindingRefused,
                "a listener that reads a request before its accept is on loopback (ADR-008)",
            ));
        }
        let listener = TcpListener::bind(addr)?;
        listener.set_nonblocking(true)?;
        let local = listener.local_addr()?;
        let gate = lock(&self.listen_rule)
            .clone()
            .map(|rule| Gate::Admission(Arc::new(Admission::new(rule))));
        let handle = lock(&self.handles).insert_listener(listener, local, gate);
        Ok(Outcome::Listening {
            listener: handle,
            port: local.port(),
        })
    }

    fn accept(&self, handle: Handle, timeout: Option<Duration>) -> Result<Outcome, NetError> {
        let (listener, closed) = lock(&self.handles).listener(handle)?;
        let gate = lock(&self.handles).gate(handle);
        let deadline = timeout.map(|timeout| Instant::now() + timeout);
        let mut backoff = Duration::ZERO;
        loop {
            if closed.load(Ordering::Acquire) {
                return Err(NetError::invalid_handle(handle.0));
            }
            if self.stopping.load(Ordering::Acquire) {
                return Err(pool_shut_down());
            }
            // A gate keeps its checks off this loop: an adopted listener's handshake (ADR-035
            // J.6, slice WS-RJ2) and an admission (slice WS-RJ3) pass a connection at once when it
            // is ready, else keep it among their waiting ones, looked at at every turn. A full
            // admission whose oldest is young leaves the next connection in the backlog for now.
            let ready = || gate.as_ref().and_then(Gate::ready);
            // No descriptor for the next connection (slice WS-RJ3): never an error to the image,
            // whose serving would end, nor an accept that fails — macOS's drops the connection at
            // the head of the backlog. The oldest connection that sent no request is closed for
            // it, and the accept tries again at once; with none to close it waits, longer while
            // descriptors stay short.
            let mut exhausted = || {
                if gate.as_ref().is_some_and(Gate::shed_oldest) {
                    return (ready(), None);
                }
                backoff = (backoff * 2).clamp(ACCEPT_POLL, EXHAUSTED_BACKOFF);
                (ready(), Some(backoff))
            };
            // Under the pending rule a place is taken before the accept, so that the count holds
            // over every listener; the turn gives it back when it accepts none.
            let place = gate.as_ref().and_then(Gate::place);
            let (accepted, wait) = if gate
                .as_ref()
                .is_some_and(|gate| !gate.has_room(place.as_ref()))
            {
                (ready(), Some(ACCEPT_POLL))
            } else if !descriptor_free(&listener) {
                exhausted()
            } else {
                match listener.accept() {
                    Ok((stream, peer)) => {
                        backoff = Duration::ZERO;
                        let accepted = match &gate {
                            None => Some(Admitted {
                                stream,
                                peer,
                                prefix: Vec::new(),
                            }),
                            Some(gate) => gate.admit(stream, peer).or_else(ready),
                        };
                        (accepted, None)
                    }
                    Err(error) if is_retry(&error) => (ready(), Some(ACCEPT_POLL)),
                    // A peer that went before its accept: the next connection.
                    Err(error) if error.kind() == io::ErrorKind::ConnectionAborted => {
                        (ready(), None)
                    }
                    // Another thread took the descriptor since the look: the same.
                    Err(error) if descriptors_exhausted(&error) => exhausted(),
                    Err(error) => return Err(error.into()),
                }
            };
            if let Some(Admitted {
                stream,
                peer,
                prefix,
            }) = accepted
            {
                // What the image does with a connection takes a descriptor too — its hand-over's
                // entropy is read from a file on POSIX —, so a connection answered under a gate
                // leaves one free, a waiting connection closed for it where none is (slice WS-RJ3).
                if let Some(gate) = &gate
                    && !descriptor_free(&listener)
                {
                    gate.shed_oldest();
                }
                // BSD-derived systems hand out accepted sockets that inherit the listener's
                // non-blocking mode; reads and writes rely on blocking mode with timeouts.
                stream.set_nonblocking(false)?;
                let _ = stream.set_nodelay(true);
                let accepted = Instant::now();
                let exposed = self.goes_beyond(&stream, peer);
                let connection = lock(&self.handles).insert_connection(stream, prefix, exposed);
                if let Some(place) = place {
                    place.hold(connection, accepted);
                }
                return Ok(Outcome::Accepted { connection, peer });
            }
            drop(place);
            if let Some(wait) = wait {
                let Some(left) = remaining(deadline) else {
                    return Ok(Outcome::AcceptTimedOut);
                };
                thread::sleep(slice(left, wait));
            }
        }
    }

    /// Refuses a connection to `addr` before any attempt when it is an address other than loopback
    /// that was not granted, as a listen is refused (ADR-008), and when its port is `0`.
    fn may_connect(&self, addr: SocketAddr) -> Result<(), NetError> {
        if self.is_exposed(addr.ip()) && !lock(&self.reach).connect.contains(&addr) {
            return Err(NetError::new(
                NetErrorKind::RemoteBindingRefused,
                "connecting to an address other than loopback is refused unless it is granted \
                 (ADR-008)",
            ));
        }
        if addr.port() == 0 {
            return Err(NetError::new(
                NetErrorKind::InvalidArgument,
                "a connection needs a port from 1 to 65535",
            ));
        }
        if self.stopping.load(Ordering::Acquire) {
            return Err(pool_shut_down());
        }
        Ok(())
    }

    /// `netConnect` (ADR-T01 F row H4): a connection to `addr`, entered in the handle table as an
    /// accepted connection is, where [`may_connect`](Self::may_connect) admits it. With a timeout each
    /// attempt takes at most a slice ([`WAIT_SLICE`]) and one that ends unanswered is made again,
    /// so that the deadline and the pool's stop are looked at as every other wait looks at them;
    /// a timeout of zero makes one attempt of a millisecond. On Windows the attempt is one, for
    /// the whole time ([`connect_attempt`]). Without a timeout, the one attempt is the operating
    /// system's blocking connect under its own limit (the module's note). A refusal and an
    /// attempt not made in time are outcomes; any other failure — no descriptor left, no ephemeral
    /// port — is the error.
    fn connect(&self, addr: SocketAddr, timeout: Option<Duration>) -> Result<Outcome, NetError> {
        self.may_connect(addr)?;
        let stream = match timeout {
            None => match TcpStream::connect(addr) {
                Ok(stream) => stream,
                Err(error) if is_refusal(&error) => return Ok(Outcome::ConnectRefused),
                Err(error) if error.kind() == io::ErrorKind::TimedOut => {
                    return Ok(Outcome::ConnectTimedOut);
                }
                Err(error) => return Err(error.into()),
            },
            Some(timeout) => {
                let deadline = Instant::now() + timeout;
                loop {
                    let left = deadline.saturating_duration_since(Instant::now());
                    match TcpStream::connect_timeout(&addr, connect_attempt(left)) {
                        Ok(stream) => break stream,
                        Err(error) if is_refusal(&error) => return Ok(Outcome::ConnectRefused),
                        Err(error) if is_retry(&error) => {
                            if Instant::now() >= deadline {
                                return Ok(Outcome::ConnectTimedOut);
                            }
                            if self.stopping.load(Ordering::Acquire) {
                                return Err(pool_shut_down());
                            }
                        }
                        Err(error) => return Err(error.into()),
                    }
                }
            }
        };
        // `connect_timeout` leaves the stream in blocking mode, which reads and writes rely on,
        // as `connect` does; small writes go out at once, as an accepted connection's do.
        let _ = stream.set_nodelay(true);
        let exposed = self.goes_beyond(&stream, addr);
        let connection = lock(&self.handles).insert_connection(stream, Vec::new(), exposed);
        Ok(Outcome::Connected { connection })
    }

    fn read(
        &self,
        handle: Handle,
        max: usize,
        timeout: Option<Duration>,
    ) -> Result<Outcome, NetError> {
        if max == 0 || max > MAX_READ_BYTES {
            return Err(NetError::new(
                NetErrorKind::InvalidArgument,
                format!("a read asks for 1 to {MAX_READ_BYTES} bytes"),
            ));
        }
        let Some(timeout) = self.made_within(handle, timeout)? else {
            return Ok(Outcome::ReadTimedOut);
        };
        let (stream, closed, line) = lock(&self.handles).connection(handle)?;
        let plain = match line.plain() {
            Ok(plain) => plain,
            Err(NotPlain::Refused) => return Err(self.refuse_plain(handle)),
            Err(NotPlain::Secured(secured)) => {
                let connection = (handle, &*stream, &*closed);
                return self.read_secured(secured, connection, max, timeout);
            }
        };
        // What an admission read of the connection comes first (slice WS-RJ3).
        if let Some(prefix) = lock(&self.handles).take_prefix(handle, max) {
            return Ok(Outcome::Data(prefix));
        }
        let deadline = timeout.map(|timeout| Instant::now() + timeout);
        let mut buffer = vec![0u8; max];
        loop {
            if closed.load(Ordering::Acquire) {
                return Err(NetError::invalid_handle(handle.0));
            }
            if self.stopping.load(Ordering::Acquire) {
                return Err(pool_shut_down());
            }
            let Some(left) = remaining(deadline) else {
                return Ok(Outcome::ReadTimedOut);
            };
            // ADR-024 B.12: on Windows the read waits for readability under the slice and reads
            // only once the socket is reported — never under a receive timeout, whose expiry
            // Windows documents as leaving the connection indeterminate.
            #[cfg(windows)]
            {
                use std::os::windows::io::AsSocket;
                let wait = slice(left, WAIT_SLICE);
                if mt_platform::wait_readable(stream.as_socket(), wait)?
                    == mt_platform::Readiness::TimedOut
                {
                    continue;
                }
            }
            #[cfg(not(windows))]
            if let Err(error) = stream.set_read_timeout(Some(slice(left, WAIT_SLICE))) {
                // macOS refuses the option (EINVAL) once both directions are shut — the peer's
                // end of file has arrived and this side shut its sending direction, as a client
                // that sent its request whole does (slice tessera-hood-connect) —; a read then
                // never blocks: it answers the bytes still buffered, then end of file. Elsewhere,
                // and for any other error, the read fails as before.
                if !(cfg!(target_os = "macos") && error.kind() == io::ErrorKind::InvalidInput) {
                    return Err(error.into());
                }
            }
            match (&*stream).read(&mut buffer) {
                Ok(count) => {
                    plain.used();
                    buffer.truncate(count);
                    return Ok(Outcome::Data(buffer));
                }
                Err(error) if is_retry(&error) => {}
                Err(error) => return Err(error.into()),
            }
        }
    }

    /// On Windows (ADR-024 B.12) a blocking send that times out has taken an unknown part of its
    /// bytes, so the write takes one send timeout — the operation's remaining time, at most
    /// [`WINDOWS_WRITE_LIMIT`], also when the image gives none — and a send that times out fails
    /// the operation and shuts the connection down instead of being retried. A deadline that
    /// passes between two sends answers the count written, which is known, as on Unix.
    #[cfg(windows)]
    fn write(
        &self,
        handle: Handle,
        bytes: &[u8],
        timeout: Option<Duration>,
    ) -> Result<Outcome, NetError> {
        let Some(timeout) = self.made_within(handle, timeout)? else {
            return Ok(Outcome::Written(0));
        };
        let (stream, closed, line) = lock(&self.handles).connection(handle)?;
        let _plain = match line.plain() {
            Ok(plain) => {
                if !bytes.is_empty() {
                    plain.used();
                }
                plain
            }
            Err(NotPlain::Refused) => return Err(self.refuse_plain(handle)),
            Err(NotPlain::Secured(secured)) => {
                let connection = (handle, &*stream, &*closed);
                return self.write_secured(secured, connection, bytes, timeout);
            }
        };
        let limit = timeout.map_or(WINDOWS_WRITE_LIMIT, |timeout| {
            timeout.min(WINDOWS_WRITE_LIMIT)
        });
        let deadline = Instant::now() + limit;
        let mut written = 0;
        while written < bytes.len() {
            if closed.load(Ordering::Acquire) {
                return Err(NetError::invalid_handle(handle.0));
            }
            if self.stopping.load(Ordering::Acquire) {
                return Err(pool_shut_down());
            }
            let Some(Some(left)) = remaining(Some(deadline)) else {
                return Ok(Outcome::Written(written));
            };
            stream.set_write_timeout(Some(left.max(Duration::from_millis(1))))?;
            match (&*stream).write(&bytes[written..]) {
                Ok(0) => {
                    return Err(NetError::new(
                        NetErrorKind::ConnectionClosed,
                        "the connection accepted no more bytes",
                    ));
                }
                Ok(count) => written += count,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) if is_retry(&error) => {
                    let _ = stream.shutdown(net::Shutdown::Both);
                    return Err(NetError::new(
                        NetErrorKind::TimedOut,
                        "a send timed out with its bytes unaccounted for; the connection is shut \
                         down (ADR-024 B.12)",
                    ));
                }
                Err(error) => return Err(error.into()),
            }
        }
        Ok(Outcome::Written(written))
    }

    #[cfg(not(windows))]
    fn write(
        &self,
        handle: Handle,
        bytes: &[u8],
        timeout: Option<Duration>,
    ) -> Result<Outcome, NetError> {
        let Some(timeout) = self.made_within(handle, timeout)? else {
            return Ok(Outcome::Written(0));
        };
        let (stream, closed, line) = lock(&self.handles).connection(handle)?;
        let _plain = match line.plain() {
            Ok(plain) => {
                if !bytes.is_empty() {
                    plain.used();
                }
                plain
            }
            Err(NotPlain::Refused) => return Err(self.refuse_plain(handle)),
            Err(NotPlain::Secured(secured)) => {
                let connection = (handle, &*stream, &*closed);
                return self.write_secured(secured, connection, bytes, timeout);
            }
        };
        let deadline = timeout.map(|timeout| Instant::now() + timeout);
        let mut written = 0;
        while written < bytes.len() {
            if closed.load(Ordering::Acquire) {
                return Err(NetError::invalid_handle(handle.0));
            }
            if self.stopping.load(Ordering::Acquire) {
                return Err(pool_shut_down());
            }
            let Some(left) = remaining(deadline) else {
                return Ok(Outcome::Written(written));
            };
            stream.set_write_timeout(Some(slice(left, WAIT_SLICE)))?;
            match (&*stream).write(&bytes[written..]) {
                Ok(0) => {
                    return Err(NetError::new(
                        NetErrorKind::ConnectionClosed,
                        "the connection accepted no more bytes",
                    ));
                }
                Ok(count) => written += count,
                Err(error) if is_retry(&error) => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(Outcome::Written(written))
    }

    fn sleep(&self, duration: Duration) -> Result<Outcome, NetError> {
        let deadline = Instant::now() + duration;
        loop {
            if self.stopping.load(Ordering::Acquire) {
                return Err(pool_shut_down());
            }
            let now = Instant::now();
            if now >= deadline {
                return Ok(Outcome::Slept);
            }
            thread::sleep((deadline - now).min(WAIT_SLICE));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_operation_names_a_primitive_of_the_table() {
        let operations = [
            Operation::Listen {
                addr: "127.0.0.1:0".parse().unwrap(),
            },
            Operation::LocalPort {
                listener: Handle(1),
            },
            Operation::Accept {
                listener: Handle(1),
                timeout: None,
            },
            Operation::Connect {
                addr: "127.0.0.1:1".parse().unwrap(),
                timeout: None,
            },
            Operation::Begin {
                addr: "127.0.0.1:1".parse().unwrap(),
                timeout: None,
            },
            Operation::Read {
                connection: Handle(2),
                max: 1,
                timeout: None,
            },
            Operation::Write {
                connection: Handle(2),
                bytes: vec![],
                timeout: None,
            },
            Operation::Shutdown {
                connection: Handle(2),
            },
            Operation::Close { handle: Handle(2) },
            Operation::MonotonicMillis,
            Operation::ContinuousMicros,
            Operation::WallMillis,
            Operation::Sleep {
                duration: Duration::ZERO,
            },
            Operation::Entropy { count: 1 },
            Operation::ReadFile {
                path: PathBuf::from("assets/app.js"),
            },
            Operation::WriteFile {
                path: PathBuf::from("corpus/Pkg/A.class.st"),
                bytes: b"x".to_vec(),
            },
        ];
        // ADR-T01 F row H5: the data directory's seven, one operation each.
        let data_root =
            crate::data::DataRoot::open(&std::env::temp_dir().canonicalize().unwrap()).unwrap();
        let data = |kind| {
            let path = crate::data::DataPath::parse(if kind == crate::data::DataKind::List {
                ""
            } else {
                "log/1"
            })
            .unwrap();
            Operation::Data(DataOperation::new(data_root.clone(), path, kind).unwrap())
        };
        let operations: Vec<Operation> = operations
            .into_iter()
            .chain([
                data(crate::data::DataKind::Append {
                    bytes: vec![1],
                    sync: true,
                }),
                data(crate::data::DataKind::Read {
                    offset: 0,
                    count: 1,
                }),
                data(crate::data::DataKind::Size),
                data(crate::data::DataKind::List),
                data(crate::data::DataKind::Delete),
                data(crate::data::DataKind::Replace { bytes: vec![2] }),
                data(crate::data::DataKind::Truncate { size: 0 }),
            ])
            // ADR-T01 F row H8: the trust suite's nine, each the host's own function.
            .chain(
                [
                    "trustKeyGenerate",
                    "trustKeyPublic",
                    "trustKeyDestroy",
                    "trustKeyNames",
                    "trustSign",
                    "trustMac",
                    "trustMacMatches",
                    "trustSecretGenerate",
                    "trustSecretDerive",
                ]
                .map(|name| {
                    Operation::Hosted(HostedOperation::new(name, || Ok(Outcome::HostedDone)))
                }),
            )
            // ADR-T01 F rows H7 and H8, slice tessera-carrier.
            .chain([
                Operation::Secure {
                    connection: Handle(2),
                    role: CarrierRole::Initiator,
                },
                Operation::Carrier {
                    connection: Handle(2),
                },
                Operation::Exporter {
                    connection: Handle(2),
                    context: [0; BINDING_BYTES],
                },
                Operation::Rekey {
                    connection: Handle(2),
                },
                Operation::Ready {
                    handles: vec![Handle(1), Handle(2)],
                    timeout: None,
                },
                Operation::Pending {
                    listener: Handle(1),
                    rule: PendingRule::new(64, Duration::from_secs(10)).unwrap(),
                },
                Operation::Opened {
                    connection: Handle(2),
                },
            ])
            .collect();
        assert_eq!(operations.len(), crate::PRIMITIVES.len());
        for operation in &operations {
            assert!(
                primitive_effect(operation.primitive_name()).is_some(),
                "{} is missing from PRIMITIVES",
                operation.primitive_name()
            );
            assert_eq!(
                operation.may_suspend(),
                matches!(
                    operation,
                    Operation::Accept { .. }
                        | Operation::Connect { .. }
                        | Operation::Read { .. }
                        | Operation::Write { .. }
                        | Operation::Sleep { .. }
                        | Operation::Ready { .. }
                )
            );
        }
        assert_eq!(
            Operation::Sleep {
                duration: Duration::ZERO
            }
            .effect(),
            PrimitiveEffect::Suspension
        );
        assert_eq!(Handle(3).to_string(), "#3");
        assert_eq!(
            Operation::ReadFile {
                path: PathBuf::new()
            }
            .effect(),
            PrimitiveEffect::ExternalEffect
        );
        assert_eq!(
            Operation::WriteFile {
                path: PathBuf::new(),
                bytes: Vec::new(),
            }
            .effect(),
            PrimitiveEffect::ExternalEffect
        );
    }

    #[test]
    fn files_are_replaced_whole_and_a_missing_package_directory_is_created() {
        let dir = std::env::temp_dir().join(format!("mt-net-write-file-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Pkg/A.class.st");
        // The package directory is created, one level.
        assert_eq!(
            write_file(&file, b"first").unwrap(),
            Outcome::FileWritten(5)
        );
        assert_eq!(fs::read(&file).unwrap(), b"first");
        // A second write replaces the whole file.
        assert_eq!(write_file(&file, b"2").unwrap(), Outcome::FileWritten(1));
        assert_eq!(fs::read(&file).unwrap(), b"2");
        // No temporary file is left beside it.
        let names: Vec<_> = fs::read_dir(dir.join("Pkg"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["A.class.st"]);
        // Two levels are not created; a failed write leaves nothing behind.
        assert!(write_file(&dir.join("X/Y/A.class.st"), b"no").is_err());
        assert!(!dir.join("X").exists());
        // A directory in the file's place: the operating system's error, the directory kept.
        fs::create_dir(dir.join("Pkg/D.class.st")).unwrap();
        assert!(write_file(&dir.join("Pkg/D.class.st"), b"no").is_err());
        assert!(dir.join("Pkg/D.class.st").is_dir());
        assert_eq!(fs::read_dir(dir.join("Pkg")).unwrap().count(), 2);
        // Too large.
        let large = vec![b'x'; MAX_FILE_BYTES + 1];
        assert_eq!(
            write_file(&file, &large).unwrap_err().kind,
            NetErrorKind::InvalidArgument
        );
        assert_eq!(fs::read(&file).unwrap(), b"2");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn files_are_read_whole_and_missing_ones_fail() {
        let dir = std::env::temp_dir().join(format!("mt-net-read-file-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("asset.txt");
        fs::write(&file, b"first light").unwrap();
        assert_eq!(
            read_file(&file).unwrap(),
            Outcome::FileContents(b"first light".to_vec())
        );
        assert!(matches!(
            read_file(&dir.join("missing.txt")).unwrap_err().kind,
            NetErrorKind::Io(io::ErrorKind::NotFound)
        ));
        // A directory is not a file; the operating system's error, not a panic.
        assert!(read_file(&dir).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn completion_queue_orders_and_takes_by_id() {
        let queue = CompletionQueue::new();
        assert!(queue.is_empty());
        for id in 1..=3 {
            queue.push(Completion {
                id: OperationId(id),
                result: Ok(Outcome::Slept),
            });
        }
        assert_eq!(queue.len(), 3);
        assert_eq!(queue.take(OperationId(2)).unwrap().id, OperationId(2));
        assert_eq!(queue.take(OperationId(9)), None);
        assert_eq!(queue.try_pop().unwrap().id, OperationId(1));
        assert_eq!(
            queue
                .wait_for(OperationId(3), Some(Duration::from_millis(10)))
                .unwrap()
                .id,
            OperationId(3)
        );
        assert_eq!(
            queue.wait_for(OperationId(4), Some(Duration::from_millis(5))),
            None
        );
        assert_eq!(queue.pop_timeout(Duration::from_millis(5)), None);
        // The waker is told of every push, after the completion is in the queue.
        let woken = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&woken);
        queue.set_waker(Box::new(move |id| lock(&seen).push(id)));
        queue.push(Completion {
            id: OperationId(7),
            result: Ok(Outcome::Slept),
        });
        assert_eq!(*lock(&woken), vec![OperationId(7)]);
        assert_eq!(queue.take(OperationId(7)).unwrap().id, OperationId(7));
        queue.clear_waker();
        queue.push(Completion {
            id: OperationId(8),
            result: Ok(Outcome::Slept),
        });
        assert_eq!(lock(&woken).len(), 1);
    }

    #[test]
    fn completions_of_both_kinds_share_the_order_and_only_a_submitted_one_calls_the_waker() {
        // ADR-011 notes "WS-K6": the completion of an operation its submitter waits for itself
        // takes its place in the queue's one order and wakes the waiters, as any other, and
        // never reaches the waker.
        let queue = Arc::new(CompletionQueue::new());
        let woken = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&woken);
        queue.set_waker(Box::new(move |id| lock(&seen).push(id)));
        let completion = |id| Completion {
            id: OperationId(id),
            result: Ok(Outcome::Slept),
        };
        for id in 1..=4 {
            let notify = if id % 2 == 0 {
                Notify::Waiters
            } else {
                Notify::Waker
            };
            queue.deliver(completion(id), notify);
        }
        assert_eq!(*lock(&woken), vec![OperationId(1), OperationId(3)]);
        let waiter = {
            let queue = Arc::clone(&queue);
            thread::spawn(move || queue.wait_for(OperationId(6), Some(Duration::from_secs(5))))
        };
        queue.push(completion(5));
        queue.deliver(completion(6), Notify::Waiters);
        assert_eq!(
            waiter.join().unwrap().map(|completion| completion.id),
            Some(OperationId(6))
        );
        let order: Vec<u64> = std::iter::from_fn(|| queue.try_pop())
            .map(|completion| completion.id.0)
            .collect();
        assert_eq!(order, vec![1, 2, 3, 4, 5]);
        assert_eq!(
            *lock(&woken),
            vec![OperationId(1), OperationId(3), OperationId(5)]
        );
    }

    #[test]
    fn remaining_and_slice_are_bounded() {
        assert_eq!(remaining(None), Some(None));
        assert_eq!(
            remaining(Some(Instant::now() - Duration::from_secs(1))),
            None
        );
        let left = remaining(Some(Instant::now() + Duration::from_secs(10)))
            .unwrap()
            .unwrap();
        assert!(left > Duration::from_secs(9));
        assert_eq!(slice(None, WAIT_SLICE), WAIT_SLICE);
        assert_eq!(
            slice(Some(Duration::ZERO), WAIT_SLICE),
            Duration::from_millis(1)
        );
        assert_eq!(
            slice(Some(Duration::from_millis(3)), WAIT_SLICE),
            Duration::from_millis(3)
        );
    }
}
