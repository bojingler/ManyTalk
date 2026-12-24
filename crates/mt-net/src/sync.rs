//! A synchronous convenience API over the pool for single-process use (M1).
//!
//! Every method submits one [`Operation`] and blocks the calling thread until the pool
//! delivers the matching completion. The scheduler of M2 replaces this waiting with parking
//! the logical process for the operations a host submits ([`ServicePool::submit`]); the host's
//! synchronous externals stay here (ADR-011 B.3), and their completions bypass the queue's
//! waker, since no process waits for them ([`ServicePool::submit_without_waker`]; ADR-011 notes
//! "WS-K6").

use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::time::Duration;

use crate::data::DataOperation;
use crate::entropy;
use crate::error::{NetError, NetErrorKind};
use crate::pool::{Handle, HostedOperation, Operation, Outcome, ServicePool};

/// Blocking façade over a [`ServicePool`].
pub struct SyncNet {
    pool: ServicePool,
}

fn unexpected(outcome: &Outcome) -> NetError {
    NetError::new(
        NetErrorKind::Internal,
        format!("the pool answered {outcome:?} to an operation of another kind"),
    )
}

impl SyncNet {
    /// A façade over a fresh pool of `max_threads` threads.
    pub fn new(max_threads: usize) -> Self {
        Self::with_pool(ServicePool::new(max_threads))
    }

    /// A façade over an existing pool.
    pub fn with_pool(pool: ServicePool) -> Self {
        Self { pool }
    }

    /// The underlying pool.
    pub fn pool(&self) -> &ServicePool {
        &self.pool
    }

    /// Submits `operation` and blocks this thread until its completion arrives. This thread
    /// collects the completion itself and no logical process registers for it, so it bypasses
    /// the queue's waker ([`ServicePool::submit_without_waker`]): told of it, a scheduler would
    /// keep the id among its early completions for good (ADR-011 notes "WS-K6"; §27.1).
    fn run(&self, operation: Operation) -> Result<Outcome, NetError> {
        let id = self.pool.submit_without_waker(operation)?;
        self.pool.completions().wait_for(id, None).map_or_else(
            || {
                Err(NetError::new(
                    NetErrorKind::PoolShutDown,
                    "the blocking-service pool is shutting down",
                ))
            },
            |completion| completion.result,
        )
    }

    /// Binds a listener on a loopback address, or on one beyond that was granted
    /// ([`ServicePool::grant`]); answers its handle and the bound port. Any other address fails with
    /// [`NetErrorKind::RemoteBindingRefused`](crate::NetErrorKind).
    pub fn listen(&self, addr: SocketAddr) -> Result<(Handle, u16), NetError> {
        match self.run(Operation::Listen { addr })? {
            Outcome::Listening { listener, port } => Ok((listener, port)),
            other => Err(unexpected(&other)),
        }
    }

    /// Adopts a listener the host bound on loopback, each accepted connection held to `handshake`
    /// first ([`ServicePool::adopt_listener`]; ADR-035 J.6, slice WS-RJ2).
    pub fn adopt_listener(
        &self,
        listener: std::net::TcpListener,
        handshake: Option<crate::handshake::Handshake>,
    ) -> Result<(Handle, u16), NetError> {
        self.pool.adopt_listener(listener, handshake)
    }

