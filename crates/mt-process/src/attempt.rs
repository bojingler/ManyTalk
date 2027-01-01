//! The attempt record of a transaction (ADR-019 B.3; §16.1, §16.5, §17.1–17.3): what one attempt
//! of `Transaction atomic:` keeps while it runs — its ids and read version, the logs of its
//! rollback coverage and its shared accesses, the per-process state copied at entry, its chunks
//! and quota charges, its deferred effects — boxed in [`crate::Process::attempt`].
//!
//! The record lives in its process, so it moves with it between workers through hand-over H1
//! (ADR-015) and is traced with the process's roots (ADR-019 M, [`Attempt::trace`]). The ledger
//! keeps no record of an attempt: rollback and the end of its process allocate nothing (B.7), and
//! its one reporting reservation is the process's (`Process.reserved_failure`, L.7).
//!
//! **Slice M5.0 declared the types** (ADR-019 A.4); **WS-T1.1 builds** what an attempt over
//! owner-only state needs (`mt_interp::transactions` drives it): the record created at entry
//! (B.3–B.4), the undo log with its 64-entry filter ([`UndoLog::log`], C.2), the attempt's own
//! allocations recognised by the address ranges of its chunks ([`Attempt::owns`],
//! [`ChunkRanges`]), the entry checkpoint copied at entry and restored by a rollback
//! ([`EntryCheckpoint::capture`], [`EntryCheckpoint::restore_into`], C.4) and the quota charges
//! credited back at a discard ([`QuotaCharges`], C.6). **WS-T1.2 adds the retry** (B.6): the
//! record's read set and redo buffer are WS-T2.1's (`mt_authority::tm`), which `InAttempt` drives
//! through a `tm::Tx` over the record's fields for every `SharedStorage` cell access and at the
//! commit; a retry drops the record with its logs at the rollback, and the next attempt's record
//! takes a fresh id with the transaction's age and its count of retries ([`Attempt::retrying`]),
//! which the boundary frame carries across the retry point (`AtomicPhase::Retry`). WS-T1.3 fills
//! [`Attempt::after_commit`] with the `afterCommit:` registrations (H.4) — the commit moves them
//! onto the boundary frame's operand stack, to run in its `AtomicPhase::Committed`, and a retry
//! or an abort drops them with the record — and reads the record's ids, retries and log sizes
//! for `RuntimeDiagnostics attempts` (N). WS-T1.4 counted the shared reads the attempt's mode
//! made without the TM recording them, round 1's region-0 slots (C.11); since WS-T2.2 the TM
//! records every one (D.7: `var` bindings and stripes in the read set), and the count is gone.
//! M6 fills
//! [`Attempt::parent`] and [`Attempt::marks`] (closed children, B.11); [`Attempt::local_grants`]
//! stays the harness's, a family's grants being its invocations' (ADR-020 I.6; slice WS-A10.2).
//! The logs keep their entries private so that their owner may change the representation without
//! changing a caller.
//!
//! **Slice M6.0 declares the closed children's fields** (ADR-020 A.2; §20, §16.7): the layers of
//! `atomicNested:` ([`Attempt::layers`], each a [`Layer`] with its [`LayerMarks`] — now also the
//! lengths of `after_commit`, `local_grants` and the quota charges —, its label and chunk ranges,
//! boundary frame, entry checkpoint, reservation and spare; B.2, F.5), a member's link to its
//! family ([`Attempt::member`], [`MemberLink`]; B.3), the family a parent is parked in
//! ([`Attempt::operation`]) and the transaction's root ([`Attempt::root`]; `mt_process::family`),
//! the witness log ([`Attempt::witness`]; D.3), the spare of an outermost layer
//! ([`Attempt::nested_spare`]; F.5) and whether the process's cancellation began in the attempt
//! ([`Attempt::cancelling`]; E.5), every one traced (M). [`RetryWait::Pending`] is keyed by the
//! pending count's [`PendingKey`] (I.5), a storage's as before.
//!
//! **Slice WS-T3.1 opens the layers** (ADR-020 B.2, F.5; §20.14), which `mt_interp::transactions`
//! drives: [`Attempt::push_layer`] at `atomicNested:`'s entry, with the layer's
//! [`Attempt::entry_marks`] and the undo filter cleared, and [`Attempt::pop_layer`] at its merge or
//! discard, the filter cleared again; [`UndoLog::truncate`] drops a discarded layer's segment after
//! its replay. **Two ownership predicates** replace M5's one: [`Attempt::owns`] — the object
//! carries a label of the record or of an open layer — decides that an access bypasses the TM, and
//! [`Attempt::owns_innermost`] — it carries the innermost open label — that a store needs no undo
//! entry, so a layer's store into an object of an older label is logged in the layer's segment.
//! [`QuotaCharges::charge`] coalesces only above the innermost layer's mark, so a discard credits
//! back exactly the layer's charges ([`QuotaCharges::charges_above`]). A layer's unspent
//! reservation becomes the spare of the layer enclosing it ([`Attempt::spare_slot`]). Families
//! exist since WS-F4.1: a member's record carries its [`MemberLink`], a parent's its family in
//! [`Attempt::operation`], both the transaction's root.
//!
//! **Slice WS-X2.1 places the failures** (ADR-020 F.2, F.5): a layer's reservation lies in the
//! chunks of the label enclosing it — its spare too —, so a rollback that drops open layers takes
//! them with the chunks it discards; a member's failure is encoded under a report label of its own
//! ([`Attempt::report`]), which its hand-in moves into the contribution.
//!
//! **TESSERA's slice tessera-hood-tx-float** (ADR-T01 F row H2, decision T11)
//! reads the logs as the attempt's write set: [`Attempt::written_objects`] lists the distinct
//! targets of the undo log and the redo buffer, without runtime-protected objects, `var` bindings
//! or the attempt's own allocations, for `Transaction writtenObjects`. It changes no log.
//!
//! **TESSERA's slice tessera-hood-steplimit** (ADR-T01 F row H3, ADR-019 B.3
//! and B.12 as amended) adds [`Attempt::meters`], the live step limits of `Transaction
//! stepLimit:during:` ([`StepMeter`]), dropped with the record by a retry or an abort, so every
//! attempt starts without one. `crate::Process::step_limit` reads
//! the innermost live one.
//!
//! **TESSERA's slice tessera-hood-stepcharge** (ADR-T01 F row H3, second part; the decision T47;
//! ADR-019 B.3 and B.12 as amended again) gives a meter a key, compared by identity and traced
//! with the record, and adds [`Attempt::pauses`] ([`StepPause`]): `Transaction uncounted:key:`
//! pauses the live meters carrying its key ([`Attempt::pause_meters`]) and moves their limits by
//! the steps it took when it ends ([`Attempt::resume_pauses`]); `Transaction chargeSteps:key:`
//! lowers them ([`Attempt::charge_meters`]). Each meter keeps the least limit of the counting
//! meters at or below it (`StepMeter::floor`), so the least limit in force is still one load.
//!
//! **A limit on what a run allocates** (B.12's amendment of that name): a meter may count words in place of
//! steps ([`StepMeter::of_words`]), with the same key, pauses and floor. The heap counts ([`Attempt::words`] is
//! what it has counted), and refuses what would pass the limit (`mt_heap::Heap::limit_allocation`). The growth of
//! the process's stacks lowers the limit ([`Attempt::charge_stacks`]).
//!
//! **TESSERA's slice tessera-hood-readset** (ADR-T01 F row H14; ADR-019 B.3 and C.12 as amended)
//! adds [`Attempt::owned_reads`] ([`OwnedReads`]): once `Transaction recordReads` asked, the
//! distinct objects of owner-only storage the attempt reads, in the order of their first read,
//! which the attempt's mode records and `Transaction readObjects` answers. Deduplicated by a
//! last-object filter and an index keyed by identity hashes, so a moving collection leaves it
//! valid; dropped with the record, kept across a layer's merge and discard.
//!
//! **Allocation-free rollback** (B.7, §27.6.8): everything a rollback calls here —
//! [`UndoLog::entries`], [`EntryCheckpoint::restore_into`], [`QuotaCharges::charges`] and the
//! `clear`s — swaps, truncates or reads, and allocates nothing.

use std::sync::Arc;

use mt_authority::tm::{Location, ReadCounts, ReadSet, RedoBuffer, RedoCounts, WitnessLog};
use mt_authority::{Access, FootprintId, PendingKey, Selection};
use mt_core::{AttemptId, LeaseIdx, Oop, Tag};
use mt_heap::{AttemptStamp, Heap, Held, open_plan};

use crate::family::{TxFamily, TxRoot};
use crate::frame::FrameRef;

/// A step limit of an attempt (ADR-019 B.12 as amended for ADR-T01 H3, TESSERA; `Transaction
/// stepLimit: aCount during: aBlock`): the attempt ends when the process's step count reaches
/// `limit` while `frame`, the activation of the limited block, is live and the meter counts.
/// Kept in [`Attempt::meters`], innermost last; a meter whose frame is gone is dropped where the
/// limit is read (`crate::Process::step_limit`).
///
/// Since slice tessera-hood-stepcharge (B.3 and B.12 as amended again for H3, the decision T47)
/// a meter may carry a `key`, an object compared by identity, so that only the key's holder can
/// pause it ([`StepPause`]) or charge it ([`Attempt::charge_meters`]); `limit` is the meter's own
/// end, lowered by charges and moved by pauses, and `floor` the least `limit` of the meters at
/// or below it that count, which [`Attempt`]'s methods keep, so that the least limit in force is
/// the innermost live meter's `floor` (one load). Change the meters through those methods only.
/// The key is the meter's one oop, traced with the record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepMeter {
    /// The limited block's activation: the limit applies while it is live (`Process::live_index`:
    /// its index and its generation, which no reused slot carries; ADR-036 B.10).
    pub frame: FrameRef,
    /// The absolute `Process.steps` value at which the attempt ends while the meter counts.
    pub limit: u64,
    /// The key the meter was opened with (`stepLimit:key:during:`), or `Oop::NULL` for a meter
    /// `stepLimit:during:` opened, which nothing pauses or charges.
    pub key: Oop,
    /// How many pauses are in force over the meter: it counts while this is zero.
    pub paused: u32,
    /// `Process.steps` when the first pause in force over the meter began (read while `paused`).
    pub paused_at: u64,
    /// The least `limit` of this meter and the meters before it that count, `None` when none
    /// does: what `crate::Process::step_limit` answers while this meter is the innermost live one.
    pub floor: Option<u64>,
    /// The value of [`Attempt::words`] past which the attempt ends while the meter counts
    /// (`Transaction allocationLimit:during:`), or [`StepMeter::NONE`] for a meter of steps. A
    /// meter of words has `NONE` for its `limit`.
    pub words: u64,
    /// [`Attempt::words`] when the first pause in force over the meter began.
    pub words_paused_at: u64,
    /// The least `words` of this meter and the meters before it that count, or `NONE`.
    pub words_floor: u64,
    /// The height of the process's two stacks, in bytes, above which a meter of words charges their growth: the most
    /// that it has seen while it counted, and [`STACKS_FREE`] above their height at its beginning before that
    /// ([`Attempt::charge_stacks`]).
    pub stacks: usize,
}

/// What the stacks of a process may grow for nothing under a limit of words: the height of a stack is looked at between
/// steps, so what they charge depends a little on where the looks fall. An ordinary run stays below this, and whether
/// it ends at its limit depends on what it allocates alone.
pub const STACKS_FREE: usize = 1 << 20;

impl StepMeter {
    /// No limit, of steps or of words: a count that nothing reaches.
    pub const NONE: u64 = u64::MAX;

    /// A counting meter over `frame` that ends the attempt at `limit`, carrying `key`
    /// (`Oop::NULL` for none); [`Attempt::push_meter`] sets its `floor`.
    pub fn new(frame: FrameRef, limit: u64, key: Oop) -> StepMeter {
        StepMeter {
            frame,
            limit,
            key,
            paused: 0,
            paused_at: 0,
            floor: Some(limit),
            words: Self::NONE,
            words_paused_at: 0,
            words_floor: Self::NONE,
            stacks: 0,
        }
    }

    /// A counting meter over `frame` that ends the attempt once it has allocated more than `words`
    /// ([`Attempt::words`]), carrying `key` as [`new`](Self::new)'s does. It stands until
    /// [`crate::Process::end_word_meters`] is asked with the frame gone: its block's wrapper does so
    /// (`allocationLimit:during:`), and where a run has passed the limit in its last steps
    /// it still ends there. `stacks` is the height of the process's stacks where it begins
    /// (`crate::Process::stack_bytes`), which is not charged, nor are the [`STACKS_FREE`] bytes above it.
    pub fn of_words(frame: FrameRef, words: u64, key: Oop, stacks: usize) -> StepMeter {
        StepMeter {
            words: words.min(Self::NONE - 1),
            stacks: stacks.saturating_add(STACKS_FREE),
            ..StepMeter::new(frame, Self::NONE, key)
        }
    }

    /// Whether it limits words, and not steps.
    pub fn limits_words(&self) -> bool {
        self.words != Self::NONE
    }

    /// Whether the meter counts the steps taken now (no pause in force over it).
    pub fn counts(&self) -> bool {
        self.paused == 0
    }

    /// Whether `key`, which is never `Oop::NULL` here, is the meter's key.
    fn carries(&self, key: Oop) -> bool {
        !self.key.is_null() && self.key == key
    }
}

/// A pause of the meters carrying `key` (ADR-019 B.12 as amended again for ADR-T01 H3, T47,
/// TESSERA; `Transaction uncounted: aBlock key: aKey`): it pauses those of the first `meters`
/// meters of the record — the ones live when it began — that carry `key`, from its beginning
/// ([`Attempt::pause_meters`]) to its end ([`Attempt::resume_pauses`]), the `ensure:` block of
/// `uncounted:key:`, or a handler search moving below `frame` (`crate::Process::end_pauses_above`).
/// Kept in [`Attempt::pauses`], innermost last. The key is traced with the record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepPause {
    /// The activation of `uncounted:key:` that began the pause; its generation is the token the
    /// bracket's end hands back.
    pub frame: FrameRef,
    /// The key of the meters it pauses.
    pub key: Oop,
    /// How many meters were live when it began.
    pub meters: u32,
}

/// What a holder of a step limit's key has the attempt keep past its own end (ADR-019 B.12 as
/// amended for ADR-T01 B.4 and C.8, TESSERA; `Transaction privateKeep: aValue key: aKey`): copied out of
/// the heap, since the attempt's end at a limit rolls everything else back. No rollback of an
/// `atomicNested:` layer touches it. Where a limit ends the attempt it goes to
/// [`crate::Process::kept`], and `Transaction privateKeptKey: aKey` answers it there once; a commit, a
/// retry and every other end drop it with the record. The key is traced with its holder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// The key of the live meter it was kept under: who may read it.
    pub key: Oop,
    /// The value.
    pub value: KeptValue,
}

/// The value of a [`Kept`]: what needs no object of the attempt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeptValue {
    /// A SmallInteger.
    Integer(i64),
    /// The bytes of a `ByteArray`.
    Bytes(Box<[u8]>),
}

impl KeptValue {
    /// `bytes`, copied. Their number is the program's, so the memory is asked for: an error where
    /// there is none.
    pub fn of_bytes(bytes: &[u8]) -> Result<Self, std::collections::TryReserveError> {
        let mut copy = Vec::new();
        copy.try_reserve_exact(bytes.len())?;
        copy.extend_from_slice(bytes);
        Ok(KeptValue::Bytes(copy.into_boxed_slice()))
    }

    /// A copy for a reader inside the attempt, which goes on keeping the value; an error as
    /// [`KeptValue::of_bytes`]'s.
    pub fn try_copy(&self) -> Result<Self, std::collections::TryReserveError> {
        match self {
            KeptValue::Integer(integer) => Ok(KeptValue::Integer(*integer)),
            KeptValue::Bytes(bytes) => KeptValue::of_bytes(bytes),
        }
    }
}

/// The end of a chain in [`OwnedReads`]' index: no further object with the same identity hash.
const NO_NEXT: u32 = u32::MAX;

/// The hasher of [`OwnedReads`]' index (std only, ADR-007): an identity hash, which the heap
/// draws from the worker's stream (ADR-019 C.7), multiplied by the golden ratio's 64-bit constant,
/// so that neighbouring hashes spread over the table.
#[derive(Clone, Copy, Debug, Default)]
struct IdentityHashHasher(u64);

impl std::hash::Hasher for IdentityHashHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0.rotate_left(8) ^ u64::from(b)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        }
    }

    fn write_u32(&mut self, n: u32) {
        self.0 = (u64::from(n) ^ self.0).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

/// The growth of the owned-read record failed ([`OwnedReads::record`]): the caller ends the
/// attempt as a failed growth of its other logs ends it, a witness exhaustion
/// (`mt_authority::tm::Conflict::Exhausted`; ADR-020 F.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadsExhausted;

/// The owned reads of an attempt (ADR-019 B.3 and C.12 as amended for ADR-T01 H14, TESSERA;
/// `Transaction recordReads`, `Transaction readObjects`; slice tessera-hood-readset): from the
/// moment the attempt's code asks for it ([`begin`](Self::begin)) until the attempt ends, the
/// distinct objects whose contents the attempt reads in **owner-only storage**, each once, in the
/// order of their first read. Not the read set of shared locations ([`Attempt::reads`], TL2's,
/// D.3): those are versioned and validated; these are plain loads, recorded and never validated.
///
/// What enters is decided by the access mode (`mt_interp::transactions::AttemptAccess`): reads
/// the barrier admits as owned — not completed values or read-only identity objects (tag 1), not
/// runtime-protected objects (tag 0), never a shared location — of objects the attempt did not
/// allocate. This type only keeps them:
///
/// - **Deduplication** without an address-keyed table: a last-object filter catches a loop over one
///   object; behind it an index keyed by the object's **identity hash** — assigned at allocation
///   and never changed but by a value's completion (ADR-001; C.7), which inside an attempt only the
///   attempt's own construction storage meets, never recorded — chains the recorded objects of each
///   hash, and a hit is confirmed against the recorded oop itself. A moving collection updates the
///   oops in place ([`trace`](Self::trace)) and leaves the index valid, so nothing is rebuilt; the
///   last-object filter, which holds an address, is forgotten at every trace and at every layer's
///   end ([`Attempt::pop_layer`]), the two moments an address can come to name another object.
/// - **Growth** by `try_reserve`: a failed growth records nothing and answers [`ReadsExhausted`].
/// - **Lifetime**: the record's, so a retry or an abort drops it — the next attempt records only
///   if its code asks again — and an `atomicNested:` layer's merge or discard keeps it, as a
///   discarded layer's shared reads stay (ADR-020 B.2): a read stays observed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnedReads {
    /// Whether reads are recorded: set once by [`begin`](Self::begin), never cleared.
    recording: bool,
    /// The objects, in the order of their first read (roots while the record lives).
    objects: Vec<Oop>,
    /// For `objects[k]`, the index of the next recorded object with the same identity hash, or
    /// [`NO_NEXT`].
    next: Vec<u32>,
    /// The identity hash of a recorded object → the index of the first recorded object with it.
    index: std::collections::HashMap<u32, u32, std::hash::BuildHasherDefault<IdentityHashHasher>>,
    /// The last object asked about, recorded or not, or `Oop::NULL` (forgotten at a trace and at a
    /// layer's end).
    last: Oop,
}

impl OwnedReads {
    /// Begins recording (`Transaction recordReads`); idempotent.
    pub fn begin(&mut self) {
        self.recording = true;
    }

    /// Whether reads are recorded: one load, the attempt's mode's test on every owned read.
    #[inline(always)]
    pub fn recording(&self) -> bool {
        self.recording
    }

    /// The recorded objects in the order of their first read, each once.
    pub fn objects(&self) -> &[Oop] {
        &self.objects
    }

    /// How many distinct objects are recorded.
    pub fn len(&self) -> usize {
        self.objects.len()
    }

    /// Whether no object is recorded.
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    /// Whether `oop` is the last object asked about: the caller's filter before anything else.
    #[inline]
    pub fn is_last(&self, oop: Oop) -> bool {
        self.last == oop
    }

    /// Notes `oop` as the last object asked about without recording it: an object the caller
    /// decided to leave out (the attempt's own allocation, a value), so that a loop over it is
    /// filtered too.
    pub fn pass(&mut self, oop: Oop) {
        self.last = oop;
    }

    /// Records `oop`, whose identity hash is `hash`, unless it is recorded already; grows with
    /// `try_reserve`, so a failed growth records nothing and answers [`ReadsExhausted`].
    pub fn record(&mut self, oop: Oop, hash: u32) -> Result<(), ReadsExhausted> {
        if self.last == oop {
            return Ok(());
        }
        let mut k = self.index.get(&hash).copied().unwrap_or(NO_NEXT);
        while k != NO_NEXT {
            if self.objects[k as usize] == oop {
                self.last = oop;
                return Ok(());
            }
            k = self.next[k as usize];
        }
        let at = u32::try_from(self.objects.len()).map_err(|_| ReadsExhausted)?;
        if at == NO_NEXT
            || self.objects.try_reserve(1).is_err()
            || self.next.try_reserve(1).is_err()
            || self.index.try_reserve(1).is_err()
        {
            return Err(ReadsExhausted);
        }
        // The new object heads its hash's chain; the older ones follow it.
        let older = self.index.insert(hash, at).unwrap_or(NO_NEXT);
        self.objects.push(oop);
        self.next.push(older);
        self.last = oop;
        Ok(())
    }

    /// Forgets the last object asked about (a layer's end: its label's chunks may be discarded,
    /// and an address of them reused).
    pub fn forget_last(&mut self) {
        self.last = Oop::NULL;
    }

    /// Visits the recorded objects (ADR-019 M) and forgets the last object asked about, whose
    /// address a moving collection may give to another object. The index, keyed by identity
    /// hashes, stays valid.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.objects.iter_mut().for_each(&mut *visitor);
        self.last = Oop::NULL;
    }
}

