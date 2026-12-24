//! External-effect primitives: sockets, clock and entropy on a bounded blocking-service pool.
//!
//! Specification: §27.1 ("Blocking native service may use a separately bounded facility"),
//! §30 (effect categories, external-effect contracts, §30.4 external entropy); ADR-007 (std
//! only, no `unsafe`), ADR-008 (loopback binding and session token; "Rust serves bytes only").
//!
//! # Shape
//!
//! - [`ServicePool`] executes blocking [`Operation`]s on at most `max_threads` OS threads and
//!   delivers every result as a [`Completion`] to its [`CompletionQueue`], whose
//!   [`Waker`] (installed by the scheduler, ADR-011 B.3) wakes the parked logical process; the
//!   re-executed primitive then takes its completion from the queue.
//! - [`SyncNet`] is the blocking façade: submit, then block on the completion (the synchronous
//!   externals of ADR-011 B.3, and hosts without a scheduler). Its operations go through
//!   [`ServicePool::submit_without_waker`], so their completions never reach the waker: no
//!   process waits for them (ADR-011 notes "WS-K6").
//! - [`PRIMITIVES`] is the table of `<primitive: #...>` selectors and their §30.1 effect
//!   categories that the interpreter imports; [`SUSPENDING`] names those whose completion is
//!   asynchronous. The image-side contract of each primitive is in
//!   `corpus/Web-Server/PRIMITIVES.md`.
//! - [`clock`] and [`entropy`] are the direct implementations, usable without a pool.
//!
//! # Invariants
//!
//! - A listener binds a loopback address, and a connection (`netConnect`, ADR-T01 F row H4) is made
//!   to one, unless the host granted another address with its port ([`ServicePool::grant`],
//!   [`Reach`]; the branch TESSERA's decision T70): any other is refused with
//!   [`NetErrorKind::RemoteBindingRefused`] before anything is bound or sent (ADR-008). A connection
//!   made is held in the handle table as an accepted one is. Which loopback ports an image may
//!   connect to is its host's grant (T32: the CLI admits the ports of the pool's own open
//!   listeners, [`ServicePool::listens_on`], and those `manytalk run --connect` names,
//!   [`ServicePool::grants_connect`]).
//! - A connection can be begun and answered at once (`netConnectBegin`), so that who waits for many
//!   machines waits for none: at most [`MAX_ATTEMPTS`] are being made at a time, each on a thread of
//!   its own that [`ServicePool::shutdown`] does not wait for.
//! - No plain byte passes on a connection whose own or peer address is not loopback: it is secured
//!   (`netSecure`) or closed. A plain read, write or shutdown of one fails with
//!   [`NetErrorKind::NotSecured`] and closes it, nothing sent and nothing given, and no listener on
//!   such an address reads a request or a secret before its accept answers ([`address`]; T70).
//! - Every wait inside a pool thread is bounded by a slice ([`WAIT_SLICE`], [`ACCEPT_POLL`]),
//!   so [`ServicePool::shutdown`] always terminates and closing a handle wakes its users. Two
//!   waits are bounded otherwise: a connect without a timeout by the operating system's own limit
//!   ([`Operation::Connect`]), and a Windows send by its timeout (the `pool` module).
//! - A listener's accept never fails for lack of descriptors: it closes the oldest connection
//!   that waits for its request, if any, and backs off up to [`EXHAUSTED_BACKOFF`]; and a host
//!   may hold the listeners it has the image bind to an [`AdmissionRule`]
//!   ([`ServicePool::admit_listens`]): their accepts answer a connection only once it sent a
//!   request, and at most [`AdmissionRule::pending`] wait for theirs, each at most
//!   [`AdmissionRule::first_request`] (ADR-035 C.5, D.3; slice WS-RJ3; [`admission`]).
//! - Of the connections a listener accepts under a [`PendingRule`] (`netPending`; ADR-T01 F row H7,
//!   slice tessera-carrier, on the branch TESSERA) at most so many have not opened yet, over all
//!   such listeners, and the pool closes one that has not at its deadline, whatever the image does
//!   ([`pending`]).
//! - A secured connection (`netSecure`; ADR-T01 F row H8) carries no plain byte, gives none before
//!   its handshake is over or after its carrier failed, and tells an end the peer spoke from a cut
//!   ([`carrier`]).
//! - Nothing in this crate prints or logs; error messages carry no addresses, tokens or
//!   payload bytes (SECURITY.md).
//! - The two file operations: [`Operation::ReadFile`] (`fileRead`) reads a whole file of at
//!   most [`MAX_FILE_BYTES`] for `manytalk serve --assets-dir`, and [`Operation::WriteFile`]
//!   (`fileWrite`, ADR-021 D.6) replaces one whole file for `manytalk serve --sources-dir`; which
//!   paths an image may read or write is the host's policy, not the pool's: the CLI limits reads
//!   to the assets directory and to the Tonel files of the sources directory, and writes to those
//!   Tonel files, under the rules of [`sources`] (canonical paths, exactly
//!   `<Package>/<Class>.class.st`, `<Package>/<Class>.extension.st` and `<Package>/package.st`
//!   inside the granted directory).
//! - The data directory (ADR-T01 F row H5; slice tessera-hood-data, on the branch TESSERA):
//!   [`Operation::Data`] (`dataAppend`, `dataRead`, `dataSize`, `dataList`, `dataDelete`,
//!   `dataReplace`, `dataTruncate`) appends with or without a sync, reads a range of at most
//!   [`data::MAX_READ_BYTES`], sizes, lists, deletes, atomically replaces or truncates a file
//!   inside the one directory the host grants — `manytalk run --data-dir`, a scratch directory
//!   under `manytalk test` —, under the rules of [`data`]: a relative path of plain names, at
//!   most four, no symbolic link followed. The policy of whether a process has a data directory
//!   is the host's, as every other.

pub mod address;
pub mod admission;
pub mod carrier;
pub mod clock;
pub mod data;
pub mod effect;
pub mod entropy;
pub mod error;
pub mod handshake;
pub mod pending;
pub mod pool;
pub mod sources;
pub mod sync;

pub use address::{Reach, parse_address, parse_endpoint};
pub use admission::{
    Admission, AdmissionRule, Admitted, FIRST_REQUEST, MAX_HEAD, PENDING_MAX, PENDING_MIN,
    RESERVED_DESCRIPTORS, descriptor_free, descriptors_exhausted, pending_for,
};
pub use carrier::{BINDING_BYTES, Carrier, CarrierRole, Carriers, Held};
pub use data::{DataKind, DataOperation, DataPath, DataRoot};
pub use effect::{
    PRIMITIVES, PrimitiveEffect, SUSPENDING, primitive_effect, primitive_may_suspend,
};
pub use error::{NetError, NetErrorKind};
pub use handshake::{HANDSHAKE_READ, Handshake, PENDING_HANDSHAKES};
pub use pending::{MAX_PENDING_DEADLINE, MAX_PENDING_PLACES, PendingRule};
pub use pool::{
    ACCEPT_POLL, Carrying, Completion, CompletionQueue, EXHAUSTED_BACKOFF, Handle, HostedOperation,
    MAX_ATTEMPTS, MAX_FILE_BYTES, MAX_READ_BYTES, MAX_READY_HANDLES, Operation, OperationId,
    Outcome, ServicePool, WAIT_SLICE, Waker,
};
pub use sources::{SourceFile, SourceFileKind, source_file};
pub use sync::SyncNet;
