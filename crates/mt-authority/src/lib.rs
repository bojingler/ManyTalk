//! Ownership domains, regions, subdivisions, footprints, the per-process authority context and
//! the access barrier, the grant table of borrows (ADR-018 B), transfer, escrow and shared
//! storage; consumer of the `Quiescer` trait.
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
//!   The trusted variants also skip the access mode, so inside a transaction's attempt they
//!   write only objects the attempt allocated, or runtime bookkeeping through
//!   [`write_bookkeeping_slot_trusted`], and a shared location is read through
//!   [`read_shared_slot_trusted`] (a `var` binding's `VALUE` through [`read_binding_trusted`]) in
//!   every mode (ADR-019 C.11; debug builds check the writes).
//! - **Dispatch order (ADR-002):** `Tag::VALUE` → reads succeed, writes are
//!   [`AccessFault::Immutable`]; `Tag::RUNTIME` → [`AccessFault::Ownership`] unless trusted;
//!   [`mt_core::layout::IMAGE_SHARED_TAG`] → a shared access of the mode (with [`Plain`] the
//!   versioned protocol over the location's orec: shared storage, §3.3–3.4; ADR-019 D.2);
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
//! - **Region-0 writes are boundary validated** (ADR-011 E.3): [`write_slot`] on an object
//!   tagged [`mt_core::layout::IMAGE_SHARED_TAG`] runs [`boundary::validate`] on the stored value
//!   with [`boundary::Recipient::Shared`] and fails with [`AccessFault::Boundary`] before the
//!   store, so a global, a class-side slot or a `#globals` instance never exposes a
//!   process-owned reference (§4.9). Reads proceed unchanged.
//!
//! Milestone M2 adds [`boundary`] (the validation engine of §7, ADR-011 D.2) and [`shared`] (the
//! versioned-cell protocol of shared-storage cells, ADR-006 hook 1, ADR-011 E.2); slice 2 puts
//! the tables behind [`SharedTables`], the reader-writer lock every worker shares (the barrier's
//! fast path never touches it), and gives the cell protocol its real compare-and-swap. Transfer
//! and escrow endpoints arrived with the ledger (M2); grants with M4 (below).
//!
//! Slice M4.0 (ADR-018 A.7) lands the shared signatures and storage of milestone M4 so that its
//! streams start apart: the tables hold regions, subdivisions and footprints by id in maps, with
//! retired tags, one kind bit per retired tag, one validity bit per freed footprint id and the
//! tag budget ([`TagBudget`]); leases are named by `mt_core::LeaseIdx`; the boundary engine has
//! [`Recipient::Owner`] for stores under a lease, [`validate_result`] for the results of
//! structured children and [`validate_structured`] for their captures, arguments and bindings,
//! the last two with interim verdicts that WS-A6 and WS-A8 extend without changing a caller.
//!
//! WS-A6 (ADR-018 B) adds [`grants`]: the grant table beside the regions — what an accepted
//! borrow covers, its mode, delegation, holder and parent lease —, the compound acceptance's
//! validation and installation, the allocation-free removal at return, and the barrier's slow
//! path with grants ([`AuthorityTables::verdict`], [`Verdict`]): an owner suspended by a
//! covering grant, a holder admitted by a lease of its context, writes under a lease validated
//! against the target's domain and never cached, bulk accesses resolved per object
//! ([`resolve_object`], [`Resolution`]).
//!
//! WS-A8 (ADR-018 C) adds [`fresh`]: allocation leases beside the borrows — each accepted lease a
//! fresh subdivision of its destination region, under the destination's root or under the
//! issuing lease's fresh subdivision, with its grant ([`Coverage::Fresh`]) and its record
//! ([`AllocationLeaseRecord`]: holder, accepted depth, quota lease) —, their validation and
//! allocation-free installation ([`AllocationGrantRequest`], `validate_allocations`,
//! `reserve_allocations`, `install_allocations`), and the slow path's fresh arm: the nearest live
//! `Fresh` subdivision admits its lease's holder alone, and a returned lease consolidates into its
//! issuer's, or into the region, by ending.
//!
//! WS-A7 (ADR-018 G.3) adds the run-time creation and retirement calls over that storage:
//! creation counted against the tag budget ([`AuthorityTables::try_create_region`], a subregion's
//! registration) or spending a tag credit an admission secured
//! ([`SharedTables::create_region_from_credit`]: a child's lazy home region; [`TagCredit`]: an
//! actor's home region), and batched retirement of the regions of forgotten processes and
//! reclaimed actors ([`SharedTables::retire_owners`]) with no verdict or descriptor answer
//! changing.
//!
//! Slice WS-A12.3 (ADR-022 J rows 5 and 6; ADR-018 G.3's open question 6; §2.1, §4.13, §29)
//! issues retired tags again once a full collection proves that no live object carries them: the
//! tables keep every retired tag awaiting a census ([`AuthorityTables::census_limit`]), the heap's
//! collection notes every survivor's H1 tag (`mt_heap::census`), and [`TagReissue`], the tables'
//! `mt_heap::CollectionHooks`, frees the tags the census proves absent inside the collection's
//! round ([`AuthorityTables::reissue_absent`]) with every authority cache flushed; a free tag is
//! issued again, with a fresh record, before the high-water mark grows — by the map's creations
//! and by the workers' batches, which take runs of free tags. The budget bounds the tags held at
//! once ([`TagBudget::held`]) and counts the tags returned ([`TagBudget::reissued`]).
//!
//! Slice WS-W2.1 (ADR-023 B.2, C.2, C.3; runtime layout version 10; §28.4, §16.3) gives the same
//! hooks the collector's weak policy: [`TagReissue`] answers each collection's
//! [`SessionWeakPolicy`], whose [`AuthorityTables::weak_treatment`] of a weak object's tag holds
//! region 0, the shared regions, every region a live grant or default allocation lease names and
//! the regions of the owners inside transaction attempts strongly for that collection, and every
//! other region application-weak, computed at each collection with no access path changed.
//!
//! Slice M5.0 (ADR-019 A.5; §3.3–3.4, §3.4.1, §4.11.3, §4.14.2, §4.14.5, §16) lands the shared
//! vocabulary of M5's transactions so that its streams start apart: [`mode`] — the trait
//! [`AccessMode`] and [`Plain`], ordinary execution's mode, keeping today's behaviour — with the
//! barrier's slot, byte and word functions generic over it (ADR-019 C.1); [`tm`], the types of
//! TL2 ([`tm::Location`], [`tm::ReadSet`], [`tm::RedoBuffer`], [`tm::Conflict`]; bodies by WS-T2);
//! [`orecs`], the striped orec table ([`StripeTable`], one per session in [`SharedTables`], sized
//! by `--orec-stripes`, used from WS-T2.2; D.1); [`AccessFault::Suspended`] (I.1, the verdicts by
//! WS-A9.1); [`Resolution::Shared`] and the third cache set [`AuthorityContext::cache_sh`],
//! flushed with the others (J.3, the verdicts by WS-A9.4); and [`Recipient::AbortBoundary`], whose
//! verdicts are interim until WS-X1.1 (L.3). Nothing here behaves differently: no attempt exists,
//! and nothing answers the new fault, resolution or recipient.
//!
//! WS-A9.1 (ADR-019 I.1; §4.11.4, §4.15.6) answers [`AccessFault::Suspended`]: the slow path
//! classifies each refusal of the grant table — `AccessSuspended` when the context's authority is
//! present and only the live grants that exclude it refuse the access, `OwnershipError` when it
//! has none — and [`AuthorityTables::shared_access`] answers the suspension for every refusal,
//! the `SharedReference` being the authority to a storage's cells (the [`grants`] module
//! documentation states the rule). WS-A9.2 (I.2, I.4; §4.14.2) keeps the waiting forms' queues
//! here, behind the tables' lock: [`AccessQueues`], one queue of [`AccessTicket`]s per storage that
//! orders the accesses to each slot, the at-once comparison
//! [`AuthorityTables::suspended_by_ancestry`] and the diagnostics' edge
//! [`AuthorityTables::access_dependency`]. WS-A9.2b (I.3) adds beside each queue the transactions
//! that wait at their retry point for the storage's grants ([`RetryWaiters`]: registered under the
//! write lock with the grant check, taken whole by a grant's return under the lock that removes it,
//! allocation-free), which hold no ticket.
//!
//! Slice WS-T2.1 (ADR-019 D.2–D.6, B.9, A.1; §3.3–3.4, §16.3, §16.5) builds [`tm`]'s bodies over
//! `SharedStorage` cells: [`tm::Tx`], which borrows an attempt record's age, read version, read
//! set and redo buffer — transactional reads with the lazy clock and D.3's sample-first extension,
//! writes buffered by `(identity hash, unit)`, commits with older wins released at
//! `max(wv, v + 1)`, read-only commits without a lock or a tick —, with the contract its caller,
//! `InAttempt` (WS-T1.2), relies on. [`shared`]'s accesses wait for a commit's hold as for an
//! ordinary writer's (a single-worker heap, the reference executor's, never meets one), and an
//! exclusive grant returns its cells above the clock (amending ADR-018 B.5).
//!
//! Slice WS-T2.2 (ADR-019 D.1, D.2, D.7; §3.3–3.4, §3.4.1, §4.9.1) brings region 0 under its
//! orecs, for ordinary and transactional accesses alike: a `var` binding's `VALUE` under the
//! binding's own `OREC` ([`tm::Location::Binding`], which the callers holding a binding name:
//! [`read_binding`], [`write_binding`], [`read_binding_trusted`]), and every other region-0
//! location — a slot of a region-0 object, a class-side `var` slot, the 64-bit units of a byte or
//! word object — under the session's [`StripeTable`] at `mix(identity hash, unit)`. The barrier's
//! byte and word accessors send a region-0 object's units to the mode
//! ([`AccessMode::read_shared_unit`], [`AccessMode::write_shared_unit`]); [`tm::Tx`] reads them in
//! the attempt's view with read-set entries (a stripe's holds no oop), buffers their writes and
//! commits them under their orecs, locking a stripe several locations share once.
//!
//! Slice WS-T2.3 (ADR-019 D.8; ADR-006 open question 4) makes a writing commit's clock a type
//! parameter of [`tm::Tx::commit_with`]: [`tm::Tick`], the default, ticks the global clock;
//! [`tm::NoTick`] releases above the clock read after the write-back, as an ordinary write does,
//! and the feature `commit-no-tick` makes it the clock of [`tm::Tx::commit`] ([`tm::DefaultClock`]).
//!
//! WS-A9.3 (ADR-019 F.3, A.5; §4.16.5–4.16.7) tells transaction-local grants apart: an access, a
//! shared access, an establishment or a structural operation that only another attempt's
//! transaction-local grant refuses is otherwise authorized and answers `Coordinate(lease)`
//! ([`AccessFault::Coordinate`], [`Denied::Wait`] to a bytecode, [`SharedVerdict::Coordinate`],
//! [`GrantRefusal::local`], [`Lent::Local`]) instead of `OwnershipError`, `AccessSuspended` or
//! `BorrowConflict`; the waits for such a grant's return queue here — a storage's in its queue as
//! local tickets, every other one in the grant's lease queue — and F.3's fairness flags (a region
//! grant entry's `pending_external`, a storage's `PENDING_EXTERNAL`, [`mark_pending_external`])
//! stopped a conflicting transaction-local re-grant while an external waiter waited — since
//! WS-A10.1 the pending counts of ADR-020 I.5 (the [`grants`] module documentation).
//!
//! WS-A9.4 (ADR-019 J; §4.5, §4.9.2, §4.14.5) builds shared regions of ordinary objects: a region
//! of [`Domain::Shared`] whose record names its manager ([`AuthorityTables::try_create_shared_region`],
//! [`AuthorityTables::manages`] — the manager holds the structural operations, nobody owns its
//! objects), and whose objects the grant table answers [`Verdict::Shared`] for: cached in the
//! third set [`AuthorityContext::cache_sh`] when no grant covers the region, decided per access
//! and never cached when one does (J.6). The barrier's dispatch admits such an object as shared
//! (`Admit::Shared`) — region 0 by its constant tag first, the third set on a miss — and its
//! slot, byte and word accessors route the access to the mode's shared path
//! (`read_shared`/`write_shared`, the versioned protocol or TL2), a store validated with
//! [`Recipient::Shared`] (J.4); [`resolve_object`] answers [`Resolution::Shared`] for them, and
//! its callers outside the barrier read them through the trusted shared accessors
//! ([`read_shared_location_trusted`], [`read_unit_trusted`], [`bytes_in_trusted`]) and write them
//! through [`write_shared_slot_trusted`] and [`write_shared_byte_trusted`]. An owned-only write
//! (`AccessMode::write_owned`) now takes the tables, so an attempt refuses one into a shared
//! region it did not allocate, and [`shared_writes_admitted`] is the check a commit makes that
//! every shared-region location it writes is still open to it (D.5 step 1 for J.6's grants).
//!
//! Slice M6.0 (ADR-020 A.3; §16.7, §20, §4.16.5–4.16.7) lands the shared vocabulary of M6's
//! closed child transactions, behaviour unchanged: in [`tm`] the layered redo's signatures
//! ([`tm::RedoBuffer::mark`], `truncate_to`, `fold_above`, `put_layered`), the frozen forms of a
//! parent's view ([`tm::FrozenRedo`], [`tm::FrozenReads`]), a family's delta ([`tm::Delta`]), the
//! view a member reads through ([`tm::ViewRef`], [`tm::Tx::with_view`]), the revalidation over
//! several read sets ([`tm::revalidate`]), the witness log with its datum and authority-verdict
//! entries ([`tm::WitnessLog`]; D35, question 10), [`tm::witness_holds`] and
//! [`tm::Conflict::Doomed`] — the bodies that need a design are WS-T4's —; the family of a
//! context ([`AuthorityContext::family`], `None` everywhere until WS-A10.1); the decider every
//! verdict path answers with its verdict ([`tm::Decided`], [`tm::Decider`]: `Own` or `External`
//! until WS-A10.1, read by nothing yet) — [`AuthorityTables::verdict_at`] on the barrier's slow
//! path, [`AuthorityTables::shared_verdict`], [`AuthorityTables::validate_grants`] and the
//! boundary checks ([`validate_store_into`], [`validate_result`], [`validate_structured`],
//! [`boundary::validate`]) —, never on a cache hit; the transaction-local exclusive grant over a
//! storage that leaves its orecs alone ([`shared::grant_exclusive_local`],
//! [`shared::return_exclusive_local`]; I.3); and the pending count per footprint
//! ([`PendingKey`], [`PendingWaiter`], [`PendingRegistration`]; I.5), declared and empty.
//!
//! Slice WS-T4.1 (ADR-020 B.2; §20.14) builds the layered redo in [`tm`], its first part: an
//! `atomicNested:` layer's write shadows the enclosing layers' entry for its location
//! ([`tm::RedoBuffer::put_layered`], through [`tm::Tx::in_layer`]), reads answer the newest
//! entry, a discard drops the layer's entries ([`tm::RedoBuffer::truncate_to`], allocation-free)
//! and a merge folds them into the enclosing layer ([`tm::RedoBuffer::fold_above`], given the
//! enclosing layer's mark too), so the commit's write-back order is unchanged. Its second part
//! (ADR-020 C, D.1–D.4, F.6; §16.7, §20.2) builds the family's views: the frozen parent view
//! ([`tm::FrozenRedo`], [`tm::FrozenReads`]), a member's reads through its family
//! ([`tm::Tx::with_view`] over [`tm::FamilyTm`]) with extensions that revalidate the retained
//! reads, the acceptor's validation ([`tm::validate_contribution`]) and establishment
//! ([`tm::Delta::establish`] into [`tm::RetainedReads`]), the fold ([`tm::Tx::fold`]), and the
//! bounds of F.6 with their exhaustion ([`tm::Conflict::Exhausted`]).
//!
//! Slice WS-T4.2 (ADR-020 C.3, D.2–D.3, J.3, F.6; §16.7.5–16.7.9) builds the candidate's half of
//! the family TM (M6b): a candidate's view skips the delta and records the datum — the slot's
//! word — of every read its frozen parent view, the parent's chain or the base answers in its
//! witness log ([`tm::Tx::with_view`], which takes the member's [`tm::WitnessLog`]); the datum
//! validation by the exact word ([`tm::witness_holds`], D.2 item 2), checked for a candidate's
//! contribution by [`tm::validate_contribution`] and at a candidate's turn by
//! [`tm::validate_promotion`] (J.3); and the witness's bound, a datum the log cannot take answering
//! [`tm::Conflict::Exhausted`].
//!
//! Slice WS-A10.1 (ADR-020 I.1, I.3, I.5, I.7, D.3; §4.16.5–4.16.7, §20.13) makes transaction-local
//! grants know their family: a grant's class carries its transaction's age
//! ([`GrantClass::TransactionLocal`]), a context its transaction's
//! ([`AuthorityContext::enter_transaction`], [`AuthorityContext::leave_transaction`]), and every
//! verdict path tells a grant's [`Locality`] for the executing context — the holder and its
//! delegates admitted, another execution of the same transaction `OwnershipError`
//! ([`SharedVerdict::Family`], [`Lent::Family`]), an external one `Coordinate` — and answers its
//! decider in D.3's order: an independent reason, then external authority, then the family's own
//! grants ([`Grant::family_decider`]: the position the grant is held for,
//! [`AuthorityTables::set_grant_position`], or the parent). The barrier's slow path hands every
//! verdict it takes to the access mode ([`AccessMode::record_verdict`], [`resolve_in`],
//! [`resolve_object_in`]), which a closed child's attempt records in its witness; the cache-hit
//! path is unchanged. The pending count per footprint replaces WS-A9.3's flags
//! ([`AccessQueues::register_count`], [`AuthorityTables::pending_conflict`],
//! [`AuthorityTables::pending_regrant`], [`Released`]): an ordinary waiter holds back every
//! transaction-local establishment over its footprint until its re-executed access has its
//! verdict, a doomed transaction every younger one's until it ends. A transaction-local exclusive
//! grant over a storage takes the local form ([`shared::grant_exclusive_local`]), whose cells
//! [`shared::cell_granted`] tells from an ordinary grant's `Granted` ones.
//!
//! Slice WS-RA (§3.4.1, ADR-019 C.2, D.3): authority over owner-only storage that another
//! execution's event gives back — an ordinary grant's return, an allocation lease's end, a unit's
//! acceptance — leaves its position on the global clock in the subdivision's record
//! ([`tables::ReturnPositions`], [`SharedTables::returned_since`]), and the slow path asks the
//! access mode before it admits the storage ([`AccessMode::takes_authority`]): an attempt extends
//! its view past the event ([`tm::Tx::extend_past`]) or retries.