/// What the boundary frame waits for at the retry point (ADR-019 B.6 step 3), after the rollback
/// and the backoff, before the next attempt begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetryWait {
    /// Nothing beyond the backoff (B.9): a failed commit, a read whose extension failed, a
    /// changed code epoch.
    None,
    /// A waiting access inside the attempt (`awaitAt:`, `awaitAt:put:`) to `slot` met an ordinary
    /// grant over `storage` that suspends it (I.3; §4.14.2: "Inside a transaction, a waiting access
    /// follows the transaction's coordination and recovery rules"): the rolled-back attempt waits
    /// at its retry point until no grant suspends the access any more, with no ticket —
    /// registered among the storage's retry waiters in the authority tables, which a grant's
    /// return over the storage wakes (WS-A9.2b; `mt_authority::RetryWaiters`) —, and re-executes
    /// from its start when woken. The boundary frame performs the wait after the backoff, through
    /// the hook the in-attempt waiting forms install (`mt_interp::transactions::RetryWaitHook`,
    /// WS-A9); without one it waits for nothing beyond the backoff. The frame's drop hook leaves
    /// the registration (`crate::AccessExit::leave_retry`), so no exit of the frame leaves one
    /// behind.
    Grants {
        /// The storage object: a root while the frame waits.
        storage: Oop,
        /// The slot of the storage that the access is to, from 0.
        slot: u32,
        /// A read (`awaitAt:`) or a write (`awaitAt:put:`): which grants suspend it — a
        /// read-only grant suspends a write and no read (ADR-018 B.5,
        /// `mt_authority::AuthorityTables::suspending_grants`).
        op: Access,
    },
    /// The attempt met another attempt's transaction-local grant `lease` (ADR-019 F.3; §4.16.6
    /// option 3, "ordinary internal conflict handling"; slice WS-A9.3) — an access of its own
    /// that only that grant excludes, the establishment of a transaction-local grant that it
    /// conflicts with, or one over a footprint an external waiter flagged (F.3's fairness): the
    /// rolled-back attempt waits at its retry point until the grant has returned, registered in
    /// the grant's lease queue (`mt_authority::AuthorityTables::register_local_wait`), and
    /// re-executes from its start. No attempt waits while it holds a grant, so the coordination
    /// forms no wait cycle. The frame's drop hook leaves the registration
    /// (`crate::AccessExit::leave_lease`).
    Lease {
        /// The transaction-local grant waited for.
        lease: LeaseIdx,
    },
    /// The attempt's transaction-local grant over `storage` was refused while an external access
    /// to the storage waited for a transaction-local grant — the storage pending external (F.3's
    /// fairness; slice WS-A9.3): the rolled-back attempt, its grants returned, waits at its retry
    /// point until the flag clears — the last such waiter has performed —, registered among the
    /// storage's pending waiters. The frame's drop hook leaves the registration
    /// (`crate::AccessExit::leave_retry`).
    ///
    /// Keyed by the pending count's [`PendingKey`] since slice M6.0 (ADR-020 I.5, A.3): a
    /// storage's key, [`PendingKey::Storage`], is WS-A9.3's wait as before; a region footprint's,
    /// [`PendingKey::Footprint`], arrives with WS-A10.1's per-footprint count and is never waited
    /// for before it.
    Pending {
        /// The pending count waited for: a storage — its object a root while the frame waits —
        /// or a footprint of a region or of a part of a storage.
        key: PendingKey,
        /// The footprint that the refused establishment names: in a storage's count, whoever waits
        /// for another slot holds it back no more than anybody else.
        footprint: FootprintId,
    },
}

impl RetryWait {
    /// Visits the oop the wait holds, if any.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match self {
            RetryWait::Grants { storage, .. } => visitor(storage),
            RetryWait::Pending { key, .. } => key.trace(visitor),
            RetryWait::None | RetryWait::Lease { .. } => {}
        }
    }
}

/// The old contents of an undo entry (ADR-019 C.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Undone {
    /// The reference a pointer slot, a context's temporary or a `Granted` cell held (a root).
    Oop(Oop),
    /// The 64-bit unit of a byte or word object that a byte or word write changes.
    Word(u64),
    /// Nothing any more: a change of the object's class has removed the variable (§28.3). The entry
    /// stays in its place, since the marks of layers and of Level 0's segments are lengths of the
    /// log, and a rollback passes it over.
    Nothing,
}

/// One undo entry (ADR-019 C.2): `(target, unit, old)` — the location written, read just before
/// the store under the authority the store was checked under, and its old contents. A rollback
/// replays the log backwards with trusted stores, so the oldest value is restored last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UndoEntry {
    /// What was written: a slot or unit of an owner-only object, a temporary of an older
    /// `Context` (C.3), or a `Granted` cell of a storage the process borrows exclusively.
    pub location: Location,
    /// Its contents before the attempt's first write of it.
    pub old: Undone,
}

impl UndoEntry {
    /// Visits the oops the entry holds.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.location.trace(visitor);
        if let Undone::Oop(old) = &mut self.old {
            visitor(old);
        }
    }

    /// Takes the entry to where its slot is under the plan open on this thread ([`open_plan`]; §28.3,
    /// slice WS-LY3). Answers whether its slot has another number or is gone.
    fn translate(&mut self) -> bool {
        let Location::Slot { object, slot } = &mut self.location else {
            return false;
        };
        match open_plan::slot(*object, *slot) {
            open_plan::Now::Same => return false,
            open_plan::Now::At(now) => *slot = now,
            open_plan::Now::Gone => self.old = Undone::Nothing,
        }
        true
    }
}

/// The number of entries of the undo log's direct-mapped filter (ADR-019 C.2, open question 13).
pub const UNDO_FILTER_WAYS: usize = 64;

/// An empty slot of the undo log's exact index.
const UNDO_EMPTY: u32 = u32::MAX;

/// The smallest exact index of the undo log, in slots (a power of two).
const UNDO_INDEX_MIN: usize = 32;

/// How many entries the undo log's exact filter lists beside its ways — each logged for a unit
/// whose way another unit held — before the exact index takes over (slice WS-K74, as the read
/// set's `mt_authority::tm::SPILL`).
pub const UNDO_SPILL: usize = 8;

/// The unit of a location within its object: the slot (or 64-bit unit) of a slot, the cell of a
/// cell, a binding's `VALUE`. A storage object's cells are never written as slots, so the two
/// never meet; a binding is shared storage, never undo-logged (D.4).
const fn unit_of(location: Location) -> usize {
    location.unit()
}

/// The key of `(identity hash, unit)` in the undo log's filter and exact index: a multiplicative
/// mix with the unit inside the product, so consecutive slots of one object spread over the ways.
const fn undo_key(hash: u32, unit: usize) -> u64 {
    (((hash as u64) << 20) ^ (unit as u64)).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// The home slot of `key` in an undo index of `2^bits` slots: the `bits` bits below the filter
/// way's six, so that keys of one way spread over the index (the review of slice WS-K71).
#[inline(always)]
const fn undo_home(key: u64, bits: u32) -> usize {
    ((key << 6) >> (64 - bits)) as usize
}

/// In debug builds, a `NoAllocZone` while `FALLIBLE`: [`UndoLog::try_log`]'s changes after their
/// reservations allocate nothing (ADR-028 B.4; the review of slice WS-K71).
#[cfg(debug_assertions)]
fn reserved_zone<const FALLIBLE: bool>() -> Option<mt_core::no_alloc::NoAllocZone> {
    FALLIBLE.then(mt_core::no_alloc::NoAllocZone::enter)
}

/// The way of the filter that `(identity hash, unit)` maps to: the top six bits of its
/// [`undo_key`].
#[cfg(test)]
const fn filter_way(hash: u32, unit: usize) -> usize {
    (undo_key(hash, unit) >> 58) as usize
}

/// What answers a miss of the [`UndoLog`]'s filter (slice WS-K71).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UndoDedup {
    /// The spill (slice WS-K74): every entry since the floor is remembered by its way or among the
    /// `spilled` listed ones, so a miss of both proves the unit unlogged.
    Filter {
        /// How many entries the spill lists, at most [`UNDO_SPILL`].
        spilled: u8,
    },
    /// The exact index, which holds the entries from the floor up to `indexed` — the rest, an
    /// established member's appended ones, entered at the next miss.
    Indexed,
    /// The index, once built: entries were added past an exact filter ([`UndoLog::append`]), a
    /// collection cleared it, or a change of a class's layout gave entries other numbers
    /// ([`UndoLog::trace`]).
    Stale,
}

/// The undo log of owner-only storage (ADR-019 C.2; §3.4.1's second row, §17.2): eager, in place,
/// one entry per first write of a unit since the floor. The attempt's own allocations take no
/// entry (a discard takes them away), and neither does anything of the attempt's frames (C.3).
///
/// **Each unit once** (slice WS-K71, after WS-K70's finding F2): the filter, 64 direct-mapped ways
/// keyed by `(identity hash, unit)`, holds the locations it remembers — oops — and is cleared at
/// every collection rather than relocated ([`UndoLog::trace`]), as the interpreter's method cache
/// is. Alone it let two units of one way, written in turn, log an entry at every write: an outer
/// attempt's log, and its rollback, grew by every write. Since the slice, while the filter is exact
/// a miss proves the unit unlogged; a miss after a collection cleared the filter or after an
/// [`append`](Self::append), or an entry the full spill cannot take, builds an exact index of
/// entry numbers keyed by `(identity hash, unit)` over the entries since the floor, which a
/// collection leaves valid (identity hashes are fixed, ADR-001), and every later miss asks it.
///
/// **The spill** (slice WS-K74): up to [`UNDO_SPILL`] entries logged for a unit whose way another
/// unit held are listed by number with their ways, the way keeping its first unit, so the filter
/// stays exact — every entry since the floor remembered by its way or listed — and a small log
/// whose units collide by chance builds no index; a write of a listed unit scans the listed ways,
/// only when its way has a listed entry.
///
/// **The floor** (ADR-020 B.2, ADR-028 C.1): [`clear_filter`](Self::clear_filter), at a layer's
/// entry and exit, and [`truncate`](Self::truncate) and [`retain_from`](Self::retain_from) forget
/// the entries logged so far, so a layer's segment logs a unit again and its replay restores the
/// value the unit had at the layer's entry. Each of them, and [`clear`](Self::clear), empties the
/// spill, and a collection or an append leaves it for the stale index, so a listed number is
/// always an entry since the floor; the scan compares through `get`, so no number at or past the
/// end could answer.
#[derive(Clone, Debug)]
pub struct UndoLog {
    entries: Vec<UndoEntry>,
    filter: [Option<Location>; UNDO_FILTER_WAYS],
    /// While `dedup` is `Filter { spilled }`: the numbers of the `spilled` entries since the floor
    /// logged for a unit whose way another unit held, in logging order (slice WS-K74).
    spill: [u32; UNDO_SPILL],
    /// The way of each listed entry, by position.
    spill_ways: [u8; UNDO_SPILL],
    /// A bit per way a listed entry takes, while `spilled` is above 0: the first listing resets
    /// it.
    spill_mask: u64,
    /// Entry numbers by an [`undo_key`]'s [`undo_home`], [`UNDO_EMPTY`] where none, for the
    /// entries from the floor on while `dedup` is `Indexed`: at least twice those entries.
    index: Vec<u32>,
    /// The index's slots as a power of two, while it is in use.
    bits: u32,
    /// The first entry the filter and the index answer for.
    floor: usize,
    /// The end of the entries the index holds, while it is in use.
    indexed: usize,
    /// What answers a miss of the filter.
    dedup: UndoDedup,
}

impl Default for UndoLog {
    fn default() -> UndoLog {
        UndoLog::new()
    }
}

impl PartialEq for UndoLog {
    /// Two logs are equal when their entries and their filters are; the index is a cache.
    fn eq(&self, other: &UndoLog) -> bool {
        self.entries == other.entries && self.filter == other.filter
    }
}

impl Eq for UndoLog {}

impl UndoLog {
    /// An empty log.
    pub const fn new() -> UndoLog {
        UndoLog {
            entries: Vec::new(),
            filter: [None; UNDO_FILTER_WAYS],
            spill: [0; UNDO_SPILL],
            spill_ways: [0; UNDO_SPILL],
            spill_mask: 0,
            index: Vec::new(),
            bits: 0,
            floor: 0,
            indexed: 0,
            dedup: UndoDedup::Filter { spilled: 0 },
        }
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the log is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries in logging order (a rollback replays them backwards).
    pub fn entries(&self) -> &[UndoEntry] {
        &self.entries
    }

    /// The old contents that `left_out` takes become `nil`, as a collection clears a weak slot: a rollback would
    /// yield an object again that a transfer has left out (§4.17.4).
    pub(crate) fn forget_old(&mut self, nil: Oop, left_out: &mut dyn FnMut(Oop) -> bool) {
        for entry in &mut self.entries {
            if let Undone::Oop(old) = &mut entry.old
                && left_out(*old)
            {
                *old = nil;
            }
        }
    }

    /// Records that `location` is about to be written and held `old` (ADR-019 C.2), unless it was
    /// logged already since the floor: answers whether an entry was added. `hash` answers an
    /// object's identity hash — the location's object's here, and the objects of the entries since
    /// the floor when the exact index is built (slice WS-K71). The caller read `old` just before
    /// the store, under the authority the store was checked under.
    #[inline]
    pub fn log(&mut self, location: Location, old: Undone, hash: impl Fn(Oop) -> u32) -> bool {
        let key = undo_key(hash(location.object()), unit_of(location));
        let way = (key >> 58) as usize;
        let remembered = self.filter[way];
        if remembered == Some(location) {
            return false;
        }
        if let UndoDedup::Filter { spilled } = self.dedup {
            if remembered.is_none() {
                // The filter is exact and the way free: the unit is unlogged and takes the way.
                self.entries.push(UndoEntry { location, old });
                self.filter[way] = Some(location);
                return true;
            }
            let spilled = usize::from(spilled);
            if self.spill_mask & (1 << way) != 0 && self.spilled(location, way, spilled) {
                return false;
            }
            if spilled < UNDO_SPILL {
                // Remembered by neither its way nor the spill: unlogged, and listed (WS-K74).
                self.list(way, spilled);
                self.entries.push(UndoEntry { location, old });
                return true;
            }
        }
        match self.log_missed::<false>(location, old, key, &hash) {
            Ok(added) => added,
            Err(_) => unreachable!("a log that may allocate reserves nothing"),
        }
    }

    /// [`log`](Self::log) for broader Level 0's chain (ADR-028 B.4, F.1; slice WS-L2.4, and the
    /// review of slice WS-K71): the entry, and the exact index this log builds or grows if it
    /// does, are reserved with `try_reserve` before anything is recorded, so that a reservation
    /// that fails records nothing and answers the error — the store then a barrier of the chain,
    /// never an allocator failure inside the access and never a store without its entry. The
    /// index's room is taken only when this log needs it — a way displaced, an index stale,
    /// lagging or full —, so a segment's log without a collision reserves no index.
    #[inline]
    pub fn try_log(
        &mut self,
        location: Location,
        old: Undone,
        hash: impl Fn(Oop) -> u32,
    ) -> Result<bool, std::collections::TryReserveError> {
        let key = undo_key(hash(location.object()), unit_of(location));
        let way = (key >> 58) as usize;
        let remembered = self.filter[way];
        if remembered == Some(location) {
            return Ok(false);
        }
        if let UndoDedup::Filter { spilled } = self.dedup {
            if remembered.is_none() {
                self.entries.try_reserve(1)?;
                self.entries.push(UndoEntry { location, old });
                self.filter[way] = Some(location);
                return Ok(true);
            }
            let spilled = usize::from(spilled);
            if self.spill_mask & (1 << way) != 0 && self.spilled(location, way, spilled) {
                return Ok(false);
            }
            if spilled < UNDO_SPILL {
                self.entries.try_reserve(1)?;
                self.list(way, spilled);
                self.entries.push(UndoEntry { location, old });
                return Ok(true);
            }
        }
        self.log_missed::<true>(location, old, key, &hash)
    }

    /// Whether the first `spilled` entries of the spill list a unit `location` of way `way`: each
    /// listed entry of that way compared, through `get`, so that no number at or past the end
    /// answers (slice WS-K74).
    #[inline(always)]
    fn spilled(&self, location: Location, way: usize, spilled: usize) -> bool {
        self.spill_ways[..spilled]
            .iter()
            .zip(&self.spill)
            .any(|(&w, &k)| {
                usize::from(w) == way
                    && self
                        .entries
                        .get(k as usize)
                        .is_some_and(|entry| entry.location == location)
            })
    }

    /// Lists the entry about to be pushed, of way `way`, at position `spilled` of the spill.
    #[inline(always)]
    fn list(&mut self, way: usize, spilled: usize) {
        let bit = 1u64 << way;
        self.spill[spilled] = self.entries.len() as u32;
        self.spill_ways[spilled] = way as u8;
        self.spill_mask = if spilled == 0 {
            bit
        } else {
            self.spill_mask | bit
        };
        self.dedup = UndoDedup::Filter {
            spilled: spilled as u8 + 1,
        };
    }

    /// [`log`](Self::log)'s and [`try_log`](Self::try_log)'s miss outside the common path: the
    /// index asked when it holds the entries — built first when it is stale, the appended
    /// entries entered first when it lags, either sized for one entry more, so that the entry
    /// this log may add does not build it again at a power of two —, a new entry entered at the
    /// free slot that probe ended on while the index has room (slice WS-K74); or the unit unlogged
    /// and logged, displacing the way's location with the spill full, which builds the index, as
    /// a full index is rebuilt. `FALLIBLE` (`try_log`)
    /// reserves every growth with `try_reserve` before the change it serves, so that an error
    /// leaves nothing recorded; debug builds hold the entry's push and every build to that with a
    /// `NoAllocZone` and the build to its room with a check first (the review of slice WS-K71).
    #[inline(never)]
    fn log_missed<const FALLIBLE: bool>(
        &mut self,
        location: Location,
        old: Undone,
        key: u64,
        hash: &dyn Fn(Oop) -> u32,
    ) -> Result<bool, std::collections::TryReserveError> {
        let way = (key >> 58) as usize;
        let since = self.entries.len() - self.floor;
        match self.dedup {
            UndoDedup::Stale => {
                self.index_room::<FALLIBLE>(since + 1)?;
                self.build::<FALLIBLE>(hash, since + 1);
            }
            UndoDedup::Indexed if self.indexed < self.entries.len() => {
                self.index_room::<FALLIBLE>(since + 1)?;
                self.catch_up::<FALLIBLE>(hash, since + 1);
            }
            _ => {}
        }
        let mut free = None;
        if self.dedup == UndoDedup::Indexed {
            match self.find(location, key) {
                Ok(()) => {
                    self.filter[way] = Some(location);
                    return Ok(false);
                }
                Err(slot) => free = Some(slot),
            }
        }
        let displaces = self.filter[way].is_some();
        let exact = matches!(self.dedup, UndoDedup::Filter { .. });
        let n = self.entries.len();
        if FALLIBLE {
            self.entries.try_reserve(1)?;
            if !exact || displaces {
                self.index_room::<true>(since + 1)?;
            }
        }
        {
            #[cfg(debug_assertions)]
            let _zone = reserved_zone::<FALLIBLE>();
            self.entries.push(UndoEntry { location, old });
        }
        self.filter[way] = Some(location);
        match free {
            _ if exact && !displaces => {}
            Some(slot) if 2 * (n + 1 - self.floor) <= self.index.len() => {
                // Room left: one probe found the unit unlogged and its slot (slice WS-K74).
                self.index[slot] = n as u32;
                self.indexed = n + 1;
            }
            _ => self.build::<FALLIBLE>(hash, since + 1),
        }
        Ok(true)
    }

    /// Capacity for an exact index of `count` entries ([`undo_index_slots`]), reserved with
    /// `try_reserve_exact` when `FALLIBLE`; otherwise the build's growth allocates it.
    fn index_room<const FALLIBLE: bool>(
        &mut self,
        count: usize,
    ) -> Result<(), std::collections::TryReserveError> {
        if FALLIBLE {
            let size = undo_index_slots(count);
            if self.index.capacity() < size {
                self.index.try_reserve_exact(size - self.index.len())?;
            }
        }
        Ok(())
    }

    /// Empties the log and its filter, keeping the capacity (a commit, a rollback;
    /// allocation-free).
    pub fn clear(&mut self) {
        self.entries.clear();
        self.clear_filter();
    }

    /// Appends `entries` — an established family member's undo log (ADR-020 D.4; slice WS-F4.1)
    /// — after this log's, without consulting the filter: replayed backwards, a rollback of the
    /// parent undoes the member's writes before the parent's earlier ones. The index takes them
    /// at the next miss (slice WS-K71) — built then over an exact filter's entries, or entering
    /// only the appended ones —: a later write of a unit any entry since the floor logged finds
    /// it, whose old contents the backward replay restores last. May allocate to grow the log (an
    /// establishment is no rollback).
    pub fn append(&mut self, entries: &[UndoEntry]) {
        self.entries.extend_from_slice(entries);
        if !entries.is_empty() && matches!(self.dedup, UndoDedup::Filter { .. }) {
            // Neither the filter nor the spill remembers them: the index answers, once built.
            self.dedup = UndoDedup::Stale;
        }
    }

    /// Forgets every unit logged so far, keeping the entries (ADR-020 B.2): at every
    /// `atomicNested:` layer's entry, so a unit an enclosing layer — or the attempt below every
    /// layer — logged is logged again in the layer's segment, whose replay then restores the
    /// value the unit had at the layer's entry; and at every layer's exit. The floor moves to the
    /// end; the filter and the spill are emptied. Allocation-free.
    pub fn clear_filter(&mut self) {
        self.filter = [None; UNDO_FILTER_WAYS];
        self.floor = self.entries.len();
        self.dedup = UndoDedup::Filter { spilled: 0 };
    }

    /// A layer's discard (ADR-020 B.2): drops the entries from `len` on — the layer's segment,
    /// which its caller replayed backwards first — and forgets the rest, as
    /// [`clear_filter`](Self::clear_filter) does: a unit only a dropped entry logged, remembered,
    /// would let the enclosing layer's next write of that unit go unlogged. Allocation-free; a
    /// `len` at or past the end drops no entry.
    pub fn truncate(&mut self, len: usize) {
        self.entries.truncate(len);
        self.clear_filter();
    }

    /// A layer's merge (ADR-020 B.2 as slice WS-K54 amends it): among the entries from `len` on —
    /// the merged layer's segment —, keeps those `keep` answers true for, in their order, and
    /// drops the others; and forgets every unit logged so far, as [`truncate`](Self::truncate)
    /// does: one only a dropped entry logged may be remembered. Allocation-free; a `len` at or
    /// past the end drops no entry.
    pub fn retain_from(&mut self, len: usize, mut keep: impl FnMut(&UndoEntry) -> bool) {
        let from = len.min(self.entries.len());
        let mut kept = from;
        for read in from..self.entries.len() {
            let entry = self.entries[read];
            if keep(&entry) {
                self.entries[kept] = entry;
                kept += 1;
            }
        }
        self.entries.truncate(kept);
        self.clear_filter();
    }

    /// Visits every oop the entries hold, and clears the filter, whose oops a collection does
    /// not relocate (ADR-019 C.2). An exact index stays valid — it keys on identity hashes and
    /// names entries by number —; an exact filter's entries since the floor, those its ways
    /// remembered and those the spill listed, are rebuilt into an index at the next miss.
    ///
    /// The one visit of a change of a class's layout (§28.3; [`open_plan`]) gives the entries the
    /// numbers that their slots have after it, which makes an index stale as well.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        let mut translated = false;
        if open_plan::is_open() {
            for entry in &mut self.entries {
                translated |= entry.translate();
            }
        }
        for entry in &mut self.entries {
            entry.trace(visitor);
        }
        self.filter = [None; UNDO_FILTER_WAYS];
        let lost = match self.dedup {
            UndoDedup::Filter { .. } => self.entries.len() > self.floor,
            // The index is keyed by the unit too.
            UndoDedup::Indexed => translated,
            UndoDedup::Stale => false,
        };
        if lost {
            self.dedup = UndoDedup::Stale;
        }
    }