    /// Binds `127.0.0.1:port` (`0` for an ephemeral port).
    pub fn listen_loopback(&self, port: u16) -> Result<(Handle, u16), NetError> {
        self.listen(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
    }

    /// The port a listener is bound to.
    pub fn local_port(&self, listener: Handle) -> Result<u16, NetError> {
        match self.run(Operation::LocalPort { listener })? {
            Outcome::LocalPort(port) => Ok(port),
            other => Err(unexpected(&other)),
        }
    }

    /// Waits for a connection; `Ok(None)` when `timeout` passes first.
    pub fn accept(
        &self,
        listener: Handle,
        timeout: Option<Duration>,
    ) -> Result<Option<(Handle, SocketAddr)>, NetError> {
        match self.run(Operation::Accept { listener, timeout })? {
            Outcome::Accepted { connection, peer } => Ok(Some((connection, peer))),
            Outcome::AcceptTimedOut => Ok(None),
            other => Err(unexpected(&other)),
        }
    }

    /// Connects to a loopback address, or to one beyond that was granted ([`Operation::Connect`],
    /// [`ServicePool::grant`]; ADR-T01 F row H4), and answers the connection's handle; `Ok(None)`
    /// when the connection is refused or not made before `timeout` (`None`: the operating system's
    /// own limit). Any other address fails with
    /// [`NetErrorKind::RemoteBindingRefused`](crate::NetErrorKind), port `0` with
    /// [`NetErrorKind::InvalidArgument`](crate::NetErrorKind).
    pub fn connect(
        &self,
        addr: SocketAddr,
        timeout: Option<Duration>,
    ) -> Result<Option<Handle>, NetError> {
        match self.run(Operation::Connect { addr, timeout })? {
            Outcome::Connected { connection } => Ok(Some(connection)),
            Outcome::ConnectRefused | Outcome::ConnectTimedOut => Ok(None),
            other => Err(unexpected(&other)),
        }
    }

    /// Connects to `127.0.0.1:port` ([`connect`](Self::connect)).
    pub fn connect_loopback(
        &self,
        port: u16,
        timeout: Option<Duration>,
    ) -> Result<Option<Handle>, NetError> {
        self.connect(SocketAddr::from((Ipv4Addr::LOCALHOST, port)), timeout)
    }

    /// Reads up to `max` bytes; `Ok(None)` when `timeout` passes first, `Ok(Some(empty))` at end
    /// of file.
    pub fn read(
        &self,
        connection: Handle,
        max: usize,
        timeout: Option<Duration>,
    ) -> Result<Option<Vec<u8>>, NetError> {
        match self.run(Operation::Read {
            connection,
            max,
            timeout,
        })? {
            Outcome::Data(bytes) => Ok(Some(bytes)),
            Outcome::ReadTimedOut => Ok(None),
            other => Err(unexpected(&other)),
        }
    }

    /// Writes `bytes`; answers how many were sent before `timeout` passed.
    pub fn write(
        &self,
        connection: Handle,
        bytes: &[u8],
        timeout: Option<Duration>,
    ) -> Result<usize, NetError> {
        match self.run(Operation::Write {
            connection,
            bytes: bytes.to_vec(),
            timeout,
        })? {
            Outcome::Written(count) => Ok(count),
            other => Err(unexpected(&other)),
        }
    }

    /// Writes all of `bytes` or fails with [`NetErrorKind::TimedOut`].
    pub fn write_all(
        &self,
        connection: Handle,
        bytes: &[u8],
        timeout: Option<Duration>,
    ) -> Result<(), NetError> {
        let written = self.write(connection, bytes, timeout)?;
        if written == bytes.len() {
            Ok(())
        } else {
            Err(NetError::new(
                NetErrorKind::TimedOut,
                format!(
                    "{written} of {} bytes written before the deadline",
                    bytes.len()
                ),
            ))
        }
    }

    /// Closes the sending direction of a connection.
    pub fn shutdown(&self, connection: Handle) -> Result<(), NetError> {
        match self.run(Operation::Shutdown { connection })? {
            Outcome::ShutDown => Ok(()),
            other => Err(unexpected(&other)),
        }
    }

    /// Releases a listener or connection handle.
    pub fn close(&self, handle: Handle) -> Result<(), NetError> {
        match self.run(Operation::Close { handle })? {
            Outcome::Closed => Ok(()),
            other => Err(unexpected(&other)),
        }
    }

    /// Milliseconds on the monotonic clock.
    pub fn monotonic_millis(&self) -> Result<u64, NetError> {
        match self.run(Operation::MonotonicMillis)? {
            Outcome::MonotonicMillis(millis) => Ok(millis),
            other => Err(unexpected(&other)),
        }
    }

    /// Microseconds since the machine's boot on the clock that counts through sleep
    /// (`clockContinuousMicros`; ADR-T01 F row H13, on the branch TESSERA); fails with
    /// [`NetErrorKind::Unsupported`] where there is none.
    pub fn continuous_micros(&self) -> Result<u64, NetError> {
        match self.run(Operation::ContinuousMicros)? {
            Outcome::ContinuousMicros(micros) => Ok(micros),
            other => Err(unexpected(&other)),
        }
    }

    /// Milliseconds since the Unix epoch.
    pub fn wall_millis(&self) -> Result<u64, NetError> {
        match self.run(Operation::WallMillis)? {
            Outcome::WallMillis(millis) => Ok(millis),
            other => Err(unexpected(&other)),
        }
    }

    /// Sleeps for `duration` on a pool thread (the caller blocks on the completion).
    pub fn sleep(&self, duration: Duration) -> Result<(), NetError> {
        match self.run(Operation::Sleep { duration })? {
            Outcome::Slept => Ok(()),
            other => Err(unexpected(&other)),
        }
    }

    /// `count` bytes of operating-system entropy.
    pub fn entropy(&self, count: usize) -> Result<Vec<u8>, NetError> {
        match self.run(Operation::Entropy { count })? {
            Outcome::Entropy(bytes) => Ok(bytes),
            other => Err(unexpected(&other)),
        }
    }

    /// A fresh session token (see [`entropy::session_token`]).
    pub fn session_token(&self) -> Result<String, NetError> {
        Ok(entropy::hex(&self.entropy(entropy::SESSION_TOKEN_BYTES)?))
    }

    /// The whole contents of the file at `path` (at most [`MAX_FILE_BYTES`](crate::MAX_FILE_BYTES)).
    pub fn read_file(&self, path: &Path) -> Result<Vec<u8>, NetError> {
        match self.run(Operation::ReadFile {
            path: path.to_path_buf(),
        })? {
            Outcome::FileContents(bytes) => Ok(bytes),
            other => Err(unexpected(&other)),
        }
    }

    /// Executes a data-directory operation (ADR-T01 F row H5; [`crate::data`]) and answers its
    /// outcome: a host's synchronous path for a process outside the scheduler.
    pub fn data(&self, operation: DataOperation) -> Result<Outcome, NetError> {
        self.run(Operation::Data(operation))
    }

    /// Executes an operation of a crate above this one ([`Operation::Hosted`]; ADR-T01 F row H8)
    /// and answers its outcome: a host's synchronous path for a process outside the scheduler.
    pub fn hosted(&self, operation: HostedOperation) -> Result<Outcome, NetError> {
        self.run(Operation::Hosted(operation))
    }

    /// Executes an operation on secured connections, on many handles or on pending places
    /// ([`Operation::Secure`] to [`Operation::Opened`]; ADR-T01 F rows H7 and H8) and answers its
    /// outcome: a host's synchronous path for a process outside the scheduler.
    pub fn carried(&self, operation: Operation) -> Result<Outcome, NetError> {
        self.run(operation)
    }

    /// Replaces the file at `path` with `bytes` (at most [`MAX_FILE_BYTES`](crate::MAX_FILE_BYTES);
    /// [`Operation::WriteFile`]) and answers how many bytes were written.
    pub fn write_file(&self, path: &Path, bytes: &[u8]) -> Result<usize, NetError> {
        match self.run(Operation::WriteFile {
            path: path.to_path_buf(),
            bytes: bytes.to_vec(),
        })? {
            Outcome::FileWritten(count) => Ok(count),
            other => Err(unexpected(&other)),
        }
    }
}