mod barrier;
pub mod batch;
/// The census's access events (ADR-029 A.2; slice WS-P7.1), `level0-bound` only.
#[cfg(feature = "level0-bound")]
pub mod bound;
pub mod boundary;
mod context;
pub mod fresh;
pub mod grant_versions;
pub mod grants;
pub mod mode;
pub mod orecs;
pub mod precedence;
mod quiesce;
pub mod shared;
mod shared_tables;
pub mod tables;
pub mod tm;
pub mod watch;

/// The `barrier-stats` measuring build's counters (ADR-021 E.4 a, slice WS-P1.2): the barrier's
/// protected accesses and its slow-path entries by cause, reported at exit by `manytalk` when
/// `MANYTALK_BARRIER_STATS` is set. Never shipped.
#[cfg(feature = "barrier-stats")]
pub use barrier::stats as barrier_stats;
pub use barrier::{
    AccessFault, Denied, Resolution, Trusted, bytes_in_trusted, bytes_trusted, check_admitted,
    growth_asks_again, judged_at_once, publish_slot_once_trusted, read_binding,
    read_binding_trusted, read_byte, read_byte_trusted, read_bytes, read_owned_trusted,
    read_shared_location_trusted, read_shared_slot_trusted, read_slot, read_slot_resolving,
    read_slot_trusted, read_unit_trusted, read_word, read_word_trusted, resolve, resolve_in,
    resolve_object, resolve_object_in, shared_store_check, shared_writes_admitted, shares,
    validate_store, write_binding, write_binding_as, write_bookkeeping_slot_trusted,
    write_bookkeeping_slot_trusted_as, write_byte, write_byte_trusted, write_owned_byte_trusted,
    write_owned_bytes_trusted, write_owned_slot_trusted, write_owned_slot_trusted_as,
    write_shared_byte_trusted, write_shared_slot_trusted, write_slot, write_slot_as,
    write_slot_resolving, write_slot_resolving_as, write_slot_trusted, write_slot_trusted_as,
    write_word, write_word_trusted,
};
pub use batch::{BATCH_TAGS, SubdivisionBatch};
pub use boundary::{
    BoundaryKinds, Carried, LentStorage, MessageWalk, Mode, Recipient, Violation, validate_message,
    validate_receiver, validate_result, validate_store_into, validate_structured,
};
pub use context::{Access, AuthorityContext, CACHE_WAYS, DefaultLease, Selection, SuspendedAccess};
pub use fresh::{
    AllocationGrantRequest, AllocationLeaseRecord, AllocationRefusal, AllocationRefusalKind,
    DefaultLeaseRecord, FreshHolder, NAMED_SLOTS, NO_FOOTPRINT,
};
pub use grant_versions::{GrantSubject, Ground};
#[cfg(debug_assertions)]
#[doc(hidden)]
pub use grants::deny_access_room;
pub use grants::{
    AccessDependency, AccessQueues, AccessTicket, AwaitGrant, Awaited, AwaitedGrant, Coverage,
    Delegation, Grant, GrantRefusal, GrantRequest, Left, Lent, LocalConflict, Locality, PendingKey,
    PendingRegistration, PendingRegrant, PendingWaiter, Released, RetryWaiter, RetryWaiters,
    SharedCell, SharedVerdict, SlotProbe, Turns, Verdict, mark_pending_external,
};
pub use mode::{AccessMode, ModeFault, Plain};
pub use mt_ledger::GrantClass;
pub use orecs::{StripeCountError, StripeTable};
pub use quiesce::{Quiescer, SingleWorker};
pub use shared_tables::{Retired, SessionWeakPolicy, SharedTables, TagCredit, TagReissue};
pub use tables::{
    AuthorityTables, Domain, Endpoint, EndpointId, EndpointState, FootprintId, FootprintKind,
    FootprintRecord, IdHasher, LeaseKind, NO_REGION, NUMBER_LIMIT, Principal, Region, RegionId,
    RestoreError, RetiredKind, SharedMode, SharedRef, Subdivision, SubdivisionId, SubdivisionKind,
    TAG_LIMIT, TagBudget, TagSpaceExhausted, TransferUnit, UnitId,
};