    /// Builds the index, sized for `count` entries — those from the floor on, or one more —, over
    /// the entries from the floor on, each keyed by its object's identity hash, which `hash`
    /// answers, and its unit. Allocates only to grow the index: `FALLIBLE`
    /// ([`try_log`](Self::try_log)) never, in the room it reserved — checked, and then held to
    /// it by a `NoAllocZone`, in debug builds.
    fn build<const FALLIBLE: bool>(&mut self, hash: &dyn Fn(Oop) -> u32, count: usize) {
        debug_assert!(count >= self.entries.len() - self.floor);
        let size = undo_index_slots(count);
        debug_assert!(
            !FALLIBLE || self.index.capacity() >= size,
            "try_log reserved the index's room"
        );
        #[cfg(debug_assertions)]
        let _zone = reserved_zone::<FALLIBLE>();
        self.index.clear();
        self.index.resize(size, UNDO_EMPTY);
        self.bits = size.trailing_zeros();
        self.indexed = self.floor;
        self.dedup = UndoDedup::Indexed;
        self.catch_up::<FALLIBLE>(hash, count);
    }

    /// Enters the entries from `indexed` on into the index, or builds it afresh, sized for
    /// `count` entries, when that many would fill it past half.
    fn catch_up<const FALLIBLE: bool>(&mut self, hash: &dyn Fn(Oop) -> u32, count: usize) {
        if 2 * count > self.index.len() {
            return self.build::<FALLIBLE>(hash, count);
        }
        for k in self.indexed..self.entries.len() {
            let location = self.entries[k].location;
            self.insert(undo_key(hash(location.object()), unit_of(location)), k);
        }
        self.indexed = self.entries.len();
    }

    /// Enters entry `k`, keyed `key`, into the index's first free slot from its home.
    fn insert(&mut self, key: u64, k: usize) {
        let mask = self.index.len() - 1;
        let mut slot = undo_home(key, self.bits);
        while self.index[slot] != UNDO_EMPTY {
            slot = (slot + 1) & mask;
        }
        self.index[slot] = k as u32;
    }

    /// Whether the index holds an entry of `location`, keyed `key`, or else the free slot its
    /// probe ended on, where a new entry of that key is entered (slice WS-K74).
    fn find(&self, location: Location, key: u64) -> Result<(), usize> {
        let mask = self.index.len() - 1;
        let mut slot = undo_home(key, self.bits);
        loop {
            match self.index[slot] {
                UNDO_EMPTY => return Err(slot),
                k if self.entries[k as usize].location == location => return Ok(()),
                _ => slot = (slot + 1) & mask,
            }
        }
    }
}

/// The slots of an undo log's exact index for `count` entries: a power of two at least twice them
/// and at least [`UNDO_INDEX_MIN`].
fn undo_index_slots(count: usize) -> usize {
    (2 * count).next_power_of_two().max(UNDO_INDEX_MIN)
}

/// The per-process state copied at an attempt's entry (ADR-019 C.4, B.4; §17.1, §17.3;
/// F-34.3-014): vectors only their process writes, so a retry and an abort restore them wholesale
/// after dropping frames and overwrite nobody's change; a commit keeps the current values. With
/// the boundary frame, the read version and the log marks it is §17.1's checkpoint — ADR-003's
/// "never a stack copy". The cancellation request word is not snapshot data (§16.7.2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EntryCheckpoint {
    /// The value-stack height at entry, below the boundary frame's receiver and argument.
    pub operand_height: usize,
    /// `Process.dyn_bindings` (§6.3).
    pub dyn_bindings: Vec<(Oop, Oop)>,
    /// `Process.proc_local` (§6.4).
    pub proc_local: Vec<(Oop, Oop)>,
    /// `Process.authority.alloc_stack`: the selected allocation domains (§4.12.2).
    pub alloc_stack: Vec<Selection>,
    /// `Process.alloc_authorities`, parallel to [`alloc_stack`](Self::alloc_stack).
    pub alloc_authorities: Vec<Oop>,
    /// `Process.authority.awaits`: the waiting-access selection (§4.14.5, §17.3).
    pub awaits: Option<std::sync::Arc<[mt_core::Pid]>>,
    /// `Process.reserved_exhaustion` (ADR-018 C.6).
    pub reserved_exhaustion: Oop,
    /// `Process.cancel.mask_depth` (§8.4).
    pub mask_depth: u32,
    /// The length of `Process.handlers`.
    pub handlers: usize,
}

impl EntryCheckpoint {
    /// The checkpoint of `process` at an attempt's entry (ADR-019 B.4 step 2, C.4): copies of its
    /// dynamic bindings, process-local state, allocation selections and their authorities, its
    /// reserved exhaustion, mask depth and handler count; `operand_height` the value-stack height
    /// below the boundary frame's receiver. The name of the process is no part of it: a label, which
    /// an abort leaves (§4.9). Allocates the copies (an entry is no settlement).
    pub fn capture(process: &crate::Process, operand_height: usize) -> EntryCheckpoint {
        EntryCheckpoint {
            operand_height,
            dyn_bindings: process.dyn_bindings.clone(),
            proc_local: process.proc_local.clone(),
            alloc_stack: process.authority.alloc_stack.clone(),
            alloc_authorities: process.alloc_authorities.clone(),
            awaits: process.authority.awaits.clone(),
            reserved_exhaustion: process.reserved_exhaustion,
            mask_depth: process.cancel.mask_depth,
            handlers: process.handlers.len(),
        }
    }

    /// Restores `process` to this checkpoint wholesale (ADR-019 C.4; a retry, an abort, a fatal
    /// end), after its frames above the boundary are gone: the vectors are swapped in — the
    /// checkpoint keeps the tentative ones, which go with the record — and the counts assigned,
    /// so the restore allocates nothing (B.7). These are per-process vectors that only their
    /// process writes, so the restore overwrites nobody's change. The cancellation request word is not
    /// snapshot data (§16.7.2) and is left alone, and so is the name of the process (§4.9).
    pub fn restore_into(&mut self, process: &mut crate::Process) {
        std::mem::swap(&mut process.dyn_bindings, &mut self.dyn_bindings);
        std::mem::swap(&mut process.proc_local, &mut self.proc_local);
        std::mem::swap(&mut process.authority.alloc_stack, &mut self.alloc_stack);
        std::mem::swap(&mut process.alloc_authorities, &mut self.alloc_authorities);
        std::mem::swap(&mut process.authority.awaits, &mut self.awaits);
        process.reserved_exhaustion = self.reserved_exhaustion;
        process.cancel.mask_depth = self.mask_depth;
        process.handlers.truncate(self.handlers);
    }

    /// Visits every oop the copies hold (ADR-019 M).
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for (k, v) in self
            .dyn_bindings
            .iter_mut()
            .chain(self.proc_local.iter_mut())
        {
            visitor(k);
            visitor(v);
        }
        self.alloc_authorities.iter_mut().for_each(&mut *visitor);
        if !self.reserved_exhaustion.is_null() {
            visitor(&mut self.reserved_exhaustion);
        }
    }
}

/// The address ranges of an attempt's chunks (ADR-019 C.2, J.7): an `InAttempt` access tells the
/// attempt's own allocations — written in place and read plainly, wherever they live, a shared
/// region included — from older storage by a range check. Addresses are the heap's virtual
/// addresses (`Oop::raw`), which a collection moves, and an attempt's allocations open chunks on
/// whichever worker runs it: the ranges carry the [`AttemptStamp`] they were read under, and
/// [`Attempt::owns`] reads them again (`Heap::attempt_chunk_ranges`) when a range check misses
/// under another stamp — after a collection, a new chunk or a migration. No oop, so nothing to
/// trace.
///
/// **The check** (slice WS-J3a; ADR-036 D.3): the heap answers a label's ranges in address order
/// and disjoint (its chunk list is sorted, ADR-020 A.5; checked in debug builds, never sorted
/// here; touching ranges joined, slice WS-J3b1), so [`contains`](Self::contains) tries the range
/// of the last hit — two compares, what J3b's compiled `InAttempt` mode inlines —, and otherwise
/// halves the ranges: an exact
/// answer in O(log n) at worst, O(1) while the hits stay in one range. The heap keeps an
/// attempt's chunks few (its TLAB survives a detach, `Heap::end_attempt`), so n is small.
/// Equality ignores the hint.
#[derive(Clone, Debug, Default)]
pub struct ChunkRanges {
    ranges: Vec<(u64, u64)>,
    stamp: Option<AttemptStamp>,
    /// The index of the range of the last hit: only a place to look first, never trusted — a
    /// hint out of bounds or on another range after a refresh costs one failed check.
    hint: u32,
}

impl PartialEq for ChunkRanges {
    fn eq(&self, other: &ChunkRanges) -> bool {
        self.ranges == other.ranges && self.stamp == other.stamp
    }
}

impl Eq for ChunkRanges {}

impl ChunkRanges {
    /// No range.
    pub const fn new() -> ChunkRanges {
        ChunkRanges {
            ranges: Vec::new(),
            stamp: None,
            hint: 0,
        }
    }

    /// Whether the ranges were read under the stamp `heap`'s worker answers now.
    pub fn is_current(&self, heap: &Heap) -> bool {
        self.stamp == Some(heap.attempt_stamp())
    }

    /// Reads the ranges of `attempt`'s chunks again from the heap's chunk table, under the
    /// current stamp, touching ranges — chunks back to back, as a label's growing chunks often
    /// lie — joined into one (slice WS-J3b1): the same addresses, fewer ranges, and a hint's range
    /// that holds them all, which compiled `InAttempt` code tests inline (its window,
    /// [`hint_range`](Self::hint_range)).
    pub fn refresh(&mut self, heap: &Heap, attempt: AttemptId) {
        self.ranges.clear();
        heap.attempt_chunk_ranges(attempt, &mut self.ranges);
        debug_assert!(
            self.ranges.windows(2).all(|w| w[0].1 <= w[1].0),
            "the heap answers a label's ranges in address order, disjoint (ADR-020 A.5)"
        );
        self.ranges.dedup_by(|next, joined| {
            let touching = joined.1 == next.0;
            if touching {
                joined.1 = next.1;
            }
            touching
        });
        self.stamp = Some(heap.attempt_stamp());
    }

    /// Number of ranges.
    pub fn len(&self) -> usize {
        self.ranges.len()
    }

    /// The range at the hint, `[start, end)`: the last hit's, or after a [`refresh`](Self::refresh)
    /// — which rebuilds the ranges, chunks back to back joined into one, and leaves the hint where
    /// it was — whichever of the label's ranges now sits there; `None` without a range or with the
    /// hint past the last one, until the next hit sets it. Only a place to look, as the hint is:
    /// the JIT's `InAttempt` code tests a store's object against it inline while the ranges are
    /// current (its window; ADR-036 D.3, slice WS-J3b1), any of the label's ranges a sound window,
    /// a miss asking [`Attempt::owns_innermost`]'s question out of line, whose hit sets the hint.
    pub fn hint_range(&self) -> Option<(u64, u64)> {
        self.ranges.get(self.hint as usize).copied()
    }

    /// Whether there is none (the attempt allocated nothing).
    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    /// Whether `oop` lies in one of the ranges: an object the attempt allocated. The range of the
    /// last hit first, then a binary search over the ranges, which remembers a hit's range.
    #[inline]
    pub fn contains(&mut self, oop: Oop) -> bool {
        if !oop.is_reference() {
            return false;
        }
        let addr = oop.raw();
        if let Some(&(start, end)) = self.ranges.get(self.hint as usize)
            && start <= addr
            && addr < end
        {
            return true;
        }
        self.search(addr)
    }

    /// [`contains`](Self::contains) past the hint: the last range starting at or below `addr`,
    /// found by halving, holds it or no range does. Out of line, so that the hint's check stays
    /// small where `owns` inlines it.
    #[inline(never)]
    fn search(&mut self, addr: u64) -> bool {
        let k = self.ranges.partition_point(|&(start, _)| start <= addr);
        if k > 0 && addr < self.ranges[k - 1].1 {
            self.hint = u32::try_from(k - 1).unwrap_or(0);
            true
        } else {
            false
        }
    }

    /// Forgets every range (a commit, a rollback).
    pub fn clear(&mut self) {
        self.ranges.clear();
        self.stamp = None;
        self.hint = 0;
    }

    /// Makes the ranges stale, so the next test reads them again whatever the stamp says: a
    /// family member's establishment relabelled chunks into the record's label on a worker whose
    /// stamp the record's process never reads (ADR-020 C.6, A.5, as amended by slice WS-A11.2: a
    /// member establishes itself on its own worker). Allocation-free.
    pub fn invalidate(&mut self) {
        self.stamp = None;
    }
}

/// What an attempt's allocations charged to allocation-lease quotas (ADR-019 C.6): words per
/// lease, credited back without allocating at a retry and an abort, so internal retries never
/// wear a lease down (§16.1, §16.5).
///
/// **Layers** (ADR-020 B.2; slice WS-T3.1): a charge coalesces with an earlier one of its lease
/// only above the **floor**, the innermost open `atomicNested:` layer's mark (`LayerMarks.quota`,
/// which [`Attempt::push_layer`] and [`Attempt::pop_layer`] keep it at; 0 without a layer). A
/// layer's charges therefore stay entries of their own, which a length mark can split: its discard
/// credits back exactly them ([`charges_above`](Self::charges_above),
/// [`truncate`](Self::truncate)), and a merge leaves them to the enclosing layer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuotaCharges {
    charges: Vec<(LeaseIdx, u64)>,
    /// The innermost open layer's mark: charges coalesce at or above it only.
    floor: usize,
}

impl QuotaCharges {
    /// No charge.
    pub const fn new() -> QuotaCharges {
        QuotaCharges {
            charges: Vec::new(),
            floor: 0,
        }
    }

    /// Number of leases charged.
    pub fn len(&self) -> usize {
        self.charges.len()
    }

    /// Whether nothing was charged.
    pub fn is_empty(&self) -> bool {
        self.charges.is_empty()
    }

    /// The words charged to `lease`.
    pub fn charged(&self, lease: LeaseIdx) -> u64 {
        self.charges
            .iter()
            .filter(|(l, _)| *l == lease)
            .map(|(_, words)| words)
            .sum()
    }

    /// Records that an allocation of the attempt charged `words` to the quota `lease` carries
    /// (ADR-019 C.6): added to the lease's entry, a new entry for a lease charged first — since
    /// WS-T3.1 the lease's entry at or above the floor, the innermost open layer's mark (ADR-020
    /// B.2), so a charge never joins an entry an enclosing layer or the attempt made.
    pub fn charge(&mut self, lease: LeaseIdx, words: u64) {
        let floor = self.floor.min(self.charges.len());
        match self.charges[floor..].iter_mut().find(|(l, _)| *l == lease) {
            Some((_, charged)) => *charged += words,
            None => self.charges.push((lease, words)),
        }
    }

    /// Takes `words` of the innermost layer's charge to `lease` back: the primitive whose
    /// allocation charged them has refused and answers no object, and the ledger has them again
    /// (ADR-018 C.6), so a later discard must not credit them a second time. Allocation-free.
    pub fn take_back(&mut self, lease: LeaseIdx, words: u64) {
        let floor = self.floor.min(self.charges.len());
        if let Some((_, charged)) = self.charges[floor..].iter_mut().find(|(l, _)| *l == lease) {
            *charged = charged.saturating_sub(words);
        }
    }

    /// Every `(lease, words)` charged, for the credit-back of a discard (allocation-free).
    pub fn charges(&self) -> impl Iterator<Item = (LeaseIdx, u64)> + '_ {
        self.charges.iter().copied()
    }

    /// The `(lease, words)` charged from entry `mark` on — an `atomicNested:` layer's charges,
    /// for the credit-back of its discard (ADR-020 B.2; allocation-free).
    pub fn charges_above(&self, mark: usize) -> impl Iterator<Item = (LeaseIdx, u64)> + '_ {
        self.charges[mark.min(self.charges.len())..].iter().copied()
    }

    /// Forgets the charges from entry `mark` on, once a layer's discard has credited them back
    /// (ADR-020 B.2; allocation-free).
    pub fn truncate(&mut self, mark: usize) {
        self.charges.truncate(mark);
    }

    /// Sets the floor at or above which a charge coalesces: the innermost open layer's mark, 0
    /// without a layer (ADR-020 B.2).
    pub fn set_floor(&mut self, floor: usize) {
        self.floor = floor;
    }

    /// Forgets every charge (a commit keeps them, a credit-back has returned them).
    pub fn clear(&mut self) {
        self.charges.clear();
        self.floor = 0;
    }
}

/// A nested layer's marks in the logs (ADR-019 B.3, B.11; ADR-020 A.2, B.2): where an
/// `atomicNested:` layer's undo segment, redo layer, read-set portion, `afterCommit:`
/// registrations, transaction-local grants and quota charges begin — the lengths of the record's
/// logs at the layer's entry ([`Attempt::entry_marks`]). A discard replays and truncates above
/// them (the reads stay: a discarded layer's reads are its failure witness), a merge folds above
/// them. Zero for an outer attempt; slice M6.0 extended the type, WS-T3.1 sets it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayerMarks {
    /// The undo log's length at the layer's start.
    pub undo: u32,
    /// The redo buffer's length at the layer's start (`RedoBuffer::mark`).
    pub redo: u32,
    /// The read set's length at the layer's start.
    pub reads: u32,
    /// The number of `afterCommit:` blocks registered before the layer (ADR-020 L.2).
    pub after_commit: u32,
    /// The number of transaction-local grants held before the layer (`local_grants`).
    pub grants: u32,
    /// The number of quota-charge entries before the layer: charges coalesce only above the
    /// innermost layer's mark, so a discard refunds exactly the layer's (ADR-020 B.2).
    pub quota: u32,
    /// The number of temporary footprints established before the layer
    /// ([`Attempt::temporaries`]; ADR-020 H.5, F-34.3-135; slice WS-A10.2): a discard
    /// invalidates the layer's.
    pub temporaries: u32,
}

/// One `atomicNested:` layer in progress (ADR-020 A.2, B.2; §20.14): a nested segment of the
/// invoking process's own attempt record — its marks in the record's logs, the fresh label its
/// chunks carry (`Process.epoch` inside it), that label's ranges for the innermost-label test, its
/// `NestedBoundary` frame, the per-process state at its entry, its own reservation, which only
/// its boundary spends, and the unspent reservation of a layer it enclosed, reused by its next
/// nested entry (F.5). Layers stack innermost last in [`Attempt::layers`]; a rollback that drops
/// open layers without running their exits drops them with the record — their reservations and
/// spares lie in chunks that the same rollback discards: a layer's reservation is allocated in
/// the chunks of the label enclosing it, and a spare lies in the chunks of the layer that keeps it
/// (since WS-X2.1; T3.1 allocated them outside any attempt). Declared by slice M6.0;
/// WS-T3.1 pushes them ([`Attempt::push_layer`], `atomicNestedRun`'s entry) and pops them
/// ([`Attempt::pop_layer`], the `NestedBoundary` frame's merge and discard).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    /// Where the layer begins in the record's logs.
    pub marks: LayerMarks,
    /// The layer's label (a fresh `AttemptId`), its chunks' and `Process.epoch` inside it.
    pub label: AttemptId,
    /// Its label's chunk ranges (`Heap::attempt_chunk_ranges`), read again under a new stamp.
    pub chunks: ChunkRanges,
    /// Its `NativeKind::NestedBoundary` frame.
    pub boundary: FrameRef,
    /// The per-process state at its entry (ADR-019 C.4), which its discard restores and its
    /// merge drops (§20.14 merges execution-state changes).
    pub checkpoint: EntryCheckpoint,
    /// Its own receiving-domain `TransactionFailure`, spent only by its boundary (F.5), or
    /// `Oop::NULL`.
    pub reserved: Oop,
    /// An unspent reservation of a layer it enclosed, reused by its next nested entry, or
    /// `Oop::NULL` (F.5).
    pub spare: Oop,
}

