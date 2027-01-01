//! Oop tagging, object header layout, object IDs and error categories; no logic beyond bit
//! manipulation and newtypes.
//!
//! Specification: §1 (object model — the identity/value branch and completion bits), §2 (identity
//! hashes and stable 64-bit object IDs), §3.2 (a tagged word is the atomic reference unit),
//! §4.11.4 (error categories), §27.6 (allocation classes), §27.6.10 (injection points). ADR-001
//! fixes the header layout and the ID encoding (binding), ADR-002 the semantics of the H1
//! ownership tag, ADR-006 hook 2 the reserved header bits and the reserved oop tag for deferred
//! references (§25), ADR-011 the M2 ids ([`Pid`], [`ChildIdx`], [`EndpointIdx`], [`PoolId`],
//! [`CheckpointId`], [`ServiceId`]), the fault vocabulary ([`InjectionPoint`],
//! [`FaultOperation`]), the seeded generator of reference mode ([`Xorshift64Star`]), the
//! settlement guard ([`NoAllocZone`], §27.6.8) and the runtime layouts of the concurrency
//! facilities (`layout`); ADR-018 A.1–A.3 the structured-execution vocabulary of M4.0 — the
//! 48-bit [`Pid`], [`LeaseIdx`], [`ScopeIdx`], the layouts of task scopes, scoped results, child
//! authorities, leases, requests and structured failures, and the fault operations of M4; ADR-019
//! A.1–A.3 the transaction vocabulary of M5.0 — what an [`AttemptId`] names (§16.5: one attempt,
//! a retry taking a fresh id), [`AccessWaitIdx`] (§4.14.2), runtime layout version 7 with the
//! `transaction_failure` and `shared_region` layouts, the `OREC` slot of every global binding
//! (§3.3–3.4, §4.9.1) and the well-known classes 73–75, and the fault operations `AttemptEntry`,
//! `FailureReconstruct` and `SharedRegionCreate` (§27.6.10); ADR-020 A.4 (slice M6.0) the fault
//! operation `NestedEntry` of a nested abort boundary's reservation (§20.14, §27.6.10 row 3);
//! ADR-040 F the fault operations `TransferExtract` and `TransferPerform` of a transfer that leaves
//! a transaction (§18.5); ADR-041 the fault operations `RestartDeclare` (D, §19.12.2) and `OfferPost`
//! of a live restart offer (I.2, §19.12.8); ADR-018's amendment on the ranges of a shared storage
//! the fault operation `RangeRegister` (§4.14.1);
//! ADR-021 E.4 (d) as built (slice WS-A11.2) the one helper beyond names, [`sync::lock`], the
//! mutex acquisition that tries before it blocks, which the ledger's, the chunk table's and a
//! family's slot stripes' hot sections take.
//!
//! # Invariants maintained
//!
//! - Every field of [`Header0`] and [`Header1`] occupies exactly the bit range of ADR-001; the
//!   fields never overlap, and every accessor round-trips its maximum value (tested exhaustively
//!   in this crate).
//! - An [`Oop`] is one of: the null word, an 8-byte-aligned heap reference, a SmallInteger, a
//!   Character, the reserved SmallFloat pattern, or a deferred reference (§25; ADR-022 D.1): the
//!   slot and generation of the issuing process's attempt table, never an address, encoded by
//!   [`Oop::deferred`] and read by [`Oop::deferred_slot`] and [`Oop::deferred_generation`].
//!   Only `mt-interp`'s `Level0` mode produces one, through that constructor, at a candidate
//!   send's issue (slice WS-L1.1); a deferred word never lives in a heap slot, an image or a
//!   value (D.2).
//! - An [`ObjectId`] is a 48-bit counter value plus 16 reserved high bits that are stored and
//!   returned verbatim and never interpreted (decision D5).
//! - A packed record index ([`ChildIdx::pack`], [`EndpointIdx::pack`], [`ActorId::pack`],
//!   [`LeaseIdx::pack`], [`ScopeIdx::pack`], [`AccessWaitIdx::pack`]) is a non-negative
//!   SmallInteger and unpacks to the same slot and generation; a [`Pid`] is below 2⁴⁸ and so is a
//!   SmallInteger too; a valid [`AttemptId`] lies in `1..2⁶⁰`, the payload of an orec.
//!
//! Since slice WS-J1a (ADR-036 B.10, the administrator's decision D164 (1)) it also holds the
//! stack type of a process's two stacks, [`Stack`]: a growable array whose header — the first
//! element's address, the length, the capacity — is `#[repr(C)]`, so that the JIT's compiled
//! code can be lent its raw parts.
//!
//! The plan of a changed class layout (§28.3; slice WS-LY0) is here as well, [`reshape`]: which slot
//! of an instance goes where, as plain data that the heap, the bytecodes and the authority tables
//! read alike.
//!
//! Apart from [`Stack`], which allocates its storage as a `Vec` does, and [`reshape`], whose plans are
//! `std` collections, this crate performs no allocation, no I/O and no `unsafe` operations; it only
//! names bits (the xorshift generator is integer arithmetic; [`sync::lock`] only calls `std`'s
//! mutex).
// The workspace denies `unsafe_code`; this crate is one of the crates allowed to opt in (ADR-007),
// and since slice WS-J1a uses the allowance in one module alone, `stack` (ADR-036 B.10; ADR-007's
// amendment of that slice), whose every block carries its `// SAFETY:` comment.

mod categories;
mod header;
mod ids;
pub mod layout;
pub mod no_alloc;
mod oop;
pub mod reshape;
pub mod rng;
pub mod stack;
pub mod sync;

pub use categories::{
    AllocationClass, ErrorCategory, FaultOperation, InjectionPoint, UnknownSymbol,
};
pub use header::{Branch, ClassIndex, Format, Header0, Header1, Tag};
pub use ids::{
    AccessWaitIdx, ActorId, AttemptId, AttemptIds, ChannelIdx, CheckpointId, ChildIdx, Deadline,
    EndpointIdx, INDEX_HALF_BITS, INDEX_HALF_MAX, INDEX_MAX, InvalidObjectId, LeaseIdx, ObjectId,
    OfferIdx, Pid, PoolId, ScopeIdx, ServiceId, WorkerId,
};
pub use no_alloc::NoAllocZone;
pub use oop::{Oop, OopKind};
pub use rng::Xorshift64Star;
pub use stack::Stack;
