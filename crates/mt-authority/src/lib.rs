//! Ownership domains, regions, subdivisions, footprints, the per-process authority context and
//! the access barrier; typed stubs for leases, grants, transfer, escrow and shared storage;
//! consumer of the `Quiescer` trait.
//!
//! Specification: §4.1 (possession of a reference and authority to access protected state are
//! separate; every protected access is justified by the current logical execution's authority),
//! §4.2–4.4 (baseline domains, default allocation, outgoing references), §4.11.4 (error
//! categories), §4.12 (explicit owned regions and the allocation domain), §4.13 (registration),
//! §7 (boundary validation, later slice). ADR-002 is binding for everything in this crate:
//! the runtime-protected tables, the per-operation tag-set caches, the dispatch order of the
//! barrier and the refill-then-re-execute slow path.
//!
//! # Invariants maintained
//!
//! - **Authority is a function of (process, tag, operation), never of the reference.** The
//!   barrier never looks at who holds the oop; it reads the H1 tag and consults the caller's
//!   [`AuthorityContext`] and the [`AuthorityTables`].
//! - **One barrier.** [`read_slot`] / [`write_slot`] and the byte and word accessors beside them
//!   are the only functions through which interpreter code reaches `Heap::slot`, `Heap::set_slot`
//!   and the byte/word accessors. Runtime structures (classes, method dictionaries, compiled
//!   code, contexts, closures) are read through the `*_trusted` variants, which take a
//!   [`Trusted`] token that only primitive implementations and the interpreter's runtime paths
//!   construct; application-level accesses (bytecodes, reflection primitives) never hold one.
//! - **Dispatch order (ADR-002):** `Tag::VALUE` → reads succeed, writes are
//!   [`AccessFault::Immutable`]; `Tag::RUNTIME` → [`AccessFault::Ownership`] unless trusted;
//!   [`mt_core::layout::IMAGE_SHARED_TAG`] → plain single-worker access (M2: versioned cell);
//!   any other tag → probe `cache_rd[tag & 15]` or `cache_wr[tag & 15]` for equality with the
//!   tag; a miss calls the `#[cold]` slow path, which refills the set and answers
//!   [`Denied::Retry`] so that the interpreter loop re-executes the bytecode.
//! - **Denials are never cached**; a read-only verdict lives only in `cache_rd`.
//! - **Tags are subdivision ids.** Subdivision `IMAGE_SHARED_TAG` (2) is the root subdivision of
//!   the boot-created `Shared` region; process-owned regions receive tags from
//!   [`mt_core::layout::FIRST_DYNAMIC_TAG`] upwards, one root subdivision per region.
//! - **Nothing here dereferences an address**: cross-references are ids, and the only heap
//!   access is the physical accessor the barrier wraps.
//!
//! Borrows, leases, grants, transfer units, escrow endpoints and shared storage are typed stubs
//! in [`tables`] that answer the error category their failure contract names; they arrive with
//! M2 and M4.

mod barrier;
mod context;
mod quiesce;
pub mod tables;

pub use barrier::{
    AccessFault, Denied, Trusted, bytes_trusted, read_byte, read_byte_trusted, read_bytes,
    read_slot, read_slot_resolving, read_slot_trusted, read_word, read_word_trusted, resolve,
    write_byte, write_byte_trusted, write_slot, write_slot_resolving, write_slot_trusted,
    write_word, write_word_trusted,
};
pub use context::{Access, AuthorityContext, CACHE_WAYS, Selection};
pub use quiesce::{Quiescer, SingleWorker};
pub use tables::{
    AuthorityTables, Domain, Endpoint, EndpointId, EndpointState, FootprintId, FootprintKind,
    FootprintRecord, Lease, LeaseId, LeaseKind, Region, RegionId, SharedMode, SharedRef,
    Subdivision, SubdivisionId, SubdivisionKind, TransferUnit, UnitId,
};