impl Layer {
    /// Visits the oops the layer holds (ADR-020 M): its checkpoint's copies, its reservation and
    /// its spare.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.checkpoint.trace(visitor);
        for oop in [&mut self.reserved, &mut self.spare] {
            if !oop.is_null() {
                visitor(oop);
            }
        }
    }
}

/// The labels of an attempt record borrowed apart from its logs (ADR-020 C.6; slice WS-F4.1):
/// the fold of a family into its parent's record writes D in place where the record owns the
/// object — undo-logged unless the innermost label owns it — while a `tm::Tx` borrows the
/// record's read set and redo buffer, so the two ownership predicates of [`Attempt::owns`] and
/// [`Attempt::owns_innermost`] are asked here over the record's own label and its layers'.
#[derive(Debug)]
pub struct Labels<'a> {
    id: AttemptId,
    chunks: &'a mut ChunkRanges,
    layers: &'a mut [Layer],
}

impl<'a> Labels<'a> {
    /// The labels of the record whose id is `id`, own chunk ranges `chunks` and open layers
    /// `layers` (the record's fields, destructured).
    pub fn new(id: AttemptId, chunks: &'a mut ChunkRanges, layers: &'a mut [Layer]) -> Labels<'a> {
        Labels { id, chunks, layers }
    }

    /// [`Attempt::owns`] over these labels.
    pub fn owns(&mut self, heap: &Heap, oop: Oop) -> bool {
        if !oop.is_reference() {
            return false;
        }
        if !self.chunks.is_current(heap) {
            self.chunks.refresh(heap, self.id);
        }
        self.chunks.contains(oop)
            || self.layers.iter_mut().any(|layer| {
                if !layer.chunks.is_current(heap) {
                    layer.chunks.refresh(heap, layer.label);
                }
                layer.chunks.contains(oop)
            })
    }

    /// [`Attempt::owns_innermost`] over these labels.
    pub fn owns_innermost(&mut self, heap: &Heap, oop: Oop) -> bool {
        if !oop.is_reference() {
            return false;
        }
        let (chunks, label) = match self.layers.last_mut() {
            Some(layer) => (&mut layer.chunks, layer.label),
            None => (&mut *self.chunks, self.id),
        };
        if !chunks.is_current(heap) {
            chunks.refresh(heap, label);
        }
        chunks.contains(oop)
    }
}

/// How a family member runs (ADR-020 C.3; §16.7.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MemberMode {
    /// Every logical predecessor was established when it started: it reads the family's delta.
    Head,
    /// It started ahead of its predecessors' establishment (M6b, WS-F4.2): it reads no delta, under
    /// the implicit summary "success, empty delta", and records its witness's datums.
    Candidate,
}

/// The link of a family member's record to its family (ADR-020 A.2, B.3): the family, the
/// member's position in the operation's logical order and the mode it runs in. Declared by slice
/// M6.0; members exist since WS-F4.1.
#[derive(Clone)]
pub struct MemberLink {
    /// The family (shared by the operation's members and held by the parent's
    /// `Attempt::operation`, which traces it — the link never does).
    pub family: Arc<TxFamily>,
    /// The member's position.
    pub position: u32,
    /// Head or candidate.
    pub mode: MemberMode,
}

impl std::fmt::Debug for MemberLink {
    /// The family by its operation, not its contents: the family holds this very record once it
    /// is handed in.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MemberLink")
            .field("scope", &self.family.scope)
            .field("position", &self.position)
            .field("mode", &self.mode)
            .finish()
    }
}

impl PartialEq for MemberLink {
    /// Two links are equal when they name the same position of the same family.
    fn eq(&self, other: &MemberLink) -> bool {
        Arc::ptr_eq(&self.family, &other.family)
            && self.position == other.position
            && self.mode == other.mode
    }
}

impl Eq for MemberLink {}

/// Counts per log and per storage class of an attempt (ADR-019 C.10, N): available in every
/// build, never contents, locations or versions. C.10's harness checks that an owner-only slot
/// written twice is logged once, that a `Granted` cell takes an undo entry, that the attempt's own
/// object takes none, and that only shared reads and writes take read-set and redo entries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Census {
    /// Undo entries of slots and units: owner-only objects and older contexts.
    pub undo_slots: usize,
    /// Undo entries of `Granted` cells (an exclusive ordinary borrow of a `SharedStorage`).
    pub undo_cells: usize,
    /// Read-set entries per kind.
    pub reads: ReadCounts,
    /// Redo entries per kind.
    pub redo: RedoCounts,
    /// The `afterCommit:` blocks registered.
    pub after_commit: usize,
    /// The transaction-local grants held (M6).
    pub local_grants: usize,
    /// The attempts that came before this one.
    pub retries: u32,
}

/// What an [`Attempt`] record is the attempt of (ADR-022 C.2; ADR-019 B as amended; slice
/// M8.0): a transaction's — every record of M5 to M7 — or a speculative attempt's of restricted
/// Level 0, whose record a slot's shell carries so that the heap's label functions
/// (`begin_level0_attempt`, `end_attempt`, `commit_attempt`, `discard_attempt`) and the chunk
/// ranges serve it unchanged, every log of the record left empty (§22.1: an attempt belongs to
/// one process and to no transaction). Every constructor makes a `Transaction` record; the
/// interpreter's issue of a speculative attempt makes the `Level0` one (slice WS-L1.1).
///
/// Since slice M9.0 (ADR-028 B.2, A.6) a third kind is declared, [`AttemptKind::Level0Chain`]:
/// the record of a process's chain of segments under broader Level 0 (`--level0=broad`), held in
/// `Process.attempt` while the chain is open with `Process.txn` `None` — the process is in no
/// transaction (§22.1) —, each segment one [`Layer`] of it. No record of that kind exists before
/// slice WS-L2.1 opens the first chain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AttemptKind {
    /// A transaction's attempt (ADR-019 B).
    #[default]
    Transaction,
    /// A speculative attempt of restricted Level 0 (ADR-022 C).
    Level0,
    /// The chain of a continuation's segments under broader Level 0 (ADR-028 B.2; declared by
    /// slice M9.0, opened since slice WS-L2.1 at the first issue of a process with no open chain,
    /// and kept as the process's spare once closed): its undo log holds the segments' owned stores,
    /// its read set and redo buffer their shared reads and buffered writes, and its layers are
    /// the segments, one per live speculative attempt, in issue order.
    Level0Chain,
}

/// What broader Level 0's chain record keeps beside its logs and layers (ADR-028 B.2, B.4, B.7,
/// R.1; slice WS-L2.1, which declares B.2's `first_write` here): the read set's length at the
/// chain's first buffered shared write, the owner's step counts the bound of B.7 measures from,
/// the layers released so far, the log lengths the session's counters have counted and the
/// access's barrier flag and store count. Zero, and `first_write` `None`, in every record but an
/// [`AttemptKind::Level0Chain`] one. No oop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChainMarks {
    /// The read set's length at the chain's first `Tx::write` (B.2's `first_write`; D.3 step 2):
    /// the release validates a segment's reads from it on; `None` before the first buffered
    /// shared write. The read set's filter is cleared when it is set (C.2).
    pub first_write: Option<u32>,
    /// The owner's step count (`Process.steps`) when the chain opened (B.7: any chain is resolved
    /// once it has been open for four times `LEVEL0_CHAIN_STEPS`).
    pub opened: u64,
    /// The owner's step count at the start of the quantum in which the chain buffered its first
    /// shared write not yet released (B.7: a chain with a buffered write is resolved once its
    /// owner has run `LEVEL0_CHAIN_STEPS` steps since), 0 while no unreleased segment holds one:
    /// a release that leaves none resets it.
    pub written: u64,
    /// The owner's step count at the start of the current quantum of the `Level0Chain` mode,
    /// which the interpreter's dispatch sets: what [`written`](Self::written) takes at the first
    /// buffered write, made where the access mode cannot see the process.
    pub quantum: u64,
    /// How many layers of the record — its oldest, a prefix — are released (D.3): their labels
    /// relabelled into committed state, their entries kept below the later layers' marks.
    pub released: u8,
    /// The undo entries, read-set entries and redo entries the session's counters have counted
    /// (R.1's `storesLogged`, `sharedReads`, `sharedWrites`): the logs' lengths at the last count.
    pub counted: [u32; 3],
    /// Set by the transactions' access when it refuses one of the chain's accesses — a barrier
    /// (B.4, C.2) or a conflict —, wherever the refusal goes next: the chain mode's send takes it
    /// after a primitive's function, so that no primitive turns the refusal into a failure or an
    /// exception of the program (the review of slice WS-L2.1, finding 1).
    pub barrier: bool,
    /// The chain's stores so far, owned and shared, counted by the access (wrapping): a primitive
    /// whose call raised it stored before it met a barrier, so the send recovers rather than
    /// issuing itself again over its own stores (§23.7.3; the review's finding 3).
    pub stores: u32,
    /// An exhaustion injected after a release (ADR-028 F.2; slice WS-L2.4): the fault-injection
    /// build's governor failed the chain's next bookkeeping request at `#level0Published`, and a
    /// hold there deferred the recovery of the unreleased segments it calls for to the
    /// resolution's next execution, which takes it first.
    pub exhausted: bool,
}

/// One attempt of a transaction (ADR-019 B.3); see the module documentation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attempt {
    /// This attempt's id, fresh per attempt, retries included (A.1).
    pub id: AttemptId,
    /// A transaction's attempt, or (ADR-022 C.2) a speculative attempt of restricted Level 0
    /// carried by a slot's shell: [`AttemptKind::Transaction`] for every record of slice M8.0.
    pub kind: AttemptKind,
    /// The transaction's age: its first attempt's id, kept across retries — older wins (B.9).
    pub age: AttemptId,
    /// The attempts that came before this one.
    pub retries: u32,
    /// Of them, those a conflict discarded (B.9; §16.8.2): `RetryWait::None`'s.
    pub discards: u32,
    /// `Process.epoch` while the attempt runs: frames above the boundary carry it (ADR-006 hook
    /// 3), so a store into an older frame's context is told by a smaller epoch (C.3).
    pub epoch: u64,
    /// The `AtomicBoundary` frame (B.4 step 3).
    pub boundary: FrameRef,
    /// The read version (D.3): every read-set entry was valid at it.
    pub rv: u64,
    /// The code-modification epoch at entry (B.10): a change dooms the attempt.
    pub code_epoch: u64,
    /// Owner-only storage and older contexts (C.2, C.3).
    pub undo: UndoLog,
    /// Shared reads (D.3).
    pub reads: ReadSet,
    /// Shared writes (D.4).
    pub redo: RedoBuffer,
    /// The per-process state at entry (C.4).
    pub checkpoint: EntryCheckpoint,
    /// Its chunks' address ranges, kept current by the collector (C.2).
    pub chunks: ChunkRanges,
    /// What its allocations charged to lease quotas (C.6).
    pub quota: QuotaCharges,
    /// The deferred `afterCommit:` blocks, in registration order (H.4): tentative state of the
    /// attempt, dropped by a retry or an abort.
    pub after_commit: Vec<Oop>,
    /// The transaction-local grants it holds itself (F.3): the harness's grant API's
    /// (`Holder::Attempt`). A family's are held by its invocations and return at their
    /// establishments (ADR-020 I.6; slice WS-A10.2), so the commit and the rollback find none of
    /// them here (`return_local_grants` stays a check).
    pub local_grants: Vec<LeaseIdx>,
    /// A family member's parent label — the attempt id of the parent's innermost layer when it
    /// admitted the operation (ADR-020 B.3) —; `None` for an outer attempt.
    pub parent: Option<AttemptId>,
    /// The innermost open layer's marks (ADR-020 A.2: [`layers`](Self::layers)' last), zero
    /// without a layer; [`push_layer`](Self::push_layer) and [`pop_layer`](Self::pop_layer) keep
    /// it.
    pub marks: LayerMarks,
    /// The open `atomicNested:` layers, innermost last (ADR-020 A.2, B.2; WS-T3.1).
    pub layers: Vec<Layer>,
    /// A family member's link to its family (ADR-020 B.3); `None` for an outer attempt (set since
    /// WS-F4.1).
    pub member: Option<MemberLink>,
    /// The transaction-compatible operation the attempt is parked in, as the parent of its family
    /// (ADR-020 C.2): the family is traced through it (M). `None` outside one (set since
    /// WS-F4.1).
    pub operation: Option<Arc<TxFamily>>,
    /// The transaction's root, shared by its attempts once a family exists (ADR-020 A.2, E.3):
    /// its age, its doom and the wait a doom met. `None` before the transaction's first family
    /// (created since WS-F4.1).
    pub root: Option<Arc<TxRoot>>,
    /// The witness log beside the read set (ADR-020 D.3): a candidate's datums — recorded by its
    /// reads through `tm::Tx::with_view`, which `mt_interp`'s `tx()` gives this log (WS-T4.2) —
    /// and every member's authority verdicts (recorded since WS-A10.1).
    pub witness: WitnessLog,
    /// An unspent reservation of an outermost layer, reused by the next nested entry (ADR-020
    /// F.5), or `Oop::NULL`.
    pub nested_spare: Oop,
    /// A family member's **report label** (ADR-020 F.2; slice WS-X2.1): the fresh label its
    /// failure's description was encoded under — opened above the member's own label for the
    /// encoding and closed after it, so open on no worker —, from the export until the hand-in,
    /// which moves it into the contribution (`Contribution.report`). A rollback of the record
    /// before the hand-in (a fatal end) discards its chunks with the record's own. `None` for an
    /// outer attempt, and for a member before its export or after its hand-in. No oop: nothing to
    /// trace.
    pub report: Option<AttemptId>,
    /// Whether the cancellation control transfer of the attempt's process began in the attempt
    /// (§8.3; ADR-020 E.5; `Process::begin_cancellation`). No conflict retries such an attempt: it
    /// is rolled back, and the transfer goes on below it (§17.3). One that began outside — the
    /// transaction is a cleanup's — leaves the attempt's own recovery as it is.
    pub cancelling: bool,
    /// The temporary footprints the record established over its transaction's own allocation
    /// leases (`leaseTemporaryFootprints`; ADR-020 H.5; slice WS-A10.2): attempt-local runtime
    /// bookkeeping, invalidated at the discard of the attempt that created them — a member's
    /// re-execution or abandonment — or of the layer ([`LayerMarks::temporaries`]), and at the
    /// return of their lease (ADR-018 C.7), whichever comes first (F-34.3-135).
    pub temporaries: Vec<FootprintId>,
    /// Broader Level 0's chain marks (ADR-028 B.2, B.7; slice WS-L2.1): zero in every record but
    /// an [`AttemptKind::Level0Chain`] one.
    pub chain: ChainMarks,
    /// The live step limits of `Transaction stepLimit:during:`, innermost last (ADR-019 B.3, B.12
    /// as amended for ADR-T01 H3, TESSERA): shared by the attempt's flattened `atomic:` blocks
    /// and its `atomicNested:` layers, dropped with the record, so a retry starts with none.
    /// Opened with [`push_meter`](Self::push_meter), which keeps their floors.
    pub meters: Vec<StepMeter>,
    /// The pauses in force over the meters, innermost last (B.3 and B.12 as amended again for
    /// H3, T47; `Transaction uncounted:key:`): dropped with the record as the meters are.
    pub pauses: Vec<StepPause>,
    /// The words the process has allocated in the attempt while a meter of words counted
    /// ([`StepMeter::of_words`]): the clock of those meters, as `Process.steps` is the others'. It
    /// moves when a stretch of steps ends and before a meter or a pause is recorded
    /// ([`count_words`](Self::count_words)).
    pub words: u64,
    /// The owned reads (B.3 and C.12 as amended for ADR-T01 H14, TESSERA; `Transaction
    /// recordReads`, `Transaction readObjects`): the distinct objects of owner-only storage the
    /// attempt read since its code asked, in the order of their first read; dropped with the
    /// record, so a retry starts without recording, kept by an `atomicNested:` layer's merge and
    /// discard. The attempt's mode fills it ([`OwnedReads`]).
    pub owned_reads: OwnedReads,
    /// What the holder of a meter's key has the attempt keep past its end at a limit (B.12 as
    /// amended for ADR-T01 B.4 and C.8, TESSERA; `Transaction privateKeep:key:`); dropped with the
    /// record, so a retry starts without one.
    pub kept: Option<Kept>,
}

impl Attempt {
    /// The code epoch of an attempt that has to run again though no code has changed: a transfer has left out an
    /// object that it has read through a weak reference (§4.17.4; [`Roots::recall`](mt_heap::Roots::recall)). No
    /// session ever reaches this epoch.
    pub const RUN_AGAIN: u64 = u64::MAX;

    /// The record of the first attempt of a transaction (B.4 step 2): `id` is also its age, no
    /// retry yet, every log empty.
    pub fn new(
        id: AttemptId,
        boundary: FrameRef,
        epoch: u64,
        rv: u64,
        code_epoch: u64,
        checkpoint: EntryCheckpoint,
    ) -> Attempt {
        Attempt {
            id,
            kind: AttemptKind::Transaction,
            age: id,
            retries: 0,
            discards: 0,
            epoch,
            boundary,
            rv,
            code_epoch,
            undo: UndoLog::new(),
            reads: ReadSet::new(),
            redo: RedoBuffer::new(),
            checkpoint,
            chunks: ChunkRanges::new(),
            quota: QuotaCharges::new(),
            after_commit: Vec::new(),
            local_grants: Vec::new(),
            parent: None,
            marks: LayerMarks::default(),
            layers: Vec::new(),
            member: None,
            operation: None,
            root: None,
            witness: WitnessLog::new(),
            nested_spare: Oop::NULL,
            report: None,
            cancelling: false,
            temporaries: Vec::new(),
            chain: ChainMarks::default(),
            meters: Vec::new(),
            pauses: Vec::new(),
            words: 0,
            owned_reads: OwnedReads::default(),
            kept: None,
        }
    }

    /// This record as the next attempt of the transaction aged `age` (B.6 step 3): its fresh id
    /// and empty logs as [`new`](Self::new) made them, the age kept across the retry — older wins
    /// (B.9) — and `retries` the attempts that came before it.
    pub fn retrying(mut self, age: AttemptId, retries: u32) -> Attempt {
        self.age = age;
        self.retries = retries;
        self
    }

    /// Opens `meter` above the live ones (ADR-019 B.12 as amended for ADR-T01 H3, TESSERA;
    /// `stepLimit:during:` and `stepLimit:key:during:`): a counting meter, whose `floor` is the
    /// least of its own limit and the floor below it. The caller dropped the dead meters first
    /// (`crate::Process::prune_step_records`), so the live meters stay a prefix.
    pub fn push_meter(&mut self, mut meter: StepMeter) {
        let below = self.meters.last().and_then(|m| m.floor);
        meter.floor = Some(below.map_or(meter.limit, |floor| floor.min(meter.limit)));
        meter.words_floor = meter.words.min(self.words_floor());
        self.meters.push(meter);
    }

    /// The least limit of words in force, or [`StepMeter::NONE`]: read where a stretch of steps
    /// begins, after `crate::Process::step_limit` has dropped the meters that are gone.
    pub fn words_floor(&self) -> u64 {
        self.meters
            .last()
            .map_or(StepMeter::NONE, |meter| meter.words_floor)
    }

    /// Counts `words` more words, which the heap counted under the limit in force.
    pub fn count_words(&mut self, words: u64) {
        self.words = self.words.saturating_add(words);
    }

    /// Charges the meters of words that count for the process's stacks, which hold `bytes` now: each for what they
    /// have grown above the most that it has seen. So a recursion is paid once, however often it is as deep again,
    /// and what the stacks give back is not. A paused meter sees nothing; what still stands when it counts again,
    /// counts. One compare for each meter where nothing has grown.
    pub fn charge_stacks(&mut self, bytes: usize) {
        let (mut charged, mut passed) = (false, false);
        for meter in &mut self.meters {
            if bytes > meter.stacks && meter.limits_words() && meter.counts() {
                let words = (bytes - meter.stacks).div_ceil(size_of::<Oop>()) as u64;
                // More than the whole limit: no number of words on the clock would say so.
                passed |= words > meter.words;
                meter.words = meter.words.saturating_sub(words);
                meter.stacks = bytes;
                charged = true;
            }
        }
        if charged {
            self.refloor();
        }
        if passed {
            self.words = u64::MAX;
        }
    }

    /// The heap has refused the attempt a request, so that it ends where its next stretch of steps
    /// would begin, whatever became of the refusal. Nothing for an attempt without a limit: the one that
    /// was refused is gone.
    pub fn refused_words(&mut self) {
        if self.words_floor() != StepMeter::NONE {
            self.words = u64::MAX;
        }
    }

    /// Begins a pause of the live meters carrying `key` at step `steps` (B.12 as amended again
    /// for H3, T47; `transactionStepPause`), `frame` the activation of `uncounted:key:`: answers
    /// `false` and records nothing when no meter carries `key`. Each meter it pauses counts no
    /// more; the first pause over a meter notes `steps` in its `paused_at`. All meters are live
    /// (the caller dropped the dead ones).
    pub fn pause_meters(&mut self, key: Oop, frame: FrameRef, steps: u64) -> bool {
        if key.is_null() || !self.meters.iter().any(|m| m.carries(key)) {
            return false;
        }
        for meter in self.meters.iter_mut().filter(|m| m.carries(key)) {
            if meter.paused == 0 {
                meter.paused_at = steps;
                meter.words_paused_at = self.words;
            }
            meter.paused += 1;
        }
        self.pauses.push(StepPause {
            frame,
            key,
            meters: u32::try_from(self.meters.len()).unwrap_or(u32::MAX),
        });
        self.refloor();
        true
    }

    /// Ends the pauses from the innermost down to the one at `index` at step `steps` (B.12 as
    /// amended again for H3, T47): each meter whose last pause ends counts again from where it
    /// stood, its `limit` moved by the steps the pause took (`steps - paused_at`, saturating).
    /// Answers whether any pause ended. A meter a pause counted that is gone already (a pause
    /// whose own frame died without its end) is skipped.
    pub fn resume_pauses(&mut self, index: usize, steps: u64) -> bool {
        if index >= self.pauses.len() {
            return false;
        }
        while self.pauses.len() > index {
            let Some(pause) = self.pauses.pop() else {
                break;
            };
            let live = (pause.meters as usize).min(self.meters.len());
            for meter in self.meters[..live]
                .iter_mut()
                .filter(|m| m.carries(pause.key))
            {
                meter.paused = meter.paused.saturating_sub(1);
                if meter.paused == 0 {
                    let took = steps.saturating_sub(meter.paused_at);
                    meter.limit = meter.limit.saturating_add(took);
                    if meter.limits_words() {
                        let took = self.words.saturating_sub(meter.words_paused_at);
                        meter.words = meter.words.saturating_add(took).min(StepMeter::NONE - 1);
                    }
                }
            }
        }
        self.refloor();
        true
    }

    /// Charges `count` steps to every live meter carrying `key` at step `steps`, paused or not
    /// (B.12 as amended again for H3, T47; `transactionStepCharge`): its `limit` falls by `count`,
    /// saturating. Answers whether a charged meter reached its limit — `limit` at or below
    /// `steps`, or at or below `paused_at` for a paused meter, whose count stands still —, where
    /// the attempt ends at the charge. All meters are live (the caller dropped the dead ones).
    pub fn charge_meters(&mut self, key: Oop, count: u64, steps: u64) -> bool {
        if key.is_null() {
            return false;
        }
        let mut reached = false;
        let mut charged = false;
        for meter in self
            .meters
            .iter_mut()
            .filter(|m| m.carries(key) && !m.limits_words())
        {
            meter.limit = meter.limit.saturating_sub(count);
            let now = if meter.counts() {
                steps
            } else {
                meter.paused_at
            };
            reached |= meter.limit <= now;
            charged = true;
        }
        if charged {
            self.refloor();
        }
        reached
    }

    /// Recomputes every meter's `floor` and `words_floor`, the least limits of the counting meters at or below it,
    /// over the record's few meters: after a pause began or ended and after a charge.
    fn refloor(&mut self) {
        let mut floor: Option<u64> = None;
        let mut words_floor = StepMeter::NONE;
        for meter in &mut self.meters {
            if meter.counts() {
                floor = Some(floor.map_or(meter.limit, |f| f.min(meter.limit)));
                words_floor = words_floor.min(meter.words);
            }
            meter.floor = floor;
            meter.words_floor = words_floor;
        }
    }

    /// This record as an attempt of a transaction that conflicts have discarded `discards` times
    /// (B.9; §16.8.2).
    pub fn discarded(mut self, discards: u32) -> Attempt {
        self.discards = discards;
        self
    }

    /// The counts of C.10 and N ([`Census`]).
    pub fn census(&self) -> Census {
        let (undo_cells, undo_slots) =
            self.undo
                .entries()
                .iter()
                .fold((0, 0), |(cells, slots), entry| match entry.location {
                    Location::Cell { .. } => (cells + 1, slots),
                    Location::Slot { .. } | Location::Binding { .. } => (cells, slots + 1),
                });
        Census {
            undo_slots,
            undo_cells,
            reads: self.reads.counts(),
            redo: self.redo.counts(),
            after_commit: self.after_commit.len(),
            local_grants: self.local_grants.len(),
            retries: self.retries,
        }
    }

    /// Whether this attempt or one of its open `atomicNested:` layers allocated `oop` — whether
    /// the object carries a label of the record (ADR-019 C.2, J.7; ADR-020 B.2, "Ownership inside
    /// layers"): a range check against the attempt's chunks, then each open layer's. Such an
    /// object is owner-only for the record wherever it lives, a shared region included: an access
    /// to it **bypasses the TM** — read plainly and written in place, with no read-set or redo
    /// entry. Whether a store into it needs an undo entry is
    /// [`owns_innermost`](Self::owns_innermost)'s question. Ranges read under another stamp are
    /// read again first ([`ChunkRanges`]): a new chunk would be missing from them, and after a
    /// collection they may even cover an older object, the semispaces taking turns, so neither a
    /// hit nor a miss is trusted then. The answer is exact; an object allocated
    /// `AllocRequest::outside_attempt` — an interned Symbol, an older frame's `Context` — is
    /// older storage. Without a layer it is M5's predicate.
    ///
    /// **Its cost** (slice WS-J3a; ADR-036 D.3): a non-reference test, the stamp's compare and
    /// the range of the last hit ([`ChunkRanges::contains`]) on the common path; a binary search
    /// over the ranges on a miss of the hint; a refresh — one walk of the label's chunk list
    /// under the chunk table's lock — at the first test after a stamp change, about once a
    /// quantum, since the attach and the detach advance the worker's stamp. The heap keeps the
    /// ranges few, a label's TLAB surviving its detach (`Heap::end_attempt`). J3b's compiled
    /// `InAttempt` mode inlines the common path and calls this function out of line otherwise.
    pub fn owns(&mut self, heap: &Heap, oop: Oop) -> bool {
        if !oop.is_reference() {
            return false;
        }
        if !self.chunks.is_current(heap) {
            self.chunks.refresh(heap, self.id);
        }
        self.chunks.contains(oop) || (!self.layers.is_empty() && self.owned_by_a_layer(heap, oop))
    }

    /// The layers' half of [`owns`](Self::owns): whether an open layer's label — its own chunks,
    /// and those of the deeper layers merged into it — holds `oop`.
    #[cold]
    fn owned_by_a_layer(&mut self, heap: &Heap, oop: Oop) -> bool {
        self.layers.iter_mut().any(|layer| {
            if !layer.chunks.is_current(heap) {
                layer.chunks.refresh(heap, layer.label);
            }
            layer.chunks.contains(oop)
        })
    }

    /// Whether the innermost open label holds `oop` — the innermost `atomicNested:` layer's, or the
    /// attempt's own without a layer (ADR-020 B.2, "Ownership inside layers"): then a store into
    /// the object **needs no undo entry**, since the innermost discard takes the object away. A
    /// store into an object of an older label — the attempt's, an enclosing layer's — is
    /// undo-logged in the innermost layer's segment, replayed by its discard and kept, after its
    /// merge, for the enclosing layer's, unless the enclosing label holds the object
    /// ([`UndoLog::retain_from`]; ADR-020 B.2 as slice WS-K54 amends it). Completing construction
    /// storage asks it too, a header rewrite having no undo entry (ADR-019 C.11). Ranges are read
    /// again under a new stamp as [`owns`](Self::owns) reads them; without a layer it is
    /// [`owns`](Self::owns).
    pub fn owns_innermost(&mut self, heap: &Heap, oop: Oop) -> bool {
        if !oop.is_reference() {
            return false;
        }
        let (chunks, label) = match self.layers.last_mut() {
            Some(layer) => (&mut layer.chunks, layer.label),
            None => (&mut self.chunks, self.id),
        };
        if !chunks.is_current(heap) {
            chunks.refresh(heap, label);
        }
        chunks.contains(oop)
    }

    /// The innermost open label's chunk ranges (ADR-020 B.2): the innermost layer's, or the
    /// attempt's own without a layer — the ranges [`owns_innermost`](Self::owns_innermost) tests,
    /// and the undo log's question at a store (slice WS-J3b1: the JIT's window).
    pub fn innermost_chunks(&self) -> &ChunkRanges {
        self.layers
            .last()
            .map_or(&self.chunks, |layer| &layer.chunks)
    }

    /// The innermost open label (ADR-020 B.2): the innermost layer's, or the attempt's id without
    /// a layer — what the worker allocates for while the attempt runs, and `Process.epoch`.
    pub fn innermost_label(&self) -> AttemptId {
        self.layers.last().map_or(self.id, |layer| layer.label)
    }

    /// How many undo entries, the first ones, are of released segments of a chain (ADR-028 D.3): what those have
    /// written is established, and their old contents are nobody's any more.
    pub fn released_entries(&self) -> usize {
        match usize::from(self.chain.released) {
            0 => 0,
            released => (self.layers.get(released))
                .map_or(self.undo.entries().len(), |layer| layer.marks.undo as usize),
        }
    }

    /// The marks a layer entered now would take (ADR-020 A.2, B.2): the current lengths of the
    /// undo log, the redo buffer (`RedoBuffer::mark`), the read set, the `afterCommit:`
    /// registrations, the transaction-local grants and the quota charges.
    pub fn entry_marks(&self) -> LayerMarks {
        let mark = |len: usize| u32::try_from(len).unwrap_or(u32::MAX);
        LayerMarks {
            undo: mark(self.undo.len()),
            redo: self.redo.mark(),
            reads: mark(self.reads.len()),
            after_commit: mark(self.after_commit.len()),
            grants: mark(self.local_grants.len()),
            quota: mark(self.quota.len()),
            temporaries: mark(self.temporaries.len()),
        }
    }

    /// Opens `layer` above the open ones (ADR-020 B.2; `atomicNestedRun`'s entry): its marks
    /// become the record's [`marks`](Self::marks), the quota charges coalesce above its mark only,
    /// and the undo log's filter is cleared, so a unit an enclosing layer logged is logged again
    /// in this layer's segment. The caller opened the layer's label on the worker. Allocates only
    /// to grow the layer stack (an entry is no rollback).
    pub fn push_layer(&mut self, layer: Layer) {
        self.marks = layer.marks;
        self.quota.set_floor(layer.marks.quota as usize);
        self.undo.clear_filter();
        self.layers.push(layer);
    }

    /// Closes the innermost layer and answers it (ADR-020 B.2; the `NestedBoundary` frame's merge
    /// and discard): the enclosing layer's marks become the record's again — zero once the
    /// outermost layer closes —, the quota charges coalesce above them, and the undo log's filter
    /// is cleared. What the layer's logs hold above its marks is the caller's to fold or to
    /// replay and truncate first. Allocation-free.
    pub fn pop_layer(&mut self) -> Option<Layer> {
        let layer = self.layers.pop()?;
        self.marks = self
            .layers
            .last()
            .map_or(LayerMarks::default(), |l| l.marks);
        self.quota.set_floor(self.marks.quota as usize);
        self.undo.clear_filter();
        // B.3 as amended for ADR-T01 H14 (TESSERA): the owned reads stay, but the last object
        // asked about may lie in the layer's chunks, which a discard frees.
        self.owned_reads.forget_last();
        Some(layer)
    }

    /// The slot that keeps the spare reservation a layer entered now would reuse (ADR-020 F.5):
    /// the innermost layer's [`Layer::spare`], or [`nested_spare`](Self::nested_spare) when no
    /// layer is open. A layer's unspent reservation goes there when the layer closes.
    pub fn spare_slot(&mut self) -> &mut Oop {
        match self.layers.last_mut() {
            Some(layer) => &mut layer.spare,
            None => &mut self.nested_spare,
        }
    }

    /// Appends to `out` the distinct objects this attempt has written (ADR-T01 F row H2, C.1,
    /// C.5; TESSERA's decision T11; slice tessera-hood-tx-float), read from what the record
    /// keeps for its rollback (ADR-019 C.2, D.4; ADR-006): the targets of the undo log — owned
    /// writes, in logging order — and then those of the redo buffer — shared writes, in buffering
    /// order —, each object once whatever its count of writes, the first entry naming it deciding
    /// its place. Left out:
    ///
    /// - every object of tag 0, runtime-protected storage (§28.2): an older frame's `Context`, so
    ///   that a store into an outer temporary is no object write (C.3; §17.2), a `SharedStorage`'s
    ///   storage object, which has no application-visible backing reference (§4.14.1) — a write
    ///   of a shared cell, buffered or in place under an exclusive grant, is therefore never
    ///   listed —, and a class object whose class-side `var` slot was written (D.7);
    /// - a `var` binding's `VALUE` ([`Location::Binding`]), a runtime table no primitive answers;
    /// - an object this attempt or one of its open `atomicNested:` layers allocated
    ///   ([`owns`](Self::owns)): a layer's store into the attempt's own object is undo-logged in
    ///   the layer's segment (ADR-020 B.2), and the caller traces such objects from what it wrote.
    ///
    /// An `atomicNested:` layer is part of this record, so inside one the answer is the outer
    /// attempt's writes and every open layer's; a family member's record (another process, ADR-020
    /// B.3) holds the member's own writes only. Reads the logs and changes nothing — no barrier, no
    /// hot path; allocates only `out`'s growth and a set of what it saw.
    pub fn written_objects(&mut self, heap: &Heap, out: &mut Vec<Oop>) {
        let mut seen = std::collections::HashSet::new();
        let targets: Vec<Location> = self
            .undo
            .entries()
            .iter()
            .map(|entry| entry.location)
            .chain(self.redo.entries().iter().map(|entry| entry.location))
            .collect();
        for location in targets {
            if matches!(location, Location::Binding { .. }) {
                continue;
            }
            let object = location.object();
            if !object.is_reference() || !seen.insert(object) || heap.tag(object) == Tag::RUNTIME {
                continue;
            }
            if !self.owns(heap, object) {
                out.push(object);
            }
        }
    }

    /// Hands `see` what the attempt has written in place, by the published contents. What the released segments of a
    /// chain have written is established.
    pub(crate) fn for_each_displaced(&self, see: &mut dyn FnMut(Held)) {
        for entry in &self.undo.entries()[self.released_entries()..] {
            if let (Location::Slot { object, slot }, Undone::Oop(old)) = (entry.location, entry.old)
            {
                see(Held::Displaced {
                    object,
                    slot,
                    old,
                    attempt: self.id.0,
                });
            }
        }
    }

    /// Visits every oop the record holds (ADR-019 M; ADR-020 M): the undo entries' targets and
    /// old values, the redo entries' targets and values, the read-set entries of cells and
    /// bindings, the `afterCommit:` blocks and the checkpoint's copies; since slice M6.0 the open
    /// layers' checkpoints, reservations and spares, the witness log, the outermost layer's
    /// spare, the family the attempt is the parent of — its frozen view, delta and slots, the
    /// handed-in members' records among them — and, for an outer attempt, its transaction
    /// root's wait. A member's link to its family is not traced: the family is its parent's
    /// to trace, once. Stripe entries and the chunks' ranges hold none; the undo filter is
    /// cleared. For TESSERA (slice tessera-hood-stepcharge) the step meters' and
    /// pauses' keys too, (slice tessera-hood-readset) the owned reads, and the kept value's key.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.undo.trace(visitor);
        self.reads.trace(visitor);
        self.redo.trace(visitor);
        self.checkpoint.trace(visitor);
        self.after_commit.iter_mut().for_each(&mut *visitor);
        for layer in &mut self.layers {
            layer.trace(visitor);
        }
        self.witness.trace(visitor);
        if !self.nested_spare.is_null() {
            visitor(&mut self.nested_spare);
        }
        if let Some(family) = &self.operation {
            family.trace(visitor);
        }
        if self.member.is_none()
            && let Some(root) = &self.root
        {
            root.trace(visitor);
        }
        // B.3 as amended again for ADR-T01 H3 (T47, TESSERA): the meters' and pauses' keys.
        // `crate::Process`'s tracing drops the dead ones first.
        for meter in &mut self.meters {
            if !meter.key.is_null() {
                visitor(&mut meter.key);
            }
        }
        for pause in &mut self.pauses {
            visitor(&mut pause.key);
        }
        // B.3 as amended for ADR-T01 H14 (TESSERA): the owned reads, none of them in the
        // attempt's chunks (the mode leaves its own allocations out), so a discard never meets one.
        self.owned_reads.trace(visitor);
        if let Some(kept) = &mut self.kept {
            visitor(&mut kept.key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in identity hash for the tests' locations, whose objects are SmallIntegers.
    fn hash(object: Oop) -> u32 {
        object.raw() as u32
    }

    fn int(v: i64) -> Oop {
        Oop::small_integer(v).unwrap()
    }

    fn boundary() -> FrameRef {
        FrameRef {
            index: 2,
            generation: 7,
        }
    }

    #[test]
    fn a_fresh_record_is_its_own_age_with_empty_logs() {
        let checkpoint = EntryCheckpoint {
            operand_height: 4,
            dyn_bindings: vec![(int(1), int(2))],
            proc_local: vec![(int(3), int(4))],
            alloc_stack: Vec::new(),
            alloc_authorities: vec![int(5)],
            awaits: None,
            reserved_exhaustion: int(6),
            mask_depth: 0,
            handlers: 1,
        };
        let mut attempt = Attempt::new(AttemptId(9), boundary(), 3, 11, 2, checkpoint);
        assert_eq!(
            (attempt.id, attempt.age, attempt.retries),
            (AttemptId(9), AttemptId(9), 0)
        );
        assert_eq!((attempt.epoch, attempt.rv, attempt.code_epoch), (3, 11, 2));
        assert_eq!(attempt.boundary, boundary());
        assert!(attempt.undo.is_empty() && attempt.reads.is_empty() && attempt.redo.is_empty());
        assert!(attempt.chunks.is_empty() && attempt.quota.is_empty());
        assert_eq!(
            (attempt.parent, attempt.marks),
            (None, LayerMarks::default())
        );
        assert_eq!(attempt.census(), Census::default());
        // B.6 step 3: a retried attempt keeps the transaction's age under its fresh id.
        let next = Attempt::new(
            AttemptId(12),
            boundary(),
            12,
            13,
            2,
            EntryCheckpoint::default(),
        )
        .retrying(attempt.age, 2);
        assert_eq!(
            (next.id, next.age, next.retries, next.census().retries),
            (AttemptId(12), AttemptId(9), 2, 2)
        );
        // The checkpoint's copies are roots (ADR-019 M): two binding pairs, an authority and
        // the reservation.
        attempt.after_commit.push(int(8));
        let mut seen = Vec::new();
        attempt.trace(&mut |o| seen.push(*o));
        assert_eq!(
            seen,
            [int(1), int(2), int(3), int(4), int(5), int(6), int(8)]
        );
        assert_eq!(attempt.census().after_commit, 1);
    }

    #[test]
    fn the_closed_childrens_fields_start_empty_and_are_traced() {
        // ADR-020 A.2, M (slice M6.0): a fresh record has no layer, member, family, root, witness
        // entry, spare or accepted request; a layer's checkpoint copies, reservation and spare are roots, a null one not visited; the extended marks start at
        // zero; a storage's pending wait traces its storage, a footprint's none.
        let mut attempt = Attempt::new(
            AttemptId(9),
            boundary(),
            3,
            11,
            2,
            EntryCheckpoint::default(),
        );
        assert!(attempt.layers.is_empty() && attempt.member.is_none());
        assert!(attempt.operation.is_none() && attempt.root.is_none());
        assert!(attempt.witness.is_empty() && attempt.nested_spare.is_null());
        assert!(!attempt.cancelling);
        // ADR-020 F.2 (slice WS-X2.1): no report label before a member's export.
        assert_eq!(attempt.report, None);
        assert_eq!(
            LayerMarks::default(),
            LayerMarks {
                undo: 0,
                redo: 0,
                reads: 0,
                after_commit: 0,
                grants: 0,
                quota: 0,
                temporaries: 0
            }
        );
        attempt.layers.push(Layer {
            marks: LayerMarks {
                undo: 1,
                redo: 2,
                reads: 3,
                after_commit: 4,
                grants: 5,
                quota: 6,
                temporaries: 7,
            },
            label: AttemptId(10),
            chunks: ChunkRanges::new(),
            boundary: boundary(),
            checkpoint: EntryCheckpoint {
                reserved_exhaustion: int(20),
                ..Default::default()
            },
            reserved: int(21),
            spare: Oop::NULL,
        });
        attempt.nested_spare = int(22);
        let mut seen = Vec::new();
        attempt.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(20), int(21), int(22)]);
        let mut wait = RetryWait::Pending {
            key: PendingKey::Storage(int(23)),
            footprint: mt_authority::FootprintId(4),
        };
        seen.clear();
        wait.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(23)]);
        RetryWait::Pending {
            key: PendingKey::Footprint(mt_authority::FootprintId(1)),
            footprint: mt_authority::FootprintId(4),
        }
        .trace(&mut |_| panic!("a footprint's key holds no oop"));
    }

    #[test]
    fn the_logs_trace_their_oops_and_the_filter_is_cleared() {
        let mut log = UndoLog::new();
        assert!(log.is_empty() && log.entries().is_empty());
        log.filter[3] = Some(Location::Slot {
            object: int(1),
            slot: 0,
        });
        let mut entry = UndoEntry {
            location: Location::Slot {
                object: int(2),
                slot: 1,
            },
            old: Undone::Oop(int(3)),
        };
        let mut seen = Vec::new();
        entry.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(2), int(3)], "the target and its old value");
        let mut unit = UndoEntry {
            location: Location::byte_unit(int(4), 9),
            old: Undone::Word(0xFF),
        };
        seen.clear();
        unit.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(4)], "a unit's old contents are no oop");
        log.trace(&mut |_| {});
        assert!(log.filter.iter().all(Option::is_none), "cleared by a trace");
        log.clear();
        assert_eq!(log.len(), 0);
        let mut wait = RetryWait::Grants {
            storage: int(5),
            slot: 4,
            op: Access::Write,
        };
        seen.clear();
        wait.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(5)]);
        RetryWait::None.trace(&mut |_| panic!("no oop"));
        let mut ranges = ChunkRanges::new();
        assert!(!ranges.contains(int(1)) && ranges.is_empty());
        assert_eq!(QuotaCharges::new().charged(LeaseIdx::new(0, 0)), 0);
    }

    /// §28.3: in the one visit of a change of a class's layout each entry takes the number that its
    /// slot has after it, that of a removed variable stays and restores nothing, and the log finds
    /// by its new number what it has logged. Any other visit changes no number.
    #[test]
    fn the_entries_of_a_changed_class_take_their_new_numbers() {
        use mt_core::reshape::{LayoutChange, ReshapePlan, SlotMap, Var};
        use mt_core::{Branch, Format};
        use mt_heap::{AllocRequest, ClassRecord, Heap, HeapConfig, RootSet, open_plan};
        let mut heap = Heap::new(HeapConfig::default());
        let class = ClassRecord {
            name_symbol: Oop::NULL,
            class_object: Oop::NULL,
            format: Format::Pointers,
            branch: Branch::Identity,
            instance_size: 3,
            superclass: None,
            descriptor: None,
        };
        let class = heap.classes_mut().define(class).unwrap();
        let request = AllocRequest::pointers(class, 3 + 200);
        let worker = heap.worker();
        let object = heap.alloc(worker, &mut RootSet::new(), request).unwrap();
        let layout = |names: &str| {
            let names = names.chars();
            names
                .map(|name| Var::new(class, name.to_string()))
                .collect()
        };
        // a b c, then c x a y: b is gone, and the indexed slots move by one.
        let map = SlotMap::of(LayoutChange {
            class,
            superclass: None,
            ephemeron: false,
            old: layout("abc"),
            new: layout("cxay"),
            renamed: Vec::new(),
        });
        let plan = ReshapePlan::new(vec![map.unwrap()], heap.classes().len(), 0).unwrap();
        let at = |slot: usize| Location::Slot { object, slot };
        // Few entries, which the filter remembers, and many, which an index holds.
        for count in [5, 203] {
            let mut log = UndoLog::new();
            for slot in 0..count {
                assert!(log.log(at(slot), Undone::Oop(int(slot as i64)), hash));
            }
            let before = log.entries().to_vec();
            log.trace(&mut |_| {});
            assert_eq!(log.entries(), before, "no plan is open");
            {
                let _open = open_plan::open(heap.shared(), &plan);
                log.trace(&mut |_| {});
            }
            for (slot, entry) in log.entries().iter().enumerate() {
                let old = Undone::Oop(int(slot as i64));
                let expected = match slot {
                    0 => (2, old),
                    1 => (1, Undone::Nothing),
                    2 => (0, old),
                    _ => (slot + 1, old),
                };
                assert_eq!((entry.location.unit(), entry.old), expected);
            }
            for slot in [0, 2, 4, count] {
                let old = Undone::Oop(int(-1));
                assert!(!log.log(at(slot), old, hash), "slot {slot} is logged");
            }
            assert!(log.log(at(3), Undone::Oop(int(-1)), hash), "y is new");
            assert_eq!(log.len(), count + 1);
        }
    }

    #[test]
    fn a_merge_keeps_the_entries_it_is_told_to_from_the_mark_on_in_order() {
        // ADR-020 B.2 as slice WS-K54 amends it: `retain_from` drops, from the mark on, the
        // entries the merge names — the enclosing label's objects —, keeps the rest in their
        // order and everything below the mark, and forgets the filter.
        let mut log = UndoLog::new();
        let slot = |object: i64, slot: usize| Location::Slot {
            object: int(object),
            slot,
        };
        for (k, object) in [10, 20, 10, 30, 20, 10].into_iter().enumerate() {
            assert!(log.log(slot(object, k), Undone::Oop(int(k as i64)), hash));
        }
        log.retain_from(2, |entry| entry.location.object() != int(10));
        let kept: Vec<(Oop, usize)> = log
            .entries()
            .iter()
            .map(|e| (e.location.object(), e.location.unit()))
            .collect();
        assert_eq!(
            kept,
            [(int(10), 0), (int(20), 1), (int(30), 3), (int(20), 4)]
        );
        assert!(
            log.log(slot(20, 1), Undone::Oop(int(9)), hash),
            "the filter forgot"
        );
        log.retain_from(99, |_| false);
        assert_eq!(log.len(), 5, "a mark past the end drops nothing");
    }

    #[test]
    fn the_filter_skips_a_unit_logged_already_and_the_spill_a_colliding_one() {
        // ADR-019 C.2 as slices WS-K71 and WS-K74 amend it: the first write of a unit logs its old
        // contents; a second write of the same unit finds it in the filter; a unit of a way
        // another unit holds is listed in the spill (WS-K71 built the exact index for it), and
        // both are found from then on, so each unit keeps one entry, its oldest contents, which
        // the backward replay restores (until WS-K71 it logged again at every miss, and two units
        // of one way written in turn grew the log by every write).
        let mut log = UndoLog::new();
        let a = Location::Slot {
            object: int(10),
            slot: 2,
        };
        assert!(log.log(a, Undone::Oop(int(1)), hash));
        assert!(
            !log.log(a, Undone::Oop(int(2)), hash),
            "the filter remembers it"
        );
        let b = Location::Slot {
            object: int(10),
            slot: 3,
        };
        assert!(
            log.log(b, Undone::Oop(int(5)), hash),
            "another unit of the object"
        );
        assert_eq!(
            log.dedup,
            UndoDedup::Filter { spilled: 0 },
            "no index for a log without a collision"
        );
        // A location that maps to `a`'s way is listed in the spill; the way keeps `a`.
        let way = filter_way(hash(int(10)), 2);
        let evictor = (0..10_000usize)
            .map(|slot| Location::Slot {
                object: int(11),
                slot,
            })
            .find(|l| filter_way(hash(int(11)), unit_of(*l)) == way)
            .expect("some slot maps to the way");
        assert!(log.log(evictor, Undone::Oop(int(0)), hash));
        assert_eq!(
            (log.dedup, log.filter[way], log.index.capacity()),
            (UndoDedup::Filter { spilled: 1 }, Some(a), 0)
        );
        for n in 0..1000 {
            let (unit, old) = if n % 2 == 0 { (a, 3) } else { (evictor, 7) };
            assert!(!log.log(unit, Undone::Oop(int(old)), hash), "write {n}");
        }
        let olds: Vec<Undone> = log.entries().iter().map(|e| e.old).collect();
        assert_eq!(
            olds,
            [
                Undone::Oop(int(1)),
                Undone::Oop(int(5)),
                Undone::Oop(int(0))
            ]
        );
        let cell = Location::Cell {
            storage: int(12),
            index: 0,
        };
        assert!(log.log(cell, Undone::Oop(int(4)), hash));
        assert!(!log.log(cell, Undone::Oop(int(6)), hash));
        log.clear();
        assert!(log.is_empty());
        assert!(
            log.log(a, Undone::Oop(int(9)), hash),
            "a cleared filter forgets"
        );
    }

    /// Two locations of one undo filter way: slot 2 of the SmallInteger 10 and a slot of 11.
    fn one_way_pair() -> (Location, Location) {
        let a = Location::Slot {
            object: int(10),
            slot: 2,
        };
        let way = filter_way(hash(int(10)), 2);
        let b = (0..10_000usize)
            .map(|slot| Location::Slot {
                object: int(11),
                slot,
            })
            .find(|l| filter_way(hash(int(11)), unit_of(*l)) == way)
            .expect("some slot maps to the way");
        (a, b)
    }

    #[test]
    fn re_writing_two_units_of_one_way_keeps_two_entries() {
        // Slice WS-K71 (WS-K70's finding F2): 100 000 writes of two units of one filter way, in
        // turn, leave two entries, where each write logged again until then — an outer attempt's
        // log and its rollback grew by every write.
        let (a, b) = one_way_pair();
        let mut log = UndoLog::new();
        for n in 0..100_000 {
            let unit = if n % 2 == 0 { a } else { b };
            log.log(unit, Undone::Oop(int(n)), hash);
        }
        assert_eq!(log.len(), 2);
        assert_eq!(
            log.entries().iter().map(|e| e.old).collect::<Vec<_>>(),
            [Undone::Oop(int(0)), Undone::Oop(int(1))],
            "each unit's oldest contents"
        );
    }

    #[test]
    fn a_collection_and_an_append_leave_each_unit_logged_once() {
        // Slice WS-K71: a collection clears the filter (its oops are not relocated, ADR-019 C.2);
        // an exact filter's entries are then rebuilt into the index at the next miss, and an index
        // stays valid, keyed by identity hashes. An established member's appended entries (ADR-020
        // D.4) are found likewise: a later write of one of their units logs nothing.
        let (a, b) = one_way_pair();
        let c = Location::Slot {
            object: int(12),
            slot: 0,
        };
        let mut log = UndoLog::new();
        assert!(log.log(a, Undone::Oop(int(1)), hash));
        log.trace(&mut |_| {});
        assert_eq!(log.dedup, UndoDedup::Stale);
        assert!(
            !log.log(a, Undone::Oop(int(2)), hash),
            "found after the collection"
        );
        assert_eq!(log.dedup, UndoDedup::Indexed);
        assert!(log.log(b, Undone::Oop(int(3)), hash));
        log.trace(&mut |_| {});
        assert_eq!(
            log.dedup,
            UndoDedup::Indexed,
            "an index survives a collection"
        );
        assert!(!log.log(a, Undone::Oop(int(4)), hash));
        assert!(!log.log(b, Undone::Oop(int(5)), hash));
        let mut member = UndoLog::new();
        assert!(member.log(c, Undone::Oop(int(6)), hash));
        log.append(member.entries());
        assert_eq!(
            (log.len(), log.dedup, log.indexed),
            (3, UndoDedup::Indexed, 2),
            "an index enters only the appended entries, at the next miss"
        );
        assert!(
            !log.log(c, Undone::Oop(int(7)), hash),
            "the member's unit is logged"
        );
        assert!(!log.log(a, Undone::Oop(int(8)), hash));
        assert_eq!((log.len(), log.indexed), (3, 3));
        // Appended to an exact filter, the entries build the index at the next miss.
        let mut fresh = UndoLog::new();
        assert!(fresh.log(a, Undone::Oop(int(9)), hash));
        fresh.append(member.entries());
        assert_eq!(fresh.dedup, UndoDedup::Stale);
        assert!(!fresh.log(c, Undone::Oop(int(10)), hash));
        assert!(!fresh.log(a, Undone::Oop(int(11)), hash));
        assert_eq!((fresh.len(), fresh.dedup), (2, UndoDedup::Indexed));
    }

    #[test]
    fn a_chain_log_reserves_the_index_only_when_it_needs_it() {
        // ADR-028 B.4 with the review of slice WS-K71: broader Level 0's chain logs with try_log,
        // which reserves the entry before it records, and the exact index only when this log
        // builds or grows it — a segment's log without a collision reserves none —, and which logs
        // as `log` does.
        let mut fresh = UndoLog::new();
        for slot in 0..8 {
            let unit = Location::Slot {
                object: int(14),
                slot,
            };
            assert_eq!(fresh.try_log(unit, Undone::Oop(int(0)), hash), Ok(true));
            assert_eq!(fresh.try_log(unit, Undone::Oop(int(1)), hash), Ok(false));
        }
        assert_eq!(
            (fresh.len(), fresh.dedup, fresh.index.capacity()),
            (8, UndoDedup::Filter { spilled: 0 }, 0),
            "eight neighbouring units take eight ways: no index reserved"
        );
        let (a, b) = one_way_pair();
        let mut chain = UndoLog::new();
        let mut plain = UndoLog::new();
        let mut units = vec![a, b, a, b];
        units.extend((0..100).map(|slot| Location::Slot {
            object: int(13),
            slot,
        }));
        units.extend([b, a]);
        for (n, unit) in units.into_iter().enumerate() {
            let old = Undone::Oop(int(n as i64));
            let logged = chain.try_log(unit, old, hash);
            assert_eq!(logged, Ok(plain.log(unit, old, hash)), "write {n}");
            if n == 1 {
                assert_eq!(
                    (chain.dedup, chain.index.capacity()),
                    (UndoDedup::Filter { spilled: 1 }, 0),
                    "listed in the spill, no index reserved (WS-K74)"
                );
            }
        }
        assert_eq!(chain.entries(), plain.entries());
        assert_eq!(chain.len(), 102);
        assert_eq!(chain.index.len(), 256, "grown past 64 entries");
    }

    #[test]
    fn a_chain_log_reserves_the_index_after_a_collection_and_an_append() {
        // The review of slice WS-K71: try_log reserves the index that a stale log builds — after
        // a collection during a chain (`trace`) — and the room that a lagging one grows into —
        // after an established member's entries (`append`) —, each before its change. Debug
        // builds hold every change after its reservation to it, with a NoAllocZone and a check
        // of the index's capacity, so that a reservation left out fails here.
        let units = |object: i64, n: usize| {
            (0..n).map(move |slot| Location::Slot {
                object: int(object),
                slot,
            })
        };
        let both = |chain: &mut UndoLog, plain: &mut UndoLog, unit: Location, n: i64| {
            let old = Undone::Oop(int(n));
            let logged = chain.try_log(unit, old, hash);
            assert_eq!(logged, Ok(plain.log(unit, old, hash)), "write {n}");
        };
        let (mut chain, mut plain) = (UndoLog::new(), UndoLog::new());
        for (n, unit) in units(14, 8).enumerate() {
            both(&mut chain, &mut plain, unit, n as i64);
        }
        assert_eq!(
            (chain.dedup, chain.index.capacity()),
            (UndoDedup::Filter { spilled: 0 }, 0)
        );
        chain.trace(&mut |_| {});
        plain.trace(&mut |_| {});
        assert_eq!(chain.dedup, UndoDedup::Stale);
        let first = units(14, 1).next().unwrap();
        both(&mut chain, &mut plain, first, 100);
        assert_eq!(
            (chain.dedup, chain.index.len()),
            (UndoDedup::Indexed, 32),
            "the stale index built in the room reserved"
        );
        let mut member = UndoLog::new();
        for (n, unit) in units(15, 40).enumerate() {
            assert!(member.log(unit, Undone::Oop(int(n as i64)), hash));
        }
        chain.append(member.entries());
        plain.append(member.entries());
        assert_eq!((chain.len(), chain.indexed), (48, 8));
        let last = units(15, 40).next_back().unwrap();
        both(&mut chain, &mut plain, last, 200);
        assert_eq!(
            (chain.index.len(), chain.indexed),
            (128, 48),
            "the lagging index grown in the room reserved, for one entry more"
        );
        chain.trace(&mut |_| {});
        plain.trace(&mut |_| {});
        assert_eq!(chain.dedup, UndoDedup::Indexed, "an index survives");
        for (n, unit) in units(14, 8).chain(units(16, 30)).enumerate() {
            both(&mut chain, &mut plain, unit, 300 + n as i64);
        }
        assert_eq!(chain.entries(), plain.entries());
        assert_eq!(chain.len(), 78);
        assert_eq!(chain.index.len(), 256, "grown past 64 entries");
    }

    // WS-K74: the undo log's spill, as the read set's.

    /// Slot `slot` of the SmallInteger `object`.
    fn slot_of(object: i64, slot: usize) -> Location {
        Location::Slot {
            object: int(object),
            slot,
        }
    }

    /// Logs slots of `object` in turn from slot 0 until the spill lists `spilled` entries, each
    /// with its slot number as its old contents, and answers the units logged; the filter stays
    /// exact, no index is built.
    fn fill_undo_spill(log: &mut UndoLog, object: i64, spilled: u8) -> Vec<Location> {
        let mut logged = Vec::new();
        while log.dedup != (UndoDedup::Filter { spilled }) {
            let unit = slot_of(object, logged.len());
            assert!(log.log(unit, Undone::Oop(int(logged.len() as i64)), hash));
            logged.push(unit);
            assert!(
                matches!(log.dedup, UndoDedup::Filter { .. }),
                "{} units listed fewer than {spilled}",
                logged.len()
            );
        }
        logged
    }

    /// The first slot of `object` from `from` on whose way the log's exact filter holds.
    fn undo_displacing(log: &UndoLog, object: i64, from: usize) -> usize {
        (from..)
            .find(|&slot| log.filter[filter_way(hash(int(object)), slot)].is_some())
            .unwrap()
    }

    /// Asserts that the entries from `from` on log exactly `units`, each once.
    fn logged_once(log: &UndoLog, from: usize, units: &[Location], what: &str) {
        let key = |l: &Location| (l.object().raw(), l.unit());
        let mut held: Vec<Location> = log.entries()[from..].iter().map(|e| e.location).collect();
        let mut wanted = units.to_vec();
        held.sort_by_key(key);
        wanted.sort_by_key(key);
        assert_eq!(held, wanted, "{what}: one entry per unit");
    }

    /// Writes each of `units` once — distinct, none logged since the floor —, through `log` and
    /// `try_log` in turn, each logging exactly one entry, for its unit: a false hit, which a later
    /// pass could repair unnoticed in the final entries, fails at the write that took it (the
    /// review of WS-K74).
    fn log_each_new(log: &mut UndoLog, units: &[Location], what: &str) {
        for (n, &unit) in units.iter().enumerate() {
            let old = Undone::Oop(int(2000 + n as i64));
            let len = log.len();
            let added = if n % 2 == 0 {
                log.log(unit, old, hash)
            } else {
                log.try_log(unit, old, hash).unwrap()
            };
            assert!(added, "{what}: {unit:?} logged");
            assert_eq!(
                log.entries()[len..],
                [UndoEntry {
                    location: unit,
                    old
                }],
                "{what}: a first write logs {unit:?}, once"
            );
        }
    }

    /// Writes each of `units` again `passes` times through `log` and `try_log` alike, each
    /// answering whether it logged; answers how many did.
    fn rewrite(log: &mut UndoLog, units: &[Location], passes: usize) -> usize {
        let mut logged = 0;
        for pass in 0..passes {
            for (n, &unit) in units.iter().enumerate() {
                let old = Undone::Oop(int(1000 + n as i64));
                let added = if pass % 2 == 0 {
                    log.log(unit, old, hash)
                } else {
                    log.try_log(unit, old, hash).unwrap()
                };
                logged += usize::from(added);
            }
        }
        logged
    }

    #[test]
    fn a_small_colliding_undo_log_keeps_one_entry_per_unit_without_an_index() {
        // Units written in turn until 8 of them were logged into a way another unit held — the
        // spill full —, then written again in turn, backwards and the listed ones alone, 100
        // times through `log` and `try_log`: nothing logged again, each unit's oldest contents
        // kept, the filter exact, no index allocated.
        let mut log = UndoLog::new();
        let units = fill_undo_spill(&mut log, 20, UNDO_SPILL as u8);
        let listed: Vec<Location> = log.spill.iter().map(|&k| units[k as usize]).collect();
        let mut order = units.clone();
        order.extend(units.iter().rev());
        order.extend(&listed);
        assert_eq!(rewrite(&mut log, &order, 100), 0, "nothing logged again");
        logged_once(&log, 0, &units, "re-written");
        let olds: Vec<Undone> = (0..units.len())
            .map(|n| Undone::Oop(int(n as i64)))
            .collect();
        assert_eq!(
            log.entries().iter().map(|e| e.old).collect::<Vec<_>>(),
            olds
        );
        assert_eq!(
            (log.dedup, log.index.capacity()),
            (
                UndoDedup::Filter {
                    spilled: UNDO_SPILL as u8
                },
                0
            )
        );
    }

    #[test]
    fn the_undo_spill_switches_to_the_index_exact_on_both_sides() {
        // With the spill full, the next unit whose way is held builds the index over every entry
        // since the floor; before and after, the units written again log nothing. `try_log`
        // reserves the index's room first (a debug build's zone and check hold it to that).
        let mut log = UndoLog::new();
        let mut units = fill_undo_spill(&mut log, 21, UNDO_SPILL as u8);
        assert_eq!(rewrite(&mut log, &units, 2), 0, "before the switch");
        let over = slot_of(21, undo_displacing(&log, 21, units.len()));
        assert_eq!(log.try_log(over, Undone::Oop(int(0)), hash), Ok(true));
        units.push(over);
        assert_eq!(log.dedup, UndoDedup::Indexed);
        assert_eq!(log.index.len(), undo_index_slots(units.len()));
        units.extend((1000..1100).map(|slot| slot_of(21, slot)));
        assert_eq!(rewrite(&mut log, &units, 1), 100, "the new ones once");
        assert_eq!(rewrite(&mut log, &units, 2), 0, "after the switch");
        logged_once(&log, 0, &units, "after the switch");
    }

    #[test]
    fn a_floor_below_listed_undo_entries_keeps_one_entry_per_unit() {
        // The integrator's condition on the spill (WS-K74), for every change that shrinks the log
        // or moves its floor: a layer's discard (`truncate`, also broader Level 0's recovery of a
        // segment and `atomicNested:`'s rollback), a layer's merge (`retain_from`), a segment's
        // boundary (`clear_filter` at a layer's entry and exit), a commit or the chain's end
        // (`clear`), a collection (`trace`) and an established member's entries (`append`). Each
        // time a full spill, cut below some of its listed entries where the change shrinks the
        // log, and the same units written again: the entries below the floor unchanged, those
        // from it on logging each unit once — a listed number at or past the end never answers.
        let mut log = UndoLog::new();
        let units = fill_undo_spill(&mut log, 22, UNDO_SPILL as u8);
        // A layer's discard below the fifth listed entry: four listed numbers pass the end.
        let cut = log.spill[4] as usize;
        let kept = log.entries()[..cut].to_vec();
        log.truncate(cut);
        assert_eq!(
            (log.len(), log.floor, log.dedup),
            (cut, cut, UndoDedup::Filter { spilled: 0 })
        );
        log_each_new(&mut log, &units, "after the discard");
        assert_eq!(
            rewrite(&mut log, &units, 2),
            0,
            "the segment logs each once"
        );
        assert_eq!(log.entries()[..cut], kept, "below the floor unchanged");
        logged_once(&log, cut, &units, "after the discard");
        // A layer's merge from below the third listed entry, dropping the layer's own object
        // from there on: the units written again are each logged once above the new floor.
        log.clear_filter();
        let listed = fill_undo_spill(&mut log, 25, UNDO_SPILL as u8);
        let from = log.spill[2] as usize;
        log.retain_from(from, |e| e.location.object() != int(25));
        assert_eq!(
            (log.len(), log.floor, log.dedup),
            (from, from, UndoDedup::Filter { spilled: 0 })
        );
        log_each_new(&mut log, &listed, "after the merge");
        assert_eq!(rewrite(&mut log, &listed, 2), 0);
        logged_once(&log, from, &listed, "after the merge");
        // A segment's boundary over a full spill: each unit again above the floor, once.
        let floor = log.len();
        log.clear_filter();
        log_each_new(&mut log, &listed, "above the boundary");
        assert_eq!(rewrite(&mut log, &listed, 2), 0);
        logged_once(&log, floor, &listed, "above the boundary");
        // A collection over a full spill: stale, rebuilt at the next miss, nothing logged again.
        let mut fresh = UndoLog::new();
        let units = fill_undo_spill(&mut fresh, 26, UNDO_SPILL as u8);
        fresh.trace(&mut |_| {});
        assert_eq!(fresh.dedup, UndoDedup::Stale);
        assert_eq!(rewrite(&mut fresh, &units, 3), 0, "after the collection");
        assert_eq!(fresh.dedup, UndoDedup::Indexed);
        logged_once(&fresh, 0, &units, "after the collection");
        // An append to a log with a full spill: stale; the member's units and the log's own each
        // once.
        let mut parent = UndoLog::new();
        let own = fill_undo_spill(&mut parent, 27, UNDO_SPILL as u8);
        let mut member = UndoLog::new();
        let theirs = fill_undo_spill(&mut member, 28, 3);
        parent.append(member.entries());
        assert_eq!(parent.dedup, UndoDedup::Stale);
        let all: Vec<Location> = own.iter().chain(&theirs).copied().collect();
        assert_eq!(rewrite(&mut parent, &all, 3), 0, "after the append");
        logged_once(&parent, 0, &all, "after the append");
        // A commit: the spill emptied with the log, the same units logged afresh.
        parent.clear();
        assert_eq!(parent.dedup, UndoDedup::Filter { spilled: 0 });
        assert_eq!(fill_undo_spill(&mut parent, 27, UNDO_SPILL as u8), own);
    }

    #[test]
    fn the_undo_index_home_spreads_the_keys_of_one_way() {
        // The review of slice WS-K71, as the read set's: an undo index slot's home is taken from
        // the key's bits below the way's six, so keys sharing a way spread over the index. 4 096
        // slots of one object put about 64 keys in each way; their homes in UNDO_INDEX_MIN's 32
        // slots and in 64 are many.
        for bits in [5, 6] {
            let mut homes = vec![std::collections::BTreeSet::new(); UNDO_FILTER_WAYS];
            for slot in 0..4096 {
                let key = undo_key(hash(int(10)), slot);
                homes[(key >> 58) as usize].insert(undo_home(key, bits));
            }
            for (way, homes) in homes.iter().enumerate() {
                assert!(
                    homes.len() >= 8,
                    "way {way}, {} slots: {homes:?}",
                    1 << bits
                );
            }
        }
    }

    #[test]
    fn quota_charges_accumulate_per_lease() {
        // ADR-019 C.6: what the attempt's allocations charged, per lease, for the credit-back.
        let (one, two) = (LeaseIdx::new(1, 0), LeaseIdx::new(2, 0));
        let mut quota = QuotaCharges::new();
        quota.charge(one, 10);
        quota.charge(two, 3);
        quota.charge(one, 5);
        assert_eq!(
            (quota.len(), quota.charged(one), quota.charged(two)),
            (2, 15, 3)
        );
        assert_eq!(quota.charges().collect::<Vec<_>>(), [(one, 15), (two, 3)]);
        quota.clear();
        assert!(quota.is_empty());
        // ADR-018 C.6: a refused primitive's charge is taken back from the innermost layer's
        // entry, never from one an enclosing layer or the attempt made.
        quota.charge(one, 10);
        quota.set_floor(1);
        quota.charge(one, 7);
        quota.take_back(one, 7);
        quota.take_back(two, 3);
        assert_eq!(quota.charges().collect::<Vec<_>>(), [(one, 10), (one, 0)]);
        assert_eq!(quota.charges_above(1).map(|(_, w)| w).sum::<u64>(), 0);
    }

    #[test]
    fn the_checkpoint_is_copied_at_entry_and_restored_wholesale() {
        // ADR-019 C.4 (F-34.3-014's mechanism): the per-process state at entry is copied; what
        // the attempt then binds, stores, selects or masks is replaced by the copies at a
        // rollback, without allocating; a commit would simply keep the current values.
        use mt_authority::{AuthorityContext, RegionId, SubdivisionId};
        let mut process = crate::Process::new(
            1,
            int(1),
            AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
        );
        process.bind(int(20), int(21));
        process.set_local(int(30), int(31));
        let home = process.authority.home;
        process.authority.push_selection(home);
        process.alloc_authorities.push(int(40));
        process.reserved_exhaustion = int(50);
        process.cancel.mask_depth = 0;
        process.authority.awaits = Some([mt_core::Pid(1)].into());
        let mut checkpoint = EntryCheckpoint::capture(&process, 7);
        assert_eq!(checkpoint.operand_height, 7);
        assert_eq!(checkpoint.dyn_bindings, [(int(20), int(21))]);
        // The attempt changes everything the checkpoint covers.
        process.bind(int(20), int(22));
        process.bind(int(23), int(24));
        process.set_local(int(30), int(32));
        process.authority.restore_selection_depth(0);
        process.alloc_authorities.clear();
        process.reserved_exhaustion = Oop::NULL;
        process.cancel.mask_depth = 2;
        process.authority.awaits = None;
        process.handlers.push(crate::HandlerActivation {
            exception: int(70),
            handler: FrameRef {
                index: 0,
                generation: 1,
            },
            run: FrameRef {
                index: 1,
                generation: 2,
            },
        });
        {
            let _zone = mt_core::no_alloc::NoAllocZone::enter();
            checkpoint.restore_into(&mut process);
        }
        assert_eq!(process.binding(int(20)), Some(int(21)));
        assert_eq!(process.binding(int(23)), None);
        assert_eq!(process.local(int(30)), Some(int(31)));
        assert_eq!(process.authority.alloc_stack.len(), 1);
        assert_eq!(process.alloc_authorities, [int(40)]);
        assert_eq!(process.reserved_exhaustion, int(50));
        assert_eq!(process.cancel.mask_depth, 0);
        assert!(process.authority.awaits.is_some());
        assert!(process.handlers.is_empty());
        // The checkpoint now holds the tentative vectors, which go with the record.
        assert_eq!(checkpoint.dyn_bindings.len(), 2);
    }

    #[test]
    fn an_attempts_own_objects_are_told_by_the_ranges_of_its_chunks() {
        // ADR-019 C.2, B.8: objects allocated while the attempt is attached lie in its chunks,
        // older ones and those allocated outside the attempt do not; the ranges are read again
        // after a new chunk and after a collection moved everything.
        use mt_core::{ClassIndex, WorkerId};
        use mt_heap::{AllocRequest, HeapConfig, RootSet};
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 14,
            max_words: 1 << 20,
            ..HeapConfig::default()
        });
        let mut roots = RootSet::new();
        let class = ClassIndex::new(1).unwrap();
        let alloc = |heap: &mut Heap, roots: &mut RootSet, outside: bool| {
            let mut request = AllocRequest::pointers(class, 4);
            if outside {
                request = request.outside_attempt();
            }
            let oop = heap.alloc(WorkerId(0), roots, request).unwrap();
            roots.push(oop);
            roots.len() - 1
        };
        let older = alloc(&mut heap, &mut roots, false);
        let id = AttemptId(5);
        heap.begin_attempt(WorkerId(0), id);
        let mut attempt = Attempt::new(
            id,
            FrameRef {
                index: 0,
                generation: 1,
            },
            id.0,
            0,
            0,
            EntryCheckpoint::default(),
        );
        let fresh = alloc(&mut heap, &mut roots, false);
        let outside = alloc(&mut heap, &mut roots, true);
        assert!(attempt.owns(&heap, roots[fresh]));
        assert!(!attempt.owns(&heap, roots[older]));
        assert!(!attempt.owns(&heap, roots[outside]));
        assert!(!attempt.owns(&heap, int(3)), "an immediate is nobody's");
        // Enough allocations to open further chunks: each fresh object is told as the
        // attempt's own, whichever chunk it landed in.
        let many: Vec<usize> = (0..2_000)
            .map(|_| alloc(&mut heap, &mut roots, false))
            .collect();
        assert!(many.iter().all(|&h| attempt.owns(&heap, roots[h])));
        // Slice WS-J3b1: chunks back to back read as one range, so that the range of the last
        // hit — compiled `InAttempt` code's window — holds them all; here, alone in the heap, the
        // attempt's chunks follow each other.
        let ranges = &attempt.chunks.ranges;
        assert!(
            ranges.windows(2).all(|w| w[0].1 < w[1].0),
            "touching ranges joined: {ranges:x?}"
        );
        assert_eq!(ranges.len(), 1, "{ranges:x?}");
        assert!(
            many.iter().all(|&h| {
                let (lo, hi) = attempt.chunks.hint_range().unwrap();
                (lo..hi).contains(&roots[h].raw())
            }),
            "the window holds every fresh object"
        );
        // A collection moves every object and every chunk: the ranges are read again. Two
        // collections bring the objects back into the semispace they started in, where the
        // ranges read before the first one could cover an older object: never trusted.
        for _ in 0..2 {
            heap.collect(&mut [&mut roots]);
            assert!(attempt.owns(&heap, roots[fresh]));
            assert!(many.iter().all(|&h| attempt.owns(&heap, roots[h])));
            assert!(!attempt.owns(&heap, roots[older]));
            assert!(!attempt.owns(&heap, roots[outside]));
        }
        let before = attempt.chunks.clone();
        heap.collect(&mut [&mut roots]);
        heap.collect(&mut [&mut roots]);
        assert!(
            !attempt.owns(&heap, roots[older]),
            "read again, not {before:?}"
        );
        heap.end_attempt(WorkerId(0), id).unwrap();
        heap.discard_attempt(id).unwrap();
    }

    #[test]
    fn the_check_answers_the_scan_at_every_edge() {
        // Slice WS-J3a (ADR-036 D.3): the hint and the binary search answer exactly what the
        // linear scan they replaced answered — at every range's first and last word, its end and
        // the gaps, below the first range and above the last —, in three probe orders, so that the
        // hint stands on every range, on none and out of bounds; touching ranges (two chunks back
        // to back) included. An immediate whose word lies in a range is nobody's; no range holds
        // nothing; one range over the whole address space holds every reference; equality ignores
        // the hint.
        let scan = |ranges: &[(u64, u64)], addr: u64| {
            ranges
                .iter()
                .any(|&(start, end)| (start..end).contains(&addr))
        };
        let mut ranges = Vec::new();
        let mut at = 0x1_0000u64;
        for k in 0..1_000u64 {
            let len = 8 * (1 + (k * 37) % 64);
            ranges.push((at, at + len));
            at += len + if k % 3 == 0 { 0 } else { 8 * (1 + k % 8) };
        }
        let mut probes = vec![8, ranges[0].0 - 8, at, at + 8, !7_u64];
        for &(start, end) in &ranges {
            probes.extend([start - 8, start, end - 8, end]);
        }
        let mut set = ChunkRanges {
            ranges: ranges.clone(),
            stamp: None,
            hint: 0,
        };
        for order in 0..3 {
            let mut probes = probes.clone();
            match order {
                1 => probes.reverse(),
                2 => probes.sort_by_key(|p| p.wrapping_mul(0x9E37_79B9_7F4A_7C15)),
                _ => {}
            }
            for &p in &probes {
                let oop = Oop::from_address(p);
                assert_eq!(set.contains(oop), scan(&ranges, p), "{p:#x}, order {order}");
                assert!((set.hint as usize) < ranges.len(), "the hint in bounds");
            }
        }
        set.hint = 5_000;
        assert!(
            set.contains(Oop::from_address(ranges[999].0)),
            "a hint out of bounds"
        );
        assert_eq!(set.hint, 999, "a hit's range remembered");
        assert!(
            !set.contains(Oop::from_raw(ranges[999].0 | 1)),
            "an immediate"
        );
        assert!(!set.contains(Oop::NULL));
        let mut none = ChunkRanges::new();
        assert!(!none.contains(Oop::from_address(0x1_0000)), "no range");
        let mut all = ChunkRanges {
            ranges: vec![(8, u64::MAX)],
            stamp: None,
            hint: 0,
        };
        assert!(
            [8, 0x1_0000, !7_u64]
                .into_iter()
                .all(|p| all.contains(Oop::from_address(p)))
        );
        let other = ChunkRanges {
            hint: 17,
            ..set.clone()
        };
        assert_eq!(other, set, "equality ignores the hint");
    }

    #[test]
    fn the_test_answers_the_chunk_table_through_runs_layers_relabels_and_collections() {
        // Slice WS-J3a (ADR-036 D.3; ADR-019 B.8, C.2, C.6, J.7; ADR-020 B.2, C.6): over a real
        // heap, after every step of a transaction's life — runs that detach and attach its labels
        // again (the heap continuing each label's chunk, so the hint keeps standing on a range
        // that grows), another process's committed allocations between the runs, objects
        // allocated `outside_attempt`, layers opened, merged (a relabel into the enclosing label)
        // and discarded, collections between two tests, a member's establishment on another
        // worker relabelling into the record's label (`invalidate`), and the commit's relabel
        // into committed state — `owns` and `owns_innermost` answer for every object what the
        // chunk table answers (`Heap::attempt_of`): a label of the record, the innermost label.
        // The record's ranges stay few.
        use mt_core::{ClassIndex, WorkerId};
        use mt_heap::{AllocRequest, HeapConfig, RootSet};
        let (w0, w1) = (WorkerId(0), WorkerId(1));
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 14,
            max_words: 1 << 22,
            workers: 2,
            ..HeapConfig::default()
        });
        let mut roots = RootSet::new();
        let class = ClassIndex::new(1).unwrap();
        let alloc = |heap: &mut Heap, roots: &mut RootSet, len: usize, outside: bool| {
            let mut request = AllocRequest::pointers(class, len);
            if outside {
                request = request.outside_attempt();
            }
            let worker = heap.worker();
            let oop = heap.alloc(worker, roots, request).unwrap();
            roots.push(oop);
            roots.len() - 1
        };
        // The executor's attach and detach (`Interpreter::attach_attempt`, `detach_attempt`).
        let attach = |heap: &mut Heap, attempt: &Attempt| {
            let worker = heap.worker();
            heap.begin_attempt(worker, attempt.id);
            for layer in &attempt.layers {
                heap.begin_nested_attempt(worker, layer.label);
            }
        };
        let detach = |heap: &mut Heap, attempt: &Attempt| {
            let worker = heap.worker();
            for layer in attempt.layers.iter().rev() {
                heap.end_attempt(worker, layer.label).unwrap();
            }
            heap.end_attempt(worker, attempt.id).unwrap();
        };
        let agree = |heap: &Heap, roots: &RootSet, attempt: &mut Attempt, what: &str| {
            let labels: Vec<AttemptId> = std::iter::once(attempt.id)
                .chain(attempt.layers.iter().map(|l| l.label))
                .collect();
            let innermost = attempt.innermost_label();
            for k in 0..roots.len() {
                let oop = roots[k];
                if !oop.is_reference() {
                    continue;
                }
                let label = heap.attempt_of(oop);
                assert_eq!(
                    attempt.owns(heap, oop),
                    label.is_some_and(|l| labels.contains(&l)),
                    "{what}: owns of object {k} (label {label:?})"
                );
                assert_eq!(
                    attempt.owns_innermost(heap, oop),
                    label == Some(innermost),
                    "{what}: owns_innermost of object {k}"
                );
            }
            assert!(!attempt.owns(heap, int(7)), "{what}: an immediate");
        };
        for _ in 0..8 {
            alloc(&mut heap, &mut roots, 3, false);
        }
        let id = AttemptId(100);
        let mut attempt = Attempt::new(id, boundary(), id.0, 0, 0, EntryCheckpoint::default());
        heap.begin_attempt(w0, id);
        let mut next_label = 101u64;
        for run in 0..48u64 {
            // The run: allocations of the innermost label, some outside the attempt.
            for k in 0..(1 + run % 5) {
                let len = 2 + ((run * 7 + k) % 40) as usize;
                alloc(&mut heap, &mut roots, len, k == 2);
            }
            agree(&heap, &roots, &mut attempt, &format!("run {run}"));
            match run % 8 {
                // A layer opened: its label above the record's.
                1 | 4 if attempt.layers.len() < 2 => {
                    let label = AttemptId(next_label);
                    next_label += 1;
                    heap.begin_nested_attempt(w0, label);
                    attempt.push_layer(layer(label, attempt.entry_marks()));
                }
                // The innermost layer merged: relabelled into the enclosing label.
                3 if !attempt.layers.is_empty() => {
                    let merged = attempt.pop_layer().expect("a layer");
                    heap.end_attempt(w0, merged.label).unwrap();
                    let into = attempt.innermost_label();
                    heap.commit_attempt(merged.label, Some(into)).unwrap();
                }
                // The innermost layer discarded.
                6 if !attempt.layers.is_empty() => {
                    let discarded = attempt.pop_layer().expect("a layer");
                    heap.end_attempt(w0, discarded.label).unwrap();
                    heap.discard_attempt(discarded.label).unwrap();
                }
                // A collection between two tests.
                5 => heap.collect(&mut [&mut roots]),
                _ => {}
            }
            agree(
                &heap,
                &roots,
                &mut attempt,
                &format!("after run {run}'s step"),
            );
            // The run ends; another process allocates committed objects; the next run begins.
            detach(&mut heap, &attempt);
            alloc(&mut heap, &mut roots, 5, false);
            attach(&mut heap, &attempt);
        }
        assert!(
            attempt.chunks.len() <= 12,
            "few ranges after 48 runs: {}",
            attempt.chunks.len()
        );
        // A member's establishment on worker 1 relabels its label into the record's, advancing
        // worker 1's stamp only: the record reads its ranges again once invalidated (ADR-020
        // C.6, A.5 as amended by WS-A11.2).
        while let Some(open) = attempt.pop_layer() {
            heap.end_attempt(w0, open.label).unwrap();
            heap.commit_attempt(open.label, Some(attempt.innermost_label()))
                .unwrap();
        }
        let member = AttemptId(next_label);
        let mut h1 = heap.shared().clone().attach(w1);
        let mut roots1 = RootSet::new();
        let k = heap.idle(&mut [&mut roots], || {
            h1.begin_member_attempt(w1, member);
            let k = alloc(&mut h1, &mut roots1, 3, false);
            h1.end_attempt(w1, member).unwrap();
            h1.commit_attempt(member, Some(id)).unwrap();
            k
        });
        drop(h1);
        attempt.chunks.invalidate();
        assert!(
            attempt.owns(&heap, roots1[k]),
            "the member's object, after the invalidation"
        );
        agree(
            &heap,
            &roots,
            &mut attempt,
            "after the member's establishment",
        );
        // The commit: relabelled into committed state, the record's ranges cleared.
        heap.end_attempt(w0, id).unwrap();
        heap.commit_attempt(id, None).unwrap();
        attempt.chunks.clear();
        attempt.chunks.invalidate();
        for k in 0..roots.len() {
            assert!(!attempt.owns(&heap, roots[k]), "committed: nobody's");
        }
    }

    /// A layer of `label` with `marks`, as `atomicNestedRun`'s entry builds it.
    fn layer(label: AttemptId, marks: LayerMarks) -> Layer {
        Layer {
            marks,
            label,
            chunks: ChunkRanges::new(),
            boundary: boundary(),
            checkpoint: EntryCheckpoint::default(),
            reserved: Oop::NULL,
            spare: Oop::NULL,
        }
    }

    #[test]
    fn the_two_predicates_tell_the_labels_of_the_record_and_its_layers_apart() {
        // ADR-020 B.2, "Ownership inside layers" (WS-T3.1): `owns` recognises an object of any
        // label of the record — the attempt's or an open layer's —, `owns_innermost` only the
        // innermost label's; a merge's relabel moves the inner layer's objects to the enclosing
        // label, whose ranges are read again (the relabel stamp, A.5); a collection moves
        // everything and every range is read again; objects allocated before the attempt or
        // outside it belong to no label.
        use mt_core::{ClassIndex, WorkerId};
        use mt_heap::{AllocRequest, HeapConfig, RootSet};
        let w = WorkerId(0);
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 14,
            max_words: 1 << 20,
            ..HeapConfig::default()
        });
        let mut roots = RootSet::new();
        let class = ClassIndex::new(1).unwrap();
        let alloc = |heap: &mut Heap, roots: &mut RootSet, outside: bool| {
            let mut request = AllocRequest::pointers(class, 3);
            if outside {
                request = request.outside_attempt();
            }
            let oop = heap.alloc(w, roots, request).unwrap();
            roots.push(oop);
            roots.len() - 1
        };
        let older = alloc(&mut heap, &mut roots, false);
        let (outer, l1, l2) = (AttemptId(20), AttemptId(21), AttemptId(22));
        heap.begin_attempt(w, outer);
        let mut attempt =
            Attempt::new(outer, boundary(), outer.0, 0, 0, EntryCheckpoint::default());
        let a = alloc(&mut heap, &mut roots, false);
        heap.begin_nested_attempt(w, l1);
        attempt.push_layer(layer(l1, attempt.entry_marks()));
        let b = alloc(&mut heap, &mut roots, false);
        heap.begin_nested_attempt(w, l2);
        attempt.push_layer(layer(l2, attempt.entry_marks()));
        let c = alloc(&mut heap, &mut roots, false);
        let outside = alloc(&mut heap, &mut roots, true);
        assert_eq!(attempt.innermost_label(), l2);
        for _ in 0..2 {
            for (object, any, innermost) in [
                (a, true, false),
                (b, true, false),
                (c, true, true),
                (older, false, false),
                (outside, false, false),
            ] {
                assert_eq!(attempt.owns(&heap, roots[object]), any, "owns {object}");
                assert_eq!(
                    attempt.owns_innermost(&heap, roots[object]),
                    innermost,
                    "owns_innermost {object}"
                );
            }
            heap.collect(&mut [&mut roots]);
        }
        assert!(!attempt.owns(&heap, int(3)) && !attempt.owns_innermost(&heap, int(3)));
        // The merge of l2 into l1: detached, relabelled; l1's objects are the innermost now.
        heap.end_attempt(w, l2).unwrap();
        assert!(
            heap.commit_attempt(l2, Some(l1))
                .is_ok_and(|moved| moved >= 1)
        );
        let merged = attempt.pop_layer().expect("l2");
        assert_eq!(merged.label, l2);
        assert_eq!(attempt.innermost_label(), l1);
        assert!(
            attempt.owns_innermost(&heap, roots[c]),
            "relabelled into l1"
        );
        assert!(attempt.owns_innermost(&heap, roots[b]));
        assert!(!attempt.owns_innermost(&heap, roots[a]));
        // The discard of l1: its objects (b, and c merged into it) belong to no label any more;
        // without a layer both predicates are the attempt's own.
        heap.end_attempt(w, l1).unwrap();
        heap.discard_attempt(l1).unwrap();
        attempt.pop_layer().expect("l1");
        assert_eq!(attempt.innermost_label(), outer);
        assert!(attempt.owns(&heap, roots[a]) && attempt.owns_innermost(&heap, roots[a]));
        assert!(!attempt.owns(&heap, roots[older]));
        assert!(attempt.pop_layer().is_none());
        heap.end_attempt(w, outer).unwrap();
        heap.discard_attempt(outer).unwrap();
    }

    #[test]
    fn the_entries_of_released_segments_are_the_first_ones() {
        // ADR-028 D.3: a chain's segments are released in order, and their entries stay in the log. What they have
        // written is established, so their old contents count for nobody who asks what the process holds.
        let mut attempt = Attempt::new(
            AttemptId(30),
            boundary(),
            30,
            0,
            0,
            EntryCheckpoint::default(),
        );
        for (segment, writes) in [(31, 2), (32, 0), (33, 3)] {
            attempt.push_layer(layer(AttemptId(segment), attempt.entry_marks()));
            for slot in 0..writes {
                let object = int(segment as i64);
                let unit = Location::Slot { object, slot };
                assert!(attempt.undo.log(unit, Undone::Oop(int(1)), hash));
            }
        }
        for (released, entries) in [(0, 0), (1, 2), (2, 2), (3, 5)] {
            attempt.chain.released = released;
            assert_eq!(attempt.released_entries(), entries, "{released} released");
            let mut displaced = 0;
            attempt.for_each_displaced(&mut |_| displaced += 1);
            assert_eq!(displaced, 5 - entries, "{released} released");
        }
    }

    #[test]
    fn layers_keep_their_marks_their_quota_and_their_filter() {
        // ADR-020 B.2 (WS-T3.1): a layer's marks become the record's while it is the innermost;
        // quota charges coalesce only above the innermost layer's mark, so its discard credits
        // back exactly its own and a merge leaves them to the enclosing layer; the undo filter is
        // cleared at the layer's entry — a unit the attempt logged is logged again — and at its
        // exit and by a truncation, so the enclosing layer logs a unit again whose only entry the
        // discard dropped.
        let (one, two) = (LeaseIdx::new(1, 0), LeaseIdx::new(2, 0));
        let mut attempt = Attempt::new(
            AttemptId(30),
            boundary(),
            30,
            0,
            0,
            EntryCheckpoint::default(),
        );
        let unit = Location::Slot {
            object: int(10),
            slot: 1,
        };
        assert!(attempt.undo.log(unit, Undone::Oop(int(1)), hash));
        attempt.quota.charge(one, 10);
        attempt.after_commit.push(int(2));
        let marks = attempt.entry_marks();
        assert_eq!(
            marks,
            LayerMarks {
                undo: 1,
                redo: 0,
                reads: 0,
                after_commit: 1,
                grants: 0,
                quota: 1,
                temporaries: 0
            }
        );
        attempt.push_layer(layer(AttemptId(31), marks));
        assert_eq!(attempt.marks, marks);
        assert!(
            attempt.undo.log(unit, Undone::Oop(int(4)), hash),
            "logged again in the layer's segment"
        );
        attempt.quota.charge(one, 5);
        attempt.quota.charge(two, 1);
        attempt.quota.charge(one, 3);
        assert_eq!(
            attempt.quota.charges().collect::<Vec<_>>(),
            [(one, 10), (one, 8), (two, 1)],
            "the layer's charges stay entries of their own"
        );
        assert_eq!(
            attempt
                .quota
                .charges_above(marks.quota as usize)
                .collect::<Vec<_>>(),
            [(one, 8), (two, 1)]
        );
        // A nested layer, then its discard: its segment truncated, its charges dropped.
        let inner = attempt.entry_marks();
        attempt.push_layer(layer(AttemptId(32), inner));
        attempt.quota.charge(two, 6);
        let other = Location::Slot {
            object: int(11),
            slot: 0,
        };
        assert!(attempt.undo.log(other, Undone::Oop(int(5)), hash));
        {
            let _zone = mt_core::no_alloc::NoAllocZone::enter();
            attempt.undo.truncate(inner.undo as usize);
            attempt.quota.truncate(inner.quota as usize);
            assert_eq!(attempt.pop_layer().map(|l| l.label), Some(AttemptId(32)));
        }
        assert_eq!(attempt.marks, marks, "the enclosing layer's marks again");
        assert!(
            attempt.undo.log(other, Undone::Oop(int(5)), hash),
            "the dropped entry's unit is logged again"
        );
        attempt.quota.charge(two, 2);
        assert_eq!(
            attempt.quota.charges().collect::<Vec<_>>(),
            [(one, 10), (one, 8), (two, 3)],
            "coalesced above the enclosing layer's mark again"
        );
        // The outermost layer's merge: its charges stay, and coalesce with the attempt's from now
        // on; the marks are zero again.
        assert!(attempt.pop_layer().is_some());
        assert_eq!(attempt.marks, LayerMarks::default());
        attempt.quota.charge(one, 1);
        assert_eq!(
            attempt.quota.charges().collect::<Vec<_>>(),
            [(one, 11), (one, 8), (two, 3)]
        );
        assert_eq!(attempt.quota.charged(one), 19);
        attempt.quota.clear();
        attempt.quota.charge(one, 1);
        assert_eq!(attempt.quota.len(), 1);
    }

    #[test]
    fn a_layers_unspent_reservation_is_kept_by_the_layer_enclosing_it() {
        // ADR-020 F.5: the spare a layer entered now would reuse lies in the innermost layer, or
        // in the attempt for an outermost layer; the layers' reservations and spares and the
        // attempt's spare are roots (M).
        let mut attempt = Attempt::new(
            AttemptId(40),
            boundary(),
            40,
            0,
            0,
            EntryCheckpoint::default(),
        );
        *attempt.spare_slot() = int(1);
        assert_eq!(attempt.nested_spare, int(1));
        let marks = attempt.entry_marks();
        attempt.push_layer(Layer {
            reserved: int(2),
            ..layer(AttemptId(41), marks)
        });
        *attempt.spare_slot() = int(3);
        assert_eq!(attempt.layers[0].spare, int(3));
        assert_eq!(attempt.nested_spare, int(1));
        let mut seen = Vec::new();
        attempt.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(2), int(3), int(1)]);
        let closed = attempt.pop_layer().expect("the layer");
        *attempt.spare_slot() = closed.reserved;
        assert_eq!(attempt.nested_spare, int(2));
    }

    #[test]
    fn the_written_objects_are_the_logs_targets_each_once_without_runtime_storage() {
        // ADR-T01 F row H2 (T11; slice tessera-hood-tx-float): the undo log's targets in logging
        // order, then the redo buffer's, each object once however many units it wrote; a
        // runtime-protected object (tag 0: an older Context, a SharedStorage's storage, a class
        // object) and a `var` binding are left out, and so is an object the attempt or an open
        // layer allocated, logged by a layer's store; immediates are no target. A collection
        // between the writes and the reading changes nothing but the addresses.
        use mt_core::{ClassIndex, WorkerId};
        use mt_heap::{AllocRequest, HeapConfig, RootSet, Roots, Visit};
        struct Record<'a>(&'a mut Attempt);
        impl Roots for Record<'_> {
            fn trace(&mut self, _: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
                self.0.trace(visitor);
            }
        }
        let w = WorkerId(0);
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 14,
            max_words: 1 << 20,
            ..HeapConfig::default()
        });
        let mut roots = RootSet::new();
        let class = ClassIndex::new(1).unwrap();
        let alloc = |heap: &mut Heap, roots: &mut RootSet, tag: Tag| {
            let request = AllocRequest::pointers(class, 3).with_tag(tag);
            let oop = heap.alloc(w, roots, request).unwrap();
            roots.push(oop);
            roots.len() - 1
        };
        let owned = Tag(7);
        let (a, b, shared) = (
            alloc(&mut heap, &mut roots, owned),
            alloc(&mut heap, &mut roots, owned),
            alloc(&mut heap, &mut roots, Tag(2)),
        );
        let (context, storage, binding) = (
            alloc(&mut heap, &mut roots, Tag::RUNTIME),
            alloc(&mut heap, &mut roots, Tag::RUNTIME),
            alloc(&mut heap, &mut roots, Tag(2)),
        );
        let (outer, inner) = (AttemptId(30), AttemptId(31));
        heap.begin_attempt(w, outer);
        let mut attempt =
            Attempt::new(outer, boundary(), outer.0, 0, 0, EntryCheckpoint::default());
        let fresh = alloc(&mut heap, &mut roots, owned);
        heap.begin_nested_attempt(w, inner);
        attempt.push_layer(layer(inner, attempt.entry_marks()));
        let slot = |object: usize, slot: usize| Location::Slot {
            object: roots[object],
            slot,
        };
        let logged = [
            slot(b, 0),
            slot(context, 2),
            slot(a, 1),
            slot(b, 1),
            Location::Cell {
                storage: roots[storage],
                index: 0,
            },
            slot(fresh, 0),
            Location::Slot {
                object: int(4),
                slot: 0,
            },
        ];
        for location in logged {
            attempt.undo.log(location, Undone::Oop(int(0)), hash);
        }
        for location in [
            slot(shared, 0),
            slot(a, 2),
            Location::Binding {
                binding: roots[binding],
            },
            slot(shared, 1),
        ] {
            attempt.redo.put_layered(&heap, location, int(9), None, 0);
        }
        let expect = |roots: &RootSet| vec![roots[b], roots[a], roots[shared]];
        let mut written = Vec::new();
        attempt.written_objects(&heap, &mut written);
        assert_eq!(written, expect(&roots));
        let mut traced: [&mut dyn Roots; 2] = [&mut roots, &mut Record(&mut attempt)];
        heap.collect(&mut traced);
        written.clear();
        attempt.written_objects(&heap, &mut written);
        assert_eq!(
            written,
            expect(&roots),
            "after a collection moved everything"
        );
        // Without the layer the attempt's own object is still its own.
        heap.end_attempt(w, inner).unwrap();
        heap.discard_attempt(inner).unwrap();
        attempt.pop_layer().expect("the layer");
        written.clear();
        attempt.written_objects(&heap, &mut written);
        assert_eq!(written, expect(&roots), "its own object stays out");
        heap.end_attempt(w, outer).unwrap();
        heap.discard_attempt(outer).unwrap();
        let mut empty = Attempt::new(
            AttemptId(32),
            boundary(),
            32,
            0,
            0,
            EntryCheckpoint::default(),
        );
        written.clear();
        empty.written_objects(&heap, &mut written);
        assert!(written.is_empty(), "no entry, no object");
    }

    #[test]
    fn owned_reads_keep_each_object_once_in_the_order_of_its_first_read() {
        // ADR-T01 F row H14 (ADR-019 B.3, C.12 as amended; slice tessera-hood-readset): an object
        // read again — at once, after others, under a hash it shares with another object — is kept
        // once, at its first read; nothing is recorded before `begin` asks for it (the mode tests
        // `recording` first), and `begin` is idempotent.
        let obj = |a: u64| Oop::from_address(0x1000 + 8 * a);
        let mut reads = OwnedReads::default();
        assert!(!reads.recording() && reads.is_empty());
        reads.begin();
        reads.begin();
        assert!(reads.recording());
        // `a` and `c` share the identity hash 7: the chain tells them apart.
        let (a, b, c) = (obj(1), obj(2), obj(3));
        for (oop, hash) in [
            (a, 7),
            (a, 7),
            (b, 9),
            (c, 7),
            (a, 7),
            (b, 9),
            (c, 7),
            (a, 7),
        ] {
            reads.record(oop, hash).unwrap();
        }
        assert_eq!(reads.objects(), [a, b, c]);
        assert_eq!(reads.len(), 3);
        // A left-out object passes the filter without being recorded, and filters its next read:
        // the mode's decision for an object does not change while the filter remembers it.
        reads.pass(obj(4));
        assert!(reads.is_last(obj(4)));
        reads.record(obj(4), 11).unwrap();
        assert_eq!(reads.objects(), [a, b, c]);
        reads.record(obj(5), 11).unwrap();
        assert_eq!(reads.objects(), [a, b, c, obj(5)]);
    }

    #[test]
    fn owned_reads_stay_valid_when_a_collection_moves_the_objects() {
        // ADR-T01 F row H14 (slice tessera-hood-readset): a moving collection rewrites the
        // recorded oops in place through `trace`; the index is keyed by identity hashes, which do
        // not move, so a read of a moved object finds it recorded, and the address it left — now
        // another object's — is no hit: the last-object filter is forgotten at the trace.
        let obj = |a: u64| Oop::from_address(0x1000 + 8 * a);
        let mut attempt = Attempt::new(
            AttemptId(50),
            boundary(),
            50,
            0,
            0,
            EntryCheckpoint::default(),
        );
        attempt.owned_reads.begin();
        let (a, b) = (obj(1), obj(2));
        attempt.owned_reads.record(a, 3).unwrap();
        attempt.owned_reads.record(b, 4).unwrap();
        // The collection moves `a` to 10 and `b` to 11, and another object takes `b`'s address.
        let moved = |o: Oop| {
            if o == a {
                obj(10)
            } else if o == b {
                obj(11)
            } else {
                o
            }
        };
        let mut seen = Vec::new();
        attempt.trace(&mut |o| {
            seen.push(*o);
            *o = moved(*o);
        });
        assert!(
            seen.contains(&a) && seen.contains(&b),
            "the reads are roots"
        );
        assert_eq!(attempt.owned_reads.objects(), [obj(10), obj(11)]);
        assert!(
            !attempt.owned_reads.is_last(b),
            "the filter forgot the old address"
        );
        // The moved objects are found under their hashes; the newcomer at `b`'s old address is not
        // taken for `b`.
        attempt.owned_reads.record(obj(11), 4).unwrap();
        attempt.owned_reads.record(obj(10), 3).unwrap();
        attempt.owned_reads.record(b, 5).unwrap();
        assert_eq!(attempt.owned_reads.objects(), [obj(10), obj(11), b]);
    }

    #[test]
    fn owned_reads_stay_across_a_layer_and_go_with_the_record() {
        // ADR-T01 F row H14 (slice tessera-hood-readset): an `atomicNested:` layer's end keeps the
        // reads made inside it — merged or discarded, a read stays observed — and forgets the last
        // object asked about, which may lie in a discarded chunk; a retry's record, made afresh,
        // starts without recording (B.6).
        let obj = |a: u64| Oop::from_address(0x1000 + 8 * a);
        let mut attempt = Attempt::new(
            AttemptId(60),
            boundary(),
            60,
            0,
            0,
            EntryCheckpoint::default(),
        );
        attempt.owned_reads.begin();
        attempt.owned_reads.record(obj(1), 1).unwrap();
        let marks = attempt.entry_marks();
        attempt.push_layer(layer(AttemptId(61), marks));
        attempt.owned_reads.record(obj(2), 2).unwrap();
        attempt.owned_reads.pass(obj(3));
        attempt.pop_layer().expect("the layer");
        assert_eq!(attempt.owned_reads.objects(), [obj(1), obj(2)]);
        assert!(!attempt.owned_reads.is_last(obj(3)));
        let next = Attempt::new(
            AttemptId(62),
            boundary(),
            62,
            0,
            0,
            EntryCheckpoint::default(),
        )
        .retrying(attempt.age, 1);
        assert!(!next.owned_reads.recording() && next.owned_reads.is_empty());
    }

    // The model-based fuzz of the WS-K74 review (ADR-019 C.2 as the slice amends it): writes
    // through `log` and `try_log`, segment boundaries, discards, merges, commits, collections and
    // appends in random order over pools of units clustered on a few filter ways; after every step
    // the entries equal a model's — each unit once since the floor, appended entries as appended
    // —, and the filter and the spill hold their invariants. The seed count keeps `cargo test`
    // within a second or two; `MT_SPILL_FUZZ_SEEDS` raises it (the review ran 40 000).

    /// The fuzz's generator, xorshift64.
    struct FuzzRng(u64);

    impl FuzzRng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn below(&mut self, n: usize) -> usize {
            (self.next() % n.max(1) as u64) as usize
        }
    }

    /// The seeds a fuzz test runs: `MT_SPILL_FUZZ_SEEDS`, or `default`.
    fn fuzz_seeds(default: u64) -> u64 {
        std::env::var("MT_SPILL_FUZZ_SEEDS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    }

    fn fuzz_way(location: Location) -> usize {
        filter_way(hash(location.object()), unit_of(location))
    }

    /// The log against the model `m` with floor `f`: the entries equal; while the filter is exact,
    /// every way remembers a unit of its own way logged since the floor, every listed number is an
    /// entry since the floor whose way its tag and the mask hold, and every entry since the floor
    /// is remembered or listed.
    fn fuzz_check(log: &UndoLog, m: &[UndoEntry], f: usize, ctx: &str) {
        assert_eq!(log.entries, m, "{ctx}: entries");
        assert_eq!(log.floor, f, "{ctx}: floor");
        let n = m.len();
        if let UndoDedup::Filter { spilled } = log.dedup {
            let s = usize::from(spilled);
            assert!(s <= UNDO_SPILL);
            for (w, location) in log.filter.iter().enumerate() {
                if let Some(location) = location {
                    assert_eq!(fuzz_way(*location), w, "{ctx}");
                    assert!(
                        m[f..].iter().any(|e| e.location == *location),
                        "{ctx}: way {w} remembers a unit not logged since the floor"
                    );
                }
            }
            for p in 0..s {
                let k = log.spill[p] as usize;
                assert!(
                    (f..n).contains(&k),
                    "{ctx}: spill {p} names {k} (floor {f})"
                );
                let w = usize::from(log.spill_ways[p]);
                assert_eq!(w, fuzz_way(m[k].location), "{ctx}: tag {p}");
                assert_ne!(log.filter[w], None, "{ctx}: a listed way is remembered");
                assert_ne!(log.spill_mask & (1 << w), 0, "{ctx}: mask");
            }
            for (k, entry) in m.iter().enumerate().skip(f) {
                let named = log.filter[fuzz_way(entry.location)] == Some(entry.location);
                let listed = log.spill[..s].iter().any(|&j| j as usize == k);
                assert!(
                    named || listed,
                    "{ctx}: entry {k} neither remembered nor listed"
                );
            }
        }
    }

    #[test]
    fn the_undo_log_matches_a_model_under_random_writes_floors_and_appends() {
        let mut by_way: Vec<Vec<Location>> = vec![Vec::new(); UNDO_FILTER_WAYS];
        for object in 1..40i64 {
            for slot in 0..2000usize {
                let location = slot_of(object, slot);
                by_way[fuzz_way(location)].push(location);
            }
        }
        for seed in 1..=fuzz_seeds(2000) {
            let mut rng = FuzzRng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
            let nways = [1usize, 2, 3, 5, 8, 16, 64][rng.below(7)];
            let ways: Vec<usize> = (0..nways).map(|_| rng.below(UNDO_FILTER_WAYS)).collect();
            let pool: Vec<Location> = (0..2 + rng.below(80))
                .map(|_| {
                    let w = ways[rng.below(ways.len())];
                    by_way[w][rng.below(by_way[w].len().min(400))]
                })
                .collect();
            let mut log = UndoLog::new();
            let mut m: Vec<UndoEntry> = Vec::new();
            let mut f = 0usize;
            let mut stamp = 0i64;
            for step in 0..400 {
                let ctx = format!("seed {seed} step {step}");
                let op = rng.below(100);
                if op < 70 {
                    let location = pool[rng.below(pool.len())];
                    stamp += 1;
                    let old = Undone::Oop(int(stamp));
                    let present = m[f..].iter().any(|e| e.location == location);
                    let added = if rng.below(2) == 0 {
                        log.log(location, old, hash)
                    } else {
                        log.try_log(location, old, hash).unwrap()
                    };
                    assert_eq!(added, !present, "{ctx}: {location:?}");
                    if !present {
                        m.push(UndoEntry { location, old });
                    }
                } else if op < 76 {
                    log.clear_filter();
                    f = m.len();
                } else if op < 82 {
                    let len = rng.below(m.len() + 3);
                    log.truncate(len);
                    m.truncate(len);
                    f = m.len();
                } else if op < 86 {
                    let len = rng.below(m.len() + 3);
                    let dropped = pool[rng.below(pool.len())].object();
                    log.retain_from(len, |e| e.location.object() != dropped);
                    let from = len.min(m.len());
                    let tail: Vec<UndoEntry> = m[from..]
                        .iter()
                        .copied()
                        .filter(|e| e.location.object() != dropped)
                        .collect();
                    m.truncate(from);
                    m.extend(tail);
                    f = m.len();
                } else if op < 88 {
                    log.clear();
                    m.clear();
                    f = 0;
                } else if op < 93 {
                    log.trace(&mut |_| {});
                } else {
                    // An established member's log appended.
                    let extra: Vec<UndoEntry> = (0..rng.below(6))
                        .map(|_| {
                            stamp += 1;
                            UndoEntry {
                                location: pool[rng.below(pool.len())],
                                old: Undone::Oop(int(stamp)),
                            }
                        })
                        .collect();
                    log.append(&extra);
                    m.extend(extra);
                }
                fuzz_check(&log, &m, f, &ctx);
            }
        }
    }
}
