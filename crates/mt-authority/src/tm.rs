//! TL2 over shared storage (ADR-019 D, B.9, A.1; §3.3–3.4, §16.3, §16.5, §16.7.1–16.7.2,
//! §4.15.6; ADR-006 "TL2-hybrid transactional memory"): an attempt's transactional reads and
//! writes of shared locations, its commit, and the vocabulary they share — the locations a mode's
//! accesses name ([`Location`]), what an attempt keeps of its shared reads and writes
//! ([`ReadSet`], [`RedoBuffer`]) and why an attempt must retry ([`Conflict`]).
//!
//! Slice M5.0 declared the types; **WS-T2.1 built the bodies over `SharedStorage` cells**
//! (D.2–D.6): [`Tx::read`] with the attempt's own redo first, the lazy clock and D.3's
//! sample-first extension, [`Tx::write`] into the redo buffer, and [`Tx::commit`] with older wins
//! (B.9) and releases at `max(wv, v + 1)`. **WS-T2.2 brings region 0 under the same calls** (D.1,
//! D.7): a `var` binding's `VALUE` under the binding's inline `OREC` ([`Location::Binding`]), a
//! region-0 object's or class-side `var` slot under its stripe, and a byte or word object's 64-bit
//! unit under its stripe ([`Tx::read_unit`], [`Tx::write_unit`]); a commit locks every distinct
//! orec once. WS-T1.2 drives them from the attempt.
//!
//! # The caller
//!
//! The attempt record is `mt_process::attempt::Attempt` (B.3), which this crate cannot name: a
//! [`Tx`] borrows the four fields the TM reads and writes — the transaction's `age`, the read
//! version `rv`, the read set `reads` and the redo buffer `redo` — for the duration of one
//! access or one commit. `InAttempt`'s shared accessors (WS-T1.2) build one per call, the fields
//! being disjoint borrows of the record:
//!
//! ```text
//! let a = &mut *self.attempt;
//! let mut tx = tm::Tx::new(a.age, &mut a.rv, &mut a.reads, &mut a.redo);
//! tx.read(tables, heap, location)             // AccessMode::read_shared
//! tx.write(heap, location, value)             // AccessMode::write_shared, after the caller's checks
//! tx.commit(tables, heap)                     // the boundary frame, B.5 step 3
//! ```
//!
//! An attempt's entry samples its read version with [`read_version`] (B.4 step 2: `rv := GVC`,
//! SeqCst); a retry (B.6) begins the next attempt with [`Tx::begin`] — the logs dropped, `rv`
//! sampled afresh, the same age (A.1).
//!
//! # The contract
//!
//! - **[`Tx::read`]** answers the value of a shared location in the attempt's view, one event of
//!   the view's serialization (D.3). It never touches an orec but to load it, holds nothing, and
//!   allocates only to grow the read set.
//! - **[`Tx::write`]** buffers a value for a shared location (D.4): no orec is touched before the
//!   commit, and later reads in the attempt answer the buffered value. **The caller validates the
//!   value** for repeated sharing (`BoundaryViolation` inside the attempt) **and checks the
//!   authority** (`OwnershipError`, `AccessSuspended`) first — the mode's caller, as for
//!   `Plain`: the shared primitives of `mt-facilities` (`sharedAtPut`), the barrier for slots.
//! - **[`Tx::commit`]** publishes the redo buffer atomically (D.5) or answers why it cannot. An
//!   empty buffer commits at the last `rv` sample with no lock, no tick and no validation (the
//!   reads describe one state, D.3). Otherwise the commit is **one step that neither allocates
//!   nor reaches a safepoint** (D.6; debug builds enter a `NoAllocZone` around it), so the caller
//!   runs it inside one interpreter step, and **B.10's code-epoch comparison is the caller's**,
//!   made in the same step just before: a code change runs behind a world stop, which cannot fall
//!   inside the step, so the epoch cannot change between the caller's comparison and the commit's
//!   validation. After `commit` answers — success or not — both logs are empty.
//! - **[`Tx::discard`]** drops the read set and the redo buffer without allocating: the rollback
//!   of B.6 step 2 and B.7 (§27.6.8; the record keeps a log's capacity up to [`KEPT_ENTRIES`]
//!   entries and frees a larger one, ADR-019 M).
//!
//! **What an error means.** Every function answers a `ModeFault`, the vocabulary the access
//! modes speak:
//!
//! - `ModeFault::Conflict(c)` — the attempt **must retry** (B.6): `Interpreter::retry_attempt`
//!   with `RetryWait::None`, which drops every frame above the boundary without running cleanups,
//!   rolls back (this module's part: [`Tx::discard`]), backs off (B.9) and begins a new attempt
//!   under the same age. It is internal conflict recovery, never an application exception, a
//!   cancellation or a callback (§16.5, §4.16.6; F-34.3-090), and **never the authority refill
//!   that `Denied::Retry` means**: re-executing the instruction would re-read the same
//!   inconsistent view. Since WS-T1.2 the barrier answers a conflict as
//!   `AccessFault::Conflict`, which the interpreter's `raise_fault` turns into the retry (region-0
//!   slots, bindings and units since WS-T2.2), and the shared primitives of `mt-facilities` retry
//!   on it (their `mode_failed`'s conflict arm); the boundary frame retries on a failed commit.
//!   [`Conflict`] says which kind it was.
//! - `ModeFault::Cell(e)` — the cell protocol refused, as in ordinary execution: `Bounds` (no
//!   such cell, or a location this slice's TM does not cover yet), `Corrupt` (an orec that is not a
//!   state word, or that is held by nobody, D.6). The shared primitive fails into its method body,
//!   as `Plain`'s does; nothing was published.
//!
//! # Memory ordering (D.2–D.3), and where it rests on the spike
//!
//! Every access the protocol makes to an orec, to a cell's value and to [`GVC`] is sequentially
//! consistent (`SharedHeap::slot_seqcst`, `set_slot_seqcst`, `compare_exchange_slot`, the
//! clock's `fetch_add` and `fetch_max`), so all of them lie in the single total order `S` of
//! SeqCst operations, consistent with every thread's program order. Every claim below is about
//! positions in `S`. The orderings are the measured spike's (`spikes/versioned-cell`,
//! `RESULTS.md` "What was built" and (6), "Memory ordering"): on arm64 with `rcpc` an acquire load
//! compiles to `ldapr` (RCpc), which an earlier `stlr` may pass, so the first orec load must be
//! SeqCst (`ldar`, RCsc) or store buffering fails; the spike's strong-isolation test, its negative
//! control and the SB litmus ((5), (6f)) pass with these orderings, and `mt-conformance`'s
//! `tx_stress` and `shared_cells` repeat them over this module.
//!
//! - **An ordinary access is one linearizable event (§3.3; D.2).** A read loads the orec, waits
//!   while it is `TxLocked`, loads the value and reloads the orec, retrying on any change; a
//!   writer locks the orec by CAS before it stores and releases a strictly larger version after
//!   (`Unlocked(max(GVC, v) + 1)`, `Unlocked(max(wv, v + 1))`, `Unlocked(max(GVC, saved) + 1)`), so
//!   a read whose two orec loads agree saw no store between them. The one release that reuses a
//!   version — a failed commit's `Unlocked(v)` — follows no store of the value, so it hides
//!   nothing. A reader therefore never observes a commit in part (§3.4): the commit holds every
//!   orec it writes before it stores any value (D.5 step 1) and releases them after.
//! - **A transactional read is consistent at the attempt's view point (§16.3; D.3).** Let `P` be
//!   the last sample of the attempt's read version: its entry's load of [`GVC`], or an
//!   extension's `s := max(GVC.fetch_max(v), v)`. A store into a shared location after `P` is (1)
//!   an ordinary write, which loads the clock after its store and so releases above `s`; (2) a
//!   commit whose tick follows `P`, which releases `max(wv, v + 1) > s`; (3) a commit whose tick
//!   precedes `P`, which locked every orec it writes before that tick and holds them until it
//!   releases, so a revalidation after `P` fails on any read it writes and a later read of a
//!   location it writes waits for the release and finds the value final; or (4) the holder of an
//!   exclusive grant, in place on `Granted` orecs, whose return releases
//!   `Unlocked(max(GVC, saved) + 1)` after reading the clock behind its last store
//!   (`crate::shared::return_exclusive`, amending ADR-018 B.5). So a location read at a version
//!   `≤ rv` held that value at `P`, the read set describes one state — the state at `P` (§16.7.2's
//!   "one consistent serialization view") — and a live attempt never runs on a view no
//!   serialization explains (opacity, B.9).
//! - **The extension's order is load-bearing** (review finding 1): *sample* first, then
//!   *revalidate* the whole read set, then *recheck* the location, and only then `rv := s`.
//!   Sampling after the revalidation would let a commit lock, tick and write back between the two:
//!   the attempt would then accept that commit's values at versions `≤ rv` beside older values it
//!   read before. The unit test `extension_samples_before_revalidating` runs a two-location commit
//!   in each of the three windows and sees the attempt retry each time.
//! - **No `wv == rv + 1` shortcut** (ADR-006's adjustment (ii)): ordinary writes do not tick the
//!   clock, so the shortcut would miss them; every writing commit validates its read set.
//!
//! # The commit clock (ADR-019 D.8; ADR-006 open question 4)
//!
//! A writing commit releases every orec it locked at `Unlocked(max(wv, v + 1))`; where its write
//! version `wv` comes from is the commit clock, a [`CommitClock`] type parameter of
//! [`Tx::commit_with`]:
//!
//! - **[`Tick`], the default**: one global [`GVC`] that a writing commit ticks after locking,
//!   `wv := GVC.fetch_add(1) + 1` (D.5 step 2; an `ldaddal`, which cannot fail). Read-only commits
//!   and ordinary writes never tick.
//! - **[`NoTick`], the alternative D.8 measures**: no tick at commit either. The commit reads the
//!   clock after its write-back and releases `Unlocked(max(GVC, v) + 1)`, as an ordinary write
//!   does — `wv := GVC + 1` —, and relies on the lazy clock D.3 needs anyway: a read that meets a
//!   version above its `rv` raises the clock and extends. It is sound by the argument above with
//!   the clock read in place of the tick: the read follows every store of the commit, so a commit
//!   that stores after a view point `P` reads the clock after `P` and releases above its sample
//!   `s`, and every store after `P` carries a version above `s`; one whose read precedes `P`
//!   stored before `P` and still holds its orecs, or has released them at new versions, so an
//!   older read-set entry fails its revalidation and a later read finds the value final.
//!
//! [`Tx::commit`] commits under [`DefaultClock`]: `Tick`, or `NoTick` in a build with the cargo
//! feature `commit-no-tick` (`cargo test -p mt-conformance --features commit-no-tick` runs the TM's
//! stress, litmus and row tests and the interpreter's transactions under it). The switch is a type,
//! not a run-time flag, so each variant is its own monomorphised commit and the default pays
//! nothing for the other: its commit is the code it was before the switch. `mt-conformance`'s
//! bench `commit_clock` measures both side by side in one binary (`Tx::commit_with::<Tick>`,
//! `::<NoTick>`), with D.8's rule for adopting `NoTick`.
//!
//! **D.8's measurement kept `Tick`** (slice WS-T2.3; `crates/mt-conformance/benches/RESULTS.md`):
//! without the tick, disjoint commits at 15 workers run about twice as fast (13 against 27 M
//! commits per second), but on the 1 024-location mix the read-version extensions more than double
//! — the commits whose orecs the lagging clock leaves above a new attempt's `rv` —, so aborts plus
//! extensions per commit rise by about half, where D.8's rule allows a fifth. `NoTick` stays for
//! the measurement; keeping it costs the default nothing.
//!
//! # Closed children (ADR-020 A.3, C, D; §16.7, §20; slice M6.0)
//!
//! Slice M6.0 declares the vocabulary M6's family TM and witnesses compile against, and changes
//! no behaviour: the layered redo of an `atomicNested:` layer ([`RedoBuffer::mark`],
//! [`RedoBuffer::truncate_to`], [`RedoBuffer::fold_above`], [`RedoBuffer::put_layered`]; B.2), the
//! frozen forms of a parent's view ([`FrozenRedo`], [`FrozenReads`]), a family's delta and
//! retained reads ([`Delta`]), the view a member's reads consult ([`ViewRef`], [`Tx::with_view`];
//! C.3), the revalidation over several read sets ([`revalidate`]; C.4), the witness log with its
//! datum and verdict entries ([`WitnessLog`], [`WitnessEntry`], [`VerdictEntry`]; D.3), the
//! decider every verdict path answers ([`Decider`], [`Decided`]; D.3, D35 question 10), the datum
//! validation ([`witness_holds`]; D.2) and [`Conflict::Doomed`] (E.3). Slice M6.0 declared them,
//! with the containers' bodies written; the bodies that need a design — the shadowing redo, the
//! view's read path, the datum validation — are WS-T4.1's and WS-T4.2's. Since WS-T3.1,
//! `Transaction atomicNested:` opens layers over the layered redo; no family exists before
//! WS-F4.1.
//!
//! **Slice WS-T4.1 builds the layered redo** (B.2, its first part, merged before WS-T3.1 opens
//! the first layer): a layer's write of a location an enclosing layer — or the attempt below
//! every layer — wrote appends an entry that shadows that one ([`RedoBuffer::put_layered`],
//! through [`Tx::in_layer`]'s [`Tx::write`] and [`Tx::write_unit`]), every read answers the
//! newest entry, a discard drops the layer's entries and points the index back at what they
//! shadowed ([`RedoBuffer::truncate_to`], allocation-free), and a merge folds them into the
//! enclosing layer ([`RedoBuffer::fold_above`], which takes the enclosing layer's mark beside the
//! layer's own: the one mark of ADR-020 A.3 cannot tell a shadow of the enclosing layer's entry,
//! which goes, from a shadow of an entry below it, which its discard still needs). After the
//! outermost merge each location has one entry, at its first write, so the commit is unchanged;
//! outside layers nothing shadows, and a write costs what it did.
//!
//! **Its second part builds the family's views and validation** (C, D.1–D.4, F.6): the frozen
//! parent view P and R_P with atomic oop words ([`FrozenRedo`], [`FrozenReads`]: frozen at the
//! admission, given back at the fold); a family's TM state as [`FamilyTm`], which
//! `mt_process::family::TxFamily` implements; a member's reads through its view
//! ([`Tx::with_view`], [`ViewRef`]) in C.3's order — own redo, D for the head, P, the parent's
//! chain, the base —, its extensions revalidating R_P, the chain and, for the head, R_est (a
//! stale one dooms the transaction, [`Conflict::Doomed`]) before its own reads, and the head
//! raising the family's `rv`; the owner's acceptor steps 1–2 ([`extend_family`],
//! [`base_reads_current`], [`verdicts_hold`], [`validate_contribution`]) and the establishment
//! ([`Delta::establish`]) into D and the deduplicated retained reads ([`RetainedReads`]); the
//! fold ([`Tx::fold`]), which writes D in place where the parent owns the object and into its
//! innermost layer elsewhere; and F.6's bounds — [`RETAINED_READS`], [`WITNESS_ENTRIES`], every
//! read set and witness growing with `try_reserve` — whose exhaustion is
//! [`Conflict::Exhausted`]. `mt-conformance`'s `tx_families.rs` holds them to WS-T4.0's model.
//!
//! **Slice WS-T4.2 builds the candidate's half** (C.3, D.2–D.3, J.3, F.6; M6b's TM paths, J.5): a
//! candidate's view skips D and records every read its frozen parent view, the parent's chain or
//! the base answers as a datum `(location, word)` in its witness log ([`Tx::with_view`], which
//! takes the member's [`WitnessLog`]; a read its own redo answers records nothing, §16.7.9); the
//! datum validation by the exact word ([`witness_holds`], D.2 item 2; §16.7.6's observational
//! agreement), checked for a candidate's contribution at its establishment
//! ([`validate_contribution`]) and at its promotion when its turn comes ([`validate_promotion`],
//! J.3: the family extension first when its `rv` exceeds the family's, then its witness against D
//! and its base reads); and the witness's bound — datums count against [`WITNESS_ENTRIES`] with
//! the verdicts, and a candidate's read whose datum the log cannot take answers
//! [`Conflict::Exhausted`], its contribution never established (F.6).
//!
//! # Coverage
//!
//! Every shared location is under the TM (WS-T2.2): a `SharedStorage` cell under its inline orec,
//! a `var` binding's `VALUE` under the binding's own `OREC`, and every other shared location — a
//! slot of a region-0 object, a class-side `var` slot, the 64-bit unit of a byte or word object —
//! under its stripe of the session's table (`crate::orecs`). A read-set entry names the orec it
//! was validated against: the storage and cell, the binding, or the stripe's index. A unit is
//! written back whole, so [`Tx::write_unit`] reads it in the attempt's view first and another
//! process's bytes of it are never lost. A `Granted` cell is reached only by the holder of the
//! exclusive grant, because the authority verdict comes first, and is owner-only for it under an
//! ordinary grant (C.2): its reads are plain, with no read-set entry, and its writes go in place
//! under the undo log (`mt-facilities`' `sharedAtPut`), never through [`Tx::write`]. A stripe and a
//! binding's orec have no `Granted` state: shared regions' grants are decided per access
//! (WS-A9.4, J.6), and region 0 is never lent. A `Lent(v)` cell, which a grant over a part of its
//! storage covers, is read and validated as `Unlocked(v)`, since nobody writes it meanwhile, and
//! fails the commit that would write it.
//!
//! Every type here is plain data the collector reaches through its holder: an entry that names a
//! heap object holds its oop, traced with the attempt (ADR-019 M), and an entry of a stripe holds
//! the stripe's index, no oop (D.1). The redo buffer's index and the read set's dedup filter and
//! exact index key on `(identity hash, unit)` — a stripe's read entry on its index —, never on an
//! address, and every hit compares the entry's relocated location, so a collection rehashes
//! nothing (M).
//!
//! **Slice WS-K71 makes the read set exact** (WS-K70's finding F1): it holds each `(orec,
//! version)` once ([`ReadSet`]: the 64-way filter in front, an exact index behind it from the
//! first displaced way), so a family member's [`RETAINED_READS`] bounds distinct reads and a
//! validation costs O(locations), where two locations of one way re-read in turn took an entry at
//! every read. **Slice WS-K74 defers the index** to the ninth displaced way: up to [`SPILL`]
//! entries recorded into a way another entry holds are listed beside the filter, so a small set
//! whose locations collide by chance costs what a set without a collision costs.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use mt_core::layout::{global_binding, shared_storage_object as so};
use mt_core::{AttemptId, Oop, ScopeIdx};
use mt_heap::SharedHeap;

use crate::context::Access;
use crate::grant_versions::{self, GrantSubject, Ground};
use crate::mode::ModeFault;
use crate::orecs::{StripeTable, mix};
use crate::precedence::Mark;
use crate::shared::{self, CellError, GVC, Orec};
use crate::shared_tables::SharedTables;

/// How many entries a log keeps the capacity of across [`ReadSet::clear`] and
/// [`RedoBuffer::clear`] (ADR-019 M, §29.1: "a process keeps a log's capacity up to 4 096
/// entries and frees the rest"). A larger buffer is freed whole — a deallocation, which a
/// rollback may perform where it may not allocate (§27.6.8) — and the next attempt grows a fresh
/// one.
pub const KEPT_ENTRIES: usize = 4096;

/// How many entries a family's retained reads R_est and each member's read set — its layers' and
/// its nested folds' included — hold at most (ADR-020 F.6, 2^20; §27.6.6's witness resources).
/// Passing it is a witness exhaustion ([`Conflict::Exhausted`]). An outer attempt's read set has
/// no bound but its growth, which `try_reserve` makes fallible too.
pub const RETAINED_READS: usize = 1 << 20;

/// How many entries a member's witness log holds at most, a candidate's datums and every member's
/// verdict entries together (ADR-020 F.6, 2^16). Past it the log records nothing more and says so
/// ([`WitnessLog::exhausted`]): a head's unrecorded verdicts hold by construction (D.3), a
/// candidate is discarded at its turn.
pub const WITNESS_ENTRIES: usize = 1 << 16;

/// Up to this many entries the redo buffer is searched linearly; beyond it the index answers.
const LINEAR_REDO: usize = 8;

/// The smallest index of the redo buffer, the read set and the retained reads, in slots (a power
/// of two).
const INDEX_MIN: usize = 32;

/// An empty slot of the redo buffer's index, the read set's filter and index.
const EMPTY: u32 = u32::MAX;

/// The ways of the read set's direct-mapped dedup filter, the front of its exact index (WS-K71).
const READ_FILTER_WAYS: usize = 64;

/// φ · 2⁶⁴ (odd): Knuth's multiplicative-hashing constant.
const PHI: u64 = 0x9E37_79B9_7F4A_7C15;

/// The longest index of a redo log or of a family's retained reads in which the entries of one
/// object are neighbours ([`redo_home`]): the longest one that an attempt leaves to the next
/// ([`RedoBuffer::clear`]), so that a small attempt never finds a longer one.
const NEAR_SLOTS: usize = 2 * KEPT_ENTRIES;

/// The shift that leaves a read key's top six bits, its way of the filter
/// (`READ_FILTER_WAYS` = 2⁶).
const READ_WAY_SHIFT: u32 = 64 - READ_FILTER_WAYS.trailing_zeros();

/// How many entries a [`ReadSet`]'s exact filter lists beside its ways — each recorded into a way
/// another entry held — before the exact index takes over (slice WS-K74). Random sets of 16
/// locations over 64 ways need more than 8 such entries almost never (0.0 % of 200 000 drawn),
/// of 24 in 0.2 %, of 32 in 16 %.
pub const SPILL: usize = 8;

/// The key of read entry `entry` in the read set's filter and exact index (ADR-019 D.3 as slice
/// WS-K71 amends it): the orec the entry names — a cell's storage or a binding by identity hash
/// with the unit, a stripe by its index, with no header load — multiplied by φ · 2⁶⁴, the unit
/// mixed in **before** the product, as `mt_process`'s undo filter mixes. The way is the product's
/// top six bits and an index's home slot the bits below them, so that consecutive units, units 64
/// apart and every binding's `VALUE` spread (`orecs::mix`, which adds the unit after the product
/// and keys the stripes, put units 64 apart in one way whatever the hash; WS-K70's finding F1).
/// Address-free: a collection changes no key (M). The version is no part of the key; every hit
/// compares the whole entry. Always inlined: a call of its own cost a re-read 12 instructions in
/// the slice's untimed counts, inlined it costs none over the filter before the slice.
#[inline(always)]
fn read_key(heap: &SharedHeap, entry: ReadEntry) -> u64 {
    let x = match entry {
        ReadEntry::Cell { storage, index, .. } => {
            (u64::from(heap.ident_hash(storage)) << 20) ^ u64::from(index)
        }
        ReadEntry::Binding { binding, .. } => {
            (u64::from(heap.ident_hash(binding)) << 20) ^ global_binding::VALUE as u64
        }
        ReadEntry::Stripe { stripe, .. } => (1 << 63) | u64::from(stripe),
    };
    x.wrapping_mul(PHI)
}

/// The home slot, in an index of `slots` slots (a power of two), of the redo entry that writes unit
/// `unit` of the object with identity hash `hash`.
///
/// Up to [`NEAR_SLOTS`] it is `mix`, which adds the unit after the product: neighbouring units have
/// neighbouring slots. The entries of a large object are one run then, and an entry of a second
/// object whose home falls into that run walks to its end at every search. So in a longer index
/// the home is computed as the read set's is ([`read_key`], [`index_home`]), the unit mixed in
/// before the product, and the entries lie all over it (ADR-019, the amendment on the redo log's
/// index).
///
/// The rule depends on the index's length alone, and an index gets another length only where all
/// entries are entered anew ([`RedoBuffer::reindex`]) or where the log is empty
/// ([`RedoBuffer::clear`]).
#[inline(always)]
const fn redo_home(hash: u32, unit: usize, slots: usize) -> usize {
    if slots <= NEAR_SLOTS {
        return mix(hash, unit) & (slots - 1);
    }
    let key = (((hash as u64) << 20) ^ unit as u64).wrapping_mul(PHI);
    index_home(key, slots.trailing_zeros())
}

/// The bound of a family member's read set, [`RETAINED_READS`] (ADR-020 F.6), or in this crate's
/// tests the thread's `tests::MEMBER_BOUND` when it is set, so that a test reaches the bound with
/// a few reads (slice WS-K74). Outside tests the constant, nothing read.
#[inline(always)]
fn member_bound() -> usize {
    #[cfg(test)]
    if let Some(bound) = tests::MEMBER_BOUND.with(std::cell::Cell::get) {
        return bound;
    }
    RETAINED_READS
}

/// The filter's way of read key `key`.
#[inline(always)]
const fn read_way(key: u64) -> usize {
    (key >> READ_WAY_SHIFT) as usize
}

/// The home slot of read key `key` in an index of `2^bits` slots: the `bits` bits below the way's
/// six, so that keys of one way spread over the index (the review of slice WS-K71) — the top bits
/// would give every key of a way one home, the way's own displacements one probe run.
#[inline(always)]
const fn index_home(key: u64, bits: u32) -> usize {
    ((key << READ_FILTER_WAYS.trailing_zeros()) >> (64 - bits)) as usize
}

/// The value field of a unit's redo entry (D.1): the SmallInteger 0, never a reference, so the
/// collector passes it by; the unit's contents are the entry's own.
const UNIT_VALUE: Oop = match Oop::small_integer(0) {
    Some(zero) => zero,
    None => Oop::NULL,
};

/// A shared location (ADR-019 A.5, D.1): what `mode::AccessMode::read_shared` and
/// `write_shared` access, and what `write_owned` is told is about to change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Location {
    /// Cell `index` (0-based) of a `SharedStorage`'s storage object
    /// (`mt_core::layout::shared_storage_object`), whose orec is inline beside its value.
    Cell {
        /// The storage object.
        storage: Oop,
        /// The cell, 0-based (the corpus index less one).
        index: usize,
    },
    /// Unit `slot` of `object`: a pointer slot, or the 64-bit unit of a byte or word object that
    /// a byte or word access touches (D.1: byte and word objects stripe by their units; the unit
    /// of byte `i` is `i / 8`). A shared one — a slot of a region-0 object, of a shared region's
    /// object, a class object's `var` slot — takes its orec from the session's stripe table, at
    /// `mix(identity hash, slot)` (`crate::orecs`; WS-T2.2).
    Slot {
        /// The object.
        object: Oop,
        /// The pointer slot or 64-bit unit.
        slot: usize,
    },
    /// The `VALUE` of a `var` binding (`mt_core::layout::global_binding`: a `var` class variable,
    /// any binding of the boot phase), whose orec is the binding's own inline `OREC` slot — D.1's
    /// fallback, which the stripe measurement WS-T2.0 took (layout version 7). The binding is
    /// told apart from a striped slot by the caller that knows it holds one — `pushGlobal`,
    /// `storeGlobal`, `Smalltalk at:` (`crate::read_binding`, `crate::write_binding`,
    /// `crate::read_binding_trusted`) —, never by inspecting the object: a binding is an `Array`
    /// of three slots like others in region 0. That is sound because no other path reaches a
    /// binding: bindings live in method literals, class-variable tables and the globals table,
    /// all runtime-protected, and no primitive answers one, so its `VALUE` has this one location
    /// and this one orec (WS-T2.2).
    Binding {
        /// The binding object.
        binding: Oop,
    },
}

impl Location {
    /// The heap object the location belongs to: the storage object of a cell, the object of a
    /// slot, the binding.
    pub const fn object(self) -> Oop {
        match self {
            Location::Cell { storage, .. } => storage,
            Location::Slot { object, .. } => object,
            Location::Binding { binding } => binding,
        }
    }

    /// The location of byte `index` of a byte object: its 64-bit unit (D.1).
    pub const fn byte_unit(object: Oop, index: usize) -> Location {
        Location::Slot {
            object,
            slot: index / 8,
        }
    }

    /// The unit within [`object`](Self::object): the cell's index, the slot, a binding's
    /// `VALUE`. With the object's identity hash it keys the redo buffer and the read set's filter
    /// (ADR-019 M).
    pub const fn unit(self) -> usize {
        match self {
            Location::Cell { index, .. } => index,
            Location::Slot { slot, .. } => slot,
            Location::Binding { .. } => global_binding::VALUE,
        }
    }

    /// Visits the oop the location holds.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match self {
            Location::Cell { storage, .. } => visitor(storage),
            Location::Slot { object, .. } => visitor(object),
            Location::Binding { binding } => visitor(binding),
        }
    }
}

/// One shared read of an attempt (ADR-019 D.3 step 3): the orec it was validated against and the
/// version that orec carried.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReadEntry {
    /// A `SharedStorage` cell: its inline orec (a root while recorded, ADR-019 M).
    Cell {
        /// The storage object.
        storage: Oop,
        /// The cell, 0-based.
        index: u32,
        /// The version read (`Unlocked(version)`).
        version: u64,
    },
    /// A `var` binding's `VALUE`: the binding's inline `OREC` (D.1's fallback; a root while
    /// recorded).
    Binding {
        /// The binding object.
        binding: Oop,
        /// The version read.
        version: u64,
    },
    /// A striped location (D.1): the stripe's index in the session's `orecs::StripeTable` — no
    /// oop, so a stripe entry survives collections and is never traced.
    Stripe {
        /// The stripe index.
        stripe: u32,
        /// The version read.
        version: u64,
    },
}

impl ReadEntry {
    /// The version the entry recorded.
    pub const fn version(self) -> u64 {
        match self {
            ReadEntry::Cell { version, .. }
            | ReadEntry::Binding { version, .. }
            | ReadEntry::Stripe { version, .. } => version,
        }
    }

    /// Visits the oop the entry holds, if any (a stripe holds none).
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match self {
            ReadEntry::Cell { storage, .. } => visitor(storage),
            ReadEntry::Binding { binding, .. } => visitor(binding),
            ReadEntry::Stripe { .. } => {}
        }
    }

    /// The orec the entry was validated against, as it is now (one SeqCst load), or `None` for a
    /// word that is no state word. A stripe's orec is the session's table's, which a session
    /// installs before anything runs (`SharedTables::set_stripes`), so the load allocates
    /// nothing inside a commit.
    fn current(self, tables: &SharedTables, heap: &SharedHeap) -> Option<Orec> {
        #[cfg(test)]
        tests::OREC_LOADS.with(|loads| loads.set(loads.get() + 1));
        match self {
            ReadEntry::Cell { storage, index, .. } => {
                Orec::from_oop(heap.slot_seqcst(storage, so::orec_slot(index as usize)))
            }
            ReadEntry::Binding { binding, .. } => {
                Orec::from_oop(heap.slot_seqcst(binding, global_binding::OREC))
            }
            ReadEntry::Stripe { stripe, .. } => Orec::from_word(
                tables
                    .stripes()
                    .orec(stripe as usize)
                    .load(Ordering::SeqCst),
            ),
        }
    }

    /// Whether the entry still holds (D.3 step 4, D.5 step 3): its orec `Unlocked` at the
    /// recorded version, or a cell's `Lent` at it, whose grant lets nobody write the cell. A held,
    /// `Granted` or newer orec fails it.
    fn holds(self, tables: &SharedTables, heap: &SharedHeap) -> bool {
        self.current(tables, heap).and_then(Orec::version) == Some(self.version())
    }
}

/// How many entries of each kind a [`ReadSet`] holds (`Attempt::census`, ADR-019 C.10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReadCounts {
    /// Entries of `SharedStorage` cells.
    pub cells: usize,
    /// Entries of `var` bindings.
    pub bindings: usize,
    /// Entries of stripes.
    pub stripes: usize,
}

/// The shared reads of an attempt (ADR-019 D.3): every entry was valid at the attempt's read
/// version `rv`, so the set describes one state, the state at the last sample (§16.3,
/// §16.7.2). Owner-only reads take no entry (§3.4.1). [`Tx::read`] records entries and
/// revalidates them at an extension; [`Tx::commit`] validates them; a commit and a rollback empty
/// the set (M: "proportional to live obligations").
///
/// **Each orec once** (slice WS-K71, WS-K70's finding F1). An entry names the orec it was
/// validated against — a cell, a binding, a stripe — and its version, and the set holds each
/// `(orec, version)` at most once, so each location at most once, however often it is read: a
/// polling loop inside an attempt does not grow the set (H.3: a polling `SharedQueue >> next`
/// re-reads), a family member's [`RETAINED_READS`] bounds distinct reads (ADR-020 F.6), and an
/// extension or a commit validates O(locations), not O(reads). One version per location holds
/// for an attempt that stays valid: a re-read finding a version past `rv` extends, and the
/// extension's revalidation fails on the older entry before the newer one could be recorded.
///
/// Three structures find a recorded entry, all keyed by `read_key` — the orec by identity hash
/// and unit, or the stripe's index — and all naming entries by their number, so a collection
/// changes nothing in them (M):
///
/// - **the filter**, 64 direct-mapped ways, each naming an entry of its way: the first recorded
///   there while the filter is exact, the last recorded or found there once the index answers. A
///   re-read whose way names its entry is answered by one compare, the common path;
/// - **the spill** (slice WS-K74), up to [`SPILL`] entries recorded into a way another entry
///   held, listed with their ways while the filter is exact (`Dedup::Filter`): every entry since
///   the floor is named by its way or listed there, so a miss of both proves the entry new, and a
///   small set whose locations collide by chance needs nothing more — a re-read of a listed entry
///   costs one word's byte-wise compare of the listed ways, only when its way has a listed entry,
///   and a compare of the entries it finds;
/// - **the exact index**, an open-addressing table of entry numbers (linear probing, at least
///   twice the entries), built when an entry would take a way another entry holds and the spill
///   is full, and kept from then on: a miss of the filter probes it and points the way at what it
///   found, and a new entry takes the free slot that probe ended on.
///
/// **The floor** (ADR-028 C.2, D.4): [`clear_filter`](Self::clear_filter) and
/// [`truncate`](Self::truncate) forget every entry recorded so far, so broader Level 0's later
/// segment records a location again in its own range; the filter, the spill and the index answer
/// only for the entries from the floor on. Every change that shrinks the set or moves the floor —
/// [`clear`](Self::clear), `clear_filter`, `truncate`, the freeze — empties the spill, and the
/// thaw leaves the filter for the stale index, so a listed number is always an entry since the
/// floor; the scan compares the whole entry through `get`, so no number at or past the end could
/// answer a hit.
///
/// The set grows with `try_reserve` (ADR-020 F.6), the index too: a growth that fails, or a family
/// member's set that would pass [`RETAINED_READS`], records nothing and answers
/// [`Conflict::Exhausted`], a witness exhaustion, instead of aborting the VM.
#[derive(Clone, Debug)]
pub struct ReadSet {
    entries: Vec<ReadEntry>,
    /// Entry numbers by [`read_way`], [`EMPTY`] where none. While `dedup` is `Filter`, every way
    /// that is not empty names an entry from the floor on whose own way it is, the first recorded
    /// there.
    filter: [u32; READ_FILTER_WAYS],
    /// While `dedup` is `Filter { spilled }`: the numbers of the `spilled` entries since the floor
    /// that were recorded into a way another entry held, in recording order (slice WS-K74).
    spill: [u32; SPILL],
    /// The way of each listed entry, a byte per position (position `k` in bits `8k..8k + 8`), and
    /// `0xFF`, no way, past the listed ones: the first listing sets those, so that one word's
    /// byte-wise compare finds every listed entry of a way at once.
    spill_ways: u64,
    /// A bit per way a listed entry takes, while `spilled` is above 0: the first listing resets
    /// it, so [`clear`](Self::clear) writes nothing for it.
    spill_mask: u64,
    /// Entry numbers by a read key's [`index_home`], [`EMPTY`] where none, for the entries from
    /// the floor on while `dedup` is `Indexed`: `2^bits` slots, at least twice those entries.
    /// Its capacity is kept across [`clear`](Self::clear) up to `2 ·` [`KEPT_ENTRIES`] slots.
    index: Vec<u32>,
    /// The index's slots as a power of two, while it is in use.
    bits: u32,
    /// The first entry the filter and the index answer for (ADR-028 C.2).
    floor: usize,
    /// What answers a miss of the filter.
    dedup: Dedup,
}

/// What answers a miss of a [`ReadSet`]'s filter (slice WS-K71).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dedup {
    /// The spill (slice WS-K74): every entry since the floor is named by its way or among the
    /// `spilled` listed ones, so a miss of both proves the entry new.
    Filter {
        /// How many entries the spill lists, at most [`SPILL`].
        spilled: u8,
    },
    /// The exact index, which holds every entry since the floor.
    Indexed,
    /// The index, once rebuilt: entries were added past both ([`FrozenReads::thaw`]).
    Stale,
}

impl Default for ReadSet {
    fn default() -> ReadSet {
        ReadSet::new()
    }
}

impl PartialEq for ReadSet {
    /// Two read sets are equal when their entries are; the filter and the index are caches.
    fn eq(&self, other: &ReadSet) -> bool {
        self.entries == other.entries
    }
}

impl Eq for ReadSet {}

impl ReadSet {
    /// An empty read set.
    pub const fn new() -> ReadSet {
        ReadSet {
            entries: Vec::new(),
            filter: [EMPTY; READ_FILTER_WAYS],
            spill: [0; SPILL],
            spill_ways: u64::MAX,
            spill_mask: 0,
            index: Vec::new(),
            bits: 0,
            floor: 0,
            dedup: Dedup::Filter { spilled: 0 },
        }
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the set is empty (a read-only attempt with no shared read).
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries in recording order.
    pub fn entries(&self) -> &[ReadEntry] {
        &self.entries
    }

    /// The entries per kind.
    pub fn counts(&self) -> ReadCounts {
        let mut counts = ReadCounts::default();
        for entry in &self.entries {
            match entry {
                ReadEntry::Cell { .. } => counts.cells += 1,
                ReadEntry::Binding { .. } => counts.bindings += 1,
                ReadEntry::Stripe { .. } => counts.stripes += 1,
            }
        }
        counts
    }

    /// Empties the set (a commit, a rollback) without allocating: the capacity is kept up to
    /// [`KEPT_ENTRIES`] entries, and a larger buffer is freed, the index's likewise; the filter is
    /// emptied when the set held entries (64 words), the price of `Dedup::Filter`'s proof, and the
    /// spill with `dedup`.
    pub fn clear(&mut self) {
        if !self.entries.is_empty() {
            self.filter = [EMPTY; READ_FILTER_WAYS];
        }
        if self.entries.capacity() > KEPT_ENTRIES {
            self.entries = Vec::new();
        } else {
            self.entries.clear();
        }
        if self.index.capacity() > 2 * KEPT_ENTRIES {
            self.index = Vec::new();
        }
        self.floor = 0;
        self.dedup = Dedup::Filter { spilled: 0 };
    }

    /// Visits every oop the entries hold; the filter, the spill and the index name entries by
    /// number.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for entry in &mut self.entries {
            entry.trace(visitor);
        }
    }

    /// Records `entry`, whose [`read_key`] is `key`, unless it is recorded already since the floor;
    /// within `limit` entries ([`RETAINED_READS`] for a family member, `usize::MAX` otherwise),
    /// growing with `try_reserve` (ADR-020 F.6). Past the limit or on a failed growth it records
    /// nothing and answers [`Conflict::Exhausted`]. After [`reserve`](Self::reserve) with the
    /// same key it allocates nothing and cannot fail.
    ///
    /// While the filter is exact (slice WS-K74): a free way takes the new entry; a way another
    /// entry holds sends the read to the spill, scanned only when a listed entry takes that way,
    /// and a new entry is listed there while it has room — the way keeps its first entry. Only an
    /// entry the full spill cannot take leaves this path, and builds the index. These paths make
    /// no call while the entries have room: a growth goes through
    /// [`record_missed`](Self::record_missed), so that the common path saves no register for it.
    #[inline]
    fn record(
        &mut self,
        heap: &SharedHeap,
        entry: ReadEntry,
        key: u64,
        limit: usize,
    ) -> Result<(), Conflict> {
        let way = read_way(key);
        let named = self.filter[way];
        if self.entries.get(named as usize) == Some(&entry) {
            return Ok(());
        }
        if let Dedup::Filter { spilled } = self.dedup {
            let spilled = usize::from(spilled);
            // The mask's bit and the ways' bytes may be left from before the floor last moved:
            // only `spilled` says what is listed. A hit needs no room.
            if named != EMPTY
                && spilled != 0
                && self.spill_mask & (1 << way) != 0
                && self.spilled(entry, way)
            {
                return Ok(());
            }
            let n = self.entries.len();
            if n < limit && n < EMPTY as usize && n < self.entries.capacity() {
                if named == EMPTY {
                    // The filter is exact and the way free: the entry is new and takes the way.
                    self.take_way(entry, way);
                    return Ok(());
                }
                if spilled < SPILL {
                    // Named by neither its way nor the spill: the entry is new, and listed.
                    self.list(entry, way, spilled);
                    return Ok(());
                }
            }
        }
        self.record_missed(heap, entry, key, limit)
    }

    /// Records the new `entry` into its free way `way`, while the filter is exact, in the room
    /// the entries have.
    #[inline(always)]
    fn take_way(&mut self, entry: ReadEntry, way: usize) {
        self.filter[way] = self.entries.len() as u32;
        self.entries.push(entry);
    }

    /// Records the new `entry`, whose way `way` another entry holds, and lists it as the spill's
    /// position `spilled` (below [`SPILL`]), while the filter is exact, in the room the entries
    /// have.
    #[inline(always)]
    fn list(&mut self, entry: ReadEntry, way: usize, spilled: usize) {
        self.spill[spilled] = self.entries.len() as u32;
        let (ways, mask) = if spilled == 0 {
            (u64::MAX, 0)
        } else {
            (self.spill_ways, self.spill_mask)
        };
        // The position's byte is 0xFF: the xor leaves `way` there.
        self.spill_ways = ways ^ ((0xFF ^ way as u64) << (8 * spilled));
        self.spill_mask = mask | (1 << way);
        self.dedup = Dedup::Filter {
            spilled: spilled as u8 + 1,
        };
        self.entries.push(entry);
    }

    /// Whether a listed entry is `entry`, of way `way`, while the spill lists one: the positions
    /// whose byte is `way` found in one word — a byte-wise compare that may also flag the
    /// position just above a match, never one past the listed entries, whose byte `0xFF ^ way`
    /// has its top bit set —, each entry there compared whole through `get`, so that no number
    /// at or past the end answers.
    #[inline(always)]
    fn spilled(&self, entry: ReadEntry, way: usize) -> bool {
        const ONES: u64 = 0x0101_0101_0101_0101;
        let x = self.spill_ways ^ (way as u64).wrapping_mul(ONES);
        let mut found = x.wrapping_sub(ONES) & !x & (ONES << 7);
        while found != 0 {
            let k = self.spill[found.trailing_zeros() as usize / 8 % SPILL];
            if self.entries.get(k as usize) == Some(&entry) {
                return true;
            }
            found &= found - 1;
        }
        false
    }

    /// [`record`](Self::record)'s miss outside the common path, called only after `record` asked
    /// the filter and, while the filter is exact, the spill. While the filter is exact: room made
    /// for the new entry, which a free way or the spill then takes, unless the spill is full.
    /// Then the index asked when it holds the entries — rebuilt first when it is stale —, a new
    /// entry entered at the free slot its probe ended on while the index has room; otherwise the
    /// entry recorded and the index built over the entries since the floor — the full spill's
    /// filter displaced, or the index full.
    #[inline(never)]
    fn record_missed(
        &mut self,
        heap: &SharedHeap,
        entry: ReadEntry,
        key: u64,
        limit: usize,
    ) -> Result<(), Conflict> {
        if let Dedup::Filter { spilled } = self.dedup {
            let way = read_way(key);
            let spilled = usize::from(spilled);
            if self.filter[way] == EMPTY {
                self.reserve_entry(limit)?;
                self.take_way(entry, way);
                return Ok(());
            }
            if spilled < SPILL {
                self.reserve_entry(limit)?;
                self.list(entry, way, spilled);
                return Ok(());
            }
        }
        if self.dedup == Dedup::Stale {
            self.reserve_index(self.entries.len() - self.floor)?;
            self.build(heap);
        }
        if self.dedup == Dedup::Indexed {
            match self.find(entry, key) {
                Ok(k) => {
                    self.filter[read_way(key)] = k;
                    return Ok(());
                }
                Err(slot) => {
                    let n = self.entries.len();
                    if 2 * (n + 1 - self.floor) <= self.index.len() {
                        // Room left: one probe found the entry new and its slot (slice WS-K74).
                        self.reserve_entry(limit)?;
                        self.entries.push(entry);
                        self.index[slot] = n as u32;
                        self.filter[read_way(key)] = n as u32;
                        return Ok(());
                    }
                }
            }
        }
        self.reserve(key, limit)?;
        self.filter[read_way(key)] = self.entries.len() as u32;
        self.entries.push(entry);
        self.build(heap);
        Ok(())
    }

    /// Forgets every entry recorded so far for deduplication, keeping the entries (ADR-028 C.2;
    /// slice WS-L2.1): at every issue of broader Level 0's chain, so that a location an earlier
    /// segment read is recorded again in the later segment's range, and at the chain's first
    /// buffered shared write, so that a location read before that write and read again after it
    /// is recorded again above the write's mark, where the release validates it (the re-check's
    /// finding 15). The floor moves to the end; the filter and the spill are emptied.
    /// Allocation-free.
    pub fn clear_filter(&mut self) {
        self.filter = [EMPTY; READ_FILTER_WAYS];
        self.floor = self.entries.len();
        self.dedup = Dedup::Filter { spilled: 0 };
    }

    /// Drops the entries from `len` on, and forgets the rest for deduplication as
    /// [`clear_filter`](Self::clear_filter) does (ADR-028 D.4 step 2; slice WS-L2.1): a recovered
    /// segment's reads go with it. Allocation-free; a `len` at or past the end drops no entry.
    pub fn truncate(&mut self, len: usize) {
        self.entries.truncate(len);
        self.clear_filter();
    }

    /// Makes room for one more entry within `limit` entries, growing with `try_reserve`
    /// (ADR-020 F.6), and for the index the entry keyed `key` would need — the filter's way
    /// taken while the spill is full, or the index stale or grown —, or answers
    /// [`Conflict::Exhausted`]: the extension reserves before `rv := s`, so that its record
    /// allocates nothing.
    fn reserve(&mut self, key: u64, limit: usize) -> Result<(), Conflict> {
        self.reserve_entry(limit)?;
        let builds = match self.dedup {
            Dedup::Filter { spilled } => {
                usize::from(spilled) == SPILL && self.filter[read_way(key)] != EMPTY
            }
            Dedup::Indexed | Dedup::Stale => true,
        };
        if builds {
            self.reserve_index(self.entries.len() + 1 - self.floor)?;
        }
        Ok(())
    }

    /// Room for one more entry within `limit` entries, or [`Conflict::Exhausted`].
    #[inline]
    fn reserve_entry(&mut self, limit: usize) -> Result<(), Conflict> {
        let n = self.entries.len();
        if n >= limit || n >= EMPTY as usize || self.entries.try_reserve(1).is_err() {
            return Err(Conflict::Exhausted);
        }
        Ok(())
    }

    /// Capacity for an index of `count` entries ([`index_slots`]), growing with
    /// `try_reserve_exact`, or [`Conflict::Exhausted`].
    fn reserve_index(&mut self, count: usize) -> Result<(), Conflict> {
        let size = index_slots(count);
        if self.index.capacity() < size
            && self
                .index
                .try_reserve_exact(size - self.index.len())
                .is_err()
        {
            return Err(Conflict::Exhausted);
        }
        Ok(())
    }

    /// Builds the index over the entries from the floor on, in the capacity
    /// [`reserve_index`](Self::reserve_index) made (allocation-free): each entry's key computed
    /// again from its orec — identity hashes are fixed (ADR-001) — and entered.
    fn build(&mut self, heap: &SharedHeap) {
        let size = index_slots(self.entries.len() - self.floor);
        debug_assert!(
            self.index.capacity() >= size,
            "the index's room is reserved"
        );
        self.index.clear();
        self.index.resize(size, EMPTY);
        self.bits = size.trailing_zeros();
        for k in self.floor..self.entries.len() {
            self.insert(read_key(heap, self.entries[k]), k);
        }
        self.dedup = Dedup::Indexed;
    }

    /// Enters entry `k`, keyed `key`, into the index's first free slot from its home
    /// ([`index_home`]).
    fn insert(&mut self, key: u64, k: usize) {
        let mask = self.index.len() - 1;
        let mut slot = index_home(key, self.bits);
        while self.index[slot] != EMPTY {
            slot = (slot + 1) & mask;
        }
        self.index[slot] = k as u32;
    }

    /// The number of `entry`, keyed `key`, if the index holds it, or the free slot its probe
    /// ended on, where a new entry of that key is entered (slice WS-K74).
    fn find(&self, entry: ReadEntry, key: u64) -> Result<u32, usize> {
        let mask = self.index.len() - 1;
        let mut slot = index_home(key, self.bits);
        loop {
            match self.index[slot] {
                EMPTY => return Err(slot),
                k if self.entries[k as usize] == entry => return Ok(k),
                _ => slot = (slot + 1) & mask,
            }
        }
    }
}

/// The slots of a read set's index for `count` entries: a power of two at least twice them and at
/// least [`INDEX_MIN`].
fn index_slots(count: usize) -> usize {
    (2 * count).next_power_of_two().max(INDEX_MIN)
}

/// One buffered shared write of an attempt (ADR-019 D.4): the location and the value its commit
/// writes back — for the 64-bit unit of a byte or word object (D.1), the unit's contents in the
/// attempt's view. The location and a pointer value are roots while buffered. Inside an
/// `atomicNested:` layer an entry may **shadow** an older entry of the same location (ADR-020
/// B.2; [`RedoBuffer::put_layered`]): its link names that entry by number, so it survives a
/// collection unchanged, and it sits in the padding beside `hash`, so the entry keeps its 64
/// bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RedoEntry {
    /// The location written.
    pub location: Location,
    /// The value, validated for repeated sharing when it was buffered; the SmallInteger 0 for a
    /// unit's entry, whose contents are [`unit`](Self::unit).
    pub value: Oop,
    /// The 64-bit unit of a byte or word object the commit writes back whole (D.1), or `None` for
    /// a pointer-valued location.
    unit: Option<u64>,
    /// The identity hash of the location's object, which keys the index (ADR-019 M); fixed at
    /// allocation (ADR-001), so a collection leaves it valid.
    hash: u32,
    /// The number of the entry this one shadows (ADR-020 B.2) — the location's newest entry when
    /// a layer above it buffered this one, always the location's next older entry — or [`EMPTY`]:
    /// every entry outside layers, where the buffer holds one entry per location.
    shadows: u32,
    /// The version the location's inline orec carried when the commit locked it (D.5 step 1): what
    /// a failed commit restores and what a read-set entry on the locked orec must match. A
    /// stripe's is in the commit's scratch, where the entries that share the stripe find it.
    locked: u64,
}

impl RedoEntry {
    /// Visits the oops the entry holds.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.location.trace(visitor);
        visitor(&mut self.value);
    }

    /// The buffered contents of a byte or word object's unit, or `None` for a pointer-valued
    /// location.
    pub const fn unit(&self) -> Option<u64> {
        self.unit
    }

    /// The number of the entry this one shadows (ADR-020 B.2): the location's entry in an
    /// enclosing layer or below every open layer, which [`RedoBuffer::truncate_to`] makes the
    /// newest again and [`RedoBuffer::fold_above`] may fold this one into; `None` for an entry
    /// that shadows nothing — every entry outside layers.
    pub const fn shadows(&self) -> Option<u32> {
        if self.shadows == EMPTY {
            None
        } else {
            Some(self.shadows)
        }
    }
}

/// How many entries of each kind a [`RedoBuffer`] holds (`Attempt::census`, ADR-019 C.10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RedoCounts {
    /// Entries of `SharedStorage` cells.
    pub cells: usize,
    /// Entries of slots (region-0 objects, `var` bindings, class-side `var` slots, shared
    /// regions' objects, the units of byte and word objects).
    pub slots: usize,
}

/// The shared writes of an attempt (ADR-019 D.4): no orec is touched before commit, and a later
/// read in the attempt answers the buffered value (D.3 step 1). One entry per location, keyed by
/// `(identity hash, unit)` (M): up to eight entries are searched from the newest, beyond that an
/// open-addressing index of entry numbers answers, each probe comparing the entry's relocated
/// location. A commit writes the entries back under their locked orecs (D.5) and a rollback drops
/// them.
///
/// **Layers** (ADR-020 B.2; §20.14). An `atomicNested:` layer begins at a [`mark`](Self::mark),
/// the buffer's length then, and owns the entries above it. Its write of a location whose newest
/// entry lies below its mark appends an entry that **shadows** that one
/// ([`put_layered`](Self::put_layered)), so every layer — and the attempt's own entries below the
/// outermost mark — holds at most one entry per location, every link names the location's next
/// older entry, which lies below the shadowing entry's layer, and the index answers the newest
/// entry of each location. A layer's discard drops its entries
/// ([`truncate_to`](Self::truncate_to)), its merge folds them into the enclosing layer
/// ([`fold_above`](Self::fold_above)); after the outermost merge the buffer again holds one entry
/// per location in the order of its first write, so the commit's lock and write-back order is the
/// one a run without layers buffers. Outside layers nothing shadows, and a write costs what it
/// did before layers existed.
///
/// Beside them the commit keeps, as scratch, the stripes it holds with the version each carried
/// when it was locked (reserved before the commit's allocation-free step, sorted inside it):
/// several entries may share a stripe (D.1), which the commit locks and releases once, and a
/// read-set entry of a stripe the commit holds is validated against the version found there (D.5
/// step 3).
#[derive(Clone, Debug, Default)]
pub struct RedoBuffer {
    entries: Vec<RedoEntry>,
    /// Entry numbers by [`redo_home`], [`EMPTY`] where none — one slot per location, holding
    /// its newest entry: valid while more than [`LINEAR_REDO`] entries are buffered, a power of
    /// two at least twice their number.
    index: Vec<u32>,
    /// The commit's scratch: `(stripe, version)` of every stripe it holds, each once.
    locks: Vec<(u32, u64)>,
}

impl PartialEq for RedoBuffer {
    /// Two buffers are equal when they buffer the same values for the same locations in the
    /// same order, with the same shadows (ADR-020 B.2); the index and a commit's scratch are not
    /// compared.
    fn eq(&self, other: &RedoBuffer) -> bool {
        self.entries.len() == other.entries.len()
            && self.entries.iter().zip(&other.entries).all(|(a, b)| {
                a.location == b.location
                    && a.value == b.value
                    && a.unit == b.unit
                    && a.shadows == b.shadows
            })
    }
}

impl Eq for RedoBuffer {}

impl RedoBuffer {
    /// An empty buffer.
    pub const fn new() -> RedoBuffer {
        RedoBuffer {
            entries: Vec::new(),
            index: Vec::new(),
            locks: Vec::new(),
        }
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the buffer is empty: the attempt commits at its last `rv` sample, without a lock
    /// or a clock tick (D.5).
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries in buffering order — while layers are open, a shadowed entry before those that
    /// shadow it (ADR-020 B.2).
    pub fn entries(&self) -> &[RedoEntry] {
        &self.entries
    }

    /// The entries per kind.
    pub fn counts(&self) -> RedoCounts {
        let mut counts = RedoCounts::default();
        for entry in &self.entries {
            match entry.location {
                Location::Cell { .. } => counts.cells += 1,
                Location::Slot { .. } | Location::Binding { .. } => counts.slots += 1,
            }
        }
        counts
    }

    /// Empties the buffer (a commit, a rollback) without allocating: the capacity is kept up to
    /// [`KEPT_ENTRIES`] entries, and a larger buffer, index or scratch is freed.
    pub fn clear(&mut self) {
        if self.entries.capacity() > KEPT_ENTRIES {
            self.entries = Vec::new();
        } else {
            self.entries.clear();
        }
        if self.index.len() > 2 * KEPT_ENTRIES {
            self.index = Vec::new();
        }
        if self.locks.capacity() > KEPT_ENTRIES {
            self.locks = Vec::new();
        } else {
            self.locks.clear();
        }
    }

    /// Visits every oop the entries hold. The index keys on identity hashes, so it stays valid.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for entry in &mut self.entries {
            entry.trace(visitor);
        }
    }

    /// The mark of a layer's start (ADR-020 B.2): the buffer's length when an `atomicNested:`
    /// layer begins, which the layer's `LayerMarks.redo` keeps and
    /// [`put_layered`](Self::put_layered), [`truncate_to`](Self::truncate_to) and
    /// [`fold_above`](Self::fold_above) take. Slice M6.0.
    pub fn mark(&self) -> u32 {
        u32::try_from(self.entries.len()).unwrap_or(u32::MAX)
    }

    /// A layer's discard (ADR-020 B.2; §20.14): drops every entry above `mark`, the start of the
    /// innermost open layer, and points the index back at the entries they shadowed, so the
    /// enclosing layer reads its own tentative values again and a location the layer wrote first
    /// has no entry left. Nothing is written back: the layer's shared writes were never published.
    /// Allocation-free, inside the discard's `NoAllocZone` (§27.6.8): the index is restored in
    /// place, newest entry first, and the entries' capacity is kept. A `mark` at or past the end
    /// drops nothing.
    pub fn truncate_to(&mut self, mark: u32) {
        let mark = mark as usize;
        let n = self.entries.len();
        debug_assert!(
            mark <= n,
            "an open layer's mark {mark} lies within the buffer ({n} entries)"
        );
        if mark >= n {
            return;
        }
        // While more than LINEAR_REDO entries stay the index answers, so each dropped entry's slot
        // goes back to the entry it shadowed, or is emptied when it shadowed none; with fewer the
        // index is unused until the buffer grows past LINEAR_REDO again, which rebuilds it.
        if mark > LINEAR_REDO {
            for k in (mark..n).rev() {
                let Some(slot) = self.slot_of(k) else {
                    continue;
                };
                match self.entries[k].shadows {
                    EMPTY => self.unindex(slot),
                    shadowed => self.index[slot] = shadowed,
                }
            }
        }
        self.entries.truncate(mark);
    }

    /// A layer's merge (ADR-020 B.2; §20.14): folds the innermost open layer, which began at
    /// `mark`, into the layer enclosing it, which began at `enclosing` — 0 when the layer merges
    /// into the attempt's own entries, below every layer; `enclosing ≤ mark`.
    ///
    /// Each entry above `mark` that shadows an entry of the enclosing layer — one at or above
    /// `enclosing` — has its value copied into that entry and is dropped. Every other entry above
    /// `mark` stays, moved down over the dropped ones in its order, and belongs to the enclosing
    /// layer from now on: one that shadows nothing, and one that shadows an entry below
    /// `enclosing` — a location no layer between wrote —, whose link the enclosing layer's own
    /// discard still needs. So after a merge the enclosing layer again holds one entry per
    /// location, and after the outermost merge (`enclosing` 0) the buffer holds one entry per
    /// location in the order of its first write: the commit's lock and write-back order
    /// (buffering order, [`Tx::commit_with`]) is the one the same writes buffer without layers.
    /// Allocation-free: the entries are folded and moved in place, and their index slots
    /// re-pointed.
    ///
    /// The enclosing layer's start is a parameter because the merging layer's mark alone cannot
    /// decide it: an entry above `mark` that shadows an entry below the enclosing layer must stay
    /// for the enclosing layer's discard, one that shadows the enclosing layer's own entry must go,
    /// and an empty enclosing layer shares its mark with the layer it encloses (WS-T4.1, departing
    /// from ADR-020 A.3's `fold_above(mark)`).
    pub fn fold_above(&mut self, mark: u32, enclosing: u32) {
        let (mark, enclosing) = (mark as usize, enclosing as usize);
        let n = self.entries.len();
        debug_assert!(
            enclosing <= mark && mark <= n,
            "the enclosing layer's mark {enclosing} ≤ the layer's mark {mark} ≤ {n} entries"
        );
        if mark >= n {
            return;
        }
        // The index answers now; its slots are re-pointed as the entries fold and move.
        let indexed = n > LINEAR_REDO;
        let mut kept = mark;
        for k in mark..n {
            let entry = self.entries[k];
            let slot = if indexed { self.slot_of(k) } else { None };
            match entry.shadows {
                // The enclosing layer's own entry for the location takes the newer value, and
                // stays where the location was first written.
                shadowed if shadowed != EMPTY && shadowed as usize >= enclosing => {
                    debug_assert!(
                        (shadowed as usize) < mark,
                        "a layer's entry shadows an entry below the layer"
                    );
                    let into = &mut self.entries[shadowed as usize];
                    into.value = entry.value;
                    into.unit = entry.unit;
                    if let Some(slot) = slot {
                        self.index[slot] = shadowed;
                    }
                }
                // The enclosing layer's entry from now on, shadowing what it shadowed.
                _ => {
                    if let Some(slot) = slot {
                        self.index[slot] = kept as u32;
                    }
                    self.entries[kept] = entry;
                    kept += 1;
                }
            }
        }
        self.entries.truncate(kept);
    }

    /// Buffers `value` — or, for the unit of a byte or word object, its contents `unit` — for
    /// `location` inside the innermost open layer, which began at `mark` (ADR-020 B.2): replaces
    /// the location's newest entry when it lies at or above `mark` — the layer's own —, and
    /// otherwise **shadows** it: appends a new entry linked to it, so that a later
    /// [`truncate_to`](Self::truncate_to) restores the enclosing layer's value; a location with no
    /// entry gets one that shadows nothing. Reads find the newest entry. With `mark` 0 — no layer,
    /// or a layer that began on an empty buffer — every entry is the innermost layer's and the
    /// write replaces in place: [`Tx::write`]'s put, which costs what it did before layers
    /// existed.
    pub fn put_layered(
        &mut self,
        heap: &SharedHeap,
        location: Location,
        value: Oop,
        unit: Option<u64>,
        mark: u32,
    ) {
        debug_assert!(
            mark as usize <= self.entries.len(),
            "the innermost layer's mark {mark} lies within the buffer ({} entries)",
            self.entries.len()
        );
        let shadows = match self.find(heap, location) {
            Some(k) if k >= mark as usize => {
                self.entries[k].value = value;
                self.entries[k].unit = unit;
                return;
            }
            Some(k) => k as u32,
            None => EMPTY,
        };
        self.entries.push(RedoEntry {
            location,
            value,
            unit,
            hash: heap.ident_hash(location.object()),
            shadows,
            locked: 0,
        });
        let n = self.entries.len();
        if n <= LINEAR_REDO {
            return;
        }
        if n == LINEAR_REDO + 1 || 2 * n > self.index.len() {
            // The index starts here, or grows.
            self.reindex();
        } else {
            self.index_entry(n - 1);
        }
    }

    /// Rebuilds the index from the entries' kept hashes, oldest first, so that each location's
    /// slot ends at its newest entry; nothing while [`LINEAR_REDO`] entries or fewer are searched
    /// linearly. Allocates only to grow the index.
    fn reindex(&mut self) {
        let n = self.entries.len();
        if n <= LINEAR_REDO {
            return;
        }
        let size = (2 * n).next_power_of_two().max(INDEX_MIN);
        if self.index.len() < size {
            self.index = vec![EMPTY; size];
        } else {
            self.index.fill(EMPTY);
        }
        (0..n).for_each(|k| self.index_entry(k));
    }

    /// Makes room for `additional` more entries and for the index they would need, growing with
    /// `try_reserve` (ADR-028 B.4, F.1; slice WS-L2.4): broader Level 0's chain reserves before it
    /// buffers a shared write, so that an entry that cannot be had makes the write a barrier of
    /// the chain instead of an allocator failure inside [`Tx::write`]. An index that would have to
    /// grow is grown here, fallibly, and rebuilt over the entries, so that the buffering that
    /// follows within the reservation allocates nothing (its `reindex` finds the
    /// index large enough). Nothing when the capacity suffices.
    pub fn try_reserve(
        &mut self,
        additional: usize,
    ) -> Result<(), std::collections::TryReserveError> {
        self.entries.try_reserve(additional)?;
        let n = self.entries.len().saturating_add(additional);
        if n > LINEAR_REDO {
            let size = n
                .saturating_mul(2)
                .checked_next_power_of_two()
                .unwrap_or(usize::MAX)
                .max(INDEX_MIN);
            if self.index.len() < size {
                let mut index = Vec::new();
                index.try_reserve_exact(size)?;
                index.resize(size, EMPTY);
                self.index = index;
                self.reindex();
            }
        }
        Ok(())
    }

    /// The number of `location`'s newest entry, if any (ADR-028 C.2; slice WS-L2.1): broader Level
    /// 0's chain asks it before a shared read, since a read that the buffer would answer from an
    /// earlier, unreleased segment's write — an entry below the innermost layer's mark — is a
    /// barrier.
    pub fn newest(&self, heap: &SharedHeap, location: Location) -> Option<usize> {
        self.find(heap, location)
    }

    /// The number of the location's newest entry, if any: the only one outside layers; inside
    /// them the innermost layer's that wrote it (ADR-020 B.2).
    fn find(&self, heap: &SharedHeap, location: Location) -> Option<usize> {
        if self.entries.len() <= LINEAR_REDO {
            return self.entries.iter().rposition(|e| e.location == location);
        }
        let mask = self.index.len() - 1;
        let hash = heap.ident_hash(location.object());
        let mut slot = redo_home(hash, location.unit(), self.index.len());
        loop {
            let k = self.index[slot];
            if k == EMPTY {
                return None;
            }
            if self.entries[k as usize].location == location {
                return Some(k as usize);
            }
            slot = (slot + 1) & mask;
        }
    }

    /// Enters entry `k` into the index (linear probing): into the slot of the entry it shadows,
    /// which the index holds as its location's newest, or into a free slot.
    fn index_entry(&mut self, k: usize) {
        let entry = self.entries[k];
        if entry.shadows != EMPTY
            && let Some(slot) = self.slot_of(entry.shadows as usize)
        {
            self.index[slot] = k as u32;
            return;
        }
        let mask = self.index.len() - 1;
        let mut slot = redo_home(entry.hash, entry.location.unit(), self.index.len());
        while self.index[slot] != EMPTY {
            slot = (slot + 1) & mask;
        }
        self.index[slot] = k as u32;
    }

    /// The index slot that holds entry `k`, its location's newest entry (ADR-020 B.2). Every
    /// newest entry has one; a probe that reaches a free slot first answers `None`, which debug
    /// builds report.
    fn slot_of(&self, k: usize) -> Option<usize> {
        let mask = self.index.len() - 1;
        let entry = &self.entries[k];
        let mut slot = redo_home(entry.hash, entry.location.unit(), self.index.len());
        loop {
            match self.index[slot] {
                found if found as usize == k => return Some(slot),
                EMPTY => {
                    debug_assert!(
                        false,
                        "redo entry {k} is its location's newest but unindexed"
                    );
                    return None;
                }
                _ => slot = (slot + 1) & mask,
            }
        }
    }

    /// Empties index slot `hole` (linear probing's backward shift, allocation-free): every later
    /// slot of its cluster whose entry's home slot the hole would cut off moves back into it. A
    /// layer's discard empties slots newest first, the reverse of their insertion, so each emptied
    /// slot ends its probe chains and nothing moves; the shift keeps the index whole for a slot
    /// emptied in any order.
    fn unindex(&mut self, mut hole: usize) {
        let mask = self.index.len() - 1;
        let mut next = (hole + 1) & mask;
        loop {
            let k = self.index[next];
            if k == EMPTY {
                break;
            }
            let entry = &self.entries[k as usize];
            let home = redo_home(entry.hash, entry.location.unit(), self.index.len());
            // The entry stays when its home lies cyclically in (hole, next].
            if (next.wrapping_sub(home) & mask) >= (next.wrapping_sub(hole) & mask) {
                self.index[hole] = k;
                hole = next;
            }
            next = (next + 1) & mask;
        }
        self.index[hole] = EMPTY;
    }

    /// The version the commit's lock remembered for the orec of read-set `entry`, if the commit
    /// holds it (D.5 step 3): a cell's or a binding's from its redo entry, a stripe's from the
    /// commit's sorted scratch of the stripes it holds.
    fn locked_version(&self, heap: &SharedHeap, entry: ReadEntry) -> Option<u64> {
        match entry {
            ReadEntry::Cell { storage, index, .. } => self
                .find(
                    heap,
                    Location::Cell {
                        storage,
                        index: index as usize,
                    },
                )
                .map(|k| self.entries[k].locked),
            ReadEntry::Binding { binding, .. } => self
                .find(heap, Location::Binding { binding })
                .map(|k| self.entries[k].locked),
            ReadEntry::Stripe { stripe, .. } => self
                .locks
                .binary_search_by_key(&stripe, |&(index, _)| index)
                .ok()
                .map(|i| self.locks[i].1),
        }
    }

    /// Whether the commit's sorted scratch has the stripe of every entry in `range`: an entry whose
    /// stripe carried the commit's age already relies on an earlier one having locked it.
    fn holds_the_stripes_of(
        &self,
        heap: &SharedHeap,
        stripes: &StripeTable,
        range: std::ops::Range<usize>,
    ) -> bool {
        self.entries[range].iter().all(|entry| {
            let Location::Slot { object, slot } = entry.location else {
                return true;
            };
            shared::stripe_of(stripes, heap, object, slot)
                .stripe()
                .is_some_and(|stripe| {
                    self.locks
                        .binary_search_by_key(&stripe, |&(index, _)| index)
                        .is_ok()
                })
        })
    }

    /// Releases what the commit locked — the inline orecs of the first `locked` entries and every
    /// stripe of its scratch — at the versions they carried (D.5: a failure in steps 1–3 wrote
    /// nothing).
    fn release_unchanged(&self, heap: &SharedHeap, stripes: &StripeTable, locked: usize) {
        for entry in &self.entries[..locked] {
            if let Some(orec) = shared::inline_orec(heap, entry.location) {
                orec.store(Orec::Unlocked(entry.locked));
            }
        }
        for &(index, version) in &self.locks {
            stripes
                .orec(index as usize)
                .store(Orec::Unlocked(version).to_word(), Ordering::SeqCst);
        }
    }
}

/// Why a transactional access or a commit cannot go on and the attempt must retry (ADR-019 B.6):
/// internal conflict recovery, never an application exception, cancellation or callback (§16.5,
/// §4.16.6; F-34.3-090). Plain data; the retry transition is `Interpreter::retry_attempt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Conflict {
    /// A read could not be made consistent (D.3 step 4): the read set failed its revalidation,
    /// or the location changed between the sample and the recheck.
    ReadInvalidated,
    /// The commit met an orec an older transaction's commit holds, released what it locked and
    /// gives way (B.9: no commit waits for a younger one, so no cycle forms).
    OlderHolder,
    /// The commit's validation failed (D.5 step 3): a read-set entry no longer carries its
    /// version.
    ValidationFailed,
    /// Authority changed under the attempt (D.5 step 1; §4.15.6): a `Granted` or `Lent` orec, or a
    /// live grant that now suspends a write.
    AuthorityChanged,
    /// The code-modification epoch changed (B.10): the attempt reruns under the new code.
    CodeChanged,
    /// The transaction is doomed (ADR-020 E.3): while one of its families lives, an established
    /// outcome lost its justification — a failed family extension, a stale read of the parent's
    /// own, a code change — or a member would wait on another transaction's grant or a regrant
    /// met an older transaction's registration; every execution of the transaction stops at its
    /// next safepoint and the outermost attempt retries, performing the root's wait at its retry
    /// point (whole-outer-attempt retry, D35 question 1). Declared by slice M6.0. Since WS-T4.1
    /// the TM answers it where it finds a retained read stale: a family member's extension that
    /// meets a stale R_P, chain or R_est ([`Tx::with_view`]; C.4) and a failed family extension
    /// ([`extend_family`]; D.1 step 1, C.5). WS-F4.1 performs it: the detector sets the root's
    /// flag, and the members abandon.
    Doomed,
    /// A witness exhaustion (ADR-020 F.6; §27.6.6): a read set or a family's retained reads that
    /// would pass [`RETAINED_READS`] — a family member's, its layers' and nested folds' included —
    /// or that could not grow (`try_reserve`). **Not a retry**, whose attempt would meet the same
    /// bound: a member stops, discards its contribution and hands in an exhaustion, which ends its
    /// operation with an operation-level `ResourceExhausted` failure; an outer attempt aborts
    /// without retrying and its boundary delivers its reservation (WS-F4.1, WS-X2.1). Answered
    /// since WS-T4.1 and routed so since WS-F4.1, a failure export's read included since WS-X2.1
    /// (`Export::Exhausted`); outside a family only a failed allocation reaches it.
    Exhausted,
}

impl Conflict {
    /// A short description for diagnostics (`RuntimeDiagnostics attempts`, N).
    pub const fn describe(self) -> &'static str {
        match self {
            Conflict::ReadInvalidated => "a shared read could not be made consistent",
            Conflict::OlderHolder => "an older transaction's commit holds a location",
            Conflict::ValidationFailed => "the commit's validation failed",
            Conflict::AuthorityChanged => "authority changed under the attempt",
            Conflict::CodeChanged => "code was modified while the attempt ran",
            Conflict::Doomed => "an established outcome of the transaction lost its justification",
            Conflict::Exhausted => "a read set or a witness passed its bound or could not grow",
        }
    }
}

/// What a successful [`Tx::commit`] did (ADR-019 D.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Committed {
    /// The redo buffer was empty: the attempt committed at its last read-version sample `rv`,
    /// with no lock, no clock tick and no validation.
    ReadOnly {
        /// The read version the attempt's reads are consistent at.
        rv: u64,
    },
    /// The redo buffer was written back at write version `wv` — under [`Tick`]
    /// `GVC.fetch_add(1) + 1`, under [`NoTick`] `GVC + 1` read after the write-back (D.8) —;
    /// every orec it wrote was released at `max(wv, v + 1)`, at least `wv` and above its previous
    /// version `v`.
    Written {
        /// The commit's write version.
        wv: u64,
    },
}

/// The read version a new attempt starts at (ADR-019 B.4 step 2): the global clock, sampled
/// sequentially consistent — the attempt's first view point (D.3).
pub fn read_version() -> u64 {
    GVC.load(Ordering::SeqCst)
}

/// Raises the global clock to `position` at least, so that every later [`read_version`] contains
/// the event that recorded it (ADR-019 C.2, D.3): for an attempt that begins again because it
/// cannot extend its view where it learns of the event ([`Tx::extend_past`] raises the clock
/// itself). The event did not tick: without this the next attempt could sample the clock below the
/// position and begin again for ever.
pub fn raise_clock(position: u64) {
    #[cfg(test)]
    if position > GVC.load(Ordering::SeqCst) {
        shared::clock_moves();
    }
    GVC.fetch_max(position, Ordering::SeqCst);
}

/// The commit clock of a writing commit (ADR-019 D.8; ADR-006 open question 4; §16.3): where
/// [`Tx::commit_with`] takes the write version `wv` its releases start from (D.5 steps 2 and 5).
/// Two variants exist, [`Tick`] (the default) and [`NoTick`]; the module documentation says why
/// each is sound and how the default is chosen ([`DefaultClock`]). The trait is sealed: the
/// soundness argument covers these two and nothing else.
pub trait CommitClock: sealed::Sealed {
    /// Whether a writing commit ticks [`GVC`].
    const TICKS: bool;
    /// The variant's name, as `mt-conformance`'s benches print it.
    const NAME: &'static str;

    /// D.5 step 2, after every lock and before the validation: [`Tick`] ticks the clock and
    /// answers `GVC.fetch_add(1) + 1`; [`NoTick`] does nothing and answers 0.
    fn tick() -> u64;

    /// The write version, taken after the write-back (D.5 step 4) from what [`tick`](Self::tick)
    /// answered: [`Tick`] answers its tick; [`NoTick`] reads the clock now and answers `GVC + 1`,
    /// so that `max(wv, v + 1)` is an ordinary write's `max(GVC, v) + 1`.
    fn write_version(ticked: u64) -> u64;
}

mod sealed {
    /// Seals [`super::CommitClock`].
    pub trait Sealed {}
    impl Sealed for super::Tick {}
    impl Sealed for super::NoTick {}
}

/// D.8's default commit clock: one [`GVC`], which a writing commit ticks after it has locked its
/// orecs, `wv := GVC.fetch_add(1) + 1`. Read-only commits and ordinary writes never tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Tick;

impl CommitClock for Tick {
    const TICKS: bool = true;
    const NAME: &'static str = "tick";

    #[inline(always)]
    fn tick() -> u64 {
        #[cfg(test)]
        shared::clock_moves();
        GVC.fetch_add(1, Ordering::SeqCst) + 1
    }

    #[inline(always)]
    fn write_version(ticked: u64) -> u64 {
        ticked
    }
}

/// D.8's alternative commit clock: no tick at commit either. The commit reads [`GVC`] after its
/// write-back and releases every orec at `Unlocked(max(GVC, v) + 1)`, as an ordinary write does,
/// relying on D.3's lazy clock (the module documentation has the soundness argument).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct NoTick;

impl CommitClock for NoTick {
    const TICKS: bool = false;
    const NAME: &'static str = "no-tick";

    #[inline(always)]
    fn tick() -> u64 {
        0
    }

    #[inline(always)]
    fn write_version(_ticked: u64) -> u64 {
        GVC.load(Ordering::SeqCst) + 1
    }
}

/// The commit clock [`Tx::commit`] commits under (ADR-019 D.8): [`Tick`], or [`NoTick`] in a build
/// with the cargo feature `commit-no-tick`.
#[cfg(not(feature = "commit-no-tick"))]
pub type DefaultClock = Tick;

/// The commit clock [`Tx::commit`] commits under (ADR-019 D.8): [`NoTick`] in this build, which has
/// the cargo feature `commit-no-tick`; [`Tick`] otherwise.
#[cfg(feature = "commit-no-tick")]
pub type DefaultClock = NoTick;

/// The TM state of one attempt, borrowed from its record for one access or one commit (ADR-019
/// D.3–D.5; see the module documentation for the contract). The fields are the record's
/// (`mt_process::attempt::Attempt`'s `age`, `rv`, `reads` and `redo`), and, inside an
/// `atomicNested:` layer, the innermost layer's mark in the redo buffer ([`Tx::in_layer`]); a
/// family member's also borrows its family's view ([`Tx::with_view`]).
#[derive(Debug)]
pub struct Tx<'a> {
    /// The transaction's age (A.1): its first attempt's id, kept across retries, unique among
    /// live transactions; a commit locks orecs as `TxLocked(age)` and older wins (B.9).
    pub age: AttemptId,
    /// The read version (D.3): every read-set entry was valid at it.
    pub rv: &'a mut u64,
    /// The shared reads.
    pub reads: &'a mut ReadSet,
    /// The shared writes.
    pub redo: &'a mut RedoBuffer,
    /// The innermost open layer's mark in `redo` (ADR-020 B.2; the record's `marks.redo`), at
    /// which [`Tx::write`] and [`Tx::write_unit`] buffer ([`RedoBuffer::put_layered`]); 0 outside
    /// layers.
    layer: u32,
    /// A family member's view (ADR-020 C.3; [`Tx::with_view`]), `None` for an outer attempt.
    view: Option<ViewRef<'a>>,
    /// A family member's witness log (ADR-020 D.3; the record's `witness`), into which a
    /// candidate's reads that its view answers record their datums; `None` for an outer attempt.
    witness: Option<&'a mut WitnessLog>,
}

/// The windows of D.3's extension in which `Tx::read_with`'s hook runs: after the sample, after
/// the revalidation, before `rv := s`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Window {
    AfterSample,
    AfterRevalidation,
    BeforeRvUpdate,
}

impl<'a> Tx<'a> {
    /// The TM state of an attempt of the transaction aged `age` (the record's fields).
    pub fn new(
        age: AttemptId,
        rv: &'a mut u64,
        reads: &'a mut ReadSet,
        redo: &'a mut RedoBuffer,
    ) -> Tx<'a> {
        Tx {
            age,
            rv,
            reads,
            redo,
            layer: 0,
            view: None,
            witness: None,
        }
    }

    /// This `Tx` inside the `atomicNested:` layer that began at `mark` in the redo buffer — the
    /// innermost open layer, the record's `marks.redo` (ADR-020 B.2; §20.14): its writes shadow
    /// the enclosing layers' entries instead of overwriting them ([`RedoBuffer::put_layered`]),
    /// so the layer's discard restores them; its reads answer the newest entry, as every read
    /// does. `mt_interp::transactions`' `tx()` builds it from the record (WS-T3.1). Outside
    /// layers [`Tx::new`]'s mark 0 holds.
    pub fn in_layer(self, mark: u32) -> Tx<'a> {
        Tx {
            layer: mark,
            ..self
        }
    }

    /// The TM state of a family member (ADR-020 C.3–C.4, D.3, H.6): this `Tx` — the member's own
    /// record's fields — reading through its family's `view`, with the record's `witness` log. A
    /// shared read answers, in C.3's order:
    ///
    /// 1. the member's own redo buffer, layers included, unrecorded (§16.7.9; F-34.3-060);
    /// 2. for the head only, the established predecessors' delta D, under the family's delta lock
    ///    — stable while the head runs, since the owner establishes only the next position;
    /// 3. the frozen parent view's redo P;
    /// 4. when the parent is itself a member, the parent's own chain: its family's D (that member
    ///    runs as the head, H.6) and P, and so on outward;
    /// 5. the base at the member's `rv`, recorded with per-read validation, within
    ///    [`RETAINED_READS`] entries ([`Conflict::Exhausted`] past them, F.6). A version past `rv`
    ///    extends as ADR-019 D.3 does — the sample first, `s := max(GVC.fetch_max(v), v)` — but
    ///    revalidates every part of the view (C.4): the frozen parent read set R_P and the chain's
    ///    reads, and for the head the retained reads R_est, a failure there dooming the
    ///    transaction ([`Conflict::Doomed`], E.3: an established outcome or the parent's own
    ///    execution lost its justification); then its own reads and the recheck of the location,
    ///    a failure there re-executing the member ([`Conflict::ReadInvalidated`], E.1); then `rv
    ///    := s`, and the head raises the family's `rv` with `fetch_max` (C.4), which keeps C.5's
    ///    invariant (I): it revalidated every retained read after the sample. A candidate (M6b)
    ///    keeps its `rv` private.
    ///
    /// **A candidate** (`view.head` false; M6b, slice WS-T4.2) skips step 2 — it runs under the
    /// implicit summary of every unestablished predecessor, "success, empty delta" (§16.7.5) — and
    /// records every read answered at steps 3–5 in `witness` as a datum `(location, word)`
    /// ([`WitnessEntry`]; D.3): the value's oop bits for a pointer-valued location, the unit's
    /// contents for a byte or word object's unit ([`Tx::read_unit`], which [`Tx::write_unit`]
    /// reads through), after the read is valid — a base read once it is recorded in the read set,
    /// its extension included. A read its own redo answers records nothing (§16.7.9: no comparison
    /// with the entry state), and neither does the exclusive holder's plain read of its `Granted`
    /// cell, owner-only storage that one member at a time reaches (C.1). The head records no datum:
    /// it reads its actual entry state. A datum the log cannot take — past [`WITNESS_ENTRIES`] or
    /// on a failed growth — answers [`Conflict::Exhausted`]: the candidate must stop, wait for its
    /// turn and re-execute as the head (F.6's first bullet; [`validate_promotion`] and
    /// [`validate_contribution`] refuse its exhausted log), which the interpreter tells from a
    /// read-set exhaustion by the log's [`WitnessLog::exhausted`].
    ///
    /// Writes go to the member's own redo buffer as an attempt's do. `mt_interp`'s `tx()` builds
    /// the view from the member's record (`MemberLink`'s family and mode, the record's witness;
    /// WS-F4.1 through WS-T3's `transactions.rs`), once per access, so a candidate promoted at its
    /// turn reads D from its next access on (J.3).
    pub fn with_view(self, view: ViewRef<'a>, witness: &'a mut WitnessLog) -> Tx<'a> {
        Tx {
            view: Some(view),
            witness: Some(witness),
            ..self
        }
    }

    /// Begins an attempt (B.4 step 2, B.6 step 3): drops both logs and samples the read version
    /// afresh ([`read_version`]); the age stays.
    pub fn begin(&mut self) {
        self.discard();
        *self.rv = read_version();
    }

    /// Drops the read set and the redo buffer without allocating (B.6 step 2, B.7; §27.6.8):
    /// nothing the attempt buffered was published, so a rollback writes no shared location.
    pub fn discard(&mut self) {
        self.reads.clear();
        self.redo.clear();
    }

    /// The value of the pointer-valued shared `location` in the attempt's view (D.3): a cell, a
    /// `var` binding's `VALUE`, a slot of a region-0 object or a class-side `var` slot (WS-T2.2).
    ///
    /// 1. the attempt's own redo entry for the location answers, if there is one — inside layers
    ///    the newest, so a layer reads its own write before an enclosing layer's (ADR-020 B.2);
    /// 2. otherwise the location's orec is loaded — a cell's inline, a binding's `OREC`, a slot's
    ///    stripe (D.1): `TxLocked` waits (D.6: spin, then yield; a single-worker heap never meets a
    ///    hold, which debug builds assert); `Granted` is the exclusive holder's owner-only cell,
    ///    read plainly and not recorded; `Unlocked(v)`, or a cell's `Lent(v)`, loads the value and
    ///    reloads the orec, repeating on a change;
    /// 3. `v ≤ rv` records `(orec, v)` — for a stripe its index, no oop — and answers the value;
    /// 4. `v > rv` extends, in this order: samples `s := max(GVC.fetch_max(v), v)` (the lazy
    ///    clock), revalidates the whole read set, rechecks that the location still carries `v`,
    ///    and only then sets `rv := s` and records the location.
    ///
    /// A failed revalidation or recheck answers `ModeFault::Conflict(Conflict::ReadInvalidated)`:
    /// the attempt retries (B.6). A location outside its object answers `Cell(Bounds)`.
    pub fn read(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        location: Location,
    ) -> Result<Oop, ModeFault> {
        self.read_with(tables, heap, location, |_| {})
    }

    /// The 64-bit unit at `location` — `Slot { object, slot: unit }` of a shared byte or word
    /// object — in the attempt's view (D.1, D.3): the attempt's own redo entry for the unit first,
    /// for a family member the family's view next (ADR-020 C.3, [`Tx::with_view`]), otherwise the
    /// unit read whole under its stripe and recorded as [`Tx::read`] records a slot.
    pub fn read_unit(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        location: Location,
    ) -> Result<u64, ModeFault> {
        if let Some(k) = self.redo.find(heap, location) {
            return self.redo.entries[k]
                .unit
                .ok_or(ModeFault::Cell(CellError::Bounds));
        }
        if let Some((_, unit)) = self.view_value(heap, location) {
            let bits = unit.ok_or(ModeFault::Cell(CellError::Bounds))?;
            self.witnessed(location, UNIT_VALUE, Some(bits))?;
            return Ok(bits);
        }
        let (bits, version, stripe) =
            shared::load_unit(tables, heap, location).map_err(ModeFault::Cell)?;
        let entry = ReadEntry::Stripe { stripe, version };
        self.accept(tables, heap, entry, |_| {})?;
        self.witnessed(location, UNIT_VALUE, Some(bits))?;
        Ok(bits)
    }

    /// [`Tx::read`] with `window` called in each window of the extension — the test-only hook of
    /// D.3 (`extension_samples_before_revalidating`); `read` passes a closure that does nothing.
    fn read_with(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        location: Location,
        window: impl FnMut(Window),
    ) -> Result<Oop, ModeFault> {
        // A unit's entry is read through `read_unit`, never as a pointer value.
        let pointer = |(value, unit): (Oop, Option<u64>)| match unit {
            None => Ok(value),
            Some(_) => Err(ModeFault::Cell(CellError::Bounds)),
        };
        if let Some(k) = self.redo.find(heap, location) {
            let entry = self.redo.entries[k];
            return pointer((entry.value, entry.unit));
        }
        if let Some(found) = self.view_value(heap, location) {
            let value = pointer(found)?;
            self.witnessed(location, value, None)?;
            return Ok(value);
        }
        let read = shared::load_location(tables, heap, location).map_err(ModeFault::Cell)?;
        let Some(version) = read.version else {
            // The holder of an exclusive ordinary grant: owner-only for it (C.2), no entry — and
            // no datum: one member at a time reaches a footprint lent to it (ADR-020 C.1).
            return Ok(read.value);
        };
        let entry = match (location, read.stripe) {
            (Location::Cell { storage, index }, _) => ReadEntry::Cell {
                storage,
                index: u32::try_from(index).map_err(|_| ModeFault::Cell(CellError::Bounds))?,
                version,
            },
            (Location::Binding { binding }, _) => ReadEntry::Binding { binding, version },
            (Location::Slot { .. }, Some(stripe)) => ReadEntry::Stripe { stripe, version },
            (Location::Slot { .. }, None) => return Err(ModeFault::Cell(CellError::Corrupt)),
        };
        self.accept(tables, heap, entry, window)?;
        self.witnessed(location, read.value, None)?;
        Ok(read.value)
    }

    /// A candidate's datum for a read its view answered (ADR-020 C.3, D.3; slice WS-T4.2): the
    /// pointer `value`'s bits, or a unit's contents `unit`, recorded in its witness log; nothing
    /// for an outer attempt or the head, so their reads pay one test of the view. A log that can
    /// take no more answers [`Conflict::Exhausted`] (F.6).
    #[inline(always)]
    fn witnessed(
        &mut self,
        location: Location,
        value: Oop,
        unit: Option<u64>,
    ) -> Result<(), ModeFault> {
        match self.view {
            Some(view) if !view.head => self.record_datum(location, value, unit),
            _ => Ok(()),
        }
    }

    /// [`Tx::witnessed`]'s record, out of the read path's line.
    #[cold]
    #[inline(never)]
    fn record_datum(
        &mut self,
        location: Location,
        value: Oop,
        unit: Option<u64>,
    ) -> Result<(), ModeFault> {
        let Some(witness) = self.witness.as_deref_mut() else {
            return Ok(());
        };
        let entry = WitnessEntry {
            location,
            datum: unit.unwrap_or(value.raw()),
            reference: unit.is_none(),
        };
        if witness.record_datum(entry) || !witness.exhausted() {
            Ok(())
        } else {
            Err(ModeFault::Conflict(Conflict::Exhausted))
        }
    }

    /// Steps 3–4 of [`Tx::read`] for a read that found `entry` (D.3): within `rv` it is recorded;
    /// past it the read extends — sample, revalidate, recheck, and only then `rv := s` — and is
    /// recorded, or the attempt must retry. `window` is the test-only hook of the extension.
    ///
    /// A family member's extension (ADR-020 C.4) revalidates the retained reads of its view
    /// first — R_P and the chain's, R_est for the head —, whose failure dooms the transaction,
    /// and then its own reads; the head raises the family's `rv` after `rv := s`. Its read set
    /// holds at most [`RETAINED_READS`] entries (F.6), each `(orec, version)` once (WS-K71).
    fn accept(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        entry: ReadEntry,
        mut window: impl FnMut(Window),
    ) -> Result<(), ModeFault> {
        let limit = if self.view.is_some() {
            member_bound()
        } else {
            usize::MAX
        };
        let key = read_key(heap, entry);
        let version = entry.version();
        if version <= *self.rv {
            return self
                .reads
                .record(heap, entry, key, limit)
                .map_err(ModeFault::Conflict);
        }
        // The extension (D.3 step 4): sample, revalidate, recheck, and only then `rv := s`.
        let sample = self
            .sample_past(tables, heap, version, &mut window)
            .map_err(ModeFault::Conflict)?;
        window(Window::AfterRevalidation);
        if !entry.holds(tables, heap) {
            return Err(ModeFault::Conflict(Conflict::ReadInvalidated));
        }
        window(Window::BeforeRvUpdate);
        self.reads
            .reserve(key, limit)
            .map_err(ModeFault::Conflict)?;
        // `rv := s` and the record allocate nothing (F.6): the record takes the room just
        // reserved, an index it builds or grows included — debug builds hold it to that with a
        // `NoAllocZone` that ends with `accept` (the review of slice WS-K71). A candidate's datum
        // (`witnessed`) then takes its room with `try_reserve`; a failed one leaves the witness
        // exhausted, the candidate's speculation lost (F.6), never an allocator failure.
        #[cfg(debug_assertions)]
        let _zone = mt_core::no_alloc::NoAllocZone::enter();
        self.raise(sample);
        self.reads
            .record(heap, entry, key, limit)
            .map_err(ModeFault::Conflict)
    }

    /// The first half of an extension (D.3 step 4; ADR-020 C.4): the clock sampled at or above
    /// `version`, then the reads revalidated — a member's retained ones first, whose failure
    /// dooms the transaction, then its own. Answers the sample, which [`raise`](Self::raise)
    /// installs once the caller has made its own recheck.
    fn sample_past(
        &self,
        tables: &SharedTables,
        heap: &SharedHeap,
        version: u64,
        window: &mut impl FnMut(Window),
    ) -> Result<u64, Conflict> {
        #[cfg(test)]
        if version > GVC.load(Ordering::SeqCst) {
            shared::clock_moves();
        }
        let sample = GVC.fetch_max(version, Ordering::SeqCst).max(version);
        window(Window::AfterSample);
        if let Some(view) = self.view
            && !retained_hold(tables, heap, view.family, view.head)
        {
            return Err(Conflict::Doomed);
        }
        if !revalidate(tables, heap, [self.reads.entries()]) {
            return Err(Conflict::ReadInvalidated);
        }
        Ok(sample)
    }

    /// `rv := sample` at the end of an extension, a head raising its family's `rv` with it
    /// (ADR-020 C.4). Allocation-free.
    fn raise(&mut self, sample: u64) {
        *self.rv = sample;
        if let Some(view) = self.view
            && view.head
        {
            view.family.rv().fetch_max(sample, Ordering::SeqCst);
        }
    }

    /// Extends the attempt's view past `position`, the clock position at which an event of another
    /// execution gave back authority over owner-only storage (§3.4.1; ADR-019 C.2, D.3): nothing
    /// when the read version covers it; otherwise D.3's extension without a location — sample,
    /// revalidate, `rv := s` — so that every read the attempt keeps was still current after the
    /// event. A stale read answers [`Conflict::ReadInvalidated`], a member's stale retained read
    /// [`Conflict::Doomed`], as a shared read's extension does: no view contains both it and the
    /// event. The owner-only storage itself enters no read set: from the event on nobody else
    /// writes it while the attempt runs.
    ///
    /// Why `position <= rv` is enough: `position` is the clock the event read, plus one
    /// (`ReturnPositions`), after everything done under the authority that ended; the clock only
    /// grows, so the sample that set `rv` follows that read, and D.3's argument holds with the
    /// event's read of the clock in the place of a write's.
    pub fn extend_past(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        position: u64,
    ) -> Result<(), Conflict> {
        if position <= *self.rv {
            return Ok(());
        }
        let sample = self.sample_past(tables, heap, position, &mut |_| {})?;
        self.raise(sample);
        Ok(())
    }

    /// Records what an admitted access of the attempt depends on beside its location: that no
    /// ordinary grant over `subject` suspends `op` at the point where the attempt is placed (§3.4.1,
    /// §4.14.2; [`crate::grant_versions`]). The state of the grants is read like a shared location
    /// (D.3): a version past `rv` extends the view, and one that no longer fits the reads retries the
    /// attempt. One load of an orec and one lookup in the read set.
    pub fn admitted_under(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        subject: GrantSubject,
        op: Access,
    ) -> Result<(), ModeFault> {
        let entry = grant_versions::current(tables.stripes(), heap, subject, op)
            .map_err(ModeFault::Cell)?;
        self.accept(tables, heap, entry, |_| {})
    }

    /// Records what a refusal rests on (§4.14.2; [`Ground`]), before the program learns of it: from
    /// then on the attempt keeps the refusal only as long as it stands. A later view that no longer
    /// has it, and a commit after the grant's return, begin the attempt again.
    pub fn refused_on(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        ground: &Ground,
    ) -> Result<(), Conflict> {
        for &entry in ground.entries()? {
            match self.accept(tables, heap, entry, |_| {}) {
                Ok(()) => {}
                Err(ModeFault::Conflict(conflict)) => return Err(conflict),
                Err(_) => return Err(Conflict::ReadInvalidated),
            }
        }
        Ok(())
    }

    /// C.3 steps 2–4 (ADR-020; H.6): the value and unit the family view holds for `location`, if
    /// any part of it does — for the head its family's D first, then P, then, outward, each
    /// enclosing family's D and P, the parent members having run as heads. `None` for an outer
    /// attempt, and when the base answers.
    fn view_value(&self, heap: &SharedHeap, location: Location) -> Option<(Oop, Option<u64>)> {
        let view = self.view?;
        let (mut family, mut head) = (view.family, view.head);
        loop {
            if head {
                let delta = family
                    .delta()
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                if let Some(k) = delta.redo.find(heap, location) {
                    let entry = delta.redo.entries[k];
                    return Some((entry.value, entry.unit));
                }
            }
            let frozen = family.frozen_redo();
            if let Some(k) = frozen.find(heap, location) {
                return Some((frozen.value(k), frozen.contents(k)));
            }
            family = family.outer()?;
            head = true;
        }
    }

    /// Buffers `value` for the pointer-valued shared `location` (D.4) — a cell, a `var` binding's
    /// `VALUE`, a slot of a region-0 object or a class-side `var` slot —, replacing an earlier
    /// write of it in the attempt, or, inside a layer, in the layer and shadowing an enclosing
    /// layer's (ADR-020 B.2; [`Tx::in_layer`]); no orec is touched. The caller validated `value`
    /// for repeated sharing and checked the authority first (see the module documentation). A
    /// location outside its object answers `ModeFault::Cell(CellError::Bounds)`.
    pub fn write(
        &mut self,
        heap: &SharedHeap,
        location: Location,
        value: Oop,
    ) -> Result<(), ModeFault> {
        let in_bounds = match location {
            Location::Cell { storage, index } => shared::cell_ok(heap, storage, index),
            Location::Binding { binding } => shared::binding_ok(heap, binding),
            Location::Slot { object, slot } => shared::pointer_slot_ok(heap, object, slot),
        };
        if !in_bounds {
            return Err(ModeFault::Cell(CellError::Bounds));
        }
        self.redo
            .put_layered(heap, location, value, None, self.layer);
        Ok(())
    }

    /// Buffers the bits of `bits` that `mask` selects for the 64-bit unit at `location` of a
    /// shared byte or word object (D.1, D.4). The unit is written back whole at the commit, so
    /// the write reads it first in the attempt's view ([`Tx::read_unit`]: its own redo — inside a
    /// layer the newest entry, an enclosing layer's included —, or a transactional read whose
    /// read-set entry the commit validates) — another process's bytes of the unit are never lost
    /// to the write-back — and buffers it as [`Tx::write`] buffers a value, in the innermost
    /// layer. A location that is no unit answers `Bounds`.
    pub fn write_unit(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        location: Location,
        mask: u64,
        bits: u64,
    ) -> Result<(), ModeFault> {
        let current = self.read_unit(tables, heap, location)?;
        let next = (current & !mask) | (bits & mask);
        self.redo
            .put_layered(heap, location, UNIT_VALUE, Some(next), self.layer);
        Ok(())
    }

    /// Commits the attempt's shared writes (D.5) under the [`DefaultClock`] (D.8: [`Tick`], or
    /// [`NoTick`] in a build with the feature `commit-no-tick`), leaving both logs empty whatever
    /// it answers: [`Tx::commit_with`], which says what each step does.
    #[inline]
    pub fn commit(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
    ) -> Result<Committed, ModeFault> {
        self.commit_with::<DefaultClock>(tables, heap)
    }

    /// Commits the attempt's shared writes (D.5; §16.3) under the commit clock `C` (D.8), leaving
    /// both logs empty whatever it answers.
    ///
    /// An empty redo buffer commits at the last `rv` sample: no lock, no tick, no validation
    /// ([`Committed::ReadOnly`]), under either clock. Otherwise, in one step that neither
    /// allocates nor reaches a safepoint (D.6):
    ///
    /// 1. **lock**: each distinct orec of the redo buffer — a cell's, a binding's `OREC`, a stripe
    ///    (D.1) — from `Unlocked(v)` to `TxLocked(age)`, remembering `v`; a stripe two entries
    ///    share is locked once, the second entry finding it held by this commit. A storage whose
    ///    `STATE` records a grant over the whole of it fails the commit, and so does a cell's
    ///    `Granted` or `Lent` orec — authority changed under the attempt (§4.15.6). An orec another
    ///    holder has is settled by age (B.9): an ordinary writer (`TxLocked(0)`) and a younger
    ///    commit are waited for, an older commit wins and this one gives way, and then waits with
    ///    no location in its hands until that hold has ended (`Tx::outwait`);
    /// 2. **clock**: under [`Tick`] `wv := GVC.fetch_add(1) + 1`; under [`NoTick`] nothing;
    /// 3. **validate**: every read-set entry's orec still `Unlocked` or `Lent` at its version, or
    ///    `TxLocked(age)` by this commit with the version its lock remembered;
    /// 4. **write back** every value, and every unit of a byte or word object whole (SeqCst);
    ///    under [`NoTick`] then `wv := GVC + 1`, the clock read after the last store;
    /// 5. **release** every orec once as `Unlocked(max(wv, v + 1))` ([`Committed::Written`]).
    ///
    /// A failure in steps 1–3 releases what it locked as `Unlocked(v)` — nothing was written — and
    /// answers `ModeFault::Conflict` (`OlderHolder`, `AuthorityChanged` or `ValidationFailed`: the
    /// attempt retries, B.6) or, for a corrupt orec, `ModeFault::Cell`. The linearization point of
    /// a writing commit is the end of step 3 under either clock: every orec it writes is held and
    /// every read is current. B.10's code-epoch comparison is the caller's, in the same step before
    /// this call.
    pub fn commit_with<C: CommitClock>(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
    ) -> Result<Committed, ModeFault> {
        let mut outcome = if self.redo.is_empty() {
            Ok(Committed::ReadOnly { rv: *self.rv })
        } else {
            self.commit_writes::<C>(tables, heap)
        };
        if let Err(ModeFault::Conflict(conflict)) = outcome {
            self.blame(tables, heap, conflict);
            if conflict == Conflict::OlderHolder
                && let Err(corrupt) = self.outwait(tables, heap)
            {
                outcome = Err(ModeFault::Cell(corrupt));
            }
        }
        self.discard();
        outcome
    }

    /// Waits until the older commit to which this one gave way has let go (B.9), with no location in
    /// its hands. The attempt is lost by then, and the next one would lose against the same hold: so a
    /// hold costs a transaction one attempt, however long it lasts (§16.8.2).
    ///
    /// It waits for one hold, that of the first location in the order of the writes which an older
    /// commit holds, and it is over when the word names anybody else or nobody: whoever comes after
    /// is not waited for here. Without a hold there is no wait, and none on a heap with one worker,
    /// where nobody could end it. The attempt still has its transaction-local grants, and whoever waits
    /// for one of them waits on; but a commit in its step waits for no grant, and the older one never
    /// waits for this one. So no cycle forms. Allocates nothing. `Err` for a word that nobody's commit
    /// stands behind.
    fn outwait(&self, tables: &SharedTables, heap: &SharedHeap) -> Result<(), CellError> {
        if heap.worker_count() <= 1 {
            return Ok(());
        }
        let hold = self.redo.entries().iter().find_map(|entry| {
            let orec = match entry.location {
                Location::Slot { object, slot } => {
                    shared::stripe_of(tables.stripes(), heap, object, slot)
                }
                at => shared::inline_orec(heap, at)?,
            };
            match orec.load() {
                Some(Orec::TxLocked(holder)) if holder != 0 && holder < self.age.0 => {
                    Some((orec, holder))
                }
                _ => None,
            }
        });
        let Some((orec, holder)) = hold else {
            return Ok(());
        };
        let mut waits = 0;
        while orec.load() == Some(Orec::TxLocked(holder)) {
            shared::wait_for_hold(heap, &mut waits, || orec.load())?;
        }
        Ok(())
    }

    /// Names what discards the attempt by `conflict` to the session's token (§16.8.2;
    /// [`crate::precedence`]), if the transaction has it: every read that no longer holds, a
    /// member's retained ones among them, the locations it writes that somebody else holds or has
    /// changed since `rv` when the commit could not lock, and the code. Before the logs are dropped;
    /// nothing to do once they are. A comparison for every other transaction. Allocates nothing.
    pub fn blame(&self, tables: &SharedTables, heap: &SharedHeap, conflict: Conflict) {
        let precedence = tables.precedence();
        if !precedence.has(self.age) {
            return;
        }
        if conflict == Conflict::CodeChanged {
            precedence.blame(self.age, Some(Mark::CODE));
            return;
        }
        if self.reads.is_empty() && self.redo.is_empty() && self.view.is_none() {
            return;
        }
        let mut found = false;
        let mut blame = |entry: ReadEntry| {
            if !entry.holds(tables, heap) {
                found = true;
                precedence.blame(self.age, Some(Mark::of_entry(tables, heap, entry)));
            }
        };
        self.reads.entries().iter().copied().for_each(&mut blame);
        if let Some(view) = self.view {
            for_retained(view.family, view.head, &mut |entry| {
                blame(entry);
                true
            });
        }
        if matches!(conflict, Conflict::OlderHolder | Conflict::AuthorityChanged) {
            for entry in self.redo.entries() {
                let orec = match entry.location {
                    Location::Slot { object, slot } => {
                        shared::stripe_of(tables.stripes(), heap, object, slot).load()
                    }
                    at => shared::inline_orec(heap, at).and_then(|orec| orec.load()),
                };
                if !matches!(orec, Some(Orec::Unlocked(version)) if version <= *self.rv) {
                    found = true;
                    precedence.blame(
                        self.age,
                        Some(Mark::of_location(tables, heap, entry.location)),
                    );
                }
            }
        }
        if !found {
            precedence.blame(self.age, None);
        }
    }

    /// Prepares [`Tx::commit`]'s allocation-free step (D.6): reaches the session's stripe table —
    /// installed when the session was wired, or allocated now at its first use —, gives the thread
    /// the note that says whose its holds are (D.6), and reserves the commit's scratch of the
    /// stripes it will lock, one per redo entry at most. Answers the table. A caller that enters an
    /// allocation-free zone of its own around the commit (the interpreter's boundary frame) calls
    /// it before; `commit` calls it again, which then allocates nothing.
    pub fn prepare_commit<'t>(&mut self, tables: &'t SharedTables) -> &'t StripeTable {
        let stripes = tables.stripes();
        shared::holders::prepare();
        self.redo.locks.clear();
        self.redo.locks.reserve(self.redo.entries.len());
        stripes
    }

    /// Steps 1–5 of [`Tx::commit_with`] over a non-empty redo buffer, under the commit clock `C`.
    fn commit_writes<C: CommitClock>(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
    ) -> Result<Committed, ModeFault> {
        debug_assert!(
            self.age.is_valid(),
            "a commit locks orecs with a valid age (ADR-019 A.1), not {:?}",
            self.age
        );
        // ADR-020 B.2: every layer was merged or discarded before the commit, so each location
        // has one entry and one lock, as without layers.
        debug_assert!(
            self.redo.entries.iter().all(|e| e.shadows == EMPTY),
            "a commit's redo buffer holds a layer's shadowing entry: every layer is merged \
             (fold_above) or discarded (truncate_to) before the commit (ADR-020 B.2)"
        );
        // D.6: the step allocates nothing while it holds an orec. The stripe table and the
        // scratch of the stripes it locks are therefore reached and reserved first
        // ([`Tx::prepare_commit`], which a caller inside a zone of its own has called before).
        let stripes = self.prepare_commit(tables);
        let committed = shared::holding(heap, || self.commit_held::<C>(tables, heap, stripes))?;
        // Slice WS-K89: every cell announced after every release, so that a watcher the
        // announcement wakes reads the committed value.
        announce(heap, &self.redo.entries);
        Ok(committed)
    }

    /// The allocation-free step of [`Tx::commit_writes`], from its first lock to its last release:
    /// others wait for it without a bound, so a panic in it ends the process ([`shared::holding`]).
    /// It takes no lock of `tables`, only their stripes: who waits for it may have that lock. Debug
    /// builds check it ([`shared::holders::no_commit_here`]).
    fn commit_held<C: CommitClock>(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        stripes: &StripeTable,
    ) -> Result<Committed, ModeFault> {
        let n = self.redo.entries.len();
        let _committing = shared::holders::committing(self.age.0);
        #[cfg(debug_assertions)]
        let _zone = mt_core::no_alloc::NoAllocZone::enter();
        for k in 0..n {
            if let Err(fault) = self.lock(stripes, heap, k) {
                self.redo.release_unchanged(heap, stripes, k);
                return Err(fault);
            }
        }
        #[cfg(test)]
        shared::waiting::pause();
        // Step 2 (D.8): `Tick` ticks the clock here, after every lock; `NoTick` does nothing.
        let ticked = C::tick();
        // In place, allocation-free: the validation looks a held stripe's version up by index.
        self.redo.locks.sort_unstable_by_key(|&(index, _)| index);
        debug_assert!(self.redo.holds_the_stripes_of(heap, stripes, 0..n));
        if !self.validate(tables, heap) {
            self.redo.release_unchanged(heap, stripes, n);
            return Err(ModeFault::Conflict(Conflict::ValidationFailed));
        }
        for entry in &self.redo.entries {
            write_back(heap, entry);
        }
        // `Tick`'s tick, or `NoTick`'s clock read after the last store (D.8).
        let wv = C::write_version(ticked);
        for entry in &self.redo.entries {
            if let Some(orec) = shared::inline_orec(heap, entry.location) {
                orec.store(Orec::Unlocked(wv.max(entry.locked + 1)));
            }
        }
        for &(index, version) in &self.redo.locks {
            let released = Orec::Unlocked(wv.max(version + 1));
            stripes
                .orec(index as usize)
                .store(released.to_word(), Ordering::SeqCst);
        }
        Ok(Committed::Written { wv })
    }

    /// Step 1 for redo entry `k`: locks its location's orec as `TxLocked(age)` and remembers the
    /// version it replaced — a stripe in the commit's scratch as well, once —, or answers why the
    /// commit cannot.
    fn lock(
        &mut self,
        stripes: &StripeTable,
        heap: &SharedHeap,
        k: usize,
    ) -> Result<(), ModeFault> {
        let location = self.redo.entries[k].location;
        let orec = match location {
            Location::Cell { storage, .. } => {
                // §4.15.6: a grant accepted since the write was buffered suspends it.
                if shared::state_permits_write(heap, storage).is_err() {
                    return Err(ModeFault::Conflict(Conflict::AuthorityChanged));
                }
                shared::inline_orec(heap, location).ok_or(ModeFault::Cell(CellError::Corrupt))?
            }
            Location::Binding { .. } => {
                shared::inline_orec(heap, location).ok_or(ModeFault::Cell(CellError::Corrupt))?
            }
            Location::Slot { object, slot } => shared::stripe_of(stripes, heap, object, slot),
        };
        let me = Orec::TxLocked(self.age.0);
        let mut waits = 0;
        loop {
            match orec.load() {
                Some(Orec::Unlocked(v)) => {
                    if orec.compare_exchange(Orec::Unlocked(v), me) {
                        match orec.stripe() {
                            Some(index) => self.redo.locks.push((index, v)),
                            None => self.redo.entries[k].locked = v,
                        }
                        return Ok(());
                    }
                    // Another writer claimed it between the load and the CAS: contention.
                }
                // B.9: an older commit wins; this one releases what it locked and retries once that
                // hold has ended (`outwait`).
                Some(Orec::TxLocked(holder)) if holder != 0 && holder < self.age.0 => {
                    return Err(ModeFault::Conflict(Conflict::OlderHolder));
                }
                // This commit's own lock: a stripe an earlier entry shares (D.1's collision),
                // whose version is in the scratch. It is not looked up here: a commit of many
                // writes would search a scratch of many stripes for each of them, with everything
                // locked. An inline orec has one location and one entry, so an inline orec that
                // claims so is corrupt.
                Some(Orec::TxLocked(holder)) if holder == self.age.0 => {
                    return match orec.stripe() {
                        Some(_) => Ok(()),
                        None => Err(ModeFault::Cell(CellError::Corrupt)),
                    };
                }
                // An ordinary writer's hold or a younger commit's: both end within their step.
                Some(Orec::TxLocked(_)) => {}
                // A grant over the cell accepted since the write was buffered. A binding's orec
                // and a stripe have neither state (D.3): a corrupt word.
                Some(Orec::Granted(_) | Orec::Lent(_))
                    if matches!(location, Location::Cell { .. }) =>
                {
                    return Err(ModeFault::Conflict(Conflict::AuthorityChanged));
                }
                Some(Orec::Granted(_) | Orec::Lent(_)) | None => {
                    return Err(ModeFault::Cell(CellError::Corrupt));
                }
            }
            shared::wait_for_hold(heap, &mut waits, || orec.load()).map_err(ModeFault::Cell)?;
        }
    }

    /// Step 3: every read-set entry still `Unlocked` at its version, or locked by this commit
    /// at the version its lock remembered.
    fn validate(&self, tables: &SharedTables, heap: &SharedHeap) -> bool {
        let me = Orec::TxLocked(self.age.0);
        self.reads
            .entries
            .iter()
            .all(|&entry| match entry.current(tables, heap) {
                Some(Orec::Unlocked(v) | Orec::Lent(v)) => v == entry.version(),
                Some(orec) if orec == me => {
                    self.redo.locked_version(heap, entry) == Some(entry.version())
                }
                _ => false,
            })
    }
}

// ---------------------------------------------------------------------------------------------
// Broader Level 0's release (ADR-028 D.3, E; slice WS-L2.1: the one TM function that is WS-L's,
// O.2, with the read set's and the redo buffer's small helpers above it)
// ---------------------------------------------------------------------------------------------

impl Tx<'_> {
    /// The release of one segment of broader Level 0's chain (ADR-028 D.3; §22.2's global
    /// publication, §23.7.4): the segment's buffered writes — the redo entries in `redo`, the
    /// segment's layer of the chain record's buffer — published as **ordinary writes**, after its
    /// reads in `reads` — the read-set entries of its range recorded after the chain's first
    /// buffered shared write, which the caller cut the range to (D.3 step 2: a read before that
    /// write is placed where it was made) — are validated under the locks of its writes. One step
    /// that neither allocates nor reaches a safepoint (ADR-019 D.6's commit discipline; debug
    /// builds enter a `NoAllocZone` around it), beside [`Tx::commit_with`]:
    ///
    /// 1. **lock** each distinct orec of the range's redo entries once, in buffering order, as
    ///    `TxLocked(age)` with the chain's age — a stripe several entries share once —, as a
    ///    commit's step 1 locks (a grant over the storage or over the cell fails it, authority
    ///    having changed, §4.15.6; an older holder makes it give way, B.9;
    ///    an ordinary writer or a younger commit is waited for, D.6);
    /// 2. **validate** every entry of `reads`: its orec `Unlocked` or `Lent` at its version, or held by
    ///    this release at the version its lock remembered — also when the range wrote nothing:
    ///    the reads follow, in program order, writes an earlier release published after `rv`
    ///    (§23.7.2), so they must be current now; no empty-buffer shortcut;
    /// 3. **write back** the range's entries in buffering order (a unit whole, SeqCst);
    /// 4. **release** every orec at `Unlocked(max(GVC + 1, v + 1))`, the clock read after the
    ///    write-back and **never ticked** — [`NoTick`]'s rule and ADR-006 hook 1's, because these
    ///    are ordinary writes, not a transaction's publication.
    ///
    /// The linearization point is the end of step 2: every orec the segment writes is held and
    /// every read it validates is current, so the segment's ordinary events are placed together
    /// there — segment-wide coordination (E.1). Without a write the reads are validated one after
    /// the other with nothing held, each unchanged since its load, so they hold together at the
    /// first check. Answers the number of entries written back. A failure in steps 1–2 releases
    /// what it locked at the versions it carried — nothing was written — and answers
    /// `ModeFault::Conflict` (`OlderHolder`, `AuthorityChanged`, `ValidationFailed`: the caller
    /// recovers the segment, D.4) or `ModeFault::Cell` for a corrupt orec. The logs are left as
    /// they are — the caller keeps the released entries below the later segments' marks and clears
    /// the logs when the chain closes — and the code-epoch comparison is the caller's, in the same
    /// step.
    pub fn release_level0(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        redo: std::ops::Range<usize>,
        reads: std::ops::Range<usize>,
    ) -> Result<usize, ModeFault> {
        debug_assert!(
            self.age.is_valid(),
            "a release locks orecs with a valid age (ADR-019 A.1), not {:?}",
            self.age
        );
        // Ranges cut to the logs, a start past its end read as an empty range: no slice of the
        // allocation-free step below can panic (a panic there allocates).
        let end = redo.end.min(self.redo.entries.len());
        let redo = redo.start.min(end)..end;
        let end = reads.end.min(self.reads.entries.len());
        let reads = reads.start.min(end)..end;
        // D.6: the stripe table reached and the scratch reserved before the allocation-free step.
        let stripes = tables.stripes();
        shared::holders::prepare();
        self.redo.locks.clear();
        self.redo.locks.reserve(redo.len());
        let written = redo.clone();
        let count = shared::holding(heap, || {
            self.release_held(tables, heap, stripes, redo, reads)
        })?;
        // Slice WS-K89: announced after every release, as a commit's are.
        announce(heap, &self.redo.entries[written]);
        Ok(count)
    }

    /// The allocation-free step of [`Tx::release_level0`], from its first lock to its last release,
    /// as [`Tx::commit_held`] is a commit's.
    fn release_held(
        &mut self,
        tables: &SharedTables,
        heap: &SharedHeap,
        stripes: &StripeTable,
        redo: std::ops::Range<usize>,
        reads: std::ops::Range<usize>,
    ) -> Result<usize, ModeFault> {
        let _committing = shared::holders::committing(self.age.0);
        #[cfg(debug_assertions)]
        let _zone = mt_core::no_alloc::NoAllocZone::enter();
        // §16.8.2 ([`crate::precedence`]): a release cannot wait. Recovered, its writes run as
        // ordinary code, which waits at the one that is held back.
        let precedence = tables.precedence();
        if precedence.pauses().holds()
            && self.redo.entries[redo.clone()]
                .iter()
                .any(|entry| precedence.held_back(tables, heap, entry.location).is_some())
        {
            return Err(ModeFault::Conflict(Conflict::OlderHolder));
        }
        for k in redo.clone() {
            if let Err(fault) = self.lock(stripes, heap, k) {
                self.release_range_unchanged(heap, stripes, redo.start..k);
                return Err(fault);
            }
        }
        self.redo.locks.sort_unstable_by_key(|&(index, _)| index);
        debug_assert!(self.redo.holds_the_stripes_of(heap, stripes, redo.clone()));
        if !self.validate_range(tables, heap, redo.clone(), reads) {
            self.release_range_unchanged(heap, stripes, redo);
            return Err(ModeFault::Conflict(Conflict::ValidationFailed));
        }
        for entry in &self.redo.entries[redo.clone()] {
            write_back(heap, entry);
        }
        // `NoTick`'s rule: the clock read after the last store, never ticked (D.3 step 4).
        let wv = NoTick::write_version(0);
        for entry in &self.redo.entries[redo.clone()] {
            if let Some(orec) = shared::inline_orec(heap, entry.location) {
                orec.store(Orec::Unlocked(wv.max(entry.locked + 1)));
            }
        }
        for &(index, version) in &self.redo.locks {
            let released = Orec::Unlocked(wv.max(version + 1));
            stripes
                .orec(index as usize)
                .store(released.to_word(), Ordering::SeqCst);
        }
        self.redo.locks.clear();
        Ok(redo.len())
    }

    /// Step 2 of [`Tx::release_level0`]: every read entry in `reads` still `Unlocked` at its
    /// version, or held by this release — an entry of `redo` or a stripe of its scratch — at the
    /// version its lock remembered. A cell's or a binding's entry is looked up among the range's
    /// own entries, never a later segment's, which may shadow it (ADR-020 B.2's layers).
    fn validate_range(
        &self,
        tables: &SharedTables,
        heap: &SharedHeap,
        redo: std::ops::Range<usize>,
        reads: std::ops::Range<usize>,
    ) -> bool {
        let me = Orec::TxLocked(self.age.0);
        let locked = |entry: ReadEntry| -> Option<u64> {
            match entry {
                ReadEntry::Cell { storage, index, .. } => {
                    let location = Location::Cell {
                        storage,
                        index: index as usize,
                    };
                    self.redo.entries[redo.clone()]
                        .iter()
                        .find(|e| e.location == location)
                        .map(|e| e.locked)
                }
                ReadEntry::Binding { binding, .. } => {
                    let location = Location::Binding { binding };
                    self.redo.entries[redo.clone()]
                        .iter()
                        .find(|e| e.location == location)
                        .map(|e| e.locked)
                }
                ReadEntry::Stripe { stripe, .. } => self
                    .redo
                    .locks
                    .binary_search_by_key(&stripe, |&(index, _)| index)
                    .ok()
                    .map(|i| self.redo.locks[i].1),
            }
        };
        self.reads.entries[reads]
            .iter()
            .all(|&entry| match entry.current(tables, heap) {
                Some(Orec::Unlocked(v) | Orec::Lent(v)) => v == entry.version(),
                Some(orec) if orec == me => locked(entry) == Some(entry.version()),
                _ => false,
            })
    }

    /// Releases what a failed [`Tx::release_level0`] locked — the inline orecs of the entries in
    /// `locked` and every stripe of the scratch — at the versions they carried: nothing was
    /// written (D.3: "a failed release releases what it locked unchanged").
    fn release_range_unchanged(
        &mut self,
        heap: &SharedHeap,
        stripes: &StripeTable,
        locked: std::ops::Range<usize>,
    ) {
        for entry in &self.redo.entries[locked] {
            if let Some(orec) = shared::inline_orec(heap, entry.location) {
                orec.store(Orec::Unlocked(entry.locked));
            }
        }
        for &(index, version) in &self.redo.locks {
            stripes
                .orec(index as usize)
                .store(Orec::Unlocked(version).to_word(), Ordering::SeqCst);
        }
        self.redo.locks.clear();
    }
}

/// Announces every cell of `entries` a write-back stored (slice WS-K89; [`crate::watch`]): after
/// the commit's or the release's last orec release, so that a watcher the announcement signals
/// reads the new value, and so with nothing held ([`shared::holding`] has ended). Allocation-free.
fn announce(heap: &SharedHeap, entries: &[RedoEntry]) {
    #[cfg(debug_assertions)]
    let _zone = mt_core::no_alloc::NoAllocZone::enter();
    for entry in entries {
        if let Location::Cell { storage, index } = entry.location {
            crate::watch::published(heap, storage, index);
        }
    }
}

/// D.5 step 4 for one redo entry, under its held orec: the value into a cell, a binding's
/// `VALUE` or a pointer slot, a unit whole into its byte or word object (the bytes past a byte
/// object's end left zero), each one sequentially consistent store.
fn write_back(heap: &SharedHeap, entry: &RedoEntry) {
    match (entry.location, entry.unit) {
        // Slice WS-K89: through the choke point, announced after the release ([`announce`]).
        (Location::Cell { storage, index }, _) => {
            shared::store_value(heap, storage, index, entry.value, true)
        }
        (Location::Binding { binding }, _) => {
            heap.set_slot_seqcst(binding, global_binding::VALUE, entry.value)
        }
        (Location::Slot { object, slot }, None) => heap.set_slot_seqcst(object, slot, entry.value),
        (Location::Slot { object, slot }, Some(unit)) => {
            heap.update_unit_seqcst(object, slot, u64::MAX, unit)
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Closed children (ADR-020 A.3, C, D.3; slice M6.0: the vocabulary, bodies by WS-T4 and WS-A10)
// ---------------------------------------------------------------------------------------------

/// The authority whose removal would change a verdict (ADR-020 D.3; D35, question 10): what every
/// verdict path answers beside its verdict ([`Decided`]) and what a member's witness records with
/// each verdict its evaluation depends on ([`VerdictEntry`]). Every verdict path decides the
/// independent reasons first — the evaluation's own authority, a read-only reference, an external
/// grant (§4.16.6) — and a family grant only when nothing else refuses, so each verdict has one
/// decider. At an establishment only an entry whose decider is a [`Decider::Position`] preceding
/// the member can differ under its actual entry state (D.2 item 3); every other decider holds by
/// construction, an external entry as recorded (the owner's clarification of 2026-10-21: recording
/// a verdict need not make it an establishment-time revalidation obligation).
///
/// **Slice M6.0** answers [`Own`](Decider::Own) or [`External`](Decider::External) on every path —
/// the context's own authority admitted or refused it, or a grant, registration or region state of
/// another execution decided it — and nothing reads the decider yet; WS-A10.1 tells the
/// [`None`](Decider::None), [`Parent`](Decider::Parent) and [`Position`](Decider::Position)
/// deciders apart and records the entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Decider {
    /// Nothing that can change: a value, an immutable object, region 0.
    None,
    /// The evaluation's own authority: the member's home, its leases and fresh storage, its own
    /// returns.
    Own,
    /// The parent's authority: the parent's and the operation's storage and leases, which do not
    /// change while the operation runs.
    Parent,
    /// A transaction-local grant held for `position` of the operation `scope` — one of the
    /// transaction's operations —, which precedes the member when `position` does in its family
    /// or its family hangs under a position that does.
    Position {
        /// The operation whose position holds the grant.
        scope: mt_core::ScopeIdx,
        /// The position.
        position: u32,
    },
    /// Another execution's ordinary grant, a registration, a region's state: the authority then
    /// applicable (§20.13.3), not part of the entry state (§16.7.2).
    External,
}

/// A verdict with its decider (ADR-020 A.3, D.3): what every verdict path answers —
/// `AuthorityTables::verdict_at`, `AuthorityTables::shared_verdict`,
/// `AuthorityTables::validate_grants` and the boundary checks. The decider is computed on the
/// slow paths only — refills, `SharedStorage` verdicts, plan and boundary checks —, never on
/// the barrier's cache hits, which record nothing (D.3: the caches hold positive verdicts only,
/// each recorded at its refill). A caller that records no witness entry takes
/// [`verdict`](Self::verdict) alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Decided<T> {
    /// The verdict, as the path answered it before M6.
    pub verdict: T,
    /// The authority that decided it.
    pub decider: Decider,
}

impl<T> Decided<T> {
    /// `verdict`, decided by `decider`.
    pub const fn new(verdict: T, decider: Decider) -> Decided<T> {
        Decided { verdict, decider }
    }
}

/// What an authority verdict was about (ADR-020 D.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VerdictSubject {
    /// A subdivision's tag: the barrier's checks by tag.
    Tag(mt_core::Tag),
    /// A footprint: a plan's, an establishment's or a structural operation's.
    Footprint(crate::tables::FootprintId),
    /// A `SharedStorage`'s storage object (a root while recorded).
    Storage(Oop),
    /// The logical slots `first..first + len` of one object — the checks ADR-018 B.4 and
    /// ADR-019 J.6 decide per object (a root while recorded).
    Slots {
        /// The object.
        object: Oop,
        /// The first logical slot.
        first: u32,
        /// How many slots.
        len: u32,
    },
}

/// The operation a verdict was taken for (ADR-020 D.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VerdictOp {
    /// A read.
    Read,
    /// A write.
    Write,
    /// An establishment of a grant of this kind (a nested admission's plan).
    Establish(mt_ledger::LeaseKind),
    /// A lease operation — a return, temporary footprints.
    Lease,
    /// A structural operation: a registration, an unregistration, a resize, a completion.
    Structural,
    /// A boundary check for this recipient.
    Boundary(crate::boundary::Recipient),
}

/// What a verdict was (ADR-020 D.3): admitted, or the fault the evaluation met, whether its
/// domain handles it or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VerdictOutcome {
    /// Admitted.
    Admitted,
    /// The barrier's or a shared access's refusal: `OwnershipError`, `AccessSuspended`, or a
    /// coordination with another execution's transaction-local grant.
    Fault(crate::AccessFault),
    /// A plan's refusal: `OwnershipError`, `InvalidFootprint`, `BorrowConflict`.
    Refused(mt_core::ErrorCategory),
    /// A boundary refusal.
    Boundary(crate::boundary::Violation),
}

/// One authority verdict a member's evaluation depended on (ADR-020 D.3; D35, question 10),
/// recorded in its witness where the check was made — the barrier's slow path on a miss, at a
/// refill and for every verdict it never caches; every `SharedStorage` verdict; a nested
/// admission's plan checks and establishments; the boundary checks — and
/// checked once, at the member's establishment (D.2 item 3). Recorded from WS-A10.1.
///
/// It admits and refuses nothing. The check asks for the `decider` alone ([`verdicts_hold`]); the other
/// fields say to a reader what the verdict was, and to the log's filter which entries are the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VerdictEntry {
    /// What the verdict was about.
    pub subject: VerdictSubject,
    /// The operation.
    pub op: VerdictOp,
    /// The verdict.
    pub verdict: VerdictOutcome,
    /// The authority that decided it.
    pub decider: Decider,
}

impl VerdictEntry {
    /// Visits the oops the entry's subject holds.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        match &mut self.subject {
            VerdictSubject::Storage(object) | VerdictSubject::Slots { object, .. } => {
                visitor(object)
            }
            VerdictSubject::Tag(_) | VerdictSubject::Footprint(_) => {}
        }
    }
}

/// One read of a candidate (M6b) answered by a view other than its own redo — the frozen parent
/// view, the parent's chain or the base (ADR-020 C.3, D.3) —: the location and the datum it held,
/// the slot's 64-bit word (an oop's bits, or a byte or word object's unit; the datum ADR-019 B.11
/// deferred to M6). At the candidate's turn the witness holds when the established predecessors'
/// delta holds no value for the location or holds exactly the datum (D.2 item 2,
/// [`witness_holds`]). `reference` says whether the datum is an oop's bits — a pointer-valued
/// location's —, which a collection relocates with the entry (M); a unit's datum is no oop.
/// Recorded since WS-T4.2 by a candidate's [`Tx::read`] and [`Tx::read_unit`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WitnessEntry {
    /// The location read.
    pub location: Location,
    /// The word the read answered.
    pub datum: u64,
    /// Whether `datum` is an oop's bits (a pointer-valued location's), relocated with the entry.
    pub reference: bool,
}

impl WitnessEntry {
    /// The direct-mapped filter's way of the entry: its location's object and unit and its
    /// datum, mixed. Keyed on the object's address, so a collection that moves it makes the
    /// filter miss once — a duplicate, never a lost datum (the hit compares the entry).
    fn way(&self) -> usize {
        let key = self.location.object().raw()
            ^ (self.location.unit() as u64).rotate_left(29)
            ^ self.datum.wrapping_mul(0xD6E8_FEB8_6659_FD93);
        (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 58) as usize % WITNESS_FILTER_WAYS
    }
}

/// The ways of the witness log's direct-mapped filters, one of datums and one of verdict entries
/// (ADR-020 D.3).
const WITNESS_FILTER_WAYS: usize = 64;

/// The verdict filter's mix (ADR-021 E.4 d, slice WS-A11.2): a `Hasher` that folds every word the
/// derived `Hash` of a [`VerdictEntry`] writes — its enums' discriminants and their fields — by a
/// rotate, an exclusive or and a multiply, and finishes with the 64-bit finaliser of
/// MurmurHash3, so that the way, taken from the top bits, depends on every field. Not a
/// keyed hash: an entry's way decides only which earlier entry its record compares with (a
/// direct-mapped filter that never loses an entry), so nothing an application controls can do
/// more than keep a duplicate.
#[derive(Default)]
struct WayHasher(u64);

impl WayHasher {
    /// One word folded in.
    #[inline]
    fn fold(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(23) ^ word).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

impl std::hash::Hasher for WayHasher {
    fn finish(&self) -> u64 {
        let mut x = self.0;
        x = (x ^ (x >> 33)).wrapping_mul(0xFF51_AFD7_ED55_8CCD);
        x = (x ^ (x >> 33)).wrapping_mul(0xC4CE_B9FE_1A85_EC53);
        x ^ (x >> 33)
    }

    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0u8; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.fold(u64::from_le_bytes(word) ^ ((chunk.len() as u64) << 59));
        }
    }

    fn write_u8(&mut self, i: u8) {
        self.fold(u64::from(i));
    }

    fn write_u16(&mut self, i: u16) {
        self.fold(u64::from(i));
    }

    fn write_u32(&mut self, i: u32) {
        self.fold(u64::from(i));
    }

    fn write_u64(&mut self, i: u64) {
        self.fold(i);
    }

    fn write_usize(&mut self, i: usize) {
        self.fold(i as u64);
    }

    fn write_isize(&mut self, i: isize) {
        self.fold(i as u64);
    }
}

/// A member's witness beside its read set (ADR-020 D.3; `mt_process::attempt::Attempt.witness`):
/// a candidate's datums ([`WitnessEntry`], M6b) and every member's authority verdicts
/// ([`VerdictEntry`]), each kind deduplicated by a direct-mapped filter as the read set's
/// entries are — a way names an entry by its index and a hit compares the entry itself, so a
/// stale way costs a duplicate, never a lost entry, and the filters need nothing at a
/// collection. A candidate's re-read of a location therefore takes no second datum while its way
/// remembers the first, so a polling loop (J.3's `[ flag ] whileFalse: [ … ]`) does not grow the
/// log; a re-read answers the same word, since a newer version would have extended and failed the
/// revalidation of the first read (ADR-019 D.3). Entries are checked once, at the member's
/// establishment (a candidate's datums also at its promotion), and never join the family's
/// retained reads. The entries and the filters live in one box allocated at the first record, so
/// an attempt that records nothing — every outer attempt, whose record is built at each entry and
/// each retry — holds one null word. **Slice M6.0 declares the log and its containers**: WS-A10.1
/// records the verdicts, WS-T4.2 the datums, and WS-T4.1 bounds both and validates the verdicts
/// ([`verdicts_hold`]; the datums are [`witness_holds`], WS-T4.2's).
///
/// **Bounded** (ADR-020 F.6): at most [`WITNESS_ENTRIES`] entries, each growth with
/// `try_reserve`. A record past the bound or whose growth fails records nothing, answers `false`
/// and marks the log [`exhausted`](WitnessLog::exhausted): a head past the bound records no more
/// verdicts, which hold for it by construction (D.3), while a candidate's exhausted log lacks
/// entries its evaluation depended on — its next read that would record a datum answers
/// [`Conflict::Exhausted`] ([`Tx::with_view`]), and its promotion ([`validate_promotion`]) and
/// its establishment ([`validate_contribution`]) find it invalid, so it stops, waits for its turn
/// and is discarded and re-executed as the head, which keeps no datums (F.6's first bullet; the
/// interpreter's part is WS-F4.2's).
#[derive(Clone, Debug, Default)]
pub struct WitnessLog {
    /// The entries, from the first record on.
    entries: Option<Box<WitnessEntries>>,
}

/// The contents of a [`WitnessLog`] that has recorded.
#[derive(Clone, Debug)]
struct WitnessEntries {
    datums: Vec<WitnessEntry>,
    verdicts: Vec<VerdictEntry>,
    /// Per way, one more than the index of the datum it remembers; 0 for none.
    datum_filter: [u32; WITNESS_FILTER_WAYS],
    /// Per way, one more than the index of the verdict entry it remembers; 0 for none.
    filter: [u32; WITNESS_FILTER_WAYS],
    /// Whether a record was refused, past [`WITNESS_ENTRIES`] or for a failed growth (F.6), or the
    /// speculation given up ([`WitnessLog::give_up`]).
    exhausted: bool,
}

impl WitnessEntries {
    /// Makes room for one more entry in `vector`, within [`WITNESS_ENTRIES`] entries in all and
    /// growing with `try_reserve`; marks the log exhausted and answers `false` otherwise.
    fn room<T>(vector: &mut Vec<T>, total: usize, exhausted: &mut bool) -> bool {
        if *exhausted || total >= WITNESS_ENTRIES || vector.try_reserve(1).is_err() {
            *exhausted = true;
            return false;
        }
        true
    }
}

impl PartialEq for WitnessLog {
    /// Two logs are equal when their entries are and both or neither are exhausted; the filter is
    /// a cache, and a log emptied by [`clear`](WitnessLog::clear) equals one that never recorded.
    fn eq(&self, other: &WitnessLog) -> bool {
        self.datums() == other.datums()
            && self.verdicts() == other.verdicts()
            && self.exhausted() == other.exhausted()
    }
}

impl Eq for WitnessLog {}

impl WitnessLog {
    /// An empty log, allocating nothing.
    pub const fn new() -> WitnessLog {
        WitnessLog { entries: None }
    }

    /// The entries, allocated at the first record.
    fn entries_mut(&mut self) -> &mut WitnessEntries {
        self.entries.get_or_insert_with(|| {
            Box::new(WitnessEntries {
                datums: Vec::new(),
                verdicts: Vec::new(),
                datum_filter: [0; WITNESS_FILTER_WAYS],
                filter: [0; WITNESS_FILTER_WAYS],
                exhausted: false,
            })
        })
    }

    /// Whether a record was refused since the last [`clear`](WitnessLog::clear): the log passed
    /// [`WITNESS_ENTRIES`] or could not grow (ADR-020 F.6), so it lacks entries the member's
    /// evaluation depended on — harmless for a head, whose verdicts hold by construction (D.3); a
    /// candidate is discarded at its turn.
    pub fn exhausted(&self) -> bool {
        self.entries.as_ref().is_some_and(|e| e.exhausted)
    }

    /// Gives a candidate's speculation up, as a refused record does: its evaluation has met what it may
    /// see only at its turn, where it cannot wait (ADR-020 J.3, F.6). May allocate the log's box.
    pub fn give_up(&mut self) {
        self.entries_mut().exhausted = true;
    }

    /// Number of entries, datums and verdicts.
    pub fn len(&self) -> usize {
        self.datums().len() + self.verdicts().len()
    }

    /// Whether the log is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The datum entries in recording order.
    pub fn datums(&self) -> &[WitnessEntry] {
        self.entries.as_ref().map_or(&[], |e| e.datums.as_slice())
    }

    /// The verdict entries in recording order.
    pub fn verdicts(&self) -> &[VerdictEntry] {
        self.entries.as_ref().map_or(&[], |e| e.verdicts.as_slice())
    }

    /// Records a candidate's datum (D.3) unless the filter shows it recorded already; answers
    /// whether it was recorded — `false` for a duplicate (a re-read of the same word) and once
    /// the log is [`exhausted`](WitnessLog::exhausted) (F.6), which a caller tells apart by asking
    /// [`exhausted`](WitnessLog::exhausted). May allocate, with `try_reserve`.
    pub fn record_datum(&mut self, entry: WitnessEntry) -> bool {
        let way = entry.way();
        let entries = self.entries_mut();
        let remembered = entries.datum_filter[way] as usize;
        if remembered > 0 && entries.datums.get(remembered - 1) == Some(&entry) {
            return false;
        }
        let total = entries.datums.len() + entries.verdicts.len();
        if !WitnessEntries::room(&mut entries.datums, total, &mut entries.exhausted) {
            return false;
        }
        entries.datums.push(entry);
        entries.datum_filter[way] = u32::try_from(entries.datums.len()).unwrap_or(0);
        true
    }

    /// Records an authority verdict (D.3) unless the filter shows it recorded already; answers
    /// whether it was recorded — `false` for a duplicate and once the log is
    /// [`exhausted`](WitnessLog::exhausted) (F.6). May allocate, with `try_reserve`.
    pub fn record_verdict(&mut self, entry: VerdictEntry) -> bool {
        let way = Self::way(&entry);
        let entries = self.entries_mut();
        let remembered = entries.filter[way] as usize;
        if remembered > 0 && entries.verdicts.get(remembered - 1) == Some(&entry) {
            return false;
        }
        let total = entries.datums.len() + entries.verdicts.len();
        if !WitnessEntries::room(&mut entries.verdicts, total, &mut entries.exhausted) {
            return false;
        }
        entries.verdicts.push(entry);
        entries.filter[way] = u32::try_from(entries.verdicts.len()).unwrap_or(0);
        true
    }

    /// The filter's way of `entry`: its fields folded by [`WayHasher`], a multiply per word and
    /// a final avalanche (ADR-021 E.4 d, slice WS-A11.2), where a SipHash cost 16 ns a record — a
    /// duplicate's drop included — against 3.3 ns for a datum's mix (WS-F4.3). The way only picks
    /// which remembered entry a record compares with, so the mix decides nothing but how often
    /// two live entries share a way — a duplicate kept, never an entry lost —, and it spreads
    /// entries over the ways as evenly as SipHash did (`the_verdict_filters_mix_spreads_as_siphash_did`).
    fn way(entry: &VerdictEntry) -> usize {
        use std::hash::{Hash, Hasher};
        let mut hasher = WayHasher::default();
        entry.hash(&mut hasher);
        (hasher.finish() >> 58) as usize % WITNESS_FILTER_WAYS
    }

    /// Empties the log (an establishment, a discard) without allocating, its exhaustion
    /// forgotten; the box stays for the record's next execution.
    pub fn clear(&mut self) {
        if let Some(entries) = &mut self.entries {
            entries.datums.clear();
            entries.verdicts.clear();
            entries.datum_filter = [0; WITNESS_FILTER_WAYS];
            entries.filter = [0; WITNESS_FILTER_WAYS];
            entries.exhausted = false;
        }
    }

    /// Visits every oop the entries hold (ADR-020 M): the datums' locations, the datums that are
    /// oops, the verdict entries' subjects.
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        let Some(entries) = &mut self.entries else {
            return;
        };
        for entry in &mut entries.datums {
            entry.location.trace(visitor);
            if entry.reference {
                let mut datum = Oop::from_raw(entry.datum);
                if datum.is_reference() {
                    visitor(&mut datum);
                    entry.datum = datum.raw();
                }
            }
        }
        for entry in &mut entries.verdicts {
            entry.trace(visitor);
        }
    }
}

/// Visits the reference words of `words` in place (ADR-020 M): a frozen form's oops are atomic
/// words that only the collector writes, during the world stop.
fn trace_words(words: &[AtomicU64], visitor: &mut dyn FnMut(&mut Oop)) {
    for word in words {
        let mut oop = Oop::from_raw(word.load(Ordering::Relaxed));
        if oop.is_reference() {
            visitor(&mut oop);
            word.store(oop.raw(), Ordering::Relaxed);
        }
    }
}

/// A word of a frozen form, as the collector last left it (ADR-020 M). Relaxed: the collector
/// writes the words only during a world stop, whose handshake orders its stores before every
/// member's loads after it, and nothing else writes them.
fn frozen_oop(word: &AtomicU64) -> Oop {
    Oop::from_raw(word.load(Ordering::Relaxed))
}

/// A vector of `n` elements' room, allocated with `try_reserve_exact` (ADR-020 F.6), or the
/// exhaustion.
fn room_for<T>(n: usize) -> Result<Vec<T>, Conflict> {
    let mut vector = Vec::new();
    vector
        .try_reserve_exact(n)
        .map_err(|_| Conflict::Exhausted)?;
    Ok(vector)
}

/// The kind of a frozen entry's location (ADR-019 D.1): where its orec lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FrozenKind {
    /// A `SharedStorage` cell.
    Cell,
    /// A slot or a unit under its stripe.
    Slot,
    /// A `var` binding's `VALUE`.
    Binding,
    /// A read-set entry of a stripe, which names no object.
    Stripe,
}

/// What a frozen redo entry holds beside its oops.
#[derive(Clone, Copy, Debug)]
struct FrozenEntry {
    kind: FrozenKind,
    /// The cell's index, the slot or unit, a binding's `VALUE`.
    unit: usize,
    /// A unit's contents ([`RedoEntry::unit`]).
    contents: Option<u64>,
    /// The identity hash of the location's object ([`RedoEntry`]'s `hash`).
    hash: u32,
    /// The entry it shadows ([`RedoEntry::shadows`]).
    shadows: u32,
}

/// The parent's redo buffer frozen into its family at admission (ADR-020 C.1–C.2, H.2; the P of a
/// member's entry state): read by the members without a lock while the parent waits in the
/// operation's join, given back when the operation ends (C.6). Its oops are atomic words that
/// only the collector writes, during the world stop (M), so the members read it through `&self`.
/// Slice M6.0 declared it; **WS-T4.1 builds it**: the entries as the parent buffered them — its
/// open layers' shadowing entries included (B.2), so the thaw gives back exactly what the freeze
/// took — and an index of each location's newest entry by `(identity hash, unit)`, address-free
/// (M), which C.3 step 3 consults ([`Tx::with_view`]).
#[derive(Debug, Default)]
pub struct FrozenRedo {
    /// The oops of entry `k` — its location's object at `2k`, its value at `2k + 1` (the
    /// SmallInteger 0 for a unit's entry) — as atomic words (M).
    oops: Box<[AtomicU64]>,
    /// What each entry holds beside its oops.
    entries: Box<[FrozenEntry]>,
    /// Entry numbers by [`redo_home`], [`EMPTY`] where none, each location's newest — the
    /// redo buffer's index as frozen —; empty for [`LINEAR_REDO`] entries or fewer, which are
    /// searched from the newest.
    index: Box<[u32]>,
}

impl FrozenRedo {
    /// An empty frozen buffer (a parent that buffered no shared write).
    pub fn new() -> FrozenRedo {
        FrozenRedo::default()
    }

    /// Freezes the parent's redo buffer at the admission of its operation (ADR-020 H.2, C.1):
    /// moves every entry into the frozen form, which the members share, and leaves `redo` empty
    /// with its capacity kept for the thaw ([`thaw`](Self::thaw)). Allocates the frozen form
    /// with `try_reserve_exact` (F.6): a failed allocation answers [`Conflict::Exhausted`] and
    /// leaves `redo` as it was, so the admission establishes nothing (ADR-018 D.4 row 1).
    pub fn freeze(redo: &mut RedoBuffer) -> Result<FrozenRedo, Conflict> {
        let n = redo.entries.len();
        let mut oops = room_for(2 * n)?;
        let mut entries = room_for(n)?;
        let mut index = Vec::new();
        if n > LINEAR_REDO {
            index = room_for(redo.index.len())?;
            index.extend_from_slice(&redo.index);
        }
        for entry in &redo.entries {
            oops.push(AtomicU64::new(entry.location.object().raw()));
            oops.push(AtomicU64::new(entry.value.raw()));
            let kind = match entry.location {
                Location::Cell { .. } => FrozenKind::Cell,
                Location::Slot { .. } => FrozenKind::Slot,
                Location::Binding { .. } => FrozenKind::Binding,
            };
            entries.push(FrozenEntry {
                kind,
                unit: entry.location.unit(),
                contents: entry.unit,
                hash: entry.hash,
                shadows: entry.shadows,
            });
        }
        redo.entries.clear();
        redo.locks.clear();
        Ok(FrozenRedo {
            oops: oops.into_boxed_slice(),
            entries: entries.into_boxed_slice(),
            index: index.into_boxed_slice(),
        })
    }

    /// Gives the frozen entries back to the parent's redo buffer when the operation ends (C.6),
    /// in their order and with their shadows, as [`freeze`](Self::freeze) took them, their oops
    /// as the collector left them; `redo` is the buffer the freeze emptied, whose kept capacity
    /// takes them without allocating, and the index is rebuilt.
    pub fn thaw(&self, redo: &mut RedoBuffer) {
        debug_assert!(
            redo.is_empty(),
            "the parent buffered nothing while its operation ran"
        );
        redo.entries.clear();
        redo.entries.reserve(self.entries.len());
        for (k, entry) in self.entries.iter().enumerate() {
            redo.entries.push(RedoEntry {
                location: self.location(k),
                value: self.value(k),
                unit: entry.contents,
                hash: entry.hash,
                shadows: entry.shadows,
                locked: 0,
            });
        }
        redo.reindex();
    }

    /// Number of frozen entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether nothing is frozen.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The location of entry `k`, its object as the collector last left it.
    fn location(&self, k: usize) -> Location {
        let object = frozen_oop(&self.oops[2 * k]);
        let unit = self.entries[k].unit;
        match self.entries[k].kind {
            FrozenKind::Cell => Location::Cell {
                storage: object,
                index: unit,
            },
            FrozenKind::Binding => Location::Binding { binding: object },
            FrozenKind::Slot | FrozenKind::Stripe => Location::Slot { object, slot: unit },
        }
    }

    /// The value of entry `k`: a pointer value, or the SmallInteger 0 of a unit's entry.
    fn value(&self, k: usize) -> Oop {
        frozen_oop(&self.oops[2 * k + 1])
    }

    /// The contents of entry `k` when it is a unit's ([`RedoEntry::unit`]).
    fn contents(&self, k: usize) -> Option<u64> {
        self.entries[k].contents
    }

    /// The number of `location`'s newest frozen entry, if any (C.3 step 3): searched from the
    /// newest while few, by the index otherwise, every probe comparing the relocated location.
    fn find(&self, heap: &SharedHeap, location: Location) -> Option<usize> {
        if self.index.is_empty() {
            return (0..self.entries.len())
                .rev()
                .find(|&k| self.location(k) == location);
        }
        let mask = self.index.len() - 1;
        let hash = heap.ident_hash(location.object());
        let mut slot = redo_home(hash, location.unit(), self.index.len());
        loop {
            let k = self.index[slot];
            if k == EMPTY {
                return None;
            }
            if self.location(k as usize) == location {
                return Some(k as usize);
            }
            slot = (slot + 1) & mask;
        }
    }

    /// Relocates the frozen oops in place (ADR-020 M; the world is stopped).
    pub fn trace(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        trace_words(&self.oops, visitor);
    }
}

/// What a frozen read-set entry holds beside its oop.
#[derive(Clone, Copy, Debug)]
struct FrozenRead {
    kind: FrozenKind,
    /// The cell's index or the stripe's.
    index: u32,
    /// The version read.
    version: u64,
}

/// The parent's read set frozen into its family at admission (ADR-020 C.1–C.2, H.2; R_P): every
/// member's extension revalidates it, and so does the family extension, a failure dooming the
/// transaction (C.4–C.5, E.3); it joins the parent's read set again at the fold (C.6). Its oops are
/// atomic words that only the collector writes (M). Slice M6.0 declared it; **WS-T4.1 builds
/// it**.
#[derive(Debug, Default)]
pub struct FrozenReads {
    /// The storage or binding of entry `k` whose orec it names, as an atomic word (M); 0 for a
    /// stripe's entry, which names none.
    oops: Box<[AtomicU64]>,
    /// What each entry holds beside its oop.
    entries: Box<[FrozenRead]>,
}

impl FrozenReads {
    /// An empty frozen read set.
    pub fn new() -> FrozenReads {
        FrozenReads::default()
    }

    /// Freezes the parent's read set at the admission of its operation (ADR-020 H.2, C.1): moves
    /// every entry into the frozen form and leaves `reads` empty, its capacity kept for the thaw,
    /// its filter empty and its floor at 0 (WS-K71). Allocates with `try_reserve_exact` (F.6): a
    /// failure answers [`Conflict::Exhausted`] and leaves `reads` as it was.
    pub fn freeze(reads: &mut ReadSet) -> Result<FrozenReads, Conflict> {
        let n = reads.entries.len();
        let mut oops = room_for(n)?;
        let mut entries = room_for(n)?;
        for &entry in &reads.entries {
            let (oop, kind, index) = match entry {
                ReadEntry::Cell { storage, index, .. } => (storage, FrozenKind::Cell, index),
                ReadEntry::Binding { binding, .. } => (binding, FrozenKind::Binding, 0),
                ReadEntry::Stripe { stripe, .. } => (Oop::NULL, FrozenKind::Stripe, stripe),
            };
            oops.push(AtomicU64::new(oop.raw()));
            entries.push(FrozenRead {
                kind,
                index,
                version: entry.version(),
            });
        }
        reads.entries.clear();
        reads.clear_filter();
        Ok(FrozenReads {
            oops: oops.into_boxed_slice(),
            entries: entries.into_boxed_slice(),
        })
    }

    /// Gives the frozen entries back to the parent's read set when the operation ends (C.6), in
    /// their order, growing with `try_reserve` within `limit` entries (F.6:
    /// [`RETAINED_READS`] when the parent is itself a family member, `usize::MAX` otherwise) or
    /// answering [`Conflict::Exhausted`]. The set's index is rebuilt over them at its next miss
    /// (WS-K71), so that the fold's R_est joins without duplicating a location R_P holds.
    pub fn thaw(&self, reads: &mut ReadSet, limit: usize) -> Result<(), Conflict> {
        let n = self.entries.len();
        if reads.entries.len() + n > limit || reads.entries.try_reserve(n).is_err() {
            return Err(Conflict::Exhausted);
        }
        reads.entries.extend((0..n).map(|k| self.entry(k)));
        if n > 0 {
            // The filter and the spill name none of the thawed entries: the index answers, once
            // rebuilt (WS-K71); the spill is no longer consulted until the floor moves.
            reads.dedup = Dedup::Stale;
        }
        Ok(())
    }

    /// Number of frozen entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether nothing is frozen.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Entry `k` as a read-set entry, its oop as the collector last left it.
    fn entry(&self, k: usize) -> ReadEntry {
        let FrozenRead {
            kind,
            index,
            version,
        } = self.entries[k];
        let oop = frozen_oop(&self.oops[k]);
        match kind {
            FrozenKind::Cell => ReadEntry::Cell {
                storage: oop,
                index,
                version,
            },
            FrozenKind::Binding => ReadEntry::Binding {
                binding: oop,
                version,
            },
            FrozenKind::Stripe | FrozenKind::Slot => ReadEntry::Stripe {
                stripe: index,
                version,
            },
        }
    }

    /// Whether every frozen entry still holds its recorded version (C.4–C.5's revalidation of
    /// R_P: one SeqCst load per entry, as [`revalidate`]'s).
    pub fn holds(&self, tables: &SharedTables, heap: &SharedHeap) -> bool {
        self.all(&mut |entry| entry.holds(tables, heap))
    }

    /// Whether `each` answers `true` for every frozen entry, asked until it does not.
    fn all(&self, each: &mut dyn FnMut(ReadEntry) -> bool) -> bool {
        (0..self.entries.len()).all(|k| each(self.entry(k)))
    }

    /// Relocates the frozen oops in place (ADR-020 M; the world is stopped).
    pub fn trace(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        trace_words(&self.oops, visitor);
    }
}

/// The home slot of read entry `entry` among a family's retained reads, whose index has `slots`
/// slots. Up to [`NEAR_SLOTS`] it comes from the orec the entry names — a cell's or a binding's
/// object by identity hash and unit, a stripe by its index — and from its version. In a longer
/// index it is a read set's ([`read_key`], [`index_home`]), for the reason that [`redo_home`]
/// gives; the version is no part of that key, since a family never retains two versions of an orec
/// (ADR-019, the amendment on the indexes). Address-free, so a collection changes no home
/// (ADR-019 M).
fn retained_home(heap: &SharedHeap, entry: ReadEntry, slots: usize) -> usize {
    if slots > NEAR_SLOTS {
        return index_home(read_key(heap, entry), slots.trailing_zeros());
    }
    let orec = match entry {
        ReadEntry::Cell { storage, index, .. } => mix(heap.ident_hash(storage), index as usize),
        ReadEntry::Binding { binding, .. } => mix(heap.ident_hash(binding), global_binding::VALUE),
        ReadEntry::Stripe { stripe, .. } => mix(stripe, usize::MAX),
    };
    (orec ^ entry.version().wrapping_mul(PHI) as usize) & (slots - 1)
}

/// A family's retained reads R_est (ADR-020 C.1, C.6, D.4, D.6, F.6): the read sets of the members
/// established so far — every outcome's, a failed or cancelled member's reads being its failure
/// witness (F.1) —, each `(orec, version)` kept once however many members read it, through an
/// open-addressing index keyed by the orec — an object's identity hash and unit, or a stripe —
/// and the version, address-free, that compares the relocated entry on every probe (M). At most
/// [`RETAINED_READS`] entries, every growth with `try_reserve`: a join past the
/// bound or whose growth fails is a witness exhaustion, which joins nothing (F.6). Every head's
/// extension and every family extension revalidates it (C.4–C.5); it joins the parent's read set
/// at the fold (C.6), where the outer commit validates it (§16.7.13).
#[derive(Clone, Debug, Default)]
pub struct RetainedReads {
    entries: Vec<ReadEntry>,
    /// Entry numbers by [`retained_home`], [`EMPTY`] where none: a power of two at least twice the
    /// entries, or empty before the first.
    index: Vec<u32>,
}

impl PartialEq for RetainedReads {
    /// Two sets are equal when their entries are, in order; the index is a cache.
    fn eq(&self, other: &RetainedReads) -> bool {
        self.entries == other.entries
    }
}

impl Eq for RetainedReads {}

impl RetainedReads {
    /// An empty set.
    pub const fn new() -> RetainedReads {
        RetainedReads {
            entries: Vec::new(),
            index: Vec::new(),
        }
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the set is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries in joining order.
    pub fn entries(&self) -> &[ReadEntry] {
        &self.entries
    }

    /// Joins `reads` — an established member's read set (D.4) — keeping each `(orec, version)`
    /// once. Past [`RETAINED_READS`] entries or on a failed growth it answers
    /// [`Conflict::Exhausted`] and joins nothing: the entries it had added are taken out again.
    pub fn join(&mut self, heap: &SharedHeap, reads: &[ReadEntry]) -> Result<(), Conflict> {
        let before = self.entries.len();
        for &entry in reads {
            if let Err(exhausted) = self.insert(heap, entry) {
                self.entries.truncate(before);
                self.rebuild(heap);
                return Err(exhausted);
            }
        }
        Ok(())
    }

    /// Empties the set without allocating.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.index.fill(EMPTY);
    }

    /// Visits every oop the entries hold; the index keys on identity hashes (M).
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for entry in &mut self.entries {
            entry.trace(visitor);
        }
    }

    /// Adds `entry` unless it is held already.
    fn insert(&mut self, heap: &SharedHeap, entry: ReadEntry) -> Result<(), Conflict> {
        if self.slot(heap, entry).1 {
            return Ok(());
        }
        let n = self.entries.len();
        if n >= RETAINED_READS || self.entries.try_reserve(1).is_err() {
            return Err(Conflict::Exhausted);
        }
        if 2 * (n + 1) > self.index.len() {
            let size = (2 * (n + 1)).next_power_of_two().max(INDEX_MIN);
            let mut index = room_for(size)?;
            index.resize(size, EMPTY);
            self.index = index;
            self.rebuild(heap);
        }
        self.entries.push(entry);
        let (slot, _) = self.slot(heap, entry);
        self.index[slot] = n as u32;
        Ok(())
    }

    /// The slot `entry` occupies, `true`, or the free slot it would take, `false`.
    fn slot(&self, heap: &SharedHeap, entry: ReadEntry) -> (usize, bool) {
        if self.index.is_empty() {
            return (0, false);
        }
        let mask = self.index.len() - 1;
        let mut slot = retained_home(heap, entry, self.index.len());
        loop {
            match self.index[slot] {
                EMPTY => return (slot, false),
                k if self.entries[k as usize] == entry => return (slot, true),
                _ => slot = (slot + 1) & mask,
            }
        }
    }

    /// Re-enters every entry into the index, which has room (allocation-free).
    fn rebuild(&mut self, heap: &SharedHeap) {
        self.index.fill(EMPTY);
        for k in 0..self.entries.len() {
            let entry = self.entries[k];
            let (slot, _) = self.slot(heap, entry);
            self.index[slot] = k as u32;
        }
    }
}

/// A family's delta D and retained reads R_est (ADR-020 C.1–C.2, C.6, D.4): the folded redo
/// buffers of the members established so far, newest wins in logical order, and their read sets
/// deduplicated by orec and version — written only by the operation's owner at an establishment,
/// read only by the head (C.3 step 2), under the family's delta lock (a leaf lock). Declared by
/// slice M6.0 (`mt_process::family::TxFamily` holds one); WS-T4.1 builds the establishment into it
/// ([`Delta::establish`]), the head's reads through it ([`Tx::with_view`]) and the fold out of it
/// ([`Tx::fold`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Delta {
    /// The established members' shared writes, folded in logical order: one entry per location,
    /// the newest establishment's value.
    pub redo: RedoBuffer,
    /// The established members' shared reads (R_est), every outcome's: a failed or cancelled
    /// member's reads are its failure witness (F.1).
    pub reads: RetainedReads,
}

impl Delta {
    /// An empty delta (no position established yet).
    pub const fn new() -> Delta {
        Delta {
            redo: RedoBuffer::new(),
            reads: RetainedReads::new(),
        }
    }

    /// Whether nothing is established in it.
    pub fn is_empty(&self) -> bool {
        self.redo.is_empty() && self.reads.is_empty()
    }

    /// Establishes a member's outcome in its family (ADR-020 D.4; §16.7.8 conditions 7 and the
    /// merge), the owner holding the delta lock: its read set joins R_est, deduplicated and
    /// bounded, in every outcome (F.1, D.6); a success's redo buffer — `redo`, `None` for a
    /// failure or a cancellation, whose writes are discarded — folds into D in the member's
    /// buffering order, each entry replacing D's for its location or appended, so D holds the
    /// newest value of every location in logical order. The reads join first: a witness
    /// exhaustion ([`Conflict::Exhausted`], F.6) establishes nothing, and the owner ends the
    /// operation with an operation-level `ResourceExhausted` failure (WS-F4.1).
    pub fn establish(
        &mut self,
        heap: &SharedHeap,
        redo: Option<&RedoBuffer>,
        reads: &ReadSet,
    ) -> Result<(), Conflict> {
        self.reads.join(heap, reads.entries())?;
        if let Some(redo) = redo {
            for entry in &redo.entries {
                debug_assert!(
                    entry.shadows == EMPTY,
                    "a member completes after its layers ended (ADR-020 B.2)"
                );
                self.redo
                    .put_layered(heap, entry.location, entry.value, entry.unit, 0);
            }
        }
        Ok(())
    }

    /// Visits every oop the delta holds (ADR-020 M; under its lock, which no stopped worker holds).
    pub fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.redo.trace(visitor);
        self.reads.trace(visitor);
    }
}

/// A family's part of the TM (ADR-020 C.1–C.2, H.6): what a member's view and the owner's acceptor
/// read of a family — `mt_process::family::TxFamily` implements it — its read version, the
/// parent's frozen redo P and read set R_P, its delta D with the retained reads R_est under the
/// family's delta lock, and, when the parent is itself a member, the family that member belongs to
/// and runs in as the head (H.6), whose view lies behind this one's.
pub trait FamilyTm: std::fmt::Debug {
    /// The family's read version (C.4): a member starts from it, a head's extension and a family
    /// extension raise it with `fetch_max`.
    fn rv(&self) -> &AtomicU64;
    /// The parent's frozen redo buffer P (C.3 step 3).
    fn frozen_redo(&self) -> &FrozenRedo;
    /// The parent's frozen read set R_P (C.4–C.5).
    fn frozen_reads(&self) -> &FrozenReads;
    /// D and R_est under the family's delta lock (C.3 step 2, C.4–C.5).
    fn delta(&self) -> &Mutex<Delta>;
    /// The family the parent belongs to when it is itself a member (H.6), or `None`.
    fn outer(&self) -> Option<&dyn FamilyTm>;
}

/// The family view a member's shared reads consult after its own redo buffer (ADR-020 C.3,
/// [`Tx::with_view`]): its family — D for the head only, P, then the parent's chain when the
/// parent is a member (H.6), through [`FamilyTm::outer`] — and the member's mode. Borrowed for one
/// access, as [`Tx`] is. Slice M6.0 declared it as the delta and a slice of frozen buffers;
/// WS-T4.1 gives it the family, whose chain the extensions revalidate (C.4) and whose `rv` a head
/// raises, and the mode, which decides whether D answers.
#[derive(Clone, Copy, Debug)]
pub struct ViewRef<'a> {
    /// The member's family.
    pub family: &'a dyn FamilyTm,
    /// Whether the member runs as the head (`MemberMode::Head`): its reads consult D and its
    /// extensions revalidate R_est and raise the family's `rv` (C.3–C.4); a candidate (M6b) does
    /// neither, keeps its `rv` private and records the datums of the reads its view answers in
    /// its witness log (D.3; [`Tx::with_view`]).
    pub head: bool,
}

/// Whether the retained reads of `family`'s view still hold their recorded versions (ADR-020 C.4,
/// C.5's (I)): R_P, R_est when `with_delta` — the head's view, the family extension's —, and
/// outward the chain's R_P and R_est (H.6), each parent member having run as the head. The
/// R_est checks use [`revalidate`] under the family's delta lock.
fn retained_hold(
    tables: &SharedTables,
    heap: &SharedHeap,
    family: &dyn FamilyTm,
    with_delta: bool,
) -> bool {
    for_retained(family, with_delta, &mut |entry| entry.holds(tables, heap))
}

/// Calls `each` with the retained reads of `family`'s view, as [`retained_hold`] says which, until
/// it answers `false`; whether it never did.
fn for_retained(
    family: &dyn FamilyTm,
    with_delta: bool,
    each: &mut dyn FnMut(ReadEntry) -> bool,
) -> bool {
    let (mut family, mut with_delta) = (family, with_delta);
    loop {
        if !family.frozen_reads().all(each) {
            return false;
        }
        if with_delta {
            let delta = family
                .delta()
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if !delta.reads.entries().iter().all(|&entry| each(entry)) {
                return false;
            }
        }
        match family.outer() {
            Some(outer) => (family, with_delta) = (outer, true),
            None => return true,
        }
    }
}

/// The revalidation of an extension over several read sets (ADR-020 C.4, C.5): whether every
/// entry of every set still holds its recorded version — a member's own reads, the frozen parent
/// read set and its chain, and for a head the family's retained reads. A member's own failure
/// re-executes it (E.1); a failure in R_P, the chain or R_est dooms the transaction (E.3).
/// Declared by slice M6.0 over the read sets' entries (D.3 step 4's check, one SeqCst load per
/// entry); since WS-T4.1 every extension calls it — an attempt's over its own reads, a member's
/// over its own reads and R_est, the family extension over R_est, D.2's item 1 over a
/// contribution's reads — and [`FrozenReads::holds`] checks R_P the same way.
pub fn revalidate<'r>(
    tables: &SharedTables,
    heap: &SharedHeap,
    sets: impl IntoIterator<Item = &'r [ReadEntry]>,
) -> bool {
    sets.into_iter()
        .all(|set| set.iter().all(|entry| entry.holds(tables, heap)))
}

/// The family extension (ADR-020 D.1 step 1, C.5), before the owner establishes a contribution
/// whose read version `rv` exceeds the family's: the sample first, `s := max(GVC.fetch_max(rv),
/// rv)` (ADR-019 D.3's lazy clock), then the revalidation of R_P ∪ R_est and of the chain's
/// retained reads (H.6), then the raise of the family's `rv` to `s` with `fetch_max` — the only
/// raise besides a head's extension, and like it one that revalidated R_est, which keeps (I). C.5's
/// recheck, D.2's item 1 over the contribution's base reads, runs after it, in the validation
/// ([`base_reads_current`], [`validate_contribution`]). A stale retained read answers
/// [`Conflict::Doomed`]: an established outcome or the parent's own execution lost its
/// justification (E.3). Nothing happens when `rv` does not exceed the family's.
pub fn extend_family(
    tables: &SharedTables,
    heap: &SharedHeap,
    family: &dyn FamilyTm,
    rv: u64,
) -> Result<(), Conflict> {
    if rv <= family.rv().load(Ordering::SeqCst) {
        return Ok(());
    }
    #[cfg(test)]
    if rv > GVC.load(Ordering::SeqCst) {
        shared::clock_moves();
    }
    let sample = GVC.fetch_max(rv, Ordering::SeqCst).max(rv);
    if !retained_hold(tables, heap, family, true) {
        return Err(Conflict::Doomed);
    }
    family.rv().fetch_max(sample, Ordering::SeqCst);
    Ok(())
}

/// D.2's item 1 (ADR-020): whether a contribution's base reads are current — every entry of the
/// member's read set still holds its recorded version ([`revalidate`]). It keeps (I) as the
/// reads join R_est (C.5) and catches an ordinary write or a commit since a read, which would
/// otherwise surface only at the outer commit. A stale read invalidates the contribution: the
/// member is re-executed (E.1).
pub fn base_reads_current(tables: &SharedTables, heap: &SharedHeap, reads: &ReadSet) -> bool {
    revalidate(tables, heap, [reads.entries()])
}

/// D.2's item 3 (ADR-020; D35 question 10, the owner's clarification of 2026-10-21): whether a
/// member's verdict entries hold under its actual entry state E_i. An entry differs exactly when
/// its decider is a [`Decider::Position`] that precedes the member — `precedes(scope, position)`,
/// which the caller answers from the family tree: a position before the member's in its own
/// family, or one whose family hangs under a position that is — since E_i has that grant
/// returned; every other decider holds by construction, an external one as recorded (D.3). No
/// recomputation against the tables is needed. A head's entries never fail it (M6a); a promoted
/// candidate's are checked at its establishment (M6b), and a candidate's exhausted log
/// ([`WitnessLog::exhausted`]) is refused beside this check ([`validate_contribution`],
/// [`validate_promotion`]; slice WS-T4.2).
pub fn verdicts_hold(
    witness: &WitnessLog,
    mut precedes: impl FnMut(ScopeIdx, u32) -> bool,
) -> bool {
    witness.verdicts().iter().all(|entry| match entry.decider {
        Decider::Position { scope, position } => !precedes(scope, position),
        Decider::None | Decider::Own | Decider::Parent | Decider::External => true,
    })
}

/// What the owner's acceptor found for the contribution at a family's frontier (ADR-020 D.1
/// steps 1–2, [`validate_contribution`]), or a candidate found at its turn ([`validate_promotion`],
/// J.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Validation {
    /// Valid: the owner establishes it (D.4, [`Delta::establish`]) once D.2's item 4, the code
    /// epoch, is the transaction's; a promoted candidate continues as the head.
    Valid,
    /// Invalid: its base reads are stale, a datum of a candidate's witness differs from D or its
    /// log is exhausted, or a verdict entry differs (D.2 items 1–3, F.6); the contribution or the
    /// execution is discarded and the member re-executes as the head (E.1–E.2).
    Invalid,
    /// The family extension found a retained read stale: the transaction is doomed (E.3).
    Doomed,
}

/// D.1's steps 1–2 for the contribution at a family's frontier (ADR-020), in the order of
/// WS-T4.0's model (C.8, `family_model.rs`' `establish`): the family extension when the member's
/// read version `rv` exceeds the family's ([`extend_family`], step 1: sample, revalidate R_P ∪
/// R_est, raise); then D.2's validation — item 1, the base reads in `reads` current
/// ([`base_reads_current`]), which is C.5's recheck and so runs after the sample; item 2, the
/// datums of `witness` against D ([`witness_holds`], under the family's delta lock, taken only
/// when there are datums: a head's validation takes none) and, for a contribution the member
/// completed as a candidate (`candidate`, its `MemberLink::mode`), a witness log that is not
/// [`exhausted`](WitnessLog::exhausted) (F.6); and item 3, the verdict entries of `witness`
/// ([`verdicts_hold`], `precedes` as there), which a promoted candidate's entries from before its
/// turn answer to (D.2's last paragraph). A head's exhausted log is no failure: its unrecorded
/// verdicts hold by construction, and it records no datum (D.3). Item 4, the code epoch, is the
/// caller's. The owner calls it at every establishment, under no lock (WS-F4.1).
#[allow(clippy::too_many_arguments)]
pub fn validate_contribution(
    tables: &SharedTables,
    heap: &SharedHeap,
    family: &dyn FamilyTm,
    rv: u64,
    reads: &ReadSet,
    witness: &WitnessLog,
    candidate: bool,
    precedes: impl FnMut(ScopeIdx, u32) -> bool,
) -> Validation {
    if extend_family(tables, heap, family, rv).is_err() {
        return Validation::Doomed;
    }
    if base_reads_current(tables, heap, reads)
        && !(candidate && witness.exhausted())
        && datums_hold(heap, family, witness)
        && verdicts_hold(witness, precedes)
    {
        Validation::Valid
    } else {
        Validation::Invalid
    }
}

/// Writes `entry`'s value — or a unit's contents, whole — into its object in place, as ADR-019
/// J.7's owner-only path does: no orec is touched, the object being the writer's own (the fold's
/// application of D, ADR-020 C.6).
fn write_in_place(heap: &SharedHeap, entry: &RedoEntry) {
    match (entry.location, entry.unit) {
        // Slice WS-K89: through the choke point and announced at once — no orec is held. The
        // store is not sequentially consistent, so the announcement's load of `STATE` might pass
        // it; no registration can race with it all the same: the object is the attempt's own,
        // which no other process reaches before the commit (Attempt::owns).
        (Location::Cell { storage, index }, _) => {
            shared::store_value(heap, storage, index, entry.value, false);
            crate::watch::published(heap, storage, index);
        }
        (Location::Binding { binding }, _) => {
            heap.set_slot(binding, global_binding::VALUE, entry.value)
        }
        (Location::Slot { object, slot }, None) => heap.set_slot(object, slot, entry.value),
        (Location::Slot { object, slot }, Some(unit)) => {
            heap.update_unit_seqcst(object, slot, u64::MAX, unit)
        }
    }
}

impl Tx<'_> {
    /// Folds a family into this, its parent's, record when the operation ends — every position
    /// established, every member settled (ADR-020 C.6, H.4) —, the family's frozen view `frozen`
    /// given back and its delta consumed:
    ///
    /// 1. R_P rejoins the read set, then every entry of R_est, both growing with `try_reserve` —
    ///    within [`RETAINED_READS`] entries when the parent is itself a member (H.6) — or
    ///    answering [`Conflict::Exhausted`] (F.6: an outer attempt aborts without retrying, a
    ///    member hands in an exhaustion);
    /// 2. P returns to the redo buffer, as the freeze took it ([`FrozenRedo::thaw`]);
    /// 3. **D is applied**, in logical order: an entry for which `in_place` answers `true` — the
    ///    caller's `Attempt::owns` over the entry's object, which then undo-logs the location
    ///    unless the innermost open label owns it (B.2's `owns_innermost`), with the old contents
    ///    it reads before answering — is written in place as ADR-019 J.7 writes owner-only
    ///    storage; every other entry is buffered in the innermost layer ([`Tx::in_layer`],
    ///    [`RedoBuffer::put_layered`]), so the parent's later accesses to an object its members
    ///    wrote take one path and see the members' values (§16.3), and no redo entry can
    ///    overwrite a later in-place write at the commit's write-back;
    /// 4. `rv` becomes the family's (C.6), which (I) makes sound: every retained read held at its
    ///    sample point, so a read-only commit after the fold commits at it without validation.
    ///
    /// The outer commit is ADR-019 D.5 unchanged ([`Tx::commit`]): a writing commit validates
    /// every retained read — the parent's own, every established member's — at its linearization
    /// point, §16.7.13's joint validation.
    pub fn fold(
        &mut self,
        heap: &SharedHeap,
        frozen: (&FrozenRedo, &FrozenReads),
        delta: &mut Delta,
        family_rv: u64,
        mut in_place: impl FnMut(&RedoEntry) -> bool,
    ) -> Result<(), ModeFault> {
        let limit = if self.view.is_some() {
            member_bound()
        } else {
            usize::MAX
        };
        let (redo, reads) = frozen;
        reads.thaw(self.reads, limit).map_err(ModeFault::Conflict)?;
        for &entry in delta.reads.entries() {
            let key = read_key(heap, entry);
            self.reads
                .record(heap, entry, key, limit)
                .map_err(ModeFault::Conflict)?;
        }
        redo.thaw(self.redo);
        for entry in &delta.redo.entries {
            if in_place(entry) {
                write_in_place(heap, entry);
            } else {
                self.redo
                    .put_layered(heap, entry.location, entry.value, entry.unit, self.layer);
            }
        }
        *self.rv = (*self.rv).max(family_rv);
        delta.redo.clear();
        delta.reads.clear();
        Ok(())
    }
}

/// D.2's item 2 (ADR-020 D.2–D.3, D.5; §16.7.6–16.7.7): whether a candidate's witness holds
/// against its actual entry state — for every datum entry `(L, datum)`, the family's delta `delta`
/// holds no value for `L` or holds exactly `datum`: compared by the exact word, an oop's bits for
/// a pointer-valued location, the contents of a byte or word object's unit (§16.7.6's
/// observational agreement, "not merely application-defined `=`": identical words are
/// observationally identical, and equal values held as different oops compare unequal, a
/// conservative invalidation, §16.7.1). A location D does not hold was not changed by any
/// established predecessor, so the implicit summary "success, empty delta, all locations
/// unchanged" (§16.7.5) predicted it correctly; an incorrect prediction about a location the
/// member never read does not invalidate it (§16.7.7's relevant-execution validation). The
/// datums' and D's oops are relocated by the same collection (ADR-020 M), so the words compare
/// across collections. A head holds no datum; a promoted candidate keeps those it recorded before
/// its turn, which still hold at its establishment, D unchanged since its promotion.
///
/// The caller holds the family's delta lock. This is the datum comparison alone: an
/// [`exhausted`](WitnessLog::exhausted) log lacks entries, and the callers refuse a candidate's
/// ([`validate_contribution`], [`validate_promotion`]; F.6). Declared by slice M6.0; built by
/// slice WS-T4.2, which `mt-conformance`'s `family_model.rs` holds to WS-T4.0's model's
/// `witness_holds` on the model's reachable states.
pub fn witness_holds(heap: &SharedHeap, witness: &WitnessLog, delta: &Delta) -> bool {
    witness.datums().iter().all(|entry| {
        let Some(k) = delta.redo.find(heap, entry.location) else {
            return true;
        };
        let written = &delta.redo.entries[k];
        match written.unit {
            Some(contents) => !entry.reference && contents == entry.datum,
            None => entry.reference && written.value.raw() == entry.datum,
        }
    })
}

/// D.2's item 2 over `family`'s delta, under its lock — taken only when `witness` holds datums,
/// so a head's validation takes no lock for it.
fn datums_hold(heap: &SharedHeap, family: &dyn FamilyTm, witness: &WitnessLog) -> bool {
    if witness.datums().is_empty() {
        return true;
    }
    let delta = family
        .delta()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    witness_holds(heap, witness, &delta)
}

/// J.3's promotion, at the TM level (ADR-020 J.3, D.1 step 1, D.2 items 1–2, C.3; slice WS-T4.2):
/// the validation of a candidate whose turn has come — the frontier has reached its position, so
/// every predecessor is established and D, which the owner writes only at an establishment of the
/// frontier, is stable — before it continues as the head. In the model's order (C.8,
/// `family_model.rs`' `promote`):
///
/// 1. when the candidate's private read version `rv` exceeds the family's, the family extension
///    ([`extend_family`]; D.1 step 1: sample, revalidate R_P ∪ R_est and the chain's, raise), whose
///    failure dooms the transaction ([`Validation::Doomed`], E.3) — a promoted head's later
///    extensions revalidate R_est, and C.5's (I) must hold at the `rv` it raises;
/// 2. D.2's item 2: its witness log is not [`exhausted`](WitnessLog::exhausted) (F.6) and every
///    datum holds against D ([`witness_holds`], under the delta lock);
/// 3. D.2's item 1: its base reads are current ([`base_reads_current`]), the recheck after the
///    sample (C.5).
///
/// [`Validation::Valid`]: the caller sets the member's mode to the head (`MemberLink::mode`, the
/// slot's `Running { mode }`) and lets it continue: its later reads consult D ([`Tx::with_view`]
/// reads the mode per access), its extensions revalidate R_est and raise the family's `rv`, and it
/// records no more datums. Its witness is kept: the verdict entries it recorded as a candidate are
/// D.2's item 3 at its establishment ([`validate_contribution`]), which is not checked here — a
/// verdict decided by a preceding position's grant could only be one J.3's parking rule should
/// have kept the candidate from taking, and a candidate that ran on past one is invalidated at its
/// establishment (D.2's last paragraph). [`Validation::Invalid`]: the member discards its
/// execution and re-executes as the head (E.1–E.2), its grants kept. Neither answer touches the
/// turn flag or the record; promotion at a safepoint, the `#childPromoted` arrival and the
/// re-execution are the interpreter's (WS-F4.2). Called under no lock; it takes the delta lock for
/// item 2, a leaf lock.
pub fn validate_promotion(
    tables: &SharedTables,
    heap: &SharedHeap,
    family: &dyn FamilyTm,
    rv: u64,
    reads: &ReadSet,
    witness: &WitnessLog,
) -> Validation {
    if extend_family(tables, heap, family, rv).is_err() {
        return Validation::Doomed;
    }
    if !witness.exhausted()
        && datums_hold(heap, family, witness)
        && base_reads_current(tables, heap, reads)
    {
        Validation::Valid
    } else {
        Validation::Invalid
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::{ClassIndex, Format, Tag, WorkerId};
    use mt_heap::{AllocRequest, Heap, HeapConfig, RootSet, Roots};
    use std::sync::Arc;

    thread_local! {
        /// The orecs this thread's validations loaded (`ReadEntry::current`; slice WS-K71): an
        /// untimed count of a validation's work.
        pub(super) static OREC_LOADS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
        /// A family member's read-set bound on this thread in place of `RETAINED_READS`
        /// (`member_bound`; slice WS-K74), `None` for the constant.
        pub(super) static MEMBER_BOUND: std::cell::Cell<Option<usize>> =
            const { std::cell::Cell::new(None) };
    }

    /// The orecs `f` loads on this thread, and its answer.
    fn orec_loads<T>(f: impl FnOnce() -> T) -> (u64, T) {
        let before = OREC_LOADS.with(std::cell::Cell::get);
        let answer = f();
        (OREC_LOADS.with(std::cell::Cell::get) - before, answer)
    }

    fn int(v: i64) -> Oop {
        Oop::small_integer(v).unwrap()
    }

    fn heap_with(workers: u32) -> Heap {
        Heap::new(HeapConfig {
            initial_words: 1 << 14,
            max_words: 1 << 18,
            workers,
            ..HeapConfig::default()
        })
    }

    /// A storage object of `size` cells holding 0 at `Unlocked(0)`, rooted in `roots`.
    fn storage(heap: &mut Heap, roots: &mut RootSet, size: usize) -> Oop {
        let req = AllocRequest::new(
            ClassIndex::new(1).unwrap(),
            Format::Pointers,
            so::slot_count(size),
        )
        .with_tag(Tag::RUNTIME);
        let oop = heap.alloc(WorkerId(0), roots, req).unwrap();
        shared::initialise(heap, oop, size, int(0), Oop::NULL);
        roots.push(oop);
        oop
    }

    fn cell(storage: Oop, index: usize) -> Location {
        Location::Cell { storage, index }
    }

    fn orec(heap: &SharedHeap, storage: Oop, index: usize) -> Orec {
        shared::load_orec(heap, storage, index).unwrap()
    }

    fn set_orec(heap: &SharedHeap, storage: Oop, index: usize, orec: Orec) {
        heap.set_slot_seqcst(storage, so::orec_slot(index), orec.to_oop());
    }

    fn value(heap: &SharedHeap, storage: Oop, index: usize) -> Oop {
        heap.slot_seqcst(storage, so::value_slot(index))
    }

    /// One attempt's record fields, as `mt_process::attempt::Attempt` holds them.
    struct Record {
        age: AttemptId,
        rv: u64,
        reads: ReadSet,
        redo: RedoBuffer,
        witness: WitnessLog,
    }

    impl Record {
        fn new(age: u64) -> Record {
            Record {
                age: AttemptId(age),
                rv: read_version(),
                reads: ReadSet::new(),
                redo: RedoBuffer::new(),
                witness: WitnessLog::new(),
            }
        }

        fn tx(&mut self) -> Tx<'_> {
            Tx::new(self.age, &mut self.rv, &mut self.reads, &mut self.redo)
        }
    }

    const RETRY_READ: Result<Oop, ModeFault> = Err(ModeFault::Conflict(Conflict::ReadInvalidated));

    /// The ticks of one writing commit under the [`DefaultClock`] (D.8): 1 under [`Tick`], 0
    /// under [`NoTick`] (the feature `commit-no-tick`), for the assertions of the default path.
    fn ticks() -> u64 {
        u64::from(<DefaultClock as CommitClock>::TICKS)
    }

    #[test]
    fn locations_name_their_object_and_unit_and_trace_it() {
        let mut c = Location::Cell {
            storage: int(1),
            index: 3,
        };
        let mut s = Location::Slot {
            object: int(2),
            slot: 0,
        };
        assert_eq!((c.object(), s.object()), (int(1), int(2)));
        assert_eq!((c.unit(), s.unit()), (3, 0));
        assert_eq!(
            Location::byte_unit(int(5), 17),
            Location::Slot {
                object: int(5),
                slot: 2
            },
            "byte 17 lies in unit 2"
        );
        let mut seen = Vec::new();
        c.trace(&mut |o| seen.push(*o));
        s.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(1), int(2)]);
    }

    #[test]
    fn the_logs_start_empty_and_stripe_entries_hold_no_oop() {
        // ADR-019 M: read-set entries of cells and bindings are roots, a stripe's is not.
        let mut reads = ReadSet::new();
        assert!(reads.is_empty() && reads.entries().is_empty());
        assert_eq!(reads.counts(), ReadCounts::default());
        assert_eq!(reads, ReadSet::default());
        let mut visited = 0;
        reads.trace(&mut |_| visited += 1);
        assert_eq!(visited, 0);
        let mut entries = [
            ReadEntry::Cell {
                storage: int(1),
                index: 0,
                version: 4,
            },
            ReadEntry::Binding {
                binding: int(2),
                version: 5,
            },
            ReadEntry::Stripe {
                stripe: 7,
                version: 6,
            },
        ];
        assert_eq!(entries.map(ReadEntry::version), [4, 5, 6]);
        let mut oops = 0;
        for entry in &mut entries {
            entry.trace(&mut |_| oops += 1);
        }
        assert_eq!(oops, 2, "the stripe holds none");
        let mut redo = RedoBuffer::new();
        assert!(redo.is_empty() && redo.entries().is_empty());
        assert_eq!(redo.counts(), RedoCounts::default());
        assert_eq!(redo, RedoBuffer::default());
        redo.trace(&mut |_| visited += 1);
        assert_eq!(visited, 0);
        let mut entry = RedoEntry {
            location: Location::Cell {
                storage: int(3),
                index: 1,
            },
            value: int(9),
            unit: None,
            hash: 0,
            shadows: EMPTY,
            locked: 0,
        };
        let mut seen = Vec::new();
        entry.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(3), int(9)], "the storage and the value");
        assert_eq!(entry.unit(), None, "a pointer-valued location");
        assert_eq!(entry.shadows(), None, "outside layers nothing shadows");
        let mut binding = Location::Binding { binding: int(4) };
        assert_eq!(
            (binding.object(), binding.unit()),
            (int(4), global_binding::VALUE)
        );
        let mut traced = Vec::new();
        binding.trace(&mut |o| traced.push(*o));
        assert_eq!(traced, [int(4)], "a binding location holds the binding");
        reads.clear();
        redo.clear();
        assert_eq!((reads.len(), redo.len()), (0, 0));
    }

    #[test]
    fn conflicts_are_distinct_and_described() {
        let all = [
            Conflict::ReadInvalidated,
            Conflict::OlderHolder,
            Conflict::ValidationFailed,
            Conflict::AuthorityChanged,
            Conflict::CodeChanged,
            Conflict::Doomed,
            Conflict::Exhausted,
        ];
        for (i, c) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|d| d != c));
            assert!(!c.describe().is_empty());
        }
    }

    #[test]
    fn reads_record_their_versions_and_answer_the_attempts_own_writes_first() {
        // D.3 steps 1–3, D.4: a read at a version within rv is recorded once per version; a
        // write touches no orec and later reads answer it; a slot is read under its stripe and
        // recorded, and its write buffered (WS-T2.2).
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 3);
        shared::write_cell(&heap, s, 0, int(5)).unwrap();
        let before = orec(&heap, s, 0);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(5)));
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(5)));
        assert_eq!(
            tx.reads.len(),
            1,
            "a re-read at the same version adds nothing"
        );
        assert_eq!(tx.write(&heap, cell(s, 1), int(7)), Ok(()));
        assert_eq!(tx.write(&heap, cell(s, 1), int(8)), Ok(()));
        assert_eq!(tx.redo.len(), 1, "one entry per location");
        assert_eq!(tx.read(&tables, &heap, cell(s, 1)), Ok(int(8)), "own redo");
        assert_eq!(
            tx.reads.len(),
            1,
            "a read answered by the redo takes no entry"
        );
        assert_eq!(orec(&heap, s, 1), Orec::Unlocked(0), "no orec touched");
        assert_eq!(value(&heap, s, 1), int(0), "nothing published");
        assert_eq!(orec(&heap, s, 0), before);
        assert_eq!(
            tx.write(&heap, cell(s, 3), int(1)),
            Err(ModeFault::Cell(CellError::Bounds))
        );
        let slot = Location::Slot {
            object: s,
            slot: so::SIZE,
        };
        assert_eq!(
            tx.read(&tables, &heap, slot),
            Ok(int(3)),
            "under its stripe"
        );
        assert_eq!(tx.reads.len(), 2, "a stripe's entry");
        assert_eq!(tx.write(&heap, slot, int(1)), Ok(()), "buffered");
        assert_eq!(tx.read(&tables, &heap, slot), Ok(int(1)), "own redo");
        assert_eq!(
            heap.slot(s, so::SIZE),
            int(3),
            "nothing published before the commit"
        );
        let outside = Location::Slot {
            object: s,
            slot: heap.len(s),
        };
        assert_eq!(
            tx.write(&heap, outside, int(1)),
            Err(ModeFault::Cell(CellError::Bounds))
        );
        assert_eq!(
            tx.read(&tables, &heap, outside),
            Err(ModeFault::Cell(CellError::Bounds))
        );
        assert_eq!(
            tx.read(&tables, &heap, cell(s, 3)),
            Err(ModeFault::Cell(CellError::Bounds))
        );
        assert_eq!(
            a.reads.counts(),
            ReadCounts {
                cells: 1,
                bindings: 0,
                stripes: 1
            }
        );
        assert_eq!(a.redo.counts(), RedoCounts { cells: 1, slots: 1 });
    }

    #[test]
    fn a_newer_version_extends_through_the_lazy_clock() {
        // D.3 step 4 and ADR-006's adjustment (i): ordinary writes leave the clock behind; the
        // read that meets their version raises the clock to it before it extends rv.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 2);
        let mut a = Record::new(1);
        let start = a.rv;
        let mut tx = a.tx();
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(0)));
        for v in 1..=5 {
            shared::write_cell(&heap, s, 1, int(v)).unwrap();
        }
        let ahead = orec(&heap, s, 1).version().unwrap();
        assert!(ahead > start, "the cell is ahead of the attempt");
        assert_eq!(
            read_version(),
            start,
            "ordinary writes never tick the clock"
        );
        assert_eq!(tx.read(&tables, &heap, cell(s, 1)), Ok(int(5)));
        assert_eq!(*tx.rv, ahead, "rv := s = max(GVC.fetch_max(v), v)");
        assert_eq!(
            read_version(),
            ahead,
            "the clock caught up with the version"
        );
        assert_eq!(tx.reads.len(), 2);
        // A read at a version within the new rv records without extending.
        shared::write_cell(&heap, s, 0, int(9)).unwrap();
        assert_eq!(
            tx.read(&tables, &heap, cell(s, 0)),
            RETRY_READ,
            "cell 0 changed after its read: the next extension's revalidation fails"
        );
    }

    /// The commit the extension's hook runs (D.3's unit test): `a := 1` and `c := −1` in one
    /// transaction of its own, so `a + c = 0` holds before and after, under the commit clock `C`.
    fn conflicting_commit<C: CommitClock>(tables: &SharedTables, heap: &SharedHeap, s: Oop) -> u64 {
        let mut b = Record::new(2);
        let mut tx = b.tx();
        tx.write(heap, cell(s, 0), int(1)).unwrap();
        tx.write(heap, cell(s, 1), int(-1)).unwrap();
        match tx.commit_with::<C>(tables, heap) {
            Ok(Committed::Written { wv }) => wv,
            other => panic!("the hook's commit: {other:?}"),
        }
    }

    #[test]
    fn extension_samples_before_revalidating() {
        // ADR-019 D.3 (review finding 1): the extension samples s := max(GVC.fetch_max(v), v)
        // first, then revalidates the read set, then rechecks the location, and only then sets
        // rv := s. A two-location commit runs in each window — after the sample, after the
        // revalidation, before rv := s — and the attempt retries in each: the first two at the
        // read itself (the revalidation, then the recheck, fails), the third at its next read
        // of a location the commit wrote, and at its commit, because rv was sampled before the
        // commit's tick. Sampling last, as the first draft did, would put the commit's versions
        // within rv in the third window and let the attempt accept a = 1 beside c = 0. Under both
        // commit clocks (D.8): without the tick the commit reads the clock after its write-back,
        // which follows the sample, so it releases above rv all the same.
        let _clock = shared::clock_lock();
        extension_windows::<Tick>();
        extension_windows::<NoTick>();
    }

    /// The three windows of [`extension_samples_before_revalidating`], every commit under `C`.
    fn extension_windows<C: CommitClock>() {
        for target in [
            Window::AfterSample,
            Window::AfterRevalidation,
            Window::BeforeRvUpdate,
        ] {
            let mut heap = heap_with(1);
            let mut roots = RootSet::new();
            let tables = SharedTables::new();
            // Cells a (0) and c (1), a + c = 0; d (2) is the attempt's own write.
            let s = storage(&mut heap, &mut roots, 3);
            let mut a = Record::new(1);
            let mut tx = a.tx();
            assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(0)));
            // An ordinary write carries c past the attempt's rv without ticking the clock.
            shared::write_cell(&heap, s, 1, int(0)).unwrap();
            let mut reached = Vec::new();
            let mut wv = None;
            let read = tx.read_with(&tables, &heap, cell(s, 1), |w| {
                reached.push(w);
                if w == target {
                    wv = Some(conflicting_commit::<C>(&tables, &heap, s));
                }
            });
            let wv = wv.expect("the hook ran its commit");
            match target {
                Window::AfterSample => {
                    assert_eq!(read, RETRY_READ, "the revalidation finds a changed");
                    assert_eq!(reached, [Window::AfterSample]);
                }
                Window::AfterRevalidation => {
                    assert_eq!(read, RETRY_READ, "the recheck finds c changed");
                    assert_eq!(reached, [Window::AfterSample, Window::AfterRevalidation]);
                }
                Window::BeforeRvUpdate => {
                    assert_eq!(read, Ok(int(0)), "c's value before the commit, as a's");
                    assert_eq!(
                        reached,
                        [
                            Window::AfterSample,
                            Window::AfterRevalidation,
                            Window::BeforeRvUpdate
                        ]
                    );
                    assert!(
                        *tx.rv < wv,
                        "{}: rv was sampled before the commit's tick or clock read: {} < {wv}",
                        C::NAME,
                        tx.rv
                    );
                    // Its view stays the state before the commit, so it cannot go on with it:
                    // the next read of a location the commit wrote retries...
                    assert_eq!(tx.read(&tables, &heap, cell(s, 0)), RETRY_READ);
                    // ...and so does a commit that would publish a + c.
                    tx.write(&heap, cell(s, 2), int(0)).unwrap();
                    assert_eq!(
                        tx.commit_with::<C>(&tables, &heap),
                        Err(ModeFault::Conflict(Conflict::ValidationFailed))
                    );
                }
            }
            assert_eq!((value(&heap, s, 0), value(&heap, s, 1)), (int(1), int(-1)));
            assert_eq!(value(&heap, s, 2), int(0), "the attempt published nothing");
        }
    }

    #[test]
    fn a_read_only_commit_takes_no_lock_and_no_tick() {
        // D.5: an empty redo buffer commits at the last rv sample.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 2);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        tx.read(&tables, &heap, cell(s, 0)).unwrap();
        tx.read(&tables, &heap, cell(s, 1)).unwrap();
        let (clock, rv) = (read_version(), *tx.rv);
        // A change after the reads does not matter: the attempt is serialized at rv.
        shared::write_cell(&heap, s, 0, int(3)).unwrap();
        let after = orec(&heap, s, 0);
        assert_eq!(tx.commit(&tables, &heap), Ok(Committed::ReadOnly { rv }));
        assert_eq!(read_version(), clock, "no tick");
        assert_eq!(orec(&heap, s, 0), after, "no lock");
        assert!(
            a.reads.is_empty() && a.redo.is_empty(),
            "the logs are dropped"
        );
    }

    #[test]
    fn a_level0_release_publishes_its_range_as_ordinary_writes_or_nothing() {
        // ADR-028 D.3 (slice WS-L2.1): a chain of two segments in one record — segment 1 the
        // redo entries 0..2 and reads 0..1, segment 2 the rest, its write of cell 1 shadowing
        // segment 1's (ADR-020 B.2's layers). Segment 1's release publishes its own entries only,
        // never ticks the clock, and releases above both the clock and the old versions; segment
        // 2's read made before another process's write fails its release, which writes nothing
        // and restores the orecs it held.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 4);
        let mut a = Record::new(7);
        let mut tx = a.tx();
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(0)));
        tx.write(&heap, cell(s, 1), int(11)).unwrap();
        tx.write(&heap, cell(s, 2), int(12)).unwrap();
        // Segment 2 begins: its layer's mark, a read filter cleared.
        let (redo_mark, read_mark) = (tx.redo.mark(), tx.reads.len());
        tx.reads.clear_filter();
        let mut tx = tx.in_layer(redo_mark);
        assert_eq!(tx.read(&tables, &heap, cell(s, 3)), Ok(int(0)));
        tx.write(&heap, cell(s, 1), int(21)).unwrap();
        assert_eq!(
            tx.redo.newest(&heap, cell(s, 1)),
            Some(2),
            "segment 2's entry shadows segment 1's"
        );
        let clock = read_version();
        let before = orec(&heap, s, 1);
        assert_eq!(
            tx.release_level0(&tables, &heap, 0..redo_mark as usize, 0..read_mark),
            Ok(2)
        );
        assert_eq!(read_version(), clock, "a release never ticks the clock");
        assert_eq!((value(&heap, s, 1), value(&heap, s, 2)), (int(11), int(12)));
        let Orec::Unlocked(v1) = orec(&heap, s, 1) else {
            panic!("released");
        };
        assert!(v1 > clock && Orec::Unlocked(v1) != before);
        assert_eq!(value(&heap, s, 3), int(0), "segment 2 not published");
        // Another process writes segment 2's read location before segment 2's release.
        shared::write_cell(&heap, s, 3, int(99)).unwrap();
        let held = orec(&heap, s, 1);
        let end = tx.redo.len();
        let reads_end = tx.reads.len();
        assert_eq!(
            tx.release_level0(
                &tables,
                &heap,
                redo_mark as usize..end,
                read_mark..reads_end
            ),
            Err(ModeFault::Conflict(Conflict::ValidationFailed))
        );
        assert_eq!(
            value(&heap, s, 1),
            int(11),
            "a failed release writes nothing"
        );
        assert_eq!(orec(&heap, s, 1), held, "its locks released unchanged");
        // A segment without a write validates its reads all the same (D.3 step 2).
        let mut b = Record::new(8);
        let mut tx = b.tx();
        tx.read(&tables, &heap, cell(s, 0)).unwrap();
        assert_eq!(tx.release_level0(&tables, &heap, 0..0, 0..1), Ok(0));
        shared::write_cell(&heap, s, 0, int(5)).unwrap();
        assert_eq!(
            tx.release_level0(&tables, &heap, 0..0, 0..1),
            Err(ModeFault::Conflict(Conflict::ValidationFailed))
        );
        // A range whose start passes its end — a segment that ended before the chain's first
        // buffered write — is read as empty, inside the allocation-free step as anywhere.
        #[allow(clippy::reversed_empty_ranges)]
        let reversed = 1..0;
        assert_eq!(tx.release_level0(&tables, &heap, 0..0, reversed), Ok(0));
        // The read set's helpers: a truncation drops the entries past it.
        tx.reads.truncate(0);
        assert!(tx.reads.is_empty());
    }

    #[test]
    fn a_writing_commit_locks_ticks_validates_writes_back_and_releases_above_both_versions() {
        // D.5 steps 1–5: the release is Unlocked(max(wv, v + 1)), above the clock's tick and
        // above a version that ordinary writes carried past the clock.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 3);
        // Cell 2 is far ahead of the clock (ordinary writes, or versions an image restored).
        let clock = read_version();
        set_orec(&heap, s, 2, Orec::Unlocked(clock + 100));
        let mut a = Record::new(1);
        let mut tx = a.tx();
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(0)));
        tx.write(&heap, cell(s, 0), int(10)).unwrap();
        tx.write(&heap, cell(s, 1), int(11)).unwrap();
        tx.write(&heap, cell(s, 2), int(12)).unwrap();
        let wv = match tx.commit(&tables, &heap) {
            Ok(Committed::Written { wv }) => wv,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            wv,
            clock + 1,
            "wv := GVC.fetch_add(1) + 1, or GVC + 1 without the tick"
        );
        assert_eq!(
            read_version(),
            clock + ticks(),
            "one tick under Tick, none under NoTick"
        );
        for (i, v) in [(0, 10), (1, 11), (2, 12)] {
            assert_eq!(value(&heap, s, i), int(v), "written back");
            assert_eq!(shared::read_cell(&heap, s, i), Ok(int(v)));
        }
        assert_eq!(orec(&heap, s, 0), Orec::Unlocked(wv), "max(wv, 0 + 1) = wv");
        assert_eq!(orec(&heap, s, 1), Orec::Unlocked(wv));
        assert_eq!(
            orec(&heap, s, 2),
            Orec::Unlocked(clock + 101),
            "max(wv, v + 1) = v + 1 for a cell ahead of the clock"
        );
        assert!(
            a.reads.is_empty() && a.redo.is_empty(),
            "the logs are dropped"
        );
    }

    #[test]
    fn both_commit_clocks_release_above_every_old_version_and_only_tick_ticks() {
        // ADR-019 D.8: a writing commit releases every orec at max(wv, v + 1) under either clock.
        // `Tick` takes wv := GVC.fetch_add(1) + 1 after locking, so the clock moves with every
        // writing commit, a failed one included; `NoTick` reads the clock after the write-back,
        // wv := GVC + 1, and leaves it where it was, so a later attempt that reads what the commit
        // wrote meets a version above its rv and extends through the lazy clock (D.3), which
        // raises the clock to that version. `DefaultClock` is `Tick` unless the feature
        // `commit-no-tick` is on.
        assert_eq!(
            <DefaultClock as CommitClock>::TICKS,
            !cfg!(feature = "commit-no-tick")
        );
        let _clock = shared::clock_lock();
        commit_clock_case::<Tick>();
        commit_clock_case::<NoTick>();
    }

    /// [`both_commit_clocks_release_above_every_old_version_and_only_tick_ticks`] under `C`.
    fn commit_clock_case<C: CommitClock>() {
        let name = C::NAME;
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 3);
        // Cell 2 is far ahead of the clock (ordinary writes, or versions an image restored).
        let clock = read_version();
        set_orec(&heap, s, 2, Orec::Unlocked(clock + 100));
        let mut a = Record::new(1);
        let mut tx = a.tx();
        for i in 0..3 {
            tx.write(&heap, cell(s, i), int(i as i64 + 1)).unwrap();
        }
        let wv = match tx.commit_with::<C>(&tables, &heap) {
            Ok(Committed::Written { wv }) => wv,
            other => panic!("{name}: {other:?}"),
        };
        assert_eq!(
            wv,
            clock + 1,
            "{name}: the tick, or the clock read after the write-back"
        );
        assert_eq!(
            read_version(),
            clock + u64::from(C::TICKS),
            "{name}: only Tick ticks"
        );
        assert_eq!(orec(&heap, s, 0), Orec::Unlocked(wv), "{name}");
        assert_eq!(orec(&heap, s, 1), Orec::Unlocked(wv), "{name}");
        assert_eq!(
            orec(&heap, s, 2),
            Orec::Unlocked(clock + 101),
            "{name}: max(wv, v + 1) = v + 1 for a cell ahead of the clock"
        );
        // A later attempt reads what the commit wrote.
        let mut b = Record::new(2);
        let rv = b.rv;
        let mut tx = b.tx();
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(1)), "{name}");
        if C::TICKS {
            assert_eq!(
                *tx.rv, rv,
                "{name}: the version lies within rv, no extension"
            );
        } else {
            assert_eq!(*tx.rv, wv, "{name}: the extension raised rv to the version");
            assert_eq!(
                read_version(),
                wv,
                "{name}: and the clock with it (the lazy clock)"
            );
        }
        // A commit whose validation fails: only Tick's step 2 moved the clock.
        let mut c = Record::new(3);
        let mut tx = c.tx();
        tx.read(&tables, &heap, cell(s, 1)).unwrap();
        shared::write_cell(&heap, s, 1, int(9)).unwrap();
        tx.write(&heap, cell(s, 0), int(5)).unwrap();
        let before = read_version();
        assert_eq!(
            tx.commit_with::<C>(&tables, &heap),
            Err(ModeFault::Conflict(Conflict::ValidationFailed)),
            "{name}"
        );
        assert_eq!(read_version(), before + u64::from(C::TICKS), "{name}");
        assert_eq!(value(&heap, s, 0), int(1), "{name}: nothing written");
        assert!(
            matches!(orec(&heap, s, 0), Orec::Unlocked(_)),
            "{name}: released"
        );
    }

    #[test]
    fn a_read_of_a_location_the_commit_locked_validates_against_the_remembered_version() {
        // D.5 step 3: a read-set entry on an orec this commit locked passes when the lock
        // replaced the version it read, and fails when the location changed in between.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 1);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        let x = tx.read(&tables, &heap, cell(s, 0)).unwrap();
        tx.write(&heap, cell(s, 0), int(x.small_integer_value().unwrap() + 1))
            .unwrap();
        assert!(matches!(
            tx.commit(&tables, &heap),
            Ok(Committed::Written { .. })
        ));
        assert_eq!(value(&heap, s, 0), int(1));
        // The same increment with an ordinary write between its read and its commit.
        let mut b = Record::new(2);
        let mut tx = b.tx();
        let x = tx.read(&tables, &heap, cell(s, 0)).unwrap();
        tx.write(&heap, cell(s, 0), int(x.small_integer_value().unwrap() + 1))
            .unwrap();
        shared::write_cell(&heap, s, 0, int(50)).unwrap();
        let changed = orec(&heap, s, 0);
        assert_eq!(
            tx.commit(&tables, &heap),
            Err(ModeFault::Conflict(Conflict::ValidationFailed))
        );
        assert_eq!(value(&heap, s, 0), int(50), "the other write stands");
        assert_eq!(orec(&heap, s, 0), changed, "released unchanged");
    }

    #[test]
    fn every_failure_before_the_write_back_releases_what_it_locked_unchanged() {
        // D.5: a failure in steps 1–3 releases its locks as Unlocked(v) and writes nothing —
        // a stale read (validation), a Granted orec or a grant in the storage's STATE
        // (authority changed, §4.15.6), an older commit's hold (B.9), a corrupt orec.
        let _clock = shared::clock_lock();
        // One worker, whose commit waits for no hold: the older one is set by hand.
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 3);
        let other = storage(&mut heap, &mut roots, 1);
        let untouched = |heap: &SharedHeap| {
            for i in 0..2 {
                assert_eq!(value(heap, s, i), int(0), "cell {i} unwritten");
                assert_eq!(
                    orec(heap, s, i),
                    Orec::Unlocked(0),
                    "cell {i} released as it was"
                );
            }
        };
        let attempt = |age: u64, heap: &SharedHeap| {
            // Writes cells 0 and 1 and then cell 2, which each case below spoils.
            let mut a = Record::new(age);
            let mut tx = a.tx();
            tx.write(heap, cell(s, 0), int(1)).unwrap();
            tx.write(heap, cell(s, 1), int(1)).unwrap();
            tx.write(heap, cell(s, 2), int(1)).unwrap();
            tx.commit(&tables, heap)
        };
        // A Granted orec (an exclusive grant accepted since the write was buffered).
        set_orec(&heap, s, 2, Orec::Granted(4));
        assert_eq!(
            attempt(10, &heap),
            Err(ModeFault::Conflict(Conflict::AuthorityChanged))
        );
        untouched(&heap);
        // An older commit's hold: the younger gives way at once.
        set_orec(&heap, s, 2, Orec::TxLocked(3));
        assert_eq!(
            attempt(10, &heap),
            Err(ModeFault::Conflict(Conflict::OlderHolder))
        );
        untouched(&heap);
        assert_eq!(
            orec(&heap, s, 2),
            Orec::TxLocked(3),
            "the holder's lock stays"
        );
        // A corrupt orec.
        heap.set_slot_seqcst(s, so::orec_slot(2), int(-1));
        assert_eq!(attempt(10, &heap), Err(ModeFault::Cell(CellError::Corrupt)));
        untouched(&heap);
        set_orec(&heap, s, 2, Orec::Unlocked(0));
        // A read-only grant recorded in the storage's STATE.
        shared::grant_read_only(&heap, s);
        assert_eq!(
            attempt(10, &heap),
            Err(ModeFault::Conflict(Conflict::AuthorityChanged))
        );
        untouched(&heap);
        shared::return_read_only(&heap, s);
        // A stale read: the validation fails after every lock and the tick.
        let mut a = Record::new(11);
        let mut tx = a.tx();
        tx.read(&tables, &heap, cell(other, 0)).unwrap();
        shared::write_cell(&heap, other, 0, int(5)).unwrap();
        tx.write(&heap, cell(s, 0), int(1)).unwrap();
        tx.write(&heap, cell(s, 1), int(1)).unwrap();
        let clock = read_version();
        assert_eq!(
            tx.commit(&tables, &heap),
            Err(ModeFault::Conflict(Conflict::ValidationFailed))
        );
        assert_eq!(
            read_version(),
            clock + ticks(),
            "Tick's tick of step 2 happened (NoTick has none)"
        );
        untouched(&heap);
        assert!(
            a.reads.is_empty() && a.redo.is_empty(),
            "the logs are dropped"
        );
        // And the same commit succeeds once nothing spoils it.
        assert!(matches!(attempt(12, &heap), Ok(Committed::Written { .. })));
    }

    #[test]
    fn a_lent_cell_is_read_and_validated_as_a_free_one_and_fails_the_commit_that_writes_it() {
        // §4.14.1, §4.15.5; ADR-018's amendment on parts: a grant over a part leaves the cell its
        // version. So the grant's coming and going costs an attempt that has only read the cell
        // nothing, wherever a read is judged: at the commit, at the extension of its view, at the
        // release of a Level 0 segment. The attempt that wrote it meets the grant at its lock, and
        // one that writes another cell of the storage doesn't.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 4);
        let other = storage(&mut heap, &mut roots, 1);
        shared::write_cell(&heap, s, 0, int(7)).unwrap();
        let version = orec(&heap, s, 0).version().unwrap();
        let free = |_: u32| false;
        let (part, lent) = (shared::CellRange::part(0, 2), Orec::Lent(version));
        for lent_first in [false, true] {
            let mut a = Record::new(1);
            let mut tx = a.tx();
            if lent_first {
                shared::lend_cells(&heap, s, part);
                shared::set_parts_lent(&heap, s, true);
            }
            assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(7)));
            if !lent_first {
                shared::lend_cells(&heap, s, part);
                shared::set_parts_lent(&heap, s, true);
            }
            assert_eq!(orec(&heap, s, 0), lent);
            // The clock runs ahead, and a read past it extends the view over the lent cell.
            GVC.fetch_add(3, Ordering::SeqCst);
            shared::write_cell(&heap, other, 0, int(8)).unwrap();
            assert_eq!(tx.read(&tables, &heap, cell(other, 0)), Ok(int(8)));
            // A Level 0 release that validates the reads and writes a cell beside the part.
            let reads = tx.reads.len();
            tx.write(&heap, cell(s, 3), int(9)).unwrap();
            assert_eq!(tx.release_level0(&tables, &heap, 0..1, 0..reads), Ok(1));
            tx.discard();
            // The commit of a reader that writes a cell beside the part.
            assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(7)));
            tx.write(&heap, cell(s, 2), int(1)).unwrap();
            let committed = tx.commit(&tables, &heap);
            assert!(
                matches!(committed, Ok(Committed::Written { .. })),
                "{committed:?}"
            );
            // And of one that writes the lent cell itself, which stays as it is.
            tx.write(&heap, cell(s, 0), int(2)).unwrap();
            assert_eq!(
                tx.commit(&tables, &heap),
                Err(ModeFault::Conflict(Conflict::AuthorityChanged))
            );
            assert_eq!((value(&heap, s, 0), orec(&heap, s, 0)), (int(7), lent));
            shared::free_lent_cells(&heap, s, part, free);
            shared::set_parts_lent(&heap, s, false);
            assert_eq!(orec(&heap, s, 0), Orec::Unlocked(version));
        }
        // An exclusive one: whoever read the cell before it finds another version after it.
        let mut a = Record::new(2);
        let mut tx = a.tx();
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(7)));
        tx.write(&heap, cell(s, 3), int(5)).unwrap();
        let saved = shared::grant_cells(&heap, s, part, 3);
        assert_eq!((saved, orec(&heap, s, 1)), (version, Orec::Granted(3)));
        assert_eq!(
            orec(&heap, s, 2).version().map(|v| v > 0),
            Some(true),
            "beside it"
        );
        shared::release_cells(&heap, s, part, saved);
        assert_eq!(
            tx.commit(&tables, &heap),
            Err(ModeFault::Conflict(Conflict::ValidationFailed))
        );
    }

    /// A heap of `1 + others` workers: the caller's handle and one attached handle for each of
    /// the threads of the waiting tests (a handle is one worker's, never shared).
    fn workers(others: u32) -> (Heap, Vec<Heap>) {
        let heap = heap_with(1 + others);
        let handles = (1..=others)
            .map(|w| Arc::clone(heap.shared()).attach(WorkerId(w)))
            .collect();
        (heap, handles)
    }

    #[test]
    fn an_older_commit_waits_for_a_younger_holder_and_proceeds_after_its_release() {
        // B.9: the older spins (the younger is one allocation-free step from releasing); it
        // never writes through the hold.
        let _clock = shared::clock_lock();
        let (mut heap, mut handles) = workers(1);
        let worker = handles.pop().unwrap();
        let mut roots = RootSet::new();
        let tables = Arc::new(SharedTables::new());
        let s = storage(&mut heap, &mut roots, 1);
        // A younger transaction (age 90) holds the cell, as its commit would between its lock and
        // its release.
        let _holder = shared::holders::committing(90);
        set_orec(&heap, s, 0, Orec::TxLocked(90));
        let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let older = {
            let (done, tables) = (Arc::clone(&done), Arc::clone(&tables));
            std::thread::spawn(move || {
                let mut a = Record::new(5);
                let mut tx = a.tx();
                tx.write(&worker, cell(s, 0), int(7)).unwrap();
                let outcome = tx.commit(&tables, &worker);
                done.store(true, Ordering::SeqCst);
                outcome
            })
        };
        for _ in 0..1_000 {
            std::thread::yield_now();
            assert!(
                !done.load(Ordering::SeqCst),
                "the older commit went through a hold"
            );
            assert_eq!(value(&heap, s, 0), int(0));
        }
        // The younger commit failed elsewhere and releases its lock unchanged.
        set_orec(&heap, s, 0, Orec::Unlocked(0));
        let outcome = heap.idle(&mut [&mut roots], || older.join().unwrap());
        assert!(
            matches!(outcome, Ok(Committed::Written { .. })),
            "{outcome:?}"
        );
        assert_eq!(value(&heap, s, 0), int(7));
    }

    #[test]
    fn one_hold_costs_a_transaction_one_attempt_however_long_it_lasts() {
        // §16.8.2: an older commit holds a cell until the younger transaction has waited long, or
        // has lost as many attempts as let it run alone. It writes the cell without having read it.
        let _clock = shared::clock_lock();
        let (mut heap, mut handles) = workers(1);
        let worker = handles.pop().unwrap();
        let mut roots = RootSet::new();
        let tables = Arc::new(SharedTables::new());
        let s = storage(&mut heap, &mut roots, 1);
        let _holder = shared::holders::committing(5);
        set_orec(&heap, s, 0, Orec::TxLocked(5));
        let count = || Arc::new(std::sync::atomic::AtomicU32::new(0));
        let (waits, lost) = (count(), count());
        let younger = {
            let (waits, lost, tables) =
                (Arc::clone(&waits), Arc::clone(&lost), Arc::clone(&tables));
            std::thread::spawn(move || {
                shared::waiting::count_in(&waits);
                loop {
                    let mut a = Record::new(90);
                    let mut tx = a.tx();
                    tx.write(&worker, cell(s, 0), int(7)).unwrap();
                    match tx.commit(&tables, &worker) {
                        Err(ModeFault::Conflict(Conflict::OlderHolder)) => {
                            lost.fetch_add(1, Ordering::SeqCst);
                        }
                        other => return other,
                    }
                }
            })
        };
        while waits.load(Ordering::SeqCst) < 10_000
            && lost.load(Ordering::SeqCst) < crate::precedence::ALONE_AFTER
        {
            std::thread::yield_now();
        }
        set_orec(&heap, s, 0, Orec::Unlocked(0));
        let outcome = heap.idle(&mut [&mut roots], || younger.join().unwrap());
        assert!(
            matches!(outcome, Ok(Committed::Written { .. })),
            "{outcome:?}"
        );
        assert_eq!(lost.load(Ordering::SeqCst), 1);
        assert_eq!(value(&heap, s, 0), int(7));
    }

    #[test]
    fn a_commit_that_gives_way_waits_with_nothing_held_until_that_hold_has_ended() {
        // B.9, §16.8.2: the younger commit locks cell 0, meets the older one's hold of cell 1 and
        // gives cell 0 back. It waits then, for this hold alone: an older commit that has the cell
        // next is not waited for. The conflict is answered once.
        let _clock = shared::clock_lock();
        let (mut heap, mut handles) = workers(1);
        let worker = handles.pop().unwrap();
        let mut roots = RootSet::new();
        let tables = Arc::new(SharedTables::new());
        let s = storage(&mut heap, &mut roots, 2);
        let _holder = shared::holders::committing(5);
        set_orec(&heap, s, 1, Orec::TxLocked(5));
        let waits = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let younger = {
            let (waits, tables) = (Arc::clone(&waits), Arc::clone(&tables));
            std::thread::spawn(move || {
                shared::waiting::count_in(&waits);
                let mut a = Record::new(90);
                let mut tx = a.tx();
                tx.write(&worker, cell(s, 0), int(7)).unwrap();
                tx.write(&worker, cell(s, 1), int(7)).unwrap();
                tx.commit(&tables, &worker)
            })
        };
        while waits.load(Ordering::SeqCst) < 1_000 {
            assert!(!younger.is_finished(), "it answered during the hold");
            std::thread::yield_now();
        }
        assert_eq!(orec(&heap, s, 0), Orec::Unlocked(0), "given back");
        assert!(!younger.is_finished());
        set_orec(&heap, s, 1, Orec::TxLocked(3));
        let outcome = heap.idle(&mut [&mut roots], || younger.join().unwrap());
        assert_eq!(outcome, Err(ModeFault::Conflict(Conflict::OlderHolder)));
        for i in 0..2 {
            assert_eq!(value(&heap, s, i), int(0), "cell {i} unwritten");
        }
        assert_eq!(orec(&heap, s, 0), Orec::Unlocked(0));
        assert_eq!(orec(&heap, s, 1), Orec::TxLocked(3));
    }

    #[test]
    fn ordinary_and_transactional_accesses_wait_for_a_commits_hold() {
        // D.6 under the parallel executor: a reader and a writer meeting a commit's TxLocked
        // spin and then yield instead of answering CellError::Locked, and see the commit whole.
        let _clock = shared::clock_lock();
        let (mut heap, mut handles) = workers(2);
        let mut roots = RootSet::new();
        let tables = Arc::new(SharedTables::new());
        let s = storage(&mut heap, &mut roots, 2);
        // A commit of age 9 holds both cells: locked, ticked, not yet written back.
        let _holder = shared::holders::committing(9);
        set_orec(&heap, s, 0, Orec::TxLocked(9));
        set_orec(&heap, s, 1, Orec::TxLocked(9));
        let done = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let mut spawn = |f: fn(&Heap, &SharedTables, Oop) -> (Oop, Oop)| {
            let worker = handles.pop().unwrap();
            let (tables, done) = (Arc::clone(&tables), Arc::clone(&done));
            std::thread::spawn(move || {
                let seen = f(&worker, &tables, s);
                done.fetch_add(1, Ordering::SeqCst);
                seen
            })
        };
        let ordinary = spawn(|heap, _, s| {
            let x = shared::read_cell(heap, s, 0).unwrap();
            let y = shared::read_cell(heap, s, 1).unwrap();
            shared::write_cell(heap, s, 0, int(100)).unwrap();
            (x, y)
        });
        let transactional = spawn(|heap, tables, s| {
            let mut a = Record::new(20);
            let mut tx = a.tx();
            let x = tx.read(tables, heap, cell(s, 1)).unwrap();
            let y = tx.read(tables, heap, cell(s, 0)).unwrap();
            (x, y)
        });
        for _ in 0..1_000 {
            std::thread::yield_now();
            assert_eq!(
                done.load(Ordering::SeqCst),
                0,
                "an access went through a hold"
            );
        }
        // The commit writes back and releases: x = 1, y = -1.
        heap.set_slot_seqcst(s, so::value_slot(0), int(1));
        heap.set_slot_seqcst(s, so::value_slot(1), int(-1));
        set_orec(&heap, s, 0, Orec::Unlocked(3));
        set_orec(&heap, s, 1, Orec::Unlocked(3));
        let (ordinary, transactional) = heap.idle(&mut [&mut roots], || {
            (ordinary.join().unwrap(), transactional.join().unwrap())
        });
        assert_eq!(
            ordinary,
            (int(1), int(-1)),
            "the reader saw the commit whole"
        );
        assert_eq!(transactional.0, int(-1));
        assert!(
            transactional.1 == int(1) || transactional.1 == int(100),
            "{transactional:?}"
        );
        assert_eq!(
            value(&heap, s, 0),
            int(100),
            "the writer wrote after the release"
        );
        assert!(orec(&heap, s, 0).version().unwrap() > 3);
    }

    /// What the commit of the next test holds: the cells 0 to 2 of `storage`, the slots 0 and 1 of
    /// `object` and the first unit of `bytes`.
    #[derive(Clone, Copy)]
    struct Held {
        storage: Oop,
        object: Oop,
        bytes: Oop,
    }

    #[test]
    fn every_access_waits_for_a_commits_hold_however_long_it_lasts() {
        // D.6, §3.3–3.4: a commit's hold grows with its writes, so no number of waits says that it
        // will not end. Here a commit stops with all its locations held until each of eight others
        // has waited more often than the bound that 0.9.2 had, after which an ordinary access
        // failed as if the location were none and a commit ended its process. All of them go on
        // when the commit has released, and see it whole.
        const THE_FORMER_BOUND: u32 = (1 << 12) + (1 << 20);
        type Access = fn(&Heap, &SharedTables, Held) -> bool;
        let slot = |object, slot| Location::Slot { object, slot };
        let accesses: [(&str, Access); 8] = [
            ("an ordinary read of a cell", |heap, _, held| {
                shared::read_cell(heap, held.storage, 0) == Ok(int(1))
            }),
            ("an ordinary read of a slot", |heap, tables, held| {
                let at = Location::Slot {
                    object: held.object,
                    slot: 0,
                };
                shared::plain_read(tables, heap, at) == Ok(int(1))
            }),
            ("an ordinary read of a unit", |heap, tables, held| {
                let at = Location::byte_unit(held.bytes, 0);
                shared::plain_read_unit(tables, heap, at) == Ok(0x42)
            }),
            ("an ordinary write of a cell", |heap, _, held| {
                shared::write_cell(heap, held.storage, 1, int(2)).is_ok()
            }),
            ("an ordinary write of a slot", |heap, tables, held| {
                let at = Location::Slot {
                    object: held.object,
                    slot: 1,
                };
                shared::plain_write(tables, heap, at, int(2)) == Ok(())
            }),
            ("an attempt's read of a cell", |heap, tables, held| {
                let mut a = Record::new(95);
                a.tx().read(tables, heap, cell(held.storage, 0)) == Ok(int(1))
            }),
            ("an attempt's read of a slot", |heap, tables, held| {
                let at = Location::Slot {
                    object: held.object,
                    slot: 0,
                };
                let mut a = Record::new(96);
                a.tx().read(tables, heap, at) == Ok(int(1))
            }),
            (
                "the commit of an older transaction",
                |heap, tables, held| {
                    let mut a = Record::new(5);
                    let mut tx = a.tx();
                    tx.write(heap, cell(held.storage, 2), int(5)).unwrap();
                    matches!(tx.commit(tables, heap), Ok(Committed::Written { .. }))
                },
            ),
        ];
        let _clock = shared::clock_lock();
        let (mut heap, mut handles) = workers(accesses.len() as u32);
        let mut roots = RootSet::new();
        let tables = Arc::new(SharedTables::new());
        let held = Held {
            storage: storage(&mut heap, &mut roots, 3),
            object: shared_object(&mut heap, &mut roots, Format::Pointers, 2),
            bytes: shared_object(&mut heap, &mut roots, Format::Bytes, 8),
        };
        let locked = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let ended = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let mut waits = Vec::new();
        let mut waiters = Vec::new();
        for (name, access) in accesses {
            let count = Arc::new(std::sync::atomic::AtomicU32::new(0));
            waits.push(Arc::clone(&count));
            let worker = handles.pop().unwrap();
            let tables = Arc::clone(&tables);
            let (locked, ended) = (Arc::clone(&locked), Arc::clone(&ended));
            let thread = std::thread::spawn(move || {
                while !locked.load(Ordering::SeqCst) {
                    std::thread::yield_now();
                }
                shared::waiting::count_in(&count);
                let sound = access(&worker, &tables, held);
                ended.fetch_add(1, Ordering::SeqCst);
                sound
            });
            waiters.push((name, thread));
        }
        let mut a = Record::new(90);
        let mut tx = a.tx();
        for i in 0..3 {
            tx.write(&heap, cell(held.storage, i), int(1)).unwrap();
        }
        for i in 0..2 {
            tx.write(&heap, slot(held.object, i), int(1)).unwrap();
        }
        tx.write_unit(
            &tables,
            &heap,
            Location::byte_unit(held.bytes, 0),
            u64::MAX,
            0x42,
        )
        .unwrap();
        let went_through = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let early = Arc::clone(&went_through);
        let all_ended = Arc::clone(&ended);
        shared::waiting::in_next_commit(move || {
            locked.store(true, Ordering::SeqCst);
            while waits
                .iter()
                .any(|count| count.load(Ordering::SeqCst) <= THE_FORMER_BOUND)
            {
                if all_ended.load(Ordering::SeqCst) > 0 {
                    early.store(true, Ordering::SeqCst);
                    break;
                }
                std::thread::yield_now();
            }
        });
        let committed = tx.commit(&tables, &heap);
        let seen = heap.idle(&mut [&mut roots], || {
            waiters
                .into_iter()
                .map(|(name, thread)| (name, thread.join().unwrap()))
                .collect::<Vec<_>>()
        });
        assert!(
            matches!(committed, Ok(Committed::Written { .. })),
            "{committed:?}"
        );
        assert!(
            !went_through.load(Ordering::SeqCst),
            "an access ended during the hold: {seen:?}"
        );
        assert!(seen.iter().all(|(_, sound)| *sound), "{seen:?}");
        assert_eq!(value(&heap, held.storage, 1), int(2), "after the commit");
        assert_eq!(value(&heap, held.storage, 2), int(5), "after the commit");
        assert_eq!(heap.slot(held.object, 1), int(2), "after the commit");
    }

    /// Set in the child process of the next test.
    const COMMIT_PANIC_PROBE: &str = "MT_AUTHORITY_COMMIT_PANIC_PROBE";

    /// A commit that panics with its location held, on a heap of `workers` workers.
    fn panic_in_a_commit(workers: u32) {
        let mut heap = heap_with(workers);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 1);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        tx.write(&heap, cell(s, 0), int(1)).unwrap();
        shared::waiting::in_next_commit(|| {
            // The panic allocates, which the commit's zone would report instead.
            mt_core::no_alloc::disarm();
            panic!("seeded: a panic in a commit");
        });
        let _ = tx.commit(&tables, &heap);
    }

    #[test]
    fn a_panic_in_a_commit_others_may_wait_for_ends_the_process() {
        // D.6: a waiter has no bound, so a thread that will never release may not go on as one that
        // ended. The process aborts with a line on standard error; a child process shows it. With
        // one worker nobody waits, and the panic unwinds.
        if std::env::var_os(COMMIT_PANIC_PROBE).is_some() {
            panic_in_a_commit(2);
            return;
        }
        assert!(std::panic::catch_unwind(|| panic_in_a_commit(1)).is_err());
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "tm::tests::a_panic_in_a_commit_others_may_wait_for_ends_the_process",
                "--exact",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(COMMIT_PANIC_PROBE, "1")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&child.stderr);
        assert!(!child.status.success(), "{said}");
        #[cfg(unix)]
        assert!(
            std::os::unix::process::ExitStatusExt::signal(&child.status).is_some(),
            "an abort, not a failed test: {said}"
        );
        assert!(said.contains("seeded: a panic in a commit"), "{said}");
        assert!(
            said.contains("a thread panicked while it held shared locations"),
            "{said}"
        );
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "a single worker met a held orec")]
    fn a_single_worker_never_meets_a_hold() {
        // D.6: under the reference executor no orec is held across a step, so its one worker
        // meeting a hold is a runtime bug, which debug builds report instead of spinning.
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let s = storage(&mut heap, &mut roots, 1);
        set_orec(&heap, s, 0, Orec::TxLocked(9));
        let _ = shared::read_cell(&heap, s, 0);
    }

    #[test]
    fn a_grants_return_above_the_clock_dooms_a_reader_from_before_the_borrow() {
        // D.3, amending ADR-018 B.5: an exclusive grant's return releases Unlocked(max(GVC,
        // saved) + 1). A read-only attempt that read x before the borrow and reads y after its
        // return must retry; with the old Unlocked(saved + 1) — at or below an rv sampled
        // during the borrow — it would accept y's new value beside x's old one.
        let _clock = shared::clock_lock();
        for amended in [true, false] {
            let mut heap = heap_with(1);
            let mut roots = RootSet::new();
            let tables = SharedTables::new();
            let s = storage(&mut heap, &mut roots, 2);
            // Other commits have carried the clock far past the cells' versions.
            GVC.fetch_add(1_000, Ordering::SeqCst);
            let mut a = Record::new(1);
            let mut tx = a.tx();
            assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(0)));
            // The borrow: granted inside a world stop, both cells written in place, returned.
            let saved = shared::grant_exclusive(&heap, s, 3);
            shared::write_granted_cell(&heap, s, 0, int(1)).unwrap();
            shared::write_granted_cell(&heap, s, 1, int(1)).unwrap();
            if amended {
                shared::return_exclusive(&heap, s, saved);
                let clock = read_version();
                assert_eq!(
                    orec(&heap, s, 0),
                    Orec::Unlocked(clock + 1),
                    "above the clock"
                );
                assert_eq!(tx.read(&tables, &heap, cell(s, 1)), RETRY_READ);
            } else {
                // ADR-018 B.5 as M4 built it.
                for i in 0..2 {
                    set_orec(&heap, s, i, Orec::Unlocked(saved + 1));
                }
                heap.set_slot(s, so::STATE, int(0));
                assert_eq!(
                    tx.read(&tables, &heap, cell(s, 1)),
                    Ok(int(1)),
                    "without the amendment the attempt sees y = 1 beside x = 0"
                );
            }
        }
        // A return when the clock lags the replaced versions releases saved + 1.
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let s = storage(&mut heap, &mut roots, 1);
        let high = read_version() + 500;
        set_orec(&heap, s, 0, Orec::Unlocked(high));
        let saved = shared::grant_exclusive(&heap, s, 3);
        assert_eq!(saved, high);
        shared::return_exclusive(&heap, s, saved);
        assert_eq!(orec(&heap, s, 0), Orec::Unlocked(high + 1));
    }

    #[test]
    fn a_granted_cell_is_the_holders_own_inside_its_attempt() {
        // D.3 step 2 and C.2: only the exclusive holder reaches a Granted cell, which is
        // owner-only for it: read plainly, with no read-set entry.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 1);
        let saved = shared::grant_exclusive(&heap, s, 3);
        shared::write_granted_cell(&heap, s, 0, int(4)).unwrap();
        let mut a = Record::new(1);
        let mut tx = a.tx();
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(4)));
        assert!(tx.reads.is_empty(), "owner-only: no read-set entry");
        shared::return_exclusive(&heap, s, saved);
    }

    #[test]
    fn the_state_of_the_grants_is_read_with_an_access_and_moves_with_an_event() {
        // §3.4.1, §4.14.2, ADR-019's amendment "Refusals and grants in an attempt's view": an
        // attempt that wrote a cell while no grant suspended it cannot commit once a grant came or
        // went; one that only read ends at its read version, where what it recorded still holds.
        use crate::grant_versions::{GrantSubject, change};
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 2);
        let lent = GrantSubject::Storage(heap.ident_hash(s));
        let mut a = Record::new(1);
        let mut tx = a.tx();
        tx.write(&heap, cell(s, 0), int(1)).unwrap();
        tx.admitted_under(&tables, &heap, lent, Access::Write)
            .unwrap();
        tx.admitted_under(&tables, &heap, lent, Access::Write)
            .unwrap();
        assert_eq!(tx.reads.len(), 1, "once, however often it writes");
        change(tables.stripes(), lent, true);
        assert_eq!(
            tx.commit(&tables, &heap),
            Err(ModeFault::Conflict(Conflict::ValidationFailed))
        );
        assert_eq!(value(&heap, s, 0), int(0), "nothing was published");

        // A read-only grant's event leaves the read location alone: only the exclusive one's moves
        // both.
        let mut b = Record::new(2);
        let mut tx = b.tx();
        tx.admitted_under(&tables, &heap, lent, Access::Read)
            .unwrap();
        change(tables.stripes(), lent, true);
        tx.admitted_under(&tables, &heap, lent, Access::Read)
            .unwrap();
        change(tables.stripes(), lent, false);
        // The state after the event does not fit the state before it in one view.
        assert_eq!(
            tx.admitted_under(&tables, &heap, lent, Access::Read),
            Err(ModeFault::Conflict(Conflict::ReadInvalidated))
        );
        // An attempt that has read nothing yet extends its view past an event, which does not tick
        // the clock, and keeps the new state.
        tx.begin();
        change(tables.stripes(), lent, false);
        let before = *tx.rv;
        tx.admitted_under(&tables, &heap, lent, Access::Read)
            .unwrap();
        assert!(*tx.rv > before, "the view was extended");
        let rv = *tx.rv;
        change(tables.stripes(), lent, false);
        assert_eq!(
            tx.commit(&tables, &heap),
            Ok(Committed::ReadOnly { rv }),
            "placed before the last event"
        );

        // The same for a subdivision, whose locations are not the storage's.
        let tag = Tag(77);
        let mut c = Record::new(3);
        let mut tx = c.tx();
        tx.admitted_under(&tables, &heap, GrantSubject::Subdivision(tag), Access::Read)
            .unwrap();
        change(tables.stripes(), lent, false);
        change(tables.stripes(), GrantSubject::Subdivision(tag), true);
        tx.write(&heap, cell(s, 1), int(2)).unwrap();
        assert!(tx.commit(&tables, &heap).is_ok());
        assert_eq!(value(&heap, s, 1), int(2));
    }

    #[test]
    fn two_subjects_on_one_stripe_cost_a_retry_and_nothing_else() {
        // §16.7.1, ADR-019 D.1: in a table of 16 stripes two of 17 tags share the stripe of their
        // state. The other tag's event makes the attempt run again; the second run keeps its access.
        use crate::grant_versions::{GrantSubject, change, current};
        let _clock = shared::clock_lock();
        let heap = heap_with(1);
        let tables = SharedTables::new();
        assert!(tables.set_stripes(StripeTable::new(16).unwrap()).is_ok());
        let stripe = |tag: u32| {
            let subject = GrantSubject::Subdivision(Tag(tag));
            match current(tables.stripes(), &heap, subject, Access::Write) {
                Ok(ReadEntry::Stripe { stripe, .. }) => stripe,
                other => panic!("{other:?}"),
            }
        };
        let (mine, other) = (100..117)
            .flat_map(|a| (a + 1..117).map(move |b| (a, b)))
            .find(|&(a, b)| stripe(a) == stripe(b))
            .expect("17 tags on 16 stripes");
        let subject = GrantSubject::Subdivision(Tag(mine));
        let mut a = Record::new(1);
        let mut tx = a.tx();
        tx.admitted_under(&tables, &heap, subject, Access::Write)
            .unwrap();
        change(
            tables.stripes(),
            GrantSubject::Subdivision(Tag(other)),
            true,
        );
        assert_eq!(
            tx.admitted_under(&tables, &heap, subject, Access::Write),
            Err(ModeFault::Conflict(Conflict::ReadInvalidated))
        );
        tx.begin();
        tx.admitted_under(&tables, &heap, subject, Access::Write)
            .unwrap();
        tx.admitted_under(&tables, &heap, subject, Access::Write)
            .unwrap();
    }

    /// The tables with a region of process 1, that process's context, and a default allocation
    /// lease of process 7 in the region, of the tables' maps or of a worker's batch.
    fn region_with_a_default_lease(
        stripes: usize,
        batched: bool,
    ) -> (
        std::sync::Arc<SharedTables>,
        crate::AuthorityContext,
        crate::RegionId,
        crate::SubdivisionId,
    ) {
        let tables = std::sync::Arc::new(SharedTables::new());
        assert!(
            tables
                .set_stripes(StripeTable::new(stripes).unwrap())
                .is_ok()
        );
        let region = tables.create_region(crate::Domain::Process(1));
        let root = crate::SubdivisionId(tables.root_tag(region).0);
        let owner = crate::AuthorityContext::new(1, region, root);
        tables.reserve_tag_credits(1).unwrap();
        let sub = if batched {
            let batch = tables.open_batch(None, 4).unwrap();
            batch.take(mt_core::Pid(7), region, root, true).unwrap()
        } else {
            tables
                .write()
                .create_default_from_credit(mt_core::Pid(7), region, root)
        };
        assert!(tables.read().add_default_leases(region, 1, false));
        (tables, owner, region, sub)
    }

    /// A slot of a shared object that shares the stripe `stripe` of `stripes`.
    fn neighbour(
        heap: &mut Heap,
        roots: &mut RootSet,
        stripes: &StripeTable,
        stripe: usize,
    ) -> (Oop, usize) {
        let object = shared_object(heap, roots, Format::Pointers, 64);
        let hash = heap.ident_hash(object);
        let slot = (0..64).find(|&slot| stripes.index_of(hash, slot) == stripe);
        (
            object,
            slot.expect("the table has no more stripes than the object slots"),
        )
    }

    /// Whether the location of the grants over `subject` for `op` is held.
    fn is_held(
        tables: &SharedTables,
        subject: crate::grant_versions::GrantSubject,
        op: Access,
    ) -> bool {
        let at = crate::grant_versions::location(tables.stripes(), subject, op);
        matches!(at.load(), Some(Orec::TxLocked(_)))
    }

    #[test]
    fn a_default_lease_ends_in_one_step_with_its_event() {
        // §3.4.1, §4.14.2, ADR-019's amendment "Refusals and grants in an attempt's view": a child
        // ends its default allocation lease under the tables' read lock, where others take verdicts.
        // As long as a verdict finds it live, the locations are held or carry the old versions.
        use crate::grant_versions::{GrantSubject, pauses};
        use std::{cell::Cell, rc::Rc, sync::Arc};
        let _clock = shared::clock_lock();
        for batched in [false, true] {
            let (tables, owner, region, sub) = region_with_a_default_lease(1 << 10, batched);
            let fresh = GrantSubject::Subdivision(sub.tag());
            let seen = Rc::new(Cell::new(None));
            let (inside, saw) = (Arc::clone(&tables), Rc::clone(&seen));
            pauses::next_at(pauses::Place::Held, move || {
                saw.set(Some((
                    inside
                        .verdict_at(&owner, sub.tag(), Access::Read, || None)
                        .verdict,
                    is_held(&inside, fresh, Access::Read),
                    is_held(&inside, fresh, Access::Write),
                )));
            });
            let ended = tables.read().end_default_shared(mt_core::Pid(7), Some(sub));
            assert_eq!(ended, Some(true), "batched {batched}");
            assert_eq!(
                seen.take(),
                Some((Err(crate::AccessFault::Suspended), true, true)),
                "batched {batched}: live, and both locations held"
            );
            assert!(!is_held(&tables, fresh, Access::Read));

            // The same for the count that refuses a borrow of the whole region.
            let growth = GrantSubject::Growth(tables.root_tag(region));
            let (inside, saw) = (Arc::clone(&tables), Rc::new(Cell::new(None)));
            let seen = Rc::clone(&saw);
            pauses::next_at(pauses::Place::Held, move || {
                let count = inside.read().default_lease_count(region);
                saw.set(Some((count, is_held(&inside, growth, Access::Write))));
            });
            tables.read().end_default_lease_of(region, false);
            assert_eq!(seen.take(), Some((1, true)), "batched {batched}");
            assert_eq!(tables.read().default_lease_count(region), 0);
        }
    }

    #[test]
    fn an_event_gives_its_stripe_back_before_it_waits_for_a_commit() {
        // ADR-019 D.5, D.6 and the amendment "Refusals and grants in an attempt's view". A commit
        // takes its stripes in the order of its writes and holds them while it waits for the next.
        // Here it has the higher stripe of a lease's subdivision for a neighbour and comes to the
        // lower one when the event of the lease's end has met that hold. An event that kept the
        // lower stripe would wait for the commit, and the commit for the event, whose hold it takes
        // for one step.
        use crate::grant_versions::{GrantSubject, location, pauses};
        use std::sync::mpsc::channel;
        let _clock = shared::clock_lock();
        let (mut heap, _handles) = workers(1);
        let mut roots = RootSet::new();
        for batched in [false, true] {
            let (tables, owner, _, sub) = region_with_a_default_lease(16, batched);
            let at = |op| location(tables.stripes(), GrantSubject::Subdivision(sub.tag()), op);
            let (reads, writes) = (at(Access::Read), at(Access::Write));
            let (lower, upper) = match reads.stripe() < writes.stripe() {
                true => (reads, writes),
                false => (writes, reads),
            };
            let mut a = Record::new(5);
            let mut tx = a.tx();
            for (k, orec) in [upper, lower].into_iter().enumerate() {
                let stripe = orec.stripe().unwrap() as usize;
                let (object, slot) = neighbour(&mut heap, &mut roots, tables.stripes(), stripe);
                let written = Location::Slot { object, slot };
                tx.write(&heap, written, int(k as i64)).unwrap();
            }
            tx.prepare_commit(&tables);
            tx.lock(tables.stripes(), &heap, 0).unwrap();
            let (met, commit_goes_on) = channel();
            let event = {
                let tables = std::sync::Arc::clone(&tables);
                std::thread::spawn(move || {
                    pauses::next_at(pauses::Place::PutBack, move || met.send(()).unwrap());
                    tables.read().end_default_shared(mt_core::Pid(7), Some(sub))
                })
            };
            commit_goes_on.recv().unwrap();
            assert_eq!(
                tx.lock(tables.stripes(), &heap, 1),
                Ok(()),
                "batched {batched}: the commit goes on"
            );
            let held = |&&(index, _): &&(u32, u64)| Some(index) == lower.stripe();
            assert_eq!(
                tx.redo.locks.iter().find(held).map(|&(_, version)| version),
                Some(0),
                "the version is the old one: nothing has changed yet"
            );
            let lent = tables.verdict_at(&owner, sub.tag(), Access::Read, || None);
            assert_eq!(lent.verdict, Err(crate::AccessFault::Suspended));
            tx.redo.release_unchanged(&heap, tables.stripes(), 2);
            tx.discard();
            assert_eq!(event.join().unwrap(), Some(true), "batched {batched}");
            for orec in [lower, upper] {
                assert!(matches!(orec.load(), Some(Orec::Unlocked(v)) if v > 0));
            }
        }
    }

    #[test]
    fn an_event_does_not_wait_for_its_own_hold() {
        // ADR-019 D.1: in a table of 16 stripes the ends of a lease and of its region's count meet
        // on one stripe for some tag, and the count's two locations are one for every tag. Each
        // event ends, changes its state once and leaves its locations free, with a new version.
        use crate::grant_versions::{GrantSubject, change, change_with, location};
        let _clock = shared::clock_lock();
        let stripes = StripeTable::new(StripeTable::MIN_STRIPES).unwrap();
        let version = |subject, op| match location(&stripes, subject, op).load() {
            Some(Orec::Unlocked(version)) => version,
            other => panic!("{subject:?} is free, not {other:?}"),
        };
        let mut shared_ones = 0;
        for tag in (100..164).map(Tag) {
            let (lease, count) = (GrantSubject::Subdivision(tag), GrantSubject::Growth(tag));
            let stripe = |subject, op| location(&stripes, subject, op).stripe();
            assert_eq!(stripe(count, Access::Read), stripe(count, Access::Write));
            for op in [Access::Read, Access::Write] {
                shared_ones += u32::from(stripe(lease, op) == stripe(count, op));
            }
            for subject in [lease, count] {
                let before = [Access::Read, Access::Write].map(|op| version(subject, op));
                let mut effects = 0;
                change_with(&stripes, subject, || effects += 1);
                assert_eq!(effects, 1);
                let between = [Access::Read, Access::Write].map(|op| version(subject, op));
                assert!(before[0] < between[0] && before[1] < between[1]);
                change(&stripes, subject, false);
                let after = [Access::Read, Access::Write].map(|op| version(subject, op));
                assert!(between[0] < after[0] && between[1] < after[1]);
            }
        }
        assert!(shared_ones > 0, "a lease and a count share a stripe");
    }

    #[test]
    fn a_refusal_that_ends_before_its_versions_are_taken_is_not_kept() {
        // The other half: the lease ends between an attempt's verdict and the versions of what it
        // rests on. The attempt would hold the refusal for good and the repeated access succeeding
        // beside it, so the verdict is taken again: the access is admitted.
        use crate::grant_versions::pauses;
        use std::sync::Arc;
        let _clock = shared::clock_lock();
        let heap = heap_with(1);
        for batched in [false, true] {
            let (tables, owner, region, sub) = region_with_a_default_lease(1 << 10, batched);
            let (decided, ground) =
                tables.verdict_with_ground(&heap, &owner, sub.tag(), Access::Read, || None);
            assert_eq!(decided.verdict, Err(crate::AccessFault::Suspended));
            assert!(
                !ground.entries().unwrap().is_empty(),
                "a refusal that stands"
            );
            let inside = Arc::clone(&tables);
            pauses::next_at(pauses::Place::Decided, move || {
                let ended = inside.read().end_default_shared(mt_core::Pid(7), Some(sub));
                assert_eq!(ended, Some(true));
            });
            let (decided, ground) =
                tables.verdict_with_ground(&heap, &owner, sub.tag(), Access::Read, || None);
            assert!(!pauses::waits(), "the lease ended after the first verdict");
            assert!(decided.verdict.is_ok(), "batched {batched}: {decided:?}");
            assert!(ground.entries().unwrap().is_empty());

            // A plan for the whole region, refused by the count of the leases.
            let whole = tables.write().whole_region_footprint(1, region).unwrap();
            let mut plan = vec![crate::GrantRequest {
                kind: mt_ledger::LeaseKind::Exclusive,
                class: mt_ledger::GrantClass::Ordinary,
                delegation: crate::Delegation::None,
                footprint: whole,
                region: Some(region),
                coverage: crate::Coverage::Subtree(crate::SubdivisionId(tables.root_tag(region).0)),
                holder: mt_core::Pid(9),
                parent: None,
                manager: false,
            }];
            let stripes = tables.stripes();
            let on = |plan: &mut Vec<_>| {
                tables
                    .read()
                    .validate_grants_on(stripes, &heap, &owner, plan)
            };
            let (decided, ground) = on(&mut plan);
            assert_eq!(
                decided.verdict.unwrap_err().category,
                mt_core::ErrorCategory::BorrowConflict
            );
            let mut a = Record::new(1);
            let mut tx = a.tx();
            tx.refused_on(&tables, &heap, &ground).unwrap();
            let inside = Arc::clone(&tables);
            pauses::next_at(pauses::Place::Decided, move || {
                inside.read().end_default_lease_of(region, false);
            });
            let (decided, ground) = on(&mut plan);
            assert!(!pauses::waits(), "the lease ended after the first verdict");
            assert!(decided.verdict.is_ok(), "batched {batched}: {decided:?}");
            assert_eq!(
                tx.refused_on(&tables, &heap, &ground),
                Err(Conflict::ReadInvalidated),
                "no view holds the refusal of the first plan and the second one admitted"
            );
        }
    }

    /// The read set and the redo buffer as collector roots.
    struct Logs<'a>(&'a mut ReadSet, &'a mut RedoBuffer);

    impl Roots for Logs<'_> {
        fn trace(&mut self, _visit: mt_heap::Visit, visitor: &mut dyn FnMut(&mut Oop)) {
            self.0.trace(visitor);
            self.1.trace(visitor);
        }
    }

    #[test]
    fn the_logs_key_on_identity_hashes_so_a_collection_rehashes_nothing() {
        // ADR-019 M: the redo buffer's index and the read set's filter and index key on
        // (identity hash, unit); a collection moves every storage object, and every lookup still
        // finds its entry by comparing the relocated location: no duplicate before the
        // collection or after it (WS-K71: until then the direct-mapped filter alone kept a
        // duplicate for keys that shared a way), where keys on addresses would miss everything.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let storages: Vec<Oop> = (0..20).map(|_| storage(&mut heap, &mut roots, 2)).collect();
        let mut a = Record::new(1);
        let reread = |tx: &mut Tx<'_>, heap: &Heap, storages: &[Oop]| {
            let before = tx.reads.len();
            for &s in storages {
                assert_eq!(tx.read(&tables, heap, cell(s, 0)), Ok(int(0)));
            }
            tx.reads.len() - before
        };
        let duplicates = {
            let mut tx = a.tx();
            for (k, &s) in storages.iter().enumerate() {
                tx.write(&heap, cell(s, 1), int(k as i64)).unwrap();
                tx.read(&tables, &heap, cell(s, 0)).unwrap();
            }
            assert!(tx.redo.len() > LINEAR_REDO, "the index is in use");
            reread(&mut tx, &heap, &storages)
        };
        assert_eq!(duplicates, 0, "the filter and the index merge re-reads");
        let before: Vec<u64> = roots.oops.iter().map(|o| o.raw()).collect();
        heap.collect(&mut [&mut roots, &mut Logs(&mut a.reads, &mut a.redo)]);
        assert!(
            roots.oops.iter().zip(&before).all(|(o, b)| o.raw() != *b),
            "the collection moved every storage"
        );
        let mut tx = a.tx();
        assert_eq!(
            reread(&mut tx, &heap, &roots.oops),
            0,
            "the filter and the index find after the collection what they found before"
        );
        for (k, &s) in roots.oops.iter().enumerate() {
            assert_eq!(
                tx.read(&tables, &heap, cell(s, 1)),
                Ok(int(k as i64)),
                "redo {k}"
            );
            tx.write(&heap, cell(s, 1), int(100 + k as i64)).unwrap();
        }
        assert_eq!(
            tx.redo.len(),
            20,
            "rewrites found their entries: no duplicate"
        );
        assert!(matches!(
            tx.commit(&tables, &heap),
            Ok(Committed::Written { .. })
        ));
        for (k, &s) in roots.oops.iter().enumerate() {
            assert_eq!(shared::read_cell(&heap, s, 1), Ok(int(100 + k as i64)));
        }
    }

    #[test]
    fn rollback_drops_the_logs_without_allocating() {
        // B.6 step 2, B.7 (§27.6.8): the logs are emptied inside a NoAllocZone — the debug
        // allocator panics on any allocation there — keeping a capacity up to KEPT_ENTRIES and
        // freeing a larger buffer.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, KEPT_ENTRIES + 10);
        let mut a = Record::new(1);
        for (n, kept) in [(100, true), (KEPT_ENTRIES + 10, false)] {
            let mut tx = a.tx();
            for i in 0..n {
                tx.write(&heap, cell(s, i), int(1)).unwrap();
            }
            let t = s;
            for i in 0..n {
                // Distinct cells keep the set from merging the entries.
                set_orec(&heap, t, i, Orec::Unlocked(0));
                let entry = ReadEntry::Cell {
                    storage: t,
                    index: i as u32,
                    version: 0,
                };
                tx.reads
                    .record(&heap, entry, read_key(&heap, entry), usize::MAX)
                    .unwrap();
            }
            assert_eq!((tx.reads.len(), tx.redo.len()), (n, n));
            {
                let _zone = mt_core::no_alloc::NoAllocZone::enter();
                tx.discard();
            }
            assert!(tx.reads.is_empty() && tx.redo.is_empty());
            assert_eq!(
                tx.redo.entries.capacity() >= n,
                kept,
                "{n} entries kept: {kept}"
            );
            assert_eq!(tx.reads.entries.capacity() >= n, kept);
            // The next attempt works on what was kept or grows again.
            tx.write(&heap, cell(s, 0), int(2)).unwrap();
            assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(2)));
            tx.discard();
        }
    }

    #[test]
    fn revalidation_covers_every_kind_of_entry() {
        // The read set's entries of bindings and stripes revalidate against their orecs (D.1:
        // a binding's inline OREC, a stripe of the session's table), as WS-T2.1 built them ahead
        // of WS-T2.2, which records them.
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let _ = tables.set_stripes(crate::orecs::StripeTable::new(16).unwrap());
        let binding = heap
            .alloc(
                WorkerId(0),
                &mut roots,
                AllocRequest::pointers(ClassIndex::new(1).unwrap(), global_binding::SLOT_COUNT),
            )
            .unwrap();
        roots.push(binding);
        heap.set_slot(binding, global_binding::OREC, Orec::Unlocked(4).to_oop());
        tables
            .stripes()
            .orec(7)
            .store(Orec::Unlocked(6).to_word(), Ordering::SeqCst);
        let mut reads = ReadSet::new();
        let record = |reads: &mut ReadSet, entry, _| {
            reads.record(&heap, entry, read_key(&heap, entry), usize::MAX)
        };
        record(
            &mut reads,
            ReadEntry::Binding {
                binding,
                version: 4,
            },
            0,
        )
        .unwrap();
        record(
            &mut reads,
            ReadEntry::Stripe {
                stripe: 7,
                version: 6,
            },
            1,
        )
        .unwrap();
        let holds = |reads: &ReadSet| revalidate(&tables, &heap, [reads.entries()]);
        assert!(holds(&reads));
        assert_eq!(
            reads.counts(),
            ReadCounts {
                cells: 0,
                bindings: 1,
                stripes: 1
            }
        );
        heap.set_slot(binding, global_binding::OREC, Orec::Unlocked(5).to_oop());
        assert!(!holds(&reads), "a newer binding version fails it");
        heap.set_slot(binding, global_binding::OREC, Orec::Unlocked(4).to_oop());
        tables
            .stripes()
            .orec(7)
            .store(Orec::TxLocked(2).to_word(), Ordering::SeqCst);
        assert!(!holds(&reads), "a held stripe fails it");
    }

    #[test]
    fn many_writes_over_few_stripes_lock_each_once_and_validate_their_reads() {
        // D.5, D.6: a commit whose writes share stripes finds a held stripe's version in its sorted
        // scratch, for the validation of its reads and for the release, whichever entry locked it.
        // 200 slots lie under 16 stripes; the transaction has read every one of them. A write by
        // somebody else to any stripe fails the commit, which gives every stripe back as it was.
        let _clock = shared::clock_lock();
        for touched in [None, Some(0), Some(7), Some(15)] {
            let mut heap = heap_with(1);
            let mut roots = RootSet::new();
            let tables = SharedTables::new();
            let _ = tables.set_stripes(crate::orecs::StripeTable::new(16).unwrap());
            let o = shared_object(&mut heap, &mut roots, Format::Pointers, 200);
            let at = |slot| Location::Slot { object: o, slot };
            let versions = || -> Vec<Orec> {
                (0..16)
                    .map(|k| {
                        let word = tables.stripes().orec(k).load(Ordering::SeqCst);
                        Orec::from_word(word).unwrap()
                    })
                    .collect()
            };
            let mut record = Record::new(1);
            let mut tx = record.tx();
            for i in 0..200 {
                tx.read(&tables, &heap, at(i)).unwrap();
                tx.write(&heap, at(i), int(1_000 + i as i64)).unwrap();
            }
            if let Some(slot) = touched {
                shared::plain_write(&tables, &heap, at(slot), int(-1)).unwrap();
            }
            let before = versions();
            let committed = tx.commit(&tables, &heap);
            let after = versions();
            match touched {
                None => {
                    assert!(matches!(committed, Ok(Committed::Written { .. })));
                    for (old, new) in before.iter().zip(&after) {
                        assert!(new.version().unwrap() > old.version().unwrap());
                    }
                    for i in 0..200 {
                        assert_eq!(heap.slot(o, i), int(1_000 + i as i64));
                    }
                }
                Some(slot) => {
                    assert_eq!(
                        committed,
                        Err(ModeFault::Conflict(Conflict::ValidationFailed))
                    );
                    assert_eq!(after, before, "given back as they were");
                    assert_eq!(heap.slot(o, slot), int(-1));
                }
            }
        }
    }

    /// A `var` binding of layout version 7 — KEY, VALUE, OREC `Unlocked(0)` — holding `value`,
    /// in region 0 and rooted in `roots`.
    fn binding(heap: &mut Heap, roots: &mut RootSet, value: Oop) -> Oop {
        let req = AllocRequest::pointers(ClassIndex::new(1).unwrap(), global_binding::SLOT_COUNT)
            .with_tag(Tag(mt_core::layout::IMAGE_SHARED_TAG));
        let b = heap.alloc(WorkerId(0), roots, req).unwrap();
        heap.set_slot(b, global_binding::KEY, int(0));
        heap.set_slot(b, global_binding::VALUE, value);
        heap.set_slot(b, global_binding::OREC, Orec::Unlocked(0).to_oop());
        roots.push(b);
        b
    }

    /// A region-0 object of `len` pointer slots holding 0, or of `len` bytes or words, rooted.
    fn shared_object(heap: &mut Heap, roots: &mut RootSet, format: Format, len: usize) -> Oop {
        let req = AllocRequest::new(ClassIndex::new(1).unwrap(), format, len)
            .with_tag(Tag(mt_core::layout::IMAGE_SHARED_TAG));
        let o = heap.alloc(WorkerId(0), roots, req).unwrap();
        if format == Format::Pointers {
            for i in 0..len {
                heap.set_slot(o, i, int(0));
            }
        }
        roots.push(o);
        o
    }

    fn stripe_orec(tables: &SharedTables, heap: &SharedHeap, object: Oop, unit: usize) -> Orec {
        let stripes = tables.stripes();
        let index = stripes.index_of(heap.ident_hash(object), unit);
        Orec::from_word(stripes.orec(index).load(Ordering::SeqCst)).unwrap()
    }

    fn binding_orec(heap: &SharedHeap, binding: Oop) -> Orec {
        Orec::from_oop(heap.slot_seqcst(binding, global_binding::OREC)).unwrap()
    }

    #[test]
    fn bindings_and_slots_are_read_in_the_view_buffered_and_committed_under_their_orecs() {
        // ADR-019 D.1, D.3–D.5, D.7 (WS-T2.2): a `var` binding's VALUE under its own OREC and a
        // region-0 slot under its stripe are read with read-set entries — a binding's holding the
        // binding, a stripe's its index and no oop —, written into the redo buffer without touching
        // an orec, and published by the commit, which releases both at `max(wv, v + 1)`; the
        // ordinary protocol then reads them whole and writes without ticking the clock.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let b = binding(&mut heap, &mut roots, int(10));
        let o = shared_object(&mut heap, &mut roots, Format::Pointers, 4);
        let at = Location::Binding { binding: b };
        let slot = Location::Slot { object: o, slot: 2 };
        let stripe = tables.stripes().index_of(heap.ident_hash(o), 2) as u32;
        let mut a = Record::new(1);
        let mut tx = a.tx();
        assert_eq!(tx.read(&tables, &heap, at), Ok(int(10)));
        assert_eq!(tx.read(&tables, &heap, slot), Ok(int(0)));
        assert_eq!(
            tx.reads.entries(),
            [
                ReadEntry::Binding {
                    binding: b,
                    version: 0
                },
                ReadEntry::Stripe { stripe, version: 0 }
            ]
        );
        tx.write(&heap, at, int(11)).unwrap();
        tx.write(&heap, slot, int(12)).unwrap();
        assert_eq!(tx.read(&tables, &heap, at), Ok(int(11)), "own redo");
        assert_eq!(tx.read(&tables, &heap, slot), Ok(int(12)), "own redo");
        assert_eq!(tx.redo.counts(), RedoCounts { cells: 0, slots: 2 });
        assert_eq!(heap.slot(b, global_binding::VALUE), int(10), "unpublished");
        assert_eq!(heap.slot(o, 2), int(0), "unpublished");
        assert_eq!(binding_orec(&heap, b), Orec::Unlocked(0), "no orec touched");
        assert_eq!(stripe_orec(&tables, &heap, o, 2), Orec::Unlocked(0));
        let clock = read_version();
        let wv = match tx.commit(&tables, &heap) {
            Ok(Committed::Written { wv }) => wv,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            wv,
            clock + 1,
            "one tick, or the clock read after the write-back"
        );
        assert_eq!(heap.slot(b, global_binding::VALUE), int(11));
        assert_eq!(heap.slot(o, 2), int(12));
        assert_eq!(binding_orec(&heap, b), Orec::Unlocked(wv));
        assert_eq!(stripe_orec(&tables, &heap, o, 2), Orec::Unlocked(wv));
        assert!(a.reads.is_empty() && a.redo.is_empty());
        // The ordinary protocol (D.2): one linearizable event each, no tick.
        assert_eq!(shared::plain_read(&tables, &heap, at), Ok(int(11)));
        assert_eq!(shared::plain_write(&tables, &heap, slot, int(13)), Ok(()));
        assert_eq!(shared::plain_read(&tables, &heap, slot), Ok(int(13)));
        assert_eq!(stripe_orec(&tables, &heap, o, 2), Orec::Unlocked(wv + 1));
        assert_eq!(shared::plain_write(&tables, &heap, at, int(14)), Ok(()));
        assert_eq!(binding_orec(&heap, b), Orec::Unlocked(wv + 1));
        assert_eq!(
            read_version(),
            clock + ticks(),
            "ordinary writes never tick the clock"
        );
        // Bounds: a binding without its OREC slot, a slot past the object's end.
        let short = shared_object(&mut heap, &mut roots, Format::Pointers, 2);
        let mut a = Record::new(2);
        let mut tx = a.tx();
        for location in [
            Location::Binding { binding: short },
            Location::Slot { object: o, slot: 4 },
        ] {
            assert_eq!(
                tx.read(&tables, &heap, location),
                Err(ModeFault::Cell(CellError::Bounds))
            );
            assert_eq!(
                tx.write(&heap, location, int(1)),
                Err(ModeFault::Cell(CellError::Bounds))
            );
            assert_eq!(
                shared::plain_read(&tables, &heap, location),
                Err(ModeFault::Cell(CellError::Bounds))
            );
        }
    }

    #[test]
    fn locations_that_share_a_stripe_are_locked_once_and_a_colliding_write_is_a_false_conflict() {
        // D.1, D.5 (WS-T2.2): two locations of one stripe — slots 0 and 16 of one object in a
        // table of 16 stripes — are one orec: the commit locks it once, validates the read of one
        // against the version the lock remembered and releases it once above both. A write of
        // the other location between an attempt's read and its commit fails the validation: a
        // false conflict, which §16.7.1 permits, never a lost update.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        assert!(
            tables
                .set_stripes(crate::orecs::StripeTable::new(16).unwrap())
                .is_ok()
        );
        let o = shared_object(&mut heap, &mut roots, Format::Pointers, 32);
        let hash = heap.ident_hash(o);
        assert_eq!(
            tables.stripes().index_of(hash, 0),
            tables.stripes().index_of(hash, 16),
            "one stripe"
        );
        let (x, y) = (
            Location::Slot { object: o, slot: 0 },
            Location::Slot {
                object: o,
                slot: 16,
            },
        );
        let mut a = Record::new(1);
        let mut tx = a.tx();
        assert_eq!(tx.read(&tables, &heap, x), Ok(int(0)));
        tx.write(&heap, y, int(5)).unwrap();
        tx.write(&heap, x, int(6)).unwrap();
        let wv = match tx.commit(&tables, &heap) {
            Ok(Committed::Written { wv }) => wv,
            other => panic!("{other:?}"),
        };
        assert_eq!((heap.slot(o, 0), heap.slot(o, 16)), (int(6), int(5)));
        assert_eq!(stripe_orec(&tables, &heap, o, 0), Orec::Unlocked(wv));
        // The collision: the attempt reads x and writes slot 1, another stripe; an ordinary
        // write of y meanwhile changes x's stripe, so the commit's validation fails.
        let mut b = Record::new(2);
        let mut tx = b.tx();
        assert_eq!(tx.read(&tables, &heap, x), Ok(int(6)));
        let z = Location::Slot { object: o, slot: 1 };
        tx.write(&heap, z, int(7)).unwrap();
        shared::plain_write(&tables, &heap, y, int(8)).unwrap();
        assert_eq!(
            tx.commit(&tables, &heap),
            Err(ModeFault::Conflict(Conflict::ValidationFailed))
        );
        assert_eq!(heap.slot(o, 1), int(0), "the attempt published nothing");
        assert_eq!(heap.slot(o, 16), int(8), "the other write stands");
        assert!(matches!(
            stripe_orec(&tables, &heap, o, 1),
            Orec::Unlocked(_)
        ));
    }

    #[test]
    fn a_unit_write_reads_the_unit_and_the_commit_publishes_it_whole() {
        // D.1, D.4–D.5 (WS-T2.2): byte and word objects stripe by their 64-bit units. A byte
        // write inside an attempt reads its unit in the attempt's view and buffers the unit
        // whole; an ordinary write of another byte of the unit before the commit fails the
        // commit's validation, so the write-back loses no byte; the retry publishes both bytes,
        // a word object's word too, and a byte object's bytes past its end stay zero.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let bytes = shared_object(&mut heap, &mut roots, Format::Bytes, 11);
        let words = shared_object(&mut heap, &mut roots, Format::Words, 2);
        let nine = Location::byte_unit(bytes, 9);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        tx.write_unit(&tables, &heap, nine, 0xFF << 8, 0xAB << 8)
            .unwrap();
        assert_eq!(tx.reads.counts().stripes, 1, "the unit read first");
        assert_eq!(tx.redo.counts().slots, 1);
        assert_eq!(
            tx.read_unit(&tables, &heap, Location::byte_unit(bytes, 8)),
            Ok(0xAB << 8),
            "own redo, the unit of bytes 8 to 10"
        );
        assert_eq!(heap.byte(bytes, 9), 0, "unpublished");
        assert_eq!(
            shared::plain_write_unit(
                &tables,
                &heap,
                Location::byte_unit(bytes, 10),
                0xFF << 16,
                0xCD << 16
            ),
            Ok(())
        );
        assert_eq!(
            tx.commit(&tables, &heap),
            Err(ModeFault::Conflict(Conflict::ValidationFailed))
        );
        assert_eq!((heap.byte(bytes, 9), heap.byte(bytes, 10)), (0, 0xCD));
        let mut b = Record::new(2);
        let mut tx = b.tx();
        tx.write_unit(&tables, &heap, nine, 0xFF << 8, 0xAB << 8)
            .unwrap();
        tx.write_unit(
            &tables,
            &heap,
            Location::Slot {
                object: words,
                slot: 1,
            },
            u64::MAX,
            0xFEED,
        )
        .unwrap();
        assert!(matches!(
            tx.commit(&tables, &heap),
            Ok(Committed::Written { .. })
        ));
        assert_eq!((heap.byte(bytes, 9), heap.byte(bytes, 10)), (0xAB, 0xCD));
        assert_eq!(heap.word(words, 1), 0xFEED);
        assert_eq!(
            heap.unit_seqcst(bytes, 1) >> 24,
            0,
            "the bytes past the end stay zero"
        );
        assert_eq!(
            shared::plain_read_unit(&tables, &heap, Location::byte_unit(bytes, 10)),
            Ok(0xCD_AB00)
        );
        // Bounds: unit 2 of eleven bytes, a unit of a pointer object.
        let pointers = shared_object(&mut heap, &mut roots, Format::Pointers, 1);
        let mut c = Record::new(3);
        let mut tx = c.tx();
        for location in [
            Location::Slot {
                object: bytes,
                slot: 2,
            },
            Location::Slot {
                object: pointers,
                slot: 0,
            },
        ] {
            assert_eq!(
                tx.read_unit(&tables, &heap, location),
                Err(ModeFault::Cell(CellError::Bounds))
            );
            assert_eq!(
                shared::plain_write_unit(&tables, &heap, location, 1, 1),
                Err(ModeFault::Cell(CellError::Bounds))
            );
        }
    }

    #[test]
    fn a_binding_read_past_rv_extends_unless_a_stripe_it_read_changed() {
        // D.3 step 4 over the new kinds of entry: an ordinary write carries a binding past the
        // attempt's rv; the read extends when every entry still holds and retries when a stripe
        // it recorded changed.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let b = binding(&mut heap, &mut roots, int(1));
        let o = shared_object(&mut heap, &mut roots, Format::Pointers, 2);
        let (at, slot) = (
            Location::Binding { binding: b },
            Location::Slot { object: o, slot: 0 },
        );
        for stale in [false, true] {
            let mut a = Record::new(1);
            let mut tx = a.tx();
            assert!(tx.read(&tables, &heap, slot).is_ok());
            shared::plain_write(&tables, &heap, at, int(2)).unwrap();
            if stale {
                shared::plain_write(&tables, &heap, slot, int(3)).unwrap();
                assert_eq!(tx.read(&tables, &heap, at), RETRY_READ);
            } else {
                assert_eq!(tx.read(&tables, &heap, at), Ok(int(2)));
                assert_eq!(
                    *tx.rv,
                    binding_orec(&heap, b).version().unwrap(),
                    "rv := the binding's version"
                );
            }
        }
    }

    #[test]
    fn a_prepared_commit_over_bindings_stripes_and_units_allocates_nothing() {
        // D.6: the interpreter's boundary frame commits inside an allocation-free zone of its own;
        // once `prepare_commit` has reached the stripe table and reserved the scratch, a commit
        // that locks a binding, stripes and a unit allocates nothing (the debug allocator panics
        // on any allocation inside the zone).
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let b = binding(&mut heap, &mut roots, int(1));
        let o = shared_object(&mut heap, &mut roots, Format::Pointers, 20);
        let bytes = shared_object(&mut heap, &mut roots, Format::Bytes, 3);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        tx.read(&tables, &heap, Location::Binding { binding: b })
            .unwrap();
        tx.write(&heap, Location::Binding { binding: b }, int(2))
            .unwrap();
        for i in 0..20 {
            tx.write(&heap, Location::Slot { object: o, slot: i }, int(i as i64))
                .unwrap();
        }
        tx.write_unit(
            &tables,
            &heap,
            Location::byte_unit(bytes, 1),
            0xFF00,
            0x4200,
        )
        .unwrap();
        tx.prepare_commit(&tables);
        let committed = {
            let _zone = mt_core::no_alloc::NoAllocZone::enter();
            tx.commit(&tables, &heap)
        };
        assert!(matches!(committed, Ok(Committed::Written { .. })));
        assert_eq!(heap.slot(b, global_binding::VALUE), int(2));
        assert_eq!(heap.slot(o, 19), int(19));
        assert_eq!(heap.byte(bytes, 1), 0x42);
    }
    #[test]
    fn a_commit_meeting_an_older_holders_stripe_or_binding_gives_way_and_releases_what_it_locked() {
        // B.9 and D.5 over the new orecs (WS-T2.2): a younger commit that meets an older
        // commit's hold of a stripe gives way and releases the binding it had locked unchanged;
        // a stripe or a binding's orec with a `Granted` state is a corrupt word (neither has
        // one), released likewise; and once nothing spoils it the same commit succeeds.
        let _clock = shared::clock_lock();
        // One worker, whose commit waits for no hold: the older one is set by hand.
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let b = binding(&mut heap, &mut roots, int(1));
        let o = shared_object(&mut heap, &mut roots, Format::Pointers, 1);
        let stripes = tables.stripes();
        let stripe = stripes.orec(stripes.index_of(heap.ident_hash(o), 0));
        let attempt = |age: u64| {
            let mut a = Record::new(age);
            let mut tx = a.tx();
            tx.write(&heap, Location::Binding { binding: b }, int(2))
                .unwrap();
            tx.write(&heap, Location::Slot { object: o, slot: 0 }, int(3))
                .unwrap();
            tx.commit(&tables, &heap)
        };
        stripe.store(Orec::TxLocked(3).to_word(), Ordering::SeqCst);
        assert_eq!(attempt(10), Err(ModeFault::Conflict(Conflict::OlderHolder)));
        assert_eq!(
            binding_orec(&heap, b),
            Orec::Unlocked(0),
            "released unchanged"
        );
        assert_eq!(
            Orec::from_word(stripe.load(Ordering::SeqCst)),
            Some(Orec::TxLocked(3)),
            "the holder's lock stays"
        );
        stripe.store(Orec::Granted(1).to_word(), Ordering::SeqCst);
        assert_eq!(attempt(11), Err(ModeFault::Cell(CellError::Corrupt)));
        assert_eq!(binding_orec(&heap, b), Orec::Unlocked(0));
        stripe.store(Orec::Unlocked(0).to_word(), Ordering::SeqCst);
        heap.set_slot(b, global_binding::OREC, Orec::Granted(1).to_oop());
        assert_eq!(attempt(12), Err(ModeFault::Cell(CellError::Corrupt)));
        heap.set_slot(b, global_binding::OREC, Orec::Unlocked(0).to_oop());
        assert_eq!(
            (heap.slot(b, global_binding::VALUE), heap.slot(o, 0)),
            (int(1), int(0)),
            "nothing written"
        );
        assert!(matches!(attempt(13), Ok(Committed::Written { .. })));
        assert_eq!(
            (heap.slot(b, global_binding::VALUE), heap.slot(o, 0)),
            (int(2), int(3))
        );
    }

    #[test]
    fn the_witness_log_keeps_each_verdict_once_and_traces_its_oops() {
        // ADR-020 D.3 (slice M6.0): a verdict entry recorded again is dropped while the filter
        // remembers it — a negative verdict is an entry like a positive one —; datums are kept in
        // order; a trace visits the datums' locations, the datums that are oops (never a unit's
        // look-alike word) and the verdicts' subjects; a cleared log forgets.
        let mut log = WitnessLog::new();
        assert!(log.is_empty() && log.verdicts().is_empty() && log.datums().is_empty());
        // A log that never recorded is one null word in every attempt record.
        assert_eq!(std::mem::size_of::<WitnessLog>(), 8);
        let read = VerdictEntry {
            subject: VerdictSubject::Tag(Tag(40)),
            op: VerdictOp::Read,
            verdict: VerdictOutcome::Admitted,
            decider: Decider::Own,
        };
        let denied = VerdictEntry {
            subject: VerdictSubject::Slots {
                object: int(7),
                first: 2,
                len: 1,
            },
            op: VerdictOp::Write,
            verdict: VerdictOutcome::Fault(crate::AccessFault::Suspended),
            decider: Decider::External,
        };
        assert!(log.record_verdict(read));
        assert!(!log.record_verdict(read), "a duplicate is dropped");
        assert!(
            log.record_verdict(denied),
            "a negative verdict is an entry too"
        );
        assert!(!log.record_verdict(denied));
        assert_eq!(log.verdicts(), [read, denied]);
        let reference = Oop::from_raw(0x1000);
        log.record_datum(WitnessEntry {
            location: cell(int(3), 1),
            datum: reference.raw(),
            reference: true,
        });
        log.record_datum(WitnessEntry {
            location: Location::byte_unit(int(4), 9),
            datum: 0x1000,
            reference: false,
        });
        assert_eq!(log.len(), 4);
        let mut seen = Vec::new();
        log.trace(&mut |o| seen.push(*o));
        assert_eq!(seen, [int(3), reference, int(4), int(7)]);
        let copy = log.clone();
        assert_eq!(copy, log);
        log.clear();
        assert!(log.is_empty());
        assert_eq!(log, WitnessLog::new(), "an emptied log equals a new one");
        assert!(log.record_verdict(read), "a cleared filter forgets");
        assert_ne!(log, copy);
    }

    /// The `n`-th of a pseudo-random population of verdict entries shaped as members record
    /// them: tags, footprints, storages and slot ranges of word-aligned objects, the six
    /// operations, admissions and the usual refusals, and every kind of decider.
    fn sample_verdict(n: u64) -> VerdictEntry {
        let mut x = n.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ 0x9E37_79B9;
        let mut next = |bound: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x % bound
        };
        let object = Oop::from_raw(0x10_0000 + 8 * next(1 << 16));
        let subject = match next(4) {
            0 => VerdictSubject::Tag(Tag(next(4096) as u32)),
            1 => VerdictSubject::Footprint(crate::tables::FootprintId(next(4096))),
            2 => VerdictSubject::Storage(object),
            _ => VerdictSubject::Slots {
                object,
                first: next(64) as u32,
                len: 1 + next(4) as u32,
            },
        };
        let op = match next(6) {
            0 => VerdictOp::Read,
            1 => VerdictOp::Write,
            2 => VerdictOp::Establish(mt_ledger::LeaseKind::Exclusive),
            3 => VerdictOp::Lease,
            4 => VerdictOp::Structural,
            _ => VerdictOp::Boundary(crate::boundary::Recipient::Shared),
        };
        let verdict = match next(3) {
            0 => VerdictOutcome::Admitted,
            1 => VerdictOutcome::Fault(crate::AccessFault::Ownership),
            _ => VerdictOutcome::Fault(crate::AccessFault::Suspended),
        };
        let decider = match next(5) {
            0 => Decider::None,
            1 => Decider::Own,
            2 => Decider::Parent,
            3 => Decider::Position {
                scope: ScopeIdx::new(next(64) as u32, 1),
                position: next(1024) as u32,
            },
            _ => Decider::External,
        };
        VerdictEntry {
            subject,
            op,
            verdict,
            decider,
        }
    }

    #[test]
    fn the_verdict_filters_mix_spreads_as_siphash_did() {
        // ADR-021 E.4 d (slice WS-A11.2): the verdict filter's way is a cheap mix of the entry's
        // fields where it was a SipHash. A way decides only which remembered entry a record is
        // compared with, so its quality is the filter's miss rate: how often a re-record of an
        // entry still in the log is kept as a duplicate because another entry took its way.
        // Over streams of 16 to 1 024 distinct entries, each recorded and then recorded again in
        // another order, the mix keeps no more duplicates than SipHash did (a 15 % margin and a
        // floor of 4 for the noise of small streams), and spreads the entries over the 64 ways as
        // evenly (a chi-square within the same bound).
        use std::hash::{Hash, Hasher};
        let siphash = |entry: &VerdictEntry| {
            let mut hasher = std::hash::DefaultHasher::new();
            entry.hash(&mut hasher);
            (hasher.finish() % WITNESS_FILTER_WAYS as u64) as usize
        };
        let duplicates = |way: &dyn Fn(&VerdictEntry) -> usize, entries: &[VerdictEntry]| {
            let mut filter = [usize::MAX; WITNESS_FILTER_WAYS];
            let mut kept = 0usize;
            let first = 0..entries.len();
            let again = (0..entries.len()).rev();
            for (pass, index) in first.map(|i| (0, i)).chain(again.map(|i| (1, i))) {
                let w = way(&entries[index]);
                if filter[w] == index {
                    continue;
                }
                kept += pass;
                filter[w] = index;
            }
            kept
        };
        let chi_square = |way: &dyn Fn(&VerdictEntry) -> usize, entries: &[VerdictEntry]| {
            let mut counts = [0f64; WITNESS_FILTER_WAYS];
            for entry in entries {
                counts[way(entry)] += 1.0;
            }
            let expected = entries.len() as f64 / WITNESS_FILTER_WAYS as f64;
            counts
                .iter()
                .map(|c| (c - expected) * (c - expected) / expected)
                .sum::<f64>()
        };
        let mix = |entry: &VerdictEntry| WitnessLog::way(entry);
        let (mut ours, mut theirs, mut ours_chi, mut theirs_chi) = (0, 0, 0.0, 0.0);
        for (k, size) in [16usize, 64, 256, 1024].into_iter().enumerate() {
            for round in 0..8u64 {
                let mut entries: Vec<VerdictEntry> = Vec::new();
                let mut n = (k as u64) << 32 | round << 20;
                while entries.len() < size {
                    let entry = sample_verdict(n);
                    n += 1;
                    if !entries.contains(&entry) {
                        entries.push(entry);
                    }
                }
                ours += duplicates(&mix, &entries);
                theirs += duplicates(&siphash, &entries);
                ours_chi += chi_square(&mix, &entries);
                theirs_chi += chi_square(&siphash, &entries);
            }
        }
        println!(
            "duplicates kept: the mix {ours}, SipHash {theirs}; chi-square: the mix {ours_chi:.1}, SipHash {theirs_chi:.1}"
        );
        assert!(
            ours as f64 <= theirs as f64 * 1.15 + 4.0,
            "the mix kept {ours} duplicates where SipHash kept {theirs}"
        );
        assert!(
            ours_chi <= theirs_chi * 1.15 + 4.0,
            "the mix's chi-square {ours_chi:.1} against SipHash's {theirs_chi:.1}"
        );
    }

    #[test]
    fn the_closed_child_vocabulary_starts_empty_and_revalidates_read_sets() {
        // ADR-020 A.3, C.4 (slice M6.0): the frozen forms and the delta start empty and trace
        // nothing; a doom is a conflict of its own; a decided verdict keeps its verdict; a mark is
        // the redo buffer's length (B.2); and the revalidation over several read sets — a member's
        // own and its frozen parent's — holds while every entry carries its version and fails on
        // the first that does not.
        assert!(FrozenRedo::new().is_empty() && FrozenReads::new().is_empty());
        FrozenRedo::new().trace(&mut |_| panic!("nothing frozen"));
        FrozenReads::new().trace(&mut |_| panic!("nothing frozen"));
        let mut delta = Delta::new();
        assert!(delta.is_empty());
        delta.trace(&mut |_| panic!("nothing established"));
        assert_ne!(Conflict::Doomed, Conflict::ValidationFailed);
        assert!(
            Conflict::Doomed
                .describe()
                .contains("lost its justification")
        );
        let position = Decider::Position {
            scope: mt_core::ScopeIdx::new(1, 2),
            position: 3,
        };
        assert_eq!(Decided::new(Ok::<(), ()>(()), position).verdict, Ok(()));
        let mut heap = heap_with(1);
        let tables = SharedTables::new();
        let mut roots = RootSet::new();
        let s = storage(&mut heap, &mut roots, 2);
        let mut own = Record::new(1);
        let mut parent = Record::new(2);
        own.tx().read(&tables, &heap, cell(s, 0)).unwrap();
        parent.tx().read(&tables, &heap, cell(s, 1)).unwrap();
        assert!(revalidate(
            &tables,
            &heap,
            [own.reads.entries(), parent.reads.entries()]
        ));
        shared::write_cell(&heap, s, 1, int(9)).unwrap();
        assert!(!revalidate(
            &tables,
            &heap,
            [own.reads.entries(), parent.reads.entries()]
        ));
        assert!(revalidate(&tables, &heap, [own.reads.entries()]));
        assert!(revalidate(
            &tables,
            &heap,
            std::iter::empty::<&[ReadEntry]>()
        ));
        assert_eq!(own.redo.mark(), 0);
        own.tx().write(&heap, cell(s, 0), int(4)).unwrap();
        assert_eq!(own.redo.mark(), 1);
    }

    // -----------------------------------------------------------------------------------------
    // The layered redo (ADR-020 B.2; §20.14; slice WS-T4.1)
    // -----------------------------------------------------------------------------------------

    /// A heap of one worker for the layered redo's tests. They allocate every object first and
    /// read it back from their root set, so they also run under `MANYTALK_GC_STRESS=N` — a
    /// collection at every N-th allocation, read here as `manytalk` and `mt-heap`'s tests read it.
    fn layered_heap() -> Heap {
        let heap = heap_with(1);
        if let Some(every) = std::env::var("MANYTALK_GC_STRESS")
            .ok()
            .and_then(|n| n.parse::<u32>().ok())
        {
            heap.set_gc_stress_every(every);
        }
        heap
    }

    /// `count` storages of `size` cells holding 0, read back from `roots` after the last
    /// allocation, which may have moved the earlier ones.
    fn storages(heap: &mut Heap, roots: &mut RootSet, count: usize, size: usize) -> Vec<Oop> {
        let first = roots.oops.len();
        for _ in 0..count {
            storage(heap, roots, size);
        }
        roots.oops[first..].to_vec()
    }

    /// What a read in the attempt answers first for `location` (D.3 step 1): its newest entry's
    /// value, if any.
    fn newest(heap: &SharedHeap, redo: &RedoBuffer, location: Location) -> Option<Oop> {
        redo.find(heap, location).map(|k| redo.entries[k].value)
    }

    /// The entries as `(location, value, the entry each shadows)`.
    fn layout(redo: &RedoBuffer) -> Vec<(Location, Oop, Option<u32>)> {
        redo.entries()
            .iter()
            .map(|e| (e.location, e.value, e.shadows()))
            .collect()
    }

    /// ADR-020 B.2's invariants of a buffer whose open layers began at `marks`, outermost first:
    /// the attempt's own entries and each layer's hold at most one entry per location; the
    /// attempt's own entries shadow nothing; an entry that shadows nothing is its location's
    /// oldest; a link names the location's next older entry, below the shadowing entry's layer;
    /// and while the index answers (more than `LINEAR_REDO` entries) it holds exactly each
    /// location's newest entry, which `find` answers.
    fn assert_layered(heap: &SharedHeap, redo: &RedoBuffer, marks: &[u32]) {
        let entries = redo.entries();
        let n = entries.len();
        let starts: Vec<usize> = std::iter::once(0)
            .chain(marks.iter().map(|&m| m as usize))
            .collect();
        assert!(
            starts.windows(2).all(|w| w[0] <= w[1]) && starts.iter().all(|&s| s <= n),
            "the marks {marks:?} ascend within {n} entries"
        );
        for (layer, &start) in starts.iter().enumerate() {
            let end = starts.get(layer + 1).copied().unwrap_or(n);
            for k in start..end {
                let e = entries[k];
                assert!(
                    entries[start..k].iter().all(|o| o.location != e.location),
                    "entry {k}: one entry per location in its layer"
                );
                match e.shadows() {
                    None => assert!(
                        entries[..k].iter().all(|o| o.location != e.location),
                        "entry {k} shadows nothing, so it is its location's oldest"
                    ),
                    Some(j) => {
                        let j = j as usize;
                        assert!(
                            layer > 0 && j < start,
                            "entry {k} shadows {j}, below its layer"
                        );
                        assert_eq!(entries[j].location, e.location, "entry {k} shadows {j}");
                        assert!(
                            entries[j + 1..k].iter().all(|o| o.location != e.location),
                            "entry {k} shadows its location's next older entry"
                        );
                    }
                }
            }
        }
        if n > LINEAR_REDO {
            let mut held: Vec<u32> = redo.index.iter().copied().filter(|&k| k != EMPTY).collect();
            held.sort_unstable();
            let newest: Vec<u32> = (0..n)
                .filter(|&k| {
                    entries[k + 1..]
                        .iter()
                        .all(|o| o.location != entries[k].location)
                })
                .map(|k| k as u32)
                .collect();
            assert_eq!(
                held, newest,
                "the index holds each location's newest entry, once"
            );
            for &k in &newest {
                assert_eq!(
                    redo.find(heap, entries[k as usize].location),
                    Some(k as usize)
                );
            }
        }
    }

    #[test]
    fn a_layers_write_shadows_the_enclosing_entry_and_every_read_answers_the_newest() {
        // ADR-020 B.2 (WS-T4.1): a layer's write of a location an enclosing layer — or the
        // attempt below every layer — wrote appends an entry that shadows it; the layer's second
        // write of it replaces its own entry; a location new to the buffer gets an entry that
        // shadows nothing. Every read answers the newest entry, so x, written at three depths,
        // chains its entries newest to oldest. A unit written in a layer is read in the layer's
        // view, the attempt's bytes kept, and shadows too. Outside layers nothing shadows, and
        // the link costs the entry no space.
        assert_eq!(
            std::mem::size_of::<RedoEntry>(),
            64,
            "the link sits in the padding beside the hash"
        );
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        storage(&mut heap, &mut roots, 4);
        shared_object(&mut heap, &mut roots, Format::Bytes, 16);
        let (s, bytes) = (roots.oops[0], roots.oops[1]);
        let (x, y, z, w) = (cell(s, 0), cell(s, 1), cell(s, 2), cell(s, 3));
        let unit = Location::byte_unit(bytes, 8);
        let mut a = Record::new(1);
        // The attempt: x := 1, y := 2, bytes 8 and 9 := 1 and 2 (one unit).
        let mut tx = a.tx();
        tx.write(&heap, x, int(1)).unwrap();
        tx.write(&heap, y, int(2)).unwrap();
        tx.write_unit(&tables, &heap, unit, 0xFFFF, 0x0201).unwrap();
        assert!(
            a.redo.entries().iter().all(|e| e.shadows().is_none()),
            "nothing shadows outside layers"
        );
        // Layer 1: x := 10, then 11 in its own entry; z := 3, new to the buffer.
        let m1 = a.redo.mark();
        let mut tx = a.tx().in_layer(m1);
        tx.write(&heap, x, int(10)).unwrap();
        tx.write(&heap, x, int(11)).unwrap();
        tx.write(&heap, z, int(3)).unwrap();
        assert_eq!(tx.read(&tables, &heap, x), Ok(int(11)), "the layer's own");
        assert_eq!(tx.read(&tables, &heap, y), Ok(int(2)), "the attempt's");
        // Layer 2: x := 20 shadows layer 1's; y := 21 shadows the attempt's, which layer 1 never
        // wrote; byte 9 := 0xAB reads the unit in the layer's view and shadows the attempt's.
        let m2 = a.redo.mark();
        let mut tx = a.tx().in_layer(m2);
        tx.write(&heap, x, int(20)).unwrap();
        tx.write(&heap, y, int(21)).unwrap();
        tx.write_unit(&tables, &heap, unit, 0xFF << 8, 0xAB << 8)
            .unwrap();
        assert_eq!(tx.read(&tables, &heap, x), Ok(int(20)));
        assert_eq!(tx.read(&tables, &heap, y), Ok(int(21)));
        assert_eq!(tx.read(&tables, &heap, z), Ok(int(3)), "layer 1's");
        assert_eq!(
            tx.read_unit(&tables, &heap, unit),
            Ok(0xAB01),
            "byte 8 the attempt's, byte 9 the layer's"
        );
        assert_eq!(tx.read(&tables, &heap, w), Ok(int(0)), "no entry: the base");
        assert_eq!(
            layout(&a.redo),
            [
                (x, int(1), None),
                (y, int(2), None),
                (unit, UNIT_VALUE, None),
                (x, int(11), Some(0)),
                (z, int(3), None),
                (x, int(20), Some(3)),
                (y, int(21), Some(1)),
                (unit, UNIT_VALUE, Some(2)),
            ]
        );
        assert_eq!(a.redo.entries()[7].unit(), Some(0xAB01));
        assert_eq!(
            a.redo.entries()[2].unit(),
            Some(0x0201),
            "the attempt's unit, kept under the shadow"
        );
        assert_eq!(
            a.reads.counts(),
            ReadCounts {
                cells: 1,
                bindings: 0,
                stripes: 1
            },
            "w's read and the unit's first; a read the buffer answers takes no entry"
        );
        assert_layered(&heap, &a.redo, &[m1, m2]);
    }

    #[test]
    fn truncate_to_discards_a_layer_and_points_the_index_back_at_what_it_shadowed() {
        // ADR-020 B.2 (WS-T4.1): a layer's discard drops its entries in place, allocation-free
        // (the debug allocator panics inside the `NoAllocZone`), and the enclosing layer reads its
        // own values again: a location the layer shadowed answers the older entry, one it wrote
        // first has none. Nested layers discard innermost first, back to the attempt's own buffer
        // exactly. Past `LINEAR_REDO` entries the index answers, and the discarded entries' slots
        // go back to what they shadowed or are emptied (the backward shift); a discard to
        // `LINEAR_REDO` entries or fewer leaves the index to the next growth, which rebuilds it.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storages(&mut heap, &mut roots, 1, 24)[0];
        let at = |i: usize| cell(s, i);
        let mut a = Record::new(1);
        for i in 0..12 {
            a.tx().write(&heap, at(i), int(i as i64)).unwrap();
        }
        let attempt = a.redo.clone();
        // Layer 1 shadows 0 and 1 and writes 12 first.
        let m1 = a.redo.mark();
        for (i, v) in [(0, 100), (1, 101), (12, 112)] {
            a.tx().in_layer(m1).write(&heap, at(i), int(v)).unwrap();
        }
        let layer1 = a.redo.clone();
        // Layer 2 shadows layer 1's 0 and the attempt's 2 and writes 13 first.
        let m2 = a.redo.mark();
        for (i, v) in [(0, 200), (2, 202), (13, 213)] {
            a.tx().in_layer(m2).write(&heap, at(i), int(v)).unwrap();
        }
        assert_layered(&heap, &a.redo, &[m1, m2]);
        assert_eq!(newest(&heap, &a.redo, at(0)), Some(int(200)));
        {
            let _zone = mt_core::no_alloc::NoAllocZone::enter();
            a.redo.truncate_to(m2);
        }
        assert_eq!(a.redo, layer1, "layer 1's buffer again");
        assert_layered(&heap, &a.redo, &[m1]);
        assert_eq!(
            [0, 1, 2, 12, 13].map(|i| newest(&heap, &a.redo, at(i))),
            [
                Some(int(100)),
                Some(int(101)),
                Some(int(2)),
                Some(int(112)),
                None
            ]
        );
        {
            let _zone = mt_core::no_alloc::NoAllocZone::enter();
            a.redo.truncate_to(m1);
        }
        assert_eq!(a.redo, attempt, "the attempt's own buffer again");
        assert_layered(&heap, &a.redo, &[]);
        assert_eq!(
            [0, 1, 12].map(|i| newest(&heap, &a.redo, at(i))),
            [Some(int(0)), Some(int(1)), None]
        );
        // The buffer goes on: a new layer writes 12 again and reads its writes through the index.
        let m = a.redo.mark();
        let mut tx = a.tx().in_layer(m);
        tx.write(&heap, at(12), int(312)).unwrap();
        tx.write(&heap, at(3), int(303)).unwrap();
        assert_eq!(tx.read(&tables, &heap, at(12)), Ok(int(312)));
        assert_eq!(tx.read(&tables, &heap, at(3)), Ok(int(303)));
        assert_layered(&heap, &a.redo, &[m]);
        // Across LINEAR_REDO: an attempt of 3 entries and a layer of 13 more starts the index; the
        // layer's discard leaves 3, searched linearly, and growing past LINEAR_REDO rebuilds it.
        let mut b = Record::new(2);
        for i in 0..3 {
            b.tx().write(&heap, at(i), int(i as i64)).unwrap();
        }
        let small = b.redo.clone();
        let mark = b.redo.mark();
        for i in 0..13 {
            b.tx()
                .in_layer(mark)
                .write(&heap, at(i), int(1000 + i as i64))
                .unwrap();
        }
        assert_eq!(b.redo.len(), 16);
        assert_layered(&heap, &b.redo, &[mark]);
        {
            let _zone = mt_core::no_alloc::NoAllocZone::enter();
            b.redo.truncate_to(mark);
        }
        assert_eq!(b.redo, small);
        for i in 0..20 {
            b.tx().write(&heap, at(i), int(2000 + i as i64)).unwrap();
        }
        assert_eq!(b.redo.len(), 20);
        assert_layered(&heap, &b.redo, &[]);
        for i in 0..20 {
            assert_eq!(newest(&heap, &b.redo, at(i)), Some(int(2000 + i as i64)));
        }
    }

    #[test]
    fn fold_above_merges_a_layer_into_the_enclosing_one() {
        // ADR-020 B.2 (WS-T4.1): a merge folds each entry of the layer that shadows an entry of
        // the enclosing layer into it — which takes the newer value where the location was first
        // written — and keeps the others as the enclosing layer's, moved down in their order: one
        // that shadows nothing, and one that shadows an entry below the enclosing layer, whose
        // link the enclosing layer's own discard needs. That second kind is why the merge takes
        // the enclosing layer's mark: folded into the attempt's entry, as ADR-020 A.3's one mark
        // would have it, y keeps the merged layer's value after the enclosing layer's discard. A
        // fold into an empty enclosing layer — one that wrote nothing and shares the merged
        // layer's mark, or an attempt that buffered nothing — keeps every entry. After the
        // outermost merge each location has one entry, at its first write; the index follows.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let s = storages(&mut heap, &mut roots, 1, 24)[0];
        let (x, y, z) = (cell(s, 0), cell(s, 1), cell(s, 2));
        // x := 1, y := 2; layer 1: x := 10; layer 2: x := 20, y := 21, z := 3.
        let build = |heap: &SharedHeap| {
            let mut redo = RedoBuffer::new();
            redo.put_layered(heap, x, int(1), None, 0);
            redo.put_layered(heap, y, int(2), None, 0);
            let m1 = redo.mark();
            redo.put_layered(heap, x, int(10), None, m1);
            let m2 = redo.mark();
            for (l, v) in [(x, 20), (y, 21), (z, 3)] {
                redo.put_layered(heap, l, int(v), None, m2);
            }
            (redo, m1, m2)
        };
        let fold = |redo: &mut RedoBuffer, mark: u32, enclosing: u32| {
            let _zone = mt_core::no_alloc::NoAllocZone::enter();
            redo.fold_above(mark, enclosing);
        };
        // Layer 2 merges into layer 1, which is then discarded.
        let (mut redo, m1, m2) = build(&heap);
        fold(&mut redo, m2, m1);
        assert_eq!(
            layout(&redo),
            [
                (x, int(1), None),
                (y, int(2), None),
                (x, int(20), Some(0)),
                (y, int(21), Some(1)),
                (z, int(3), None),
            ],
            "x folded into layer 1's entry; y and z kept as layer 1's"
        );
        assert_layered(&heap, &redo, &[m1]);
        redo.truncate_to(m1);
        assert_eq!(
            layout(&redo),
            [(x, int(1), None), (y, int(2), None)],
            "layer 1's discard restores y, which only the merged layer 2 wrote"
        );
        // Layer 2 merges into layer 1, and layer 1 into the attempt.
        let (mut redo, m1, m2) = build(&heap);
        fold(&mut redo, m2, m1);
        fold(&mut redo, m1, 0);
        assert_eq!(
            layout(&redo),
            [(x, int(20), None), (y, int(21), None), (z, int(3), None)]
        );
        assert_layered(&heap, &redo, &[]);
        // An empty enclosing layer: layer 1 writes nothing, so layer 2 begins at its mark.
        let mut redo = RedoBuffer::new();
        redo.put_layered(&heap, x, int(1), None, 0);
        let (m1, m2) = (redo.mark(), redo.mark());
        redo.put_layered(&heap, x, int(20), None, m2);
        redo.put_layered(&heap, z, int(3), None, m2);
        fold(&mut redo, m2, m1);
        assert_eq!(
            layout(&redo),
            [(x, int(1), None), (x, int(20), Some(0)), (z, int(3), None)],
            "nothing of layer 1's to fold into: both entries stay, layer 1's now"
        );
        assert_layered(&heap, &redo, &[m1]);
        let merged = redo.clone();
        redo.truncate_to(m1);
        assert_eq!(layout(&redo), [(x, int(1), None)], "layer 1's discard");
        let mut redo = merged;
        fold(&mut redo, m1, 0);
        assert_eq!(
            layout(&redo),
            [(x, int(20), None), (z, int(3), None)],
            "layer 1's merge"
        );
        // An attempt that buffered nothing: its layer begins at 0 and keeps its entries.
        let mut redo = RedoBuffer::new();
        let m1 = redo.mark();
        redo.put_layered(&heap, y, int(21), None, m1);
        redo.put_layered(&heap, x, int(20), None, m1);
        redo.put_layered(&heap, y, int(22), None, m1);
        fold(&mut redo, m1, 0);
        assert_eq!(layout(&redo), [(y, int(22), None), (x, int(20), None)]);
        // Through the index: the folded entries' slots go to the entries they folded into, the
        // kept entries' to their new numbers.
        let at = |i: usize| cell(s, i);
        let mut redo = RedoBuffer::new();
        for i in 0..12 {
            redo.put_layered(&heap, at(i), int(i as i64), None, 0);
        }
        let m1 = redo.mark();
        for i in [0, 1, 12, 13] {
            redo.put_layered(&heap, at(i), int(100 + i as i64), None, m1);
        }
        let m2 = redo.mark();
        for i in [0, 2, 12, 14, 15] {
            redo.put_layered(&heap, at(i), int(200 + i as i64), None, m2);
        }
        assert_layered(&heap, &redo, &[m1, m2]);
        fold(&mut redo, m2, m1);
        assert_layered(&heap, &redo, &[m1]);
        fold(&mut redo, m1, 0);
        assert_layered(&heap, &redo, &[]);
        let expected: Vec<_> = [
            200, 101, 202, 3, 4, 5, 6, 7, 8, 9, 10, 11, 212, 113, 214, 215,
        ]
        .iter()
        .enumerate()
        .map(|(i, &v)| (at(i), int(v), None))
        .collect();
        assert_eq!(layout(&redo), expected, "each location at its first write");
    }

    #[test]
    fn merged_layers_leave_the_commits_lock_and_write_back_order_unchanged() {
        // ADR-020 B.2 (WS-T4.1): after the outermost merge every location has one entry, at its
        // first write, so the commit locks and writes back in the order the same writes — less a
        // discarded layer's — buffer without layers, and publishes the newest values. A collection
        // while two layers are open relocates the shadowing entries with the others and leaves
        // their links and the index valid.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        storage(&mut heap, &mut roots, 12);
        let at = |roots: &RootSet, i: usize| cell(roots.oops[0], i);
        let mut layered = Record::new(1);
        let mut flat = Record::new(2);
        // A write of `layered` inside the layer that began at `mark`, and the same of `flat`.
        let both = |heap: &SharedHeap,
                    (layered, flat): (&mut Record, &mut Record),
                    mark: u32,
                    l: Location,
                    v: i64| {
            layered.tx().in_layer(mark).write(heap, l, int(v)).unwrap();
            flat.tx().write(heap, l, int(v)).unwrap();
        };
        // The attempt: cells 0 to 5 := 100 + i.
        for i in 0..6 {
            let l = at(&roots, i);
            both(&heap, (&mut layered, &mut flat), 0, l, 100 + i as i64);
        }
        // Layer 1: 2 := 200, 6 := 206, 7 := 207.
        let m1 = layered.redo.mark();
        for (i, v) in [(2, 200), (6, 206), (7, 207)] {
            both(&heap, (&mut layered, &mut flat), m1, at(&roots, i), v);
        }
        // Layer 2, merged: 0 := 300, 6 := 306, 8 := 308.
        let m2 = layered.redo.mark();
        for (i, v) in [(0, 300), (6, 306), (8, 308)] {
            both(&heap, (&mut layered, &mut flat), m2, at(&roots, i), v);
        }
        heap.collect(&mut [
            &mut roots,
            &mut Logs(&mut layered.reads, &mut layered.redo),
            &mut Logs(&mut flat.reads, &mut flat.redo),
        ]);
        assert_layered(&heap, &layered.redo, &[m1, m2]);
        layered.redo.fold_above(m2, m1);
        // Layer 2', discarded: 1 := 401, 9 := 409, which the flat run never writes.
        let m2 = layered.redo.mark();
        for (i, v) in [(1, 401), (9, 409)] {
            layered
                .tx()
                .in_layer(m2)
                .write(&heap, at(&roots, i), int(v))
                .unwrap();
        }
        layered.redo.truncate_to(m2);
        // Layer 1 again: 10 := 210; merged into the attempt, which writes 11 := 111, 3 := 113.
        both(&heap, (&mut layered, &mut flat), m1, at(&roots, 10), 210);
        layered.redo.fold_above(m1, 0);
        for (i, v) in [(11, 111), (3, 113)] {
            both(&heap, (&mut layered, &mut flat), 0, at(&roots, i), v);
        }
        assert_eq!(
            layered.redo, flat.redo,
            "the flat run's buffer, in its order"
        );
        assert_eq!(
            layered
                .redo
                .entries()
                .iter()
                .map(|e| e.location.unit())
                .collect::<Vec<_>>(),
            [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11],
            "each location at its first write"
        );
        assert_layered(&heap, &layered.redo, &[]);
        assert!(matches!(
            layered.tx().commit(&tables, &heap),
            Ok(Committed::Written { .. })
        ));
        let s = roots.oops[0];
        for (i, v) in [300, 101, 200, 113, 104, 105, 306, 207, 308, 0, 210, 111]
            .into_iter()
            .enumerate()
        {
            assert_eq!(value(&heap, s, i), int(v), "cell {i}");
        }
        assert_eq!(
            orec(&heap, s, 9),
            Orec::Unlocked(0),
            "the discarded layer's location untouched"
        );
    }

    #[test]
    fn a_reservation_grows_the_entries_and_the_index_before_the_write_it_covers() {
        // ADR-028 B.4, F.1 (slice WS-L2.4): broader Level 0's chain reserves before it buffers.
        // Past `LINEAR_REDO` entries the index the next write needs is grown by the reservation,
        // rebuilt over the entries, so that the write within it neither reallocates the entries
        // nor rebuilds the index into a new allocation; every read still answers the newest
        // value, and a reservation the capacity covers changes nothing.
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let s = storages(&mut heap, &mut roots, 1, 128)[0];
        let mut redo = RedoBuffer::new();
        for i in 0..100 {
            redo.try_reserve(1).expect("room for one more entry");
            let (entries, index) = (redo.entries.as_ptr(), redo.index.as_ptr());
            let (capacity, slots) = (redo.entries.capacity(), redo.index.len());
            redo.put_layered(&heap, cell(s, i), int(i as i64), None, 0);
            assert_eq!(redo.entries.capacity(), capacity, "entry {i}: no growth");
            assert_eq!(redo.entries.as_ptr(), entries, "entry {i}: not moved");
            if i >= LINEAR_REDO {
                assert_eq!(redo.index.len(), slots, "entry {i}: the index reserved");
                assert_eq!(redo.index.as_ptr(), index, "entry {i}: not reallocated");
            }
            for j in 0..=i {
                assert_eq!(newest(&heap, &redo, cell(s, j)), Some(int(j as i64)));
            }
        }
        let (capacity, slots) = (redo.entries.capacity(), redo.index.len());
        redo.try_reserve(0).unwrap();
        assert_eq!(
            (redo.entries.capacity(), redo.index.len()),
            (capacity, slots)
        );
        assert!(
            redo.try_reserve(usize::MAX).is_err(),
            "no room past the address space"
        );
        assert_eq!(redo.len(), 100, "a refused reservation changes no entry");
        assert_eq!(newest(&heap, &redo, cell(s, 99)), Some(int(99)));
    }

    #[test]
    fn emptying_an_index_slot_keeps_its_cluster_reachable() {
        // `RedoBuffer::unindex`'s backward shift (WS-T4.1): a layer's discard empties index slots
        // newest first, the reverse of their insertion, so an emptied slot always ends its probe
        // chains and the shift moves nothing; it keeps the index whole for a slot emptied
        // anywhere, which this test does by hand: of two locations with one home slot, emptying
        // the first's slot leaves the second, inserted past it, reachable.
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let s = storages(&mut heap, &mut roots, 1, 64)[0];
        let mut redo = RedoBuffer::new();
        for i in 0..9 {
            redo.put_layered(&heap, cell(s, i), int(i as i64), None, 0);
        }
        let mask = redo.index.len() - 1;
        let home = |i: usize| redo_home(heap.ident_hash(s), i, mask + 1);
        // 55 cells over 32 slots: two share a home.
        let (a, b) = (9..64)
            .flat_map(|a| (a + 1..64).map(move |b| (a, b)))
            .find(|&(a, b)| home(a) == home(b))
            .unwrap();
        redo.put_layered(&heap, cell(s, a), int(100), None, 0);
        redo.put_layered(&heap, cell(s, b), int(200), None, 0);
        assert_eq!(redo.index.len(), mask + 1, "no rebuild in between");
        let first = redo.find(&heap, cell(s, a)).unwrap();
        let slot = redo.slot_of(first).unwrap();
        redo.unindex(slot);
        assert_eq!(redo.find(&heap, cell(s, a)), None, "unindexed");
        assert_eq!(
            newest(&heap, &redo, cell(s, b)),
            Some(int(200)),
            "reachable past the emptied slot"
        );
        for i in 0..9 {
            assert_eq!(newest(&heap, &redo, cell(s, i)), Some(int(i as i64)));
        }
    }

    /// Of eight storages of `cells` cells the two whose runs of `mix` lie closest in an index of
    /// `slots` slots, the one that begins first first: at most an eighth of the index apart.
    fn closest(heap: &mut Heap, roots: &mut RootSet, cells: usize, slots: usize) -> [Oop; 2] {
        let all = storages(heap, roots, 8, cells);
        let run = |s: Oop| mix(heap.ident_hash(s), 0) & (slots - 1);
        let gap = |a: Oop, b: Oop| run(b).wrapping_sub(run(a)) & (slots - 1);
        let (a, b) = all
            .iter()
            .flat_map(|&a| all.iter().map(move |&b| (a, b)))
            .filter(|(a, b)| a != b)
            .min_by_key(|&(a, b)| gap(a, b))
            .unwrap();
        assert!(gap(a, b) <= slots / 8, "of eight on a circle");
        [a, b]
    }

    #[test]
    fn the_entries_of_two_large_objects_do_not_meet_in_the_index() {
        // ADR-019, the amendment on the redo log's index. With homes at `mix(hash, unit)` the
        // entries of one object are one run, and those of these two storages overlap by half at
        // least: each search for an entry of the one walked over 2 048 entries of the other or
        // more. Counted here as every entry's distance from its home, which its search walks, in a
        // redo log and in a family's retained reads.
        const CELLS: usize = NEAR_SLOTS / 2;
        const SLOTS: usize = 2 * NEAR_SLOTS;
        // Eight steps an entry; with `mix` they would be more than a thousand.
        const FEW: usize = 8 * 2 * CELLS;
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let pair = closest(&mut heap, &mut roots, CELLS, SLOTS);
        let walked = |slot: usize, home: usize| slot.wrapping_sub(home) & (SLOTS - 1);
        for in_turn in [false, true] {
            let cells = (0..2 * CELLS).map(|k| match in_turn {
                true => (pair[k % 2], k / 2),
                false => (pair[k / CELLS], k % CELLS),
            });
            let mut redo = RedoBuffer::new();
            let mut retained = RetainedReads::new();
            for (s, i) in cells {
                redo.put_layered(&heap, cell(s, i), int(i as i64), None, 0);
                let read = ReadEntry::Cell {
                    storage: s,
                    index: i as u32,
                    version: 7,
                };
                retained.join(&heap, &[read]).unwrap();
            }
            assert_eq!((redo.index.len(), retained.index.len()), (SLOTS, SLOTS));
            let steps: usize = (0..redo.len())
                .map(|k| {
                    let entry = redo.entries[k];
                    let home = redo_home(entry.hash, entry.location.unit(), SLOTS);
                    walked(redo.slot_of(k).unwrap(), home)
                })
                .sum();
            assert!(steps <= FEW, "in turn {in_turn}: {steps} steps");
            let steps: usize = retained
                .entries()
                .iter()
                .map(|&entry| {
                    let (slot, held) = retained.slot(&heap, entry);
                    assert!(held);
                    walked(slot, retained_home(&heap, entry, SLOTS))
                })
                .sum();
            assert!(steps <= FEW, "retained, in turn {in_turn}: {steps} steps");
        }
    }

    #[test]
    fn an_index_changes_its_homes_with_its_length_and_loses_no_entry() {
        // ADR-019, the amendment on the redo log's index: up to `NEAR_SLOTS` the home is `mix`, as
        // it always was; above, the spread one. Each way to an index of another length crosses the
        // bound here: growth in a layer that shadows, that layer's discard and its merge, which
        // keep the longer index, a frozen buffer and its thaw, the next attempt and a reservation.
        // Every state is compared with a plain map of the values.
        use std::collections::HashMap;
        const NEAR: usize = NEAR_SLOTS / 2;
        const CELLS: usize = NEAR + 200;
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let s = storage(&mut heap, &mut roots, CELLS);
        let hash = heap.ident_hash(s);
        for slots in [INDEX_MIN, 256, NEAR_SLOTS] {
            assert!((0..CELLS).all(|i| redo_home(hash, i, slots) == mix(hash, i) & (slots - 1)));
        }
        let far = |i| redo_home(hash, i, 2 * NEAR_SLOTS);
        assert!((1..CELLS).any(|i| far(i) != (far(0) + i) & (2 * NEAR_SLOTS - 1)));

        type Map = HashMap<usize, i64>;
        let agrees = |redo: &RedoBuffer, map: &Map, slots: usize, when: &str| {
            assert_eq!(redo.index.len(), slots, "{when}");
            for i in 0..CELLS {
                let expected = map.get(&i).map(|&value| int(value));
                assert_eq!(
                    newest(&heap, redo, cell(s, i)),
                    expected,
                    "{when}: cell {i}"
                );
            }
            let held = redo.index.iter().filter(|&&k| k != EMPTY).count();
            assert_eq!(held, map.len(), "{when}: one slot for each location");
        };
        let put =
            |redo: &mut RedoBuffer, map: &mut Map, cells: std::ops::Range<usize>, plus, mark| {
                for i in cells {
                    redo.put_layered(&heap, cell(s, i), int(i as i64 + plus), None, mark);
                    map.insert(i, i as i64 + plus);
                }
            };

        let (mut redo, mut below) = (RedoBuffer::new(), Map::new());
        put(&mut redo, &mut below, 0..NEAR - 100, 0, 0);
        let (mark, mut layer) = (redo.mark(), below.clone());
        put(&mut redo, &mut layer, 0..50, 10_000, mark);
        put(&mut redo, &mut layer, NEAR - 100..NEAR - 50, 10_000, mark);
        assert_eq!(redo.len(), NEAR);
        agrees(&redo, &layer, NEAR_SLOTS, "a layer at the bound");
        put(&mut redo, &mut layer, NEAR - 60..CELLS, 20_000, mark);
        put(&mut redo, &mut layer, 40..60, 30_000, mark);
        agrees(&redo, &layer, 2 * NEAR_SLOTS, "grown in the layer");
        let mut merged = redo.clone();
        redo.truncate_to(mark);
        agrees(&redo, &below, 2 * NEAR_SLOTS, "after the layer's discard");
        merged.fold_above(mark, 0);
        assert_eq!(merged.len(), layer.len());
        agrees(&merged, &layer, 2 * NEAR_SLOTS, "after the layer's merge");
        put(&mut redo, &mut below, 0..CELLS, 40_000, 0);
        agrees(
            &redo,
            &below,
            2 * NEAR_SLOTS,
            "written again after the discard",
        );

        // Frozen and thawed: the few entries into the longer index, the many into the shorter one.
        let found = |frozen: &FrozenRedo, map: &Map| {
            for i in 0..CELLS {
                let value = frozen.find(&heap, cell(s, i)).map(|k| frozen.value(k));
                assert_eq!(
                    value,
                    map.get(&i).map(|&value| int(value)),
                    "frozen: cell {i}"
                );
            }
        };
        let (mut few, mut hundred) = (RedoBuffer::new(), Map::new());
        put(&mut few, &mut hundred, 0..100, 50_000, 0);
        let short = few.index.len();
        let many = FrozenRedo::freeze(&mut merged).unwrap();
        let small = FrozenRedo::freeze(&mut few).unwrap();
        found(&many, &layer);
        found(&small, &hundred);
        small.thaw(&mut merged);
        agrees(
            &merged,
            &hundred,
            2 * NEAR_SLOTS,
            "a few thawed into the longer index",
        );
        assert!(short < NEAR_SLOTS && few.index.len() == short);
        many.thaw(&mut few);
        agrees(
            &few,
            &layer,
            2 * NEAR_SLOTS,
            "many thawed into the shorter index",
        );

        // The next attempt starts below the bound, whatever this one needed.
        redo.clear();
        let mut next = Map::new();
        put(&mut redo, &mut next, 0..100, 60_000, 0);
        agrees(&redo, &next, short, "the next attempt");
        redo.try_reserve(NEAR).unwrap();
        agrees(&redo, &next, 2 * NEAR_SLOTS, "after a reservation");
    }

    /// The reference the layered redo is held to (ADR-020 B.2): the attempt's writes and each
    /// open layer's as maps in first-write order, innermost last. A write replaces the innermost
    /// map's value or appends; a read answers the innermost map that has the location; a merge
    /// writes the innermost map into the enclosing one in its order; a discard pops it.
    struct Stack(Vec<Vec<(usize, i64)>>);

    impl Stack {
        fn write(&mut self, key: usize, value: i64) {
            let map = self.0.last_mut().unwrap();
            match map.iter_mut().find(|(k, _)| *k == key) {
                Some(entry) => entry.1 = value,
                None => map.push((key, value)),
            }
        }

        fn read(&self, key: usize) -> Option<i64> {
            self.0
                .iter()
                .rev()
                .find_map(|map| map.iter().find(|(k, _)| *k == key).map(|&(_, v)| v))
        }

        fn merge(&mut self) {
            let top = self.0.pop().unwrap();
            for (key, value) in top {
                self.write(key, value);
            }
        }
    }

    /// A seeded xorshift64* generator.
    struct Rng(u64);

    impl Rng {
        fn below(&mut self, n: u64) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) % n
        }
    }

    #[test]
    fn the_layered_redo_agrees_with_a_stack_of_maps_over_random_layers() {
        // ADR-020 B.2 (WS-T4.1) against its reference, `Stack`: 400 seeded runs of 60 operations
        // — writes in the innermost layer, layers opened up to four deep, merged and discarded —
        // over 5 locations (the buffer searched linearly) and over 40 (the index past
        // LINEAR_REDO, its slots re-pointed and emptied), with a collection at a random step of
        // each run. After every operation each location's newest entry answers the stack's value
        // and the buffer keeps B.2's invariants; at the end every layer is merged and the buffer
        // is the stack's last map, in its order, shadowing nothing: the commit's order.
        const STEPS: u64 = 60;
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let _ = storages(&mut heap, &mut roots, 4, 10);
        let at = |roots: &RootSet, key: usize| cell(roots.oops[key / 10], key % 10);
        for (keys, seeds) in [(5, 1..=200u64), (40, 201..=400)] {
            for seed in seeds {
                let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
                let mut redo = RedoBuffer::new();
                let mut marks: Vec<u32> = Vec::new();
                let mut stack = Stack(vec![Vec::new()]);
                let collect_at = rng.below(STEPS);
                for step in 0..STEPS {
                    if step == collect_at {
                        let mut reads = ReadSet::new();
                        heap.collect(&mut [&mut roots, &mut Logs(&mut reads, &mut redo)]);
                    }
                    match rng.below(10) {
                        0..=4 => {
                            let key = rng.below(keys) as usize;
                            let value = (seed * 1000 + step) as i64;
                            let mark = marks.last().copied().unwrap_or(0);
                            redo.put_layered(&heap, at(&roots, key), int(value), None, mark);
                            stack.write(key, value);
                        }
                        5 | 6 => {
                            if marks.len() < 4 {
                                marks.push(redo.mark());
                                stack.0.push(Vec::new());
                            }
                        }
                        7 | 8 => {
                            if let Some(mark) = marks.pop() {
                                let enclosing = marks.last().copied().unwrap_or(0);
                                let _zone = mt_core::no_alloc::NoAllocZone::enter();
                                redo.fold_above(mark, enclosing);
                                drop(_zone);
                                stack.merge();
                            }
                        }
                        _ => {
                            if let Some(mark) = marks.pop() {
                                let _zone = mt_core::no_alloc::NoAllocZone::enter();
                                redo.truncate_to(mark);
                                drop(_zone);
                                stack.0.pop();
                            }
                        }
                    }
                    for key in 0..keys as usize {
                        assert_eq!(
                            newest(&heap, &redo, at(&roots, key)),
                            stack.read(key).map(int),
                            "seed {seed}, step {step}, location {key}"
                        );
                    }
                    assert_layered(&heap, &redo, &marks);
                }
                while let Some(mark) = marks.pop() {
                    redo.fold_above(mark, marks.last().copied().unwrap_or(0));
                    stack.merge();
                }
                let expected: Vec<_> = stack.0[0]
                    .iter()
                    .map(|&(key, value)| (at(&roots, key), int(value), None))
                    .collect();
                assert_eq!(layout(&redo), expected, "seed {seed}: the commit's order");
                assert_layered(&heap, &redo, &[]);
            }
        }
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "holds a layer's shadowing entry")]
    fn a_commit_before_every_layer_has_ended_is_a_runtime_bug() {
        // ADR-020 B.2: every layer is merged or discarded before the outer commit (WS-T3.1's
        // boundaries), so the commit meets one entry per location; a buffer that still shadows
        // would lock a cell's orec twice, which debug builds report before the first lock.
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 1);
        let mut a = Record::new(1);
        a.tx().write(&heap, cell(s, 0), int(1)).unwrap();
        let mark = a.redo.mark();
        a.tx()
            .in_layer(mark)
            .write(&heap, cell(s, 0), int(2))
            .unwrap();
        let _ = a.tx().commit(&tables, &heap);
    }

    // -----------------------------------------------------------------------------------------
    // The family's views and validation (ADR-020 C, D.1–D.4, F.6; slice WS-T4.1, part 2)
    // -----------------------------------------------------------------------------------------

    /// A family at the tm level, as `mt_process::family::TxFamily` is one (ADR-020 C.2): its read
    /// version, the parent's frozen view, the delta, and the family its parent belongs to (H.6).
    #[derive(Debug, Default)]
    struct TestFamily {
        rv: AtomicU64,
        redo: FrozenRedo,
        reads: FrozenReads,
        delta: Mutex<Delta>,
        outer: Option<Box<TestFamily>>,
    }

    impl FamilyTm for TestFamily {
        fn rv(&self) -> &AtomicU64 {
            &self.rv
        }

        fn frozen_redo(&self) -> &FrozenRedo {
            &self.redo
        }

        fn frozen_reads(&self) -> &FrozenReads {
            &self.reads
        }

        fn delta(&self) -> &Mutex<Delta> {
            &self.delta
        }

        fn outer(&self) -> Option<&dyn FamilyTm> {
            self.outer.as_deref().map(|f| f as &dyn FamilyTm)
        }
    }

    impl TestFamily {
        /// The family `parent` admits (H.2): its redo buffer and read set frozen into it, its
        /// read version the family's.
        fn admitted(parent: &mut Record) -> TestFamily {
            TestFamily {
                rv: AtomicU64::new(parent.rv),
                redo: FrozenRedo::freeze(&mut parent.redo).unwrap(),
                reads: FrozenReads::freeze(&mut parent.reads).unwrap(),
                ..TestFamily::default()
            }
        }

        /// Establishes `member`'s success (D.4): its redo into D, its reads into R_est.
        fn establish(&self, heap: &SharedHeap, member: &Record) {
            self.delta
                .lock()
                .unwrap()
                .establish(heap, Some(&member.redo), &member.reads)
                .unwrap();
        }

        /// The family's read version now.
        fn rv_now(&self) -> u64 {
            self.rv.load(Ordering::SeqCst)
        }
    }

    impl Record {
        /// A member of `family` (B.3): the transaction's age, its `rv` the family's.
        fn member(age: u64, family: &TestFamily) -> Record {
            Record {
                age: AttemptId(age),
                rv: family.rv_now(),
                reads: ReadSet::new(),
                redo: RedoBuffer::new(),
                witness: WitnessLog::new(),
            }
        }

        /// The member's TM state reading through `family`'s view, as the head or a candidate,
        /// with its witness log.
        fn view<'a>(&'a mut self, family: &'a TestFamily, head: bool) -> Tx<'a> {
            Tx::new(self.age, &mut self.rv, &mut self.reads, &mut self.redo)
                .with_view(ViewRef { family, head }, &mut self.witness)
        }
    }

    /// A closure over the collector's visitor as roots.
    struct FnRoots<F: FnMut(&mut dyn FnMut(&mut Oop))>(F);

    impl<F: FnMut(&mut dyn FnMut(&mut Oop))> Roots for FnRoots<F> {
        fn trace(&mut self, _visit: mt_heap::Visit, visitor: &mut dyn FnMut(&mut Oop)) {
            (self.0)(visitor)
        }
    }

    /// Frozen forms as collector roots (ADR-020 M): their atomic words relocated in place.
    struct Frozen<'a>(&'a FrozenRedo, &'a FrozenReads);

    impl Roots for Frozen<'_> {
        fn trace(&mut self, _visit: mt_heap::Visit, visitor: &mut dyn FnMut(&mut Oop)) {
            self.0.trace(visitor);
            self.1.trace(visitor);
        }
    }

    const DOOMED: Result<Oop, ModeFault> = Err(ModeFault::Conflict(Conflict::Doomed));

    #[test]
    fn frozen_forms_answer_the_newest_entry_follow_a_collection_and_thaw_back() {
        // ADR-020 C.1, C.6, M (WS-T4.1): the parent's redo buffer — an open layer's shadow among
        // its entries, past LINEAR_REDO so the frozen index answers — and its read set, frozen
        // at the admission, answer each location's newest entry; a collection moves their
        // objects and relocates the atomic words in place; the thaw gives back the buffer and the
        // set as they were, whose open layer can still be discarded. The freeze leaves the
        // parent's logs empty with their capacity kept.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storages(&mut heap, &mut roots, 1, 16)[0];
        let mut parent = Record::new(1);
        for i in 0..10 {
            parent.tx().write(&heap, cell(s, i), int(i as i64)).unwrap();
        }
        let mark = parent.redo.mark();
        parent
            .tx()
            .in_layer(mark)
            .write(&heap, cell(s, 3), int(103))
            .unwrap();
        for i in 10..13 {
            assert_eq!(parent.tx().read(&tables, &heap, cell(s, i)), Ok(int(0)));
        }
        let capacity = (
            parent.redo.entries.capacity(),
            parent.reads.entries.capacity(),
        );
        let redo = FrozenRedo::freeze(&mut parent.redo).unwrap();
        let reads = FrozenReads::freeze(&mut parent.reads).unwrap();
        assert!(parent.redo.is_empty() && parent.reads.is_empty(), "moved");
        assert_eq!(
            (
                parent.redo.entries.capacity(),
                parent.reads.entries.capacity()
            ),
            capacity
        );
        assert_eq!((redo.len(), reads.len()), (11, 3));
        let found = |heap: &SharedHeap, l| redo.find(heap, l).map(|k| redo.value(k));
        for _ in 0..2 {
            let s = roots.oops[0];
            assert_eq!(found(&heap, cell(s, 3)), Some(int(103)), "the shadow");
            assert_eq!(found(&heap, cell(s, 9)), Some(int(9)));
            assert_eq!(found(&heap, cell(s, 12)), None, "read, not written");
            assert!(reads.holds(&tables, &heap));
            heap.collect(&mut [&mut roots, &mut Frozen(&redo, &reads)]);
            assert_ne!(roots.oops[0], s, "the collection moved the storage");
        }
        let s = roots.oops[0];
        redo.thaw(&mut parent.redo);
        reads.thaw(&mut parent.reads, usize::MAX).unwrap();
        let mut expected: Vec<_> = (0..10).map(|i| (cell(s, i), int(i as i64), None)).collect();
        expected.push((cell(s, 3), int(103), Some(3)));
        assert_eq!(layout(&parent.redo), expected, "the buffer as it was");
        assert_layered(&heap, &parent.redo, &[mark]);
        let read = |index| ReadEntry::Cell {
            storage: s,
            index,
            version: 0,
        };
        assert_eq!(parent.reads.entries(), [read(10), read(11), read(12)]);
        parent.redo.truncate_to(mark);
        assert_eq!(newest(&heap, &parent.redo, cell(s, 3)), Some(int(3)));
        let mut empty = Record::new(2);
        assert!(FrozenRedo::freeze(&mut empty.redo).unwrap().is_empty());
        assert!(FrozenReads::freeze(&mut empty.reads).unwrap().is_empty());
    }

    #[test]
    fn a_member_reads_its_redo_then_d_as_the_head_then_p_then_the_chain_then_the_base() {
        // ADR-020 C.3, H.6 (WS-T4.1): a member's read answers from its own redo, unrecorded; for
        // the head from D; from P; when the parent is itself a member, from that member's family's
        // D and P — its parent ran as the head —; and last from the base at the member's rv,
        // recorded. A candidate skips its own family's D. A unit reads through the view as a
        // pointer does, and a unit's entry is no pointer.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        storage(&mut heap, &mut roots, 8);
        shared_object(&mut heap, &mut roots, Format::Bytes, 16);
        let (s, bytes) = (roots.oops[0], roots.oops[1]);
        let unit = Location::byte_unit(bytes, 0);
        // The outer family O: its parent wrote cell 4 := 31 (P); an established member wrote
        // cell 4 := 32 and cell 5 := 30 (D).
        let mut grandparent = Record::new(1);
        grandparent.tx().write(&heap, cell(s, 4), int(31)).unwrap();
        let outer = TestFamily::admitted(&mut grandparent);
        let mut established = Record::member(1, &outer);
        established.tx().write(&heap, cell(s, 5), int(30)).unwrap();
        established.tx().write(&heap, cell(s, 4), int(32)).unwrap();
        outer.establish(&heap, &established);
        // The family F, admitted by a member of O: P holds cells 0 := 10, 1 := 11 and the unit's
        // byte 0 := 0x2A; R_P cell 2 and the unit.
        let mut parent = Record::member(1, &outer);
        let mut tx = parent.view(&outer, true);
        tx.write(&heap, cell(s, 0), int(10)).unwrap();
        tx.write(&heap, cell(s, 1), int(11)).unwrap();
        tx.write_unit(&tables, &heap, unit, 0xFF, 0x2A).unwrap();
        assert_eq!(tx.read(&tables, &heap, cell(s, 2)), Ok(int(0)));
        let mut family = TestFamily::admitted(&mut parent);
        family.outer = Some(Box::new(outer));
        assert_eq!(family.reads.len(), 2, "R_P: cell 2 and the unit");
        // An established member of F: cells 0 := 20 and 3 := 21 (D).
        let mut first = Record::member(1, &family);
        first.tx().write(&heap, cell(s, 0), int(20)).unwrap();
        first.tx().write(&heap, cell(s, 3), int(21)).unwrap();
        family.establish(&heap, &first);
        // The head writes cell 1 := 40 and reads through its view.
        let mut head = Record::member(1, &family);
        let mut tx = head.view(&family, true);
        tx.write(&heap, cell(s, 1), int(40)).unwrap();
        assert_eq!(tx.read(&tables, &heap, cell(s, 1)), Ok(int(40)), "own redo");
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(20)), "D, not P");
        assert_eq!(tx.read(&tables, &heap, cell(s, 3)), Ok(int(21)), "D");
        assert_eq!(tx.read_unit(&tables, &heap, unit), Ok(0x2A), "P's unit");
        assert_eq!(
            tx.read(&tables, &heap, unit),
            Err(ModeFault::Cell(CellError::Bounds)),
            "a unit's entry is no pointer"
        );
        assert_eq!(tx.read(&tables, &heap, cell(s, 4)), Ok(int(32)), "O's D");
        assert_eq!(tx.read(&tables, &heap, cell(s, 5)), Ok(int(30)), "O's D");
        assert!(tx.reads.is_empty(), "what the view answers is not recorded");
        assert_eq!(tx.read(&tables, &heap, cell(s, 6)), Ok(int(0)), "the base");
        assert_eq!(head.reads.len(), 1, "the base read is recorded");
        // A candidate skips D but not the chain: its parent ran as O's head.
        let mut candidate = Record::member(1, &family);
        let mut tx = candidate.view(&family, false);
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(10)), "P, not D");
        assert_eq!(tx.read(&tables, &heap, cell(s, 3)), Ok(int(0)), "the base");
        assert_eq!(tx.read(&tables, &heap, cell(s, 4)), Ok(int(32)), "O's D");
        assert_eq!(candidate.reads.len(), 1);
        // A unit write keeps P's byte 0: it reads the unit through the view first (D.1).
        let mut writer = Record::member(1, &family);
        let mut tx = writer.view(&family, true);
        tx.write_unit(&tables, &heap, unit, 0xFF00, 0x0700).unwrap();
        assert_eq!(tx.read_unit(&tables, &heap, unit), Ok(0x072A));
        assert!(writer.reads.is_empty(), "P answered the unit");
    }

    /// A family whose R_P is a read of cell 0 and whose R_est an established member's read of
    /// cell 1, both of storage `s` at their current versions, its `rv` the clock's now.
    fn family_reading(tables: &SharedTables, heap: &SharedHeap, s: Oop) -> TestFamily {
        let mut parent = Record::new(1);
        parent.tx().read(tables, heap, cell(s, 0)).unwrap();
        let family = TestFamily::admitted(&mut parent);
        let mut first = Record::member(1, &family);
        first
            .view(&family, true)
            .read(tables, heap, cell(s, 1))
            .unwrap();
        family.establish(heap, &first);
        family
    }

    #[test]
    fn an_extension_revalidates_the_view_and_only_the_head_raises_the_family_rv() {
        // ADR-020 C.4, C.5, E.1, E.3 (WS-T4.1): a member's base read past its rv extends —
        // sample, then R_P and, for the head, R_est, a stale one dooming the transaction; then
        // its own reads and the recheck, a stale one re-executing the member; then rv := s, and
        // the head raises the family's rv with fetch_max. A candidate keeps its rv private and
        // its view holds no R_est. Cell 0 is R_P's, cell 1 R_est's, cell 2 the member's own read,
        // cell 3 the location an ordinary write moves past the member's rv.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storages(&mut heap, &mut roots, 1, 4)[0];
        let write = |i: usize| {
            shared::write_cell(&heap, s, i, int(7)).unwrap();
        };
        // `stale` writes the cells given after the member's own read and before its extension.
        let run = |head: bool, stale: &[usize]| {
            let family = family_reading(&tables, &heap, s);
            let rv = family.rv_now();
            let mut member = Record::member(2, &family);
            let mut tx = member.view(&family, head);
            tx.read(&tables, &heap, cell(s, 2)).unwrap();
            stale.iter().for_each(|&i| write(i));
            write(3);
            let ahead = orec(&heap, s, 3).version().unwrap();
            let read = tx.read(&tables, &heap, cell(s, 3));
            (read, *tx.rv, ahead, rv, family.rv_now())
        };
        // Everything holds: the head extends and raises the family's rv.
        let (read, rv, ahead, before, family_rv) = run(true, &[]);
        assert_eq!(read, Ok(int(7)));
        assert!(ahead > before);
        assert_eq!(
            (rv, family_rv),
            (ahead, ahead),
            "rv := s, the family's raised"
        );
        // A candidate extends and keeps its rv private.
        let (read, rv, ahead, before, family_rv) = run(false, &[]);
        assert_eq!(read, Ok(int(7)));
        assert_eq!((rv, family_rv), (ahead, before), "the family's rv unraised");
        // A stale R_P dooms the head and the candidate: the parent's execution lost its
        // justification.
        assert_eq!(run(true, &[0]).0, DOOMED);
        assert_eq!(run(false, &[0]).0, DOOMED);
        // A stale R_est dooms the head; a candidate's view holds no R_est.
        assert_eq!(run(true, &[1]).0, DOOMED);
        assert_eq!(run(false, &[1]).0, Ok(int(7)));
        // A stale read of its own re-executes the member; the doom comes first when both are.
        assert_eq!(run(true, &[2]).0, RETRY_READ);
        assert_eq!(run(false, &[2]).0, RETRY_READ);
        assert_eq!(run(true, &[0, 2]).0, DOOMED);
        // A refused extension changes no rv.
        let (_, rv, _, before, family_rv) = run(true, &[1]);
        assert_eq!((rv, family_rv), (before, before));
    }

    #[test]
    fn a_view_extends_past_an_events_position_or_the_attempt_retries() {
        // §3.4.1, ADR-019 C.2, D.3: authority that came back at a position within rv is taken as
        // it is; past rv the clock is sampled at or above the position, the reads are revalidated
        // and rv := s, with no read-set entry. A stale read is the attempt's retry and leaves rv
        // alone; a member's stale retained read dooms its transaction; the head raises the
        // family's rv, a candidate keeps its own (ADR-020 C.4).
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storages(&mut heap, &mut roots, 1, 4)[0];
        let mut a = Record::new(1);
        let start = a.rv;
        a.tx().read(&tables, &heap, cell(s, 0)).unwrap();
        assert_eq!(a.tx().extend_past(&tables, &heap, start), Ok(()));
        assert_eq!(a.rv, start, "the view held the event");
        assert_eq!(a.tx().extend_past(&tables, &heap, start + 4), Ok(()));
        assert_eq!(a.rv, start + 4, "sampled at the position, a lazy clock");
        assert_eq!(read_version(), start + 4, "the clock raised to it");
        assert_eq!(a.reads.len(), 1, "the event is no read");
        shared::write_cell(&heap, s, 0, int(7)).unwrap();
        assert_eq!(
            a.tx().extend_past(&tables, &heap, start + 4),
            Ok(()),
            "within rv nothing is revalidated"
        );
        assert_eq!(
            a.tx().extend_past(&tables, &heap, start + 5),
            Err(Conflict::ReadInvalidated)
        );
        assert_eq!(a.rv, start + 4);
        // `stale`: 0 a read of R_P, 1 one of R_est, 2 the member's own.
        let run = |head: bool, stale: Option<usize>| {
            let family = family_reading(&tables, &heap, s);
            let rv = family.rv_now();
            let mut member = Record::member(2, &family);
            let mut tx = member.view(&family, head);
            tx.read(&tables, &heap, cell(s, 2)).unwrap();
            if let Some(i) = stale {
                shared::write_cell(&heap, s, i, int(9)).unwrap();
            }
            let extended = tx.extend_past(&tables, &heap, rv + 1);
            (extended, *tx.rv - rv, family.rv_now() - rv)
        };
        assert_eq!(run(true, None), (Ok(()), 1, 1), "the family's rv raised");
        assert_eq!(run(false, None), (Ok(()), 1, 0), "a candidate's own");
        assert_eq!(run(true, Some(0)), (Err(Conflict::Doomed), 0, 0));
        assert_eq!(run(false, Some(0)), (Err(Conflict::Doomed), 0, 0));
        assert_eq!(run(true, Some(1)), (Err(Conflict::Doomed), 0, 0));
        assert_eq!(run(false, Some(1)), (Ok(()), 1, 0), "no R_est in its view");
        assert_eq!(run(true, Some(2)), (Err(Conflict::ReadInvalidated), 0, 0));
    }

    #[test]
    fn a_nested_family_revalidates_the_parents_chain() {
        // ADR-020 C.4–C.5, H.6 (WS-T4.1): when the parent is itself a member, the retained reads
        // of its family — R_P and R_est — lie behind the nested family's own and are part of
        // every view in it: a stale one dooms a nested head's extension, a nested candidate's,
        // and the nested family's extension alike.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storages(&mut heap, &mut roots, 1, 4)[0];
        for stale in [0, 1] {
            for head in [true, false] {
                let outer = family_reading(&tables, &heap, s);
                let mut parent = Record::member(1, &outer);
                let mut nested = TestFamily::admitted(&mut parent);
                nested.outer = Some(Box::new(outer));
                let mut member = Record::member(1, &nested);
                shared::write_cell(&heap, s, stale, int(9)).unwrap();
                shared::write_cell(&heap, s, 3, int(9)).unwrap();
                assert_eq!(
                    member.view(&nested, head).read(&tables, &heap, cell(s, 3)),
                    DOOMED,
                    "cell {stale}, head {head}"
                );
                assert_eq!(
                    extend_family(&tables, &heap, &nested, read_version() + 1),
                    Err(Conflict::Doomed)
                );
            }
        }
    }

    #[test]
    fn the_family_extension_samples_revalidates_the_retained_reads_and_raises() {
        // ADR-020 D.1 step 1, C.5 (WS-T4.1): a contribution whose rv exceeds the family's first
        // raises the family's rv — the clock sampled with fetch_max, then R_P ∪ R_est
        // revalidated, then the raise —, and a stale retained read dooms the transaction
        // instead; a contribution within the family's rv changes nothing.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storages(&mut heap, &mut roots, 1, 2)[0];
        let family = family_reading(&tables, &heap, s);
        let (rv, clock) = (family.rv_now(), read_version());
        assert_eq!(extend_family(&tables, &heap, &family, rv), Ok(()));
        assert_eq!((family.rv_now(), read_version()), (rv, clock), "nothing");
        assert_eq!(extend_family(&tables, &heap, &family, clock + 5), Ok(()));
        assert_eq!(read_version(), clock + 5, "the lazy clock caught up");
        assert_eq!(family.rv_now(), clock + 5, "raised to the sample");
        for stale in [0, 1] {
            let family = family_reading(&tables, &heap, s);
            let rv = family.rv_now();
            shared::write_cell(&heap, s, stale, int(9)).unwrap();
            let past = read_version() + 3;
            assert_eq!(
                extend_family(&tables, &heap, &family, past),
                Err(Conflict::Doomed),
                "cell {stale} stale"
            );
            assert_eq!(family.rv_now(), rv, "no raise");
        }
    }

    #[test]
    fn validation_checks_the_base_reads_and_the_verdicts_after_the_family_extension() {
        // ADR-020 D.1 steps 1–2, D.2 items 1 and 3; D35 question 10 (WS-T4.1): a contribution is
        // valid while its base reads are current and no verdict entry's decider is a position
        // preceding the member — the owner's, the parent's, an external one, a later position's
        // hold —; a stale base read or a preceding position's verdict invalidates it, and a
        // failed family extension dooms the transaction.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storages(&mut heap, &mut roots, 1, 4)[0];
        let scope = mt_core::ScopeIdx::new(1, 2);
        let other = mt_core::ScopeIdx::new(3, 1);
        // The member at position 2 of `scope`; position 0 of `other` hangs under its position 1.
        let precedes = |s: ScopeIdx, j: u32| (s == scope && j < 2) || (s == other && j == 0);
        let verdict = |decider| VerdictEntry {
            subject: VerdictSubject::Tag(Tag(40)),
            op: VerdictOp::Write,
            verdict: VerdictOutcome::Admitted,
            decider,
        };
        let family = family_reading(&tables, &heap, s);
        let mut member = Record::member(2, &family);
        member
            .view(&family, true)
            .read(&tables, &heap, cell(s, 2))
            .unwrap();
        let validate = |member: &Record, witness: &WitnessLog| {
            validate_contribution(
                &tables,
                &heap,
                &family,
                member.rv,
                &member.reads,
                witness,
                false,
                precedes,
            )
        };
        let mut witness = WitnessLog::new();
        assert_eq!(validate(&member, &witness), Validation::Valid);
        for decider in [
            Decider::None,
            Decider::Own,
            Decider::Parent,
            Decider::External,
            Decider::Position { scope, position: 3 },
            Decider::Position {
                scope: other,
                position: 1,
            },
        ] {
            witness.record_verdict(verdict(decider));
        }
        assert_eq!(validate(&member, &witness), Validation::Valid);
        for position in [
            Decider::Position { scope, position: 1 },
            Decider::Position {
                scope: other,
                position: 0,
            },
        ] {
            let mut witness = witness.clone();
            witness.record_verdict(verdict(position));
            assert_eq!(
                validate(&member, &witness),
                Validation::Invalid,
                "{position:?}"
            );
            assert!(!verdicts_hold(&witness, precedes));
        }
        assert!(base_reads_current(&tables, &heap, &member.reads));
        shared::write_cell(&heap, s, 2, int(5)).unwrap();
        assert!(!base_reads_current(&tables, &heap, &member.reads));
        assert_eq!(validate(&member, &witness), Validation::Invalid, "stale");
        // A contribution past the family's rv extends it first; a stale R_P dooms.
        let mut ahead = Record::member(2, &family);
        ahead.rv = read_version() + 2;
        assert_eq!(validate(&ahead, &witness), Validation::Valid);
        assert_eq!(family.rv_now(), ahead.rv, "raised");
        shared::write_cell(&heap, s, 0, int(6)).unwrap();
        ahead.rv = read_version() + 2;
        assert_eq!(validate(&ahead, &witness), Validation::Doomed);
    }

    #[test]
    fn an_establishment_folds_a_success_into_d_newest_wins_and_keeps_every_outcomes_reads() {
        // ADR-020 D.4, F.1, D.6 (WS-T4.1): a success's redo folds into D in logical order — one
        // entry per location at its first establishment, the newest value —, a failure's is
        // dropped, and every outcome's reads join R_est, each (orec, version) once, across a
        // collection, which the address-free keys survive.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        storage(&mut heap, &mut roots, 8);
        let at = |roots: &RootSet, i: usize| cell(roots.oops[0], i);
        let family = TestFamily::default();
        family.rv.store(read_version(), Ordering::SeqCst);
        let member =
            |heap: &SharedHeap, roots: &RootSet, writes: &[(usize, i64)], reads: &[usize]| {
                let mut m = Record::member(1, &family);
                for &(i, v) in writes {
                    m.tx().write(heap, at(roots, i), int(v)).unwrap();
                }
                for &i in reads {
                    m.tx().read(&tables, heap, at(roots, i)).unwrap();
                }
                m
            };
        let first = member(&heap, &roots, &[(0, 1), (1, 2)], &[2]);
        family.establish(&heap, &first);
        let second = member(&heap, &roots, &[(1, 3), (3, 4)], &[2, 4]);
        family.establish(&heap, &second);
        let failed = member(&heap, &roots, &[(0, 9)], &[5]);
        family
            .delta
            .lock()
            .unwrap()
            .establish(&heap, None, &failed.reads)
            .unwrap();
        let read = |roots: &RootSet, index| ReadEntry::Cell {
            storage: roots.oops[0],
            index,
            version: 0,
        };
        {
            let delta = family.delta.lock().unwrap();
            let expected: Vec<_> = [(0, 1), (1, 3), (3, 4)]
                .iter()
                .map(|&(i, v)| (at(&roots, i), int(v), None))
                .collect();
            assert_eq!(layout(&delta.redo), expected);
            assert_eq!(
                delta.reads.entries(),
                [read(&roots, 2), read(&roots, 4), read(&roots, 5)],
                "cell 2 once"
            );
        }
        heap.collect(&mut [
            &mut roots,
            &mut FnRoots(|v: &mut dyn FnMut(&mut Oop)| family.delta.lock().unwrap().trace(v)),
        ]);
        let again = member(&heap, &roots, &[], &[2, 6]);
        family.establish(&heap, &again);
        assert_eq!(
            family.delta.lock().unwrap().reads.entries(),
            [
                read(&roots, 2),
                read(&roots, 4),
                read(&roots, 5),
                read(&roots, 6)
            ],
            "the moved storage's cell 2 found by its identity hash"
        );
    }

    #[test]
    fn the_fold_applies_d_in_place_or_into_the_innermost_layer_and_gives_back_the_view() {
        // ADR-020 C.6 (WS-T4.1): the fold gives back the parent's read set — R_P, then R_est —
        // and redo buffer, and applies D in logical order: an entry the parent owns in place,
        // after the caller's undo logging, which reads the old contents; every other entry into
        // the parent's innermost layer, which shadows an older entry, so the layer's discard
        // takes the family's effect with it, and its merge and the outer commit publish it. Its
        // rv becomes the family's; an empty fold commits read-only at it.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        storage(&mut heap, &mut roots, 8);
        shared_object(&mut heap, &mut roots, Format::Pointers, 2);
        let (s, own) = (roots.oops[0], roots.oops[1]);
        let owned = Location::Slot {
            object: own,
            slot: 0,
        };
        // The parent: cell 0 := 10, then in a layer cell 1 := 11 and a read of cell 3 (R_P);
        // the member reads cell 4 (R_est) and writes cells 0, 1, 2 and the owned slot.
        let folded = |merge: bool| {
            let mut parent = Record::new(1);
            parent.tx().write(&heap, cell(s, 0), int(10)).unwrap();
            let mark = parent.redo.mark();
            let mut tx = parent.tx().in_layer(mark);
            tx.write(&heap, cell(s, 1), int(11)).unwrap();
            tx.read(&tables, &heap, cell(s, 3)).unwrap();
            let family = TestFamily::admitted(&mut parent);
            let mut member = Record::member(1, &family);
            let mut tx = member.view(&family, true);
            assert_eq!(tx.read(&tables, &heap, cell(s, 4)), Ok(int(0)));
            for (l, v) in [
                (cell(s, 0), 20),
                (cell(s, 1), 21),
                (cell(s, 2), 22),
                (owned, 23),
            ] {
                tx.write(&heap, l, int(v)).unwrap();
            }
            family.establish(&heap, &member);
            let raised = read_version() + 1;
            family.rv.store(raised, Ordering::SeqCst);
            let mut logged = Vec::new();
            let mut delta = family.delta.lock().unwrap();
            parent
                .tx()
                .in_layer(mark)
                .fold(
                    &heap,
                    (&family.redo, &family.reads),
                    &mut delta,
                    raised,
                    |entry| {
                        let mine = entry.location == owned;
                        if mine {
                            logged.push(heap.slot(own, 0));
                        }
                        mine
                    },
                )
                .unwrap();
            assert!(delta.is_empty(), "consumed");
            assert_eq!(logged, [int(0)], "the old contents, read before the write");
            assert_eq!(heap.slot(own, 0), int(23), "in place");
            assert_eq!(parent.rv, raised, "the family's rv");
            let read = |index| ReadEntry::Cell {
                storage: s,
                index,
                version: 0,
            };
            assert_eq!(
                parent.reads.entries(),
                [read(3), read(4)],
                "R_P, then R_est"
            );
            assert_eq!(
                layout(&parent.redo),
                [
                    (cell(s, 0), int(10), None),
                    (cell(s, 1), int(21), None),
                    (cell(s, 0), int(20), Some(0)),
                    (cell(s, 2), int(22), None),
                ],
                "the layer's own entry replaced, an older one shadowed, a new one appended"
            );
            drop(delta);
            if merge {
                parent.redo.fold_above(mark, 0);
                assert!(matches!(
                    parent.tx().commit(&tables, &heap),
                    Ok(Committed::Written { .. })
                ));
            } else {
                parent.redo.truncate_to(mark);
                assert_eq!(layout(&parent.redo), [(cell(s, 0), int(10), None)]);
            }
            heap.set_slot(own, 0, int(0));
        };
        folded(false);
        folded(true);
        for (i, v) in [(0, 20), (1, 21), (2, 22)] {
            assert_eq!(value(&heap, s, i), int(v), "published by the outer commit");
        }
        // An empty family folds into a read-only commit at the family's rv.
        let mut parent = Record::new(2);
        let family = TestFamily::admitted(&mut parent);
        let rv = read_version() + 1;
        let mut delta = Delta::new();
        let mut tx = parent.tx();
        tx.fold(&heap, (&family.redo, &family.reads), &mut delta, rv, |_| {
            false
        })
        .unwrap();
        assert_eq!(tx.commit(&tables, &heap), Ok(Committed::ReadOnly { rv }));
    }

    #[test]
    fn read_sets_retained_reads_and_witness_logs_are_bounded() {
        // ADR-020 F.6 (WS-T4.1): a member's read set takes RETAINED_READS entries and then
        // answers a witness exhaustion, recording nothing, where an outer attempt's grows on; a
        // family's retained reads take RETAINED_READS distinct entries, duplicates still joining,
        // and a join past them joins nothing, the entries it had added taken out again; a witness
        // log takes WITNESS_ENTRIES entries and is then exhausted until cleared.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storages(&mut heap, &mut roots, 1, 2)[0];
        let stripe = |i: usize, version| ReadEntry::Stripe {
            stripe: i as u32,
            version,
        };
        let family = TestFamily::default();
        family.rv.store(read_version(), Ordering::SeqCst);
        let mut member = Record::member(1, &family);
        for i in 0..RETAINED_READS {
            let entry = stripe(i, 0);
            let key = read_key(&heap, entry);
            member.reads.record(&heap, entry, key, usize::MAX).unwrap();
        }
        assert_eq!(
            member.view(&family, true).read(&tables, &heap, cell(s, 0)),
            Err(ModeFault::Conflict(Conflict::Exhausted))
        );
        assert_eq!(member.reads.len(), RETAINED_READS, "nothing recorded");
        let mut outer = Record::new(2);
        outer.reads = member.reads.clone();
        assert_eq!(outer.tx().read(&tables, &heap, cell(s, 0)), Ok(int(0)));
        assert_eq!(
            outer.reads.len(),
            RETAINED_READS + 1,
            "no bound outside a family"
        );
        let mut retained = RetainedReads::new();
        let all: Vec<_> = (0..RETAINED_READS - 1).map(|i| stripe(i, 1)).collect();
        retained.join(&heap, &all).unwrap();
        retained.join(&heap, &all[..10]).unwrap();
        assert_eq!(
            retained.len(),
            RETAINED_READS - 1,
            "duplicates join nothing"
        );
        assert_eq!(
            retained.join(&heap, &[stripe(0, 2), stripe(1, 2)]),
            Err(Conflict::Exhausted)
        );
        assert_eq!(
            retained.len(),
            RETAINED_READS - 1,
            "the first taken out again"
        );
        assert_eq!(retained.join(&heap, &[stripe(1, 2)]), Ok(()));
        assert_eq!(retained.len(), RETAINED_READS);
        let mut log = WitnessLog::new();
        let verdict = |i: usize| VerdictEntry {
            subject: VerdictSubject::Slots {
                object: int(1),
                first: i as u32,
                len: 1,
            },
            op: VerdictOp::Read,
            verdict: VerdictOutcome::Admitted,
            decider: Decider::Own,
        };
        let datum = WitnessEntry {
            location: cell(int(3), 0),
            datum: 7,
            reference: false,
        };
        for i in 0..WITNESS_ENTRIES {
            assert!(log.record_verdict(verdict(i)));
        }
        assert!(!log.exhausted());
        assert!(!log.record_verdict(verdict(WITNESS_ENTRIES)));
        assert!(!log.record_datum(datum));
        assert!(log.exhausted() && log.len() == WITNESS_ENTRIES);
        log.clear();
        assert!(!log.exhausted() && log.record_datum(datum));
    }

    /// A datum entry, as a candidate's read records it.
    fn datum(location: Location, word: u64, reference: bool) -> WitnessEntry {
        WitnessEntry {
            location,
            datum: word,
            reference,
        }
    }

    /// An authority verdict for the logical slot `i` of a value, decided by `decider`.
    fn verdict_by(i: usize, decider: Decider) -> VerdictEntry {
        VerdictEntry {
            subject: VerdictSubject::Slots {
                object: int(1),
                first: i as u32,
                len: 1,
            },
            op: VerdictOp::Read,
            verdict: VerdictOutcome::Admitted,
            decider,
        }
    }

    #[test]
    fn a_candidate_records_a_datum_for_every_read_its_view_answers_and_none_for_its_own_redo() {
        // ADR-020 C.3, D.3, H.6; §16.7.9 (WS-T4.2): a candidate's read answered by P, by the
        // parent's chain or by the base records `(location, word)` in its witness log — an oop's
        // bits for a pointer-valued location, the contents for a unit, a unit write's read of the
        // unit included —, after the read is valid; a read its own redo answers records nothing,
        // a re-read takes no second entry, and the head records no datum. A collection relocates
        // the datums with their locations.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        storage(&mut heap, &mut roots, 8);
        shared_object(&mut heap, &mut roots, Format::Bytes, 16);
        shared_object(&mut heap, &mut roots, Format::Pointers, 1);
        let (s, bytes, object) = (roots.oops[0], roots.oops[1], roots.oops[2]);
        let (unit, other_unit) = (Location::byte_unit(bytes, 0), Location::byte_unit(bytes, 8));
        // The base: cell 3 holds `object`, the second unit's byte 0 holds 0x55.
        shared::write_cell(&heap, s, 3, object).unwrap();
        shared::plain_write_unit(&tables, &heap, other_unit, 0xFF, 0x55).unwrap();
        // The outer family O, whose established member wrote cell 4 := 32 (O's D); its head
        // admits F with P holding cell 0 := 10 and the first unit's byte 0 := 0x2A.
        let mut grandparent = Record::new(1);
        let outer = TestFamily::admitted(&mut grandparent);
        let mut established = Record::member(1, &outer);
        established.tx().write(&heap, cell(s, 4), int(32)).unwrap();
        outer.establish(&heap, &established);
        let mut parent = Record::member(1, &outer);
        let mut tx = parent.view(&outer, true);
        tx.write(&heap, cell(s, 0), int(10)).unwrap();
        tx.write_unit(&tables, &heap, unit, 0xFF, 0x2A).unwrap();
        assert!(parent.witness.is_empty(), "O's head records no datum");
        let mut family = TestFamily::admitted(&mut parent);
        family.outer = Some(Box::new(outer));
        // An established member of F wrote cell 1 := 20 (F's D), which the candidate skips.
        let mut first = Record::member(1, &family);
        first.tx().write(&heap, cell(s, 1), int(20)).unwrap();
        family.establish(&heap, &first);
        let mut candidate = Record::member(1, &family);
        let mut tx = candidate.view(&family, false);
        tx.write(&heap, cell(s, 2), int(7)).unwrap();
        assert_eq!(tx.read(&tables, &heap, cell(s, 2)), Ok(int(7)), "own redo");
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(10)), "P");
        assert_eq!(
            tx.read(&tables, &heap, cell(s, 1)),
            Ok(int(0)),
            "the base, not D"
        );
        assert_eq!(tx.read(&tables, &heap, cell(s, 4)), Ok(int(32)), "O's D");
        assert_eq!(tx.read(&tables, &heap, cell(s, 3)), Ok(object), "an oop");
        // A re-read finds its datum in the filter's way (a colliding way would cost a
        // duplicate, never a lost datum).
        assert_eq!(tx.read(&tables, &heap, cell(s, 3)), Ok(object));
        assert_eq!(tx.read_unit(&tables, &heap, unit), Ok(0x2A), "P's unit");
        assert_eq!(tx.read_unit(&tables, &heap, unit), Ok(0x2A));
        tx.write_unit(&tables, &heap, other_unit, 0xFF00, 0x0700)
            .unwrap();
        assert_eq!(
            tx.read_unit(&tables, &heap, other_unit),
            Ok(0x0755),
            "own redo"
        );
        let datums = [
            datum(cell(s, 0), int(10).raw(), true),
            datum(cell(s, 1), int(0).raw(), true),
            datum(cell(s, 4), int(32).raw(), true),
            datum(cell(s, 3), object.raw(), true),
            datum(unit, 0x2A, false),
            datum(other_unit, 0x55, false),
        ];
        assert_eq!(
            candidate.witness.datums(),
            datums,
            "each once, in reading order"
        );
        assert!(candidate.witness.verdicts().is_empty());
        assert_eq!(
            candidate.reads.len(),
            3,
            "cells 1 and 3 and the second unit"
        );
        // The head reads the same locations, D included, and records no datum.
        let mut head = Record::member(1, &family);
        let mut tx = head.view(&family, true);
        assert_eq!(tx.read(&tables, &heap, cell(s, 1)), Ok(int(20)), "D");
        for location in [cell(s, 0), cell(s, 3), cell(s, 4)] {
            tx.read(&tables, &heap, location).unwrap();
        }
        assert_eq!(tx.read_unit(&tables, &heap, other_unit), Ok(0x55));
        assert!(head.witness.is_empty(), "the head reads its entry state");
        // A collection moves the objects and relocates the datums, the oop's word among them.
        heap.collect(&mut [
            &mut roots,
            &mut FnRoots(|v: &mut dyn FnMut(&mut Oop)| candidate.witness.trace(v)),
        ]);
        let (s, bytes, object) = (roots.oops[0], roots.oops[1], roots.oops[2]);
        let datums = candidate.witness.datums();
        assert_eq!(datums[0].location, cell(s, 0));
        assert_eq!(datums[3], datum(cell(s, 3), object.raw(), true));
        assert_eq!(datums[5].location, Location::byte_unit(bytes, 8));
    }

    #[test]
    fn the_witness_holds_by_the_exact_word_and_only_where_d_holds_the_location() {
        // ADR-020 D.2 item 2, D.3; §16.7.6–16.7.7 (WS-T4.2): a datum holds when D holds no value
        // for its location or exactly its word — an equal SmallInteger, the same oop, the same
        // unit contents —; a different word is refused, an equal value held as another oop
        // included (observational agreement, not `=`: a conservative invalidation). The words
        // compare across a collection that relocates both D and the datums.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        storage(&mut heap, &mut roots, 4);
        shared_object(&mut heap, &mut roots, Format::Bytes, 8);
        shared_object(&mut heap, &mut roots, Format::Bytes, 8);
        shared_object(&mut heap, &mut roots, Format::Bytes, 8);
        let (s, a, b, bytes) = (roots.oops[0], roots.oops[1], roots.oops[2], roots.oops[3]);
        let unit = Location::byte_unit(bytes, 0);
        // D: cell 0 := 5, cell 1 := a, the unit := 0x2A.
        let mut delta = Delta::new();
        let mut member = Record::new(1);
        let mut tx = member.tx();
        tx.write(&heap, cell(s, 0), int(5)).unwrap();
        tx.write(&heap, cell(s, 1), a).unwrap();
        tx.write_unit(&tables, &heap, unit, u64::MAX, 0x2A).unwrap();
        delta
            .establish(&heap, Some(&member.redo), &member.reads)
            .unwrap();
        let holds = |heap: &SharedHeap, delta: &Delta, entries: &[WitnessEntry]| {
            let mut log = WitnessLog::new();
            for &entry in entries {
                assert!(log.record_datum(entry));
            }
            witness_holds(heap, &log, delta)
        };
        assert!(holds(&heap, &delta, &[]), "no datum, as a head's");
        let equal = datum(cell(s, 0), int(5).raw(), true);
        let same_oop = datum(cell(s, 1), a.raw(), true);
        let untouched = datum(cell(s, 2), int(9).raw(), true);
        let same_unit = datum(unit, 0x2A, false);
        assert!(holds(
            &heap,
            &delta,
            &[equal, same_oop, untouched, same_unit]
        ));
        for refused in [
            datum(cell(s, 0), int(6).raw(), true),
            datum(cell(s, 1), b.raw(), true),
            datum(unit, 0x2B, false),
            datum(cell(s, 0), int(5).raw(), false),
        ] {
            assert!(!holds(&heap, &delta, &[refused]), "{refused:?}");
            assert!(
                !holds(&heap, &delta, &[equal, untouched, refused]),
                "every datum must hold"
            );
        }
        assert_eq!(
            shared::load_unit(&tables, &heap, Location::byte_unit(a, 0)).map(|u| u.0),
            shared::load_unit(&tables, &heap, Location::byte_unit(b, 0)).map(|u| u.0),
            "a and b are equal byte objects, held as two oops"
        );
        // After a collection that moves the objects, D's word and the datums' still agree.
        let mut log = WitnessLog::new();
        log.record_datum(same_oop);
        let mut other = WitnessLog::new();
        other.record_datum(datum(cell(s, 1), b.raw(), true));
        heap.collect(&mut [
            &mut roots,
            &mut FnRoots(|v: &mut dyn FnMut(&mut Oop)| {
                delta.trace(v);
                log.trace(v);
                other.trace(v);
            }),
        ]);
        assert_ne!(roots.oops[1], a, "the collection moved a");
        assert!(witness_holds(&heap, &log, &delta));
        assert!(!witness_holds(&heap, &other, &delta));
    }

    #[test]
    fn a_candidates_datums_are_validated_at_its_establishment_and_at_its_promotion() {
        // ADR-020 D.1–D.2, J.3, E.1, E.3, F.6 (WS-T4.2): a candidate's contribution and a
        // candidate at its turn are valid while every datum agrees with D and its base reads are
        // current; a datum D contradicts invalidates it, and so does a candidate's exhausted log,
        // where a head's is no failure; a verdict entry decided by a preceding position's grant is
        // D.2's item 3 at the establishment, not checked at the promotion; a promotion past the
        // family's rv extends the family first, a stale R_P dooming the transaction. Once
        // promoted, the member reads D.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storages(&mut heap, &mut roots, 1, 6)[0];
        let scope = ScopeIdx::new(1, 2);
        // R_P: cell 0; R_est: cell 1. An established member wrote cell 2 := 5 and cell 3 := 0,
        // the base's value.
        let family = family_reading(&tables, &heap, s);
        let mut first = Record::member(1, &family);
        let mut tx = first.view(&family, true);
        tx.write(&heap, cell(s, 2), int(5)).unwrap();
        tx.write(&heap, cell(s, 3), int(0)).unwrap();
        family.establish(&heap, &first);
        let establish = |m: &Record, candidate: bool| {
            validate_contribution(
                &tables,
                &heap,
                &family,
                m.rv,
                &m.reads,
                &m.witness,
                candidate,
                |at, j| at == scope && j < 2,
            )
        };
        let promote =
            |m: &Record| validate_promotion(&tables, &heap, &family, m.rv, &m.reads, &m.witness);
        // The candidate at position 2 read cell 3 (D holds the same word) and cell 4 (D holds
        // none): valid at its establishment and at its promotion.
        let mut candidate = Record::member(1, &family);
        let mut tx = candidate.view(&family, false);
        assert_eq!(tx.read(&tables, &heap, cell(s, 3)), Ok(int(0)));
        assert_eq!(tx.read(&tables, &heap, cell(s, 4)), Ok(int(0)));
        assert_eq!(candidate.witness.datums().len(), 2);
        assert_eq!(establish(&candidate, true), Validation::Valid);
        assert_eq!(promote(&candidate), Validation::Valid);
        // Promoted, it reads D, records no more datums, and its establishment still holds.
        let mut tx = candidate.view(&family, true);
        assert_eq!(tx.read(&tables, &heap, cell(s, 2)), Ok(int(5)), "D");
        assert_eq!(candidate.witness.datums().len(), 2);
        assert_eq!(establish(&candidate, false), Validation::Valid);
        // One that read cell 2 — 0 in the base, where D holds 5 — is invalid at both.
        let mut stale = Record::member(1, &family);
        let mut tx = stale.view(&family, false);
        assert_eq!(tx.read(&tables, &heap, cell(s, 2)), Ok(int(0)));
        assert_eq!(establish(&stale, true), Validation::Invalid);
        assert_eq!(promote(&stale), Validation::Invalid);
        // An exhausted log: a candidate's is refused at both, a head's is no failure.
        let mut full = Record::member(1, &family);
        for i in 0..=WITNESS_ENTRIES {
            full.witness.record_verdict(verdict_by(i, Decider::Own));
        }
        assert!(full.witness.exhausted());
        assert_eq!(establish(&full, true), Validation::Invalid);
        assert_eq!(promote(&full), Validation::Invalid);
        assert_eq!(establish(&full, false), Validation::Valid);
        // A candidate that ran on past position 0's grant: promoted, then invalid at its
        // establishment (D.2's item 3); a later position's verdict holds.
        let mut ran_on = Record::member(1, &family);
        ran_on
            .witness
            .record_verdict(verdict_by(0, Decider::Position { scope, position: 0 }));
        assert_eq!(
            promote(&ran_on),
            Validation::Valid,
            "item 3 is no promotion check"
        );
        assert_eq!(establish(&ran_on, false), Validation::Invalid);
        let mut later = Record::member(1, &family);
        later
            .witness
            .record_verdict(verdict_by(0, Decider::Position { scope, position: 3 }));
        assert_eq!(establish(&later, true), Validation::Valid);
        // A base read gone stale before its turn: invalid.
        let mut reader = Record::member(1, &family);
        reader
            .view(&family, false)
            .read(&tables, &heap, cell(s, 5))
            .unwrap();
        assert_eq!(promote(&reader), Validation::Valid);
        shared::write_cell(&heap, s, 5, int(8)).unwrap();
        assert_eq!(promote(&reader), Validation::Invalid);
        // Past the family's rv: the family extension first (D.1 step 1), raising it; a stale
        // R_P then dooms the transaction.
        let mut ahead = Record::member(1, &family);
        ahead.rv = read_version() + 2;
        assert_eq!(promote(&ahead), Validation::Valid);
        assert_eq!(family.rv_now(), ahead.rv, "raised");
        shared::write_cell(&heap, s, 0, int(6)).unwrap();
        ahead.rv = read_version() + 2;
        assert_eq!(promote(&ahead), Validation::Doomed);
    }

    #[test]
    fn a_candidates_datums_count_against_the_witness_bound() {
        // ADR-020 F.6 (WS-T4.2): datums and verdicts share WITNESS_ENTRIES; a candidate's read
        // whose datum the log cannot take answers a witness exhaustion, and so does every read
        // that would record one once the log is exhausted, while its own redo still answers and
        // the head records nothing. A cleared log — a re-execution's — records again.
        const EXHAUSTED: Result<Oop, ModeFault> = Err(ModeFault::Conflict(Conflict::Exhausted));
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storages(&mut heap, &mut roots, 1, 4)[0];
        let family = TestFamily::default();
        family.rv.store(read_version(), Ordering::SeqCst);
        let mut candidate = Record::member(1, &family);
        for i in 0..WITNESS_ENTRIES - 1 {
            assert!(
                candidate
                    .witness
                    .record_verdict(verdict_by(i, Decider::Own))
            );
        }
        let mut tx = candidate.view(&family, false);
        assert_eq!(
            tx.read(&tables, &heap, cell(s, 0)),
            Ok(int(0)),
            "the last entry"
        );
        assert_eq!(
            tx.read(&tables, &heap, cell(s, 0)),
            Ok(int(0)),
            "a re-read takes none"
        );
        assert_eq!(tx.read(&tables, &heap, cell(s, 1)), EXHAUSTED);
        assert_eq!(
            tx.read(&tables, &heap, cell(s, 0)),
            EXHAUSTED,
            "the candidate stops"
        );
        tx.write(&heap, cell(s, 2), int(3)).unwrap();
        assert_eq!(
            tx.read(&tables, &heap, cell(s, 2)),
            Ok(int(3)),
            "own redo, no datum"
        );
        assert!(candidate.witness.exhausted());
        assert_eq!(candidate.witness.len(), WITNESS_ENTRIES);
        let mut tx = candidate.view(&family, true);
        assert_eq!(
            tx.read(&tables, &heap, cell(s, 3)),
            Ok(int(0)),
            "the head records none"
        );
        candidate.witness.clear();
        let mut tx = candidate.view(&family, false);
        assert_eq!(tx.read(&tables, &heap, cell(s, 1)), Ok(int(0)));
        assert_eq!(candidate.witness.datums().len(), 1);
    }

    // WS-K70, the size-sensitivity audit's finding F1 (`docs/maintain/archive/size-sensitivity-audit.md`): the
    // read set's dedup filter is direct-mapped, `READ_FILTER_WAYS` ways chosen by
    // `mix(identity hash, unit) % 64`, and `mix` adds the unit to the hash's product, so units 64
    // apart of one object share a way whatever its hash, and two objects' locations share one when
    // their identity hashes — the allocating worker's stream, so how many objects the image and
    // the session allocated before — say so. A location re-read after another location of its way
    // was recorded takes a new entry: two such locations re-read in turn take an entry at every
    // read. The tests force the collision directly, independent of any image: cells 0 and 64 of
    // one storage, and two one-cell storages whose hashes collide, found among fresh ones.

    /// The way of the read set's dedup filter the cell `location` takes (WS-K71: the way of its
    /// [`read_key`], which no longer is `mix(identity hash, unit) % 64`).
    fn dedup_way(heap: &SharedHeap, location: Location) -> usize {
        let Location::Cell { storage, index } = location else {
            unreachable!("a cell")
        };
        let entry = ReadEntry::Cell {
            storage,
            index: index as u32,
            version: 0,
        };
        read_way(read_key(heap, entry))
    }

    /// Pairs of locations whose dedup ways collide: two cells of one storage — 65 cells over 64
    /// ways hold such a pair; until WS-K71 cells 0 and 64 always did —, and the cells of two
    /// one-cell storages whose identity hashes collide — 65 fresh storages over 64 ways hold such
    /// a pair —, read back after the last allocation.
    fn colliding_pairs(heap: &mut Heap, roots: &mut RootSet) -> [(Location, Location); 2] {
        storages(heap, roots, 1, READ_FILTER_WAYS + 1);
        let narrow = storages(heap, roots, READ_FILTER_WAYS + 1, 1);
        let wide = roots.oops[roots.oops.len() - narrow.len() - 1];
        let mut units = None;
        let mut seen = [None; READ_FILTER_WAYS];
        for i in 0..=READ_FILTER_WAYS {
            let way = dedup_way(heap, cell(wide, i));
            match seen[way] {
                Some(other) if units.is_none() => units = Some((cell(wide, other), cell(wide, i))),
                _ => seen[way] = Some(i),
            }
        }
        let units = units.expect("65 cells over 64 ways");
        let mut seen = [None; READ_FILTER_WAYS];
        let mut hashes = None;
        for s in narrow {
            let way = dedup_way(heap, cell(s, 0));
            match seen[way] {
                Some(other) if hashes.is_none() => hashes = Some((cell(other, 0), cell(s, 0))),
                _ => seen[way] = Some(s),
            }
        }
        let hashes = hashes.expect("65 storages over 64 ways");
        for (a, b) in [units, hashes] {
            assert_ne!(a, b);
            assert_eq!(
                dedup_way(heap, a),
                dedup_way(heap, b),
                "{a:?} and {b:?} share a way"
            );
        }
        [units, hashes]
    }

    #[test]
    fn re_reading_locations_of_different_ways_takes_one_entry_each() {
        // The control of F1's tests: cells 0 and 1 of one storage take neighbouring ways, and
        // 10 000 re-reads of both leave two entries, in an outer attempt as in a member.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storages(&mut heap, &mut roots, 1, 2)[0];
        let (a, b) = (cell(s, 0), cell(s, 1));
        assert_ne!(dedup_way(&heap, a), dedup_way(&heap, b));
        let family = TestFamily::default();
        family.rv.store(read_version(), Ordering::SeqCst);
        let mut member = Record::member(1, &family);
        let mut outer = Record::new(2);
        for _ in 0..10_000 {
            for location in [a, b] {
                assert_eq!(
                    member.view(&family, true).read(&tables, &heap, location),
                    Ok(int(0))
                );
                assert_eq!(outer.tx().read(&tables, &heap, location), Ok(int(0)));
            }
        }
        assert_eq!((member.reads.len(), outer.reads.len()), (2, 2));
    }

    #[test]
    fn a_family_member_re_reading_two_locations_of_one_way_is_never_exhausted() {
        // ADR-020 F.6 bounds a member's read set at RETAINED_READS entries, meant as distinct
        // reads; with the two locations of one way re-read in turn every read takes an entry, so
        // a member that re-reads two shared cells 2^19 times each ends its operation with
        // ResourceExhausted, and one whose two cells take different ways never does.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let mut found = Vec::new();
        for (a, b) in colliding_pairs(&mut heap, &mut roots) {
            let family = TestFamily::default();
            family.rv.store(read_version(), Ordering::SeqCst);
            let mut member = Record::member(1, &family);
            let failed = {
                let mut tx = member.view(&family, true);
                (0..=RETAINED_READS).find_map(|n| {
                    let location = if n % 2 == 0 { a } else { b };
                    let read = tx.read(&tables, &heap, location);
                    (read != Ok(int(0))).then(|| format!("read {} answered {read:?}", n + 1))
                })
            };
            eprintln!(
                "F1 member, {a:?} and {b:?}: {failed:?}, {} entries",
                member.reads.len()
            );
            found.push((failed, member.reads.len()));
        }
        assert_eq!(
            found,
            [(None, 2), (None, 2)],
            "one entry per location, never exhausted"
        );
    }

    #[test]
    fn an_outer_attempt_re_reading_two_locations_of_one_way_keeps_two_entries() {
        // Outside a family the set has no bound but its growth, so the same loop costs memory —
        // the entries' 24 bytes or more each, doubled by the vector's growth — and validation:
        // a writing commit and every extension of `rv` revalidate each entry, O(iterations) where
        // O(locations) is meant. Here another transaction's commit to a third cell makes the
        // attempt's next read of it extend, and the attempt then commits a write.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let at = roots.oops.len();
        storages(&mut heap, &mut roots, 1, 1);
        let pairs = colliding_pairs(&mut heap, &mut roots);
        let third = cell(roots.oops[at], 0);
        let mut found = Vec::new();
        for (version, (a, b)) in (1..).zip(pairs) {
            let mut outer = Record::new(1);
            let mut tx = outer.tx();
            for n in 0..100_000 {
                let location = if n % 2 == 0 { a } else { b };
                assert_eq!(tx.read(&tables, &heap, location), Ok(int(0)));
            }
            let mut other = Record::new(2);
            let mut writer = other.tx();
            writer.write(&heap, third, int(version)).unwrap();
            writer.commit(&tables, &heap).unwrap();
            let started = std::time::Instant::now();
            assert_eq!(tx.read(&tables, &heap, third), Ok(int(version)));
            let extension = started.elapsed();
            tx.write(&heap, a, int(1)).unwrap();
            let entries = tx.reads.len();
            let bytes = tx.reads.entries.capacity() * std::mem::size_of::<ReadEntry>();
            let started = std::time::Instant::now();
            let committed = tx.commit(&tables, &heap);
            let commit = started.elapsed();
            eprintln!(
                "F1 outer attempt, {a:?} and {b:?}: {entries} entries, {bytes} bytes of set \
                 ({} a ReadEntry), extension {extension:?}, commit {committed:?} in {commit:?}",
                std::mem::size_of::<ReadEntry>()
            );
            assert!(committed.is_ok());
            found.push(entries);
        }
        assert_eq!(found, [3, 3], "one entry per location");
    }

    // WS-K71: the read set holds each (orec, version) once — the filter in front, the exact index
    // behind it from the first displaced way, the floor for broader Level 0's segments (ADR-019
    // D.3 and ADR-020 F.6 as the slice amends them).

    /// `passes` scans of cells `0..cells` of `s`, every read answering 0.
    fn scan(
        tx: &mut Tx<'_>,
        tables: &SharedTables,
        heap: &SharedHeap,
        s: Oop,
        cells: usize,
        passes: usize,
    ) {
        for _ in 0..passes {
            for i in 0..cells {
                assert_eq!(tx.read(tables, heap, cell(s, i)), Ok(int(0)), "cell {i}");
            }
        }
    }

    #[test]
    fn the_read_key_spreads_units_64_apart_and_neighbours() {
        // F1's systematic collision: `mix` adds the unit after the product, so units 64 apart of
        // one object took one way whatever its hash. The read key mixes the unit in before the
        // product: a difference d of the unit moves the way by d · φ's top bits, 39 or 40 ways for
        // a neighbour and 35 or 36 for d = 64, never 0.
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        for s in storages(&mut heap, &mut roots, 8, 1) {
            let way = |i| dedup_way(&heap, cell(s, i));
            for i in 0..4096 {
                assert_ne!(way(i), way(i + 64), "cells {i} and {} of {s:?}", i + 64);
                assert_ne!(way(i), way(i + 1), "cells {i} and {} of {s:?}", i + 1);
            }
        }
    }

    #[test]
    fn the_index_home_spreads_the_keys_of_one_way() {
        // The review of WS-K71: an index slot's home is taken from the key's bits below the way's
        // six, so keys sharing a way spread over the index. The top bits gave every key of a way
        // one home in INDEX_MIN's 32 slots and in 64 — the common indexes —, so that a way's
        // displacements made one probe run. 4 096 cells put about 64 keys in each way; their
        // homes in 32 and in 64 slots are many.
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let s = storage(&mut heap, &mut roots, 4096);
        for bits in [5, 6] {
            let mut homes = vec![std::collections::BTreeSet::new(); READ_FILTER_WAYS];
            for i in 0..4096 {
                let key = read_key(
                    &heap,
                    ReadEntry::Cell {
                        storage: s,
                        index: i,
                        version: 0,
                    },
                );
                homes[read_way(key)].insert(index_home(key, bits));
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
    fn a_small_set_without_a_collision_builds_no_index() {
        // The common path: eight neighbouring cells take eight ways (their points i · φ lie at
        // least 0.09 apart, more than a way's 1/64), so the filter stays exact, no index is
        // allocated and each re-read is one compare; a discard empties the filter it used.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 8);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        scan(&mut tx, &tables, &heap, s, 8, 100);
        assert_eq!(tx.reads.len(), 8);
        assert_eq!(tx.reads.dedup, Dedup::Filter { spilled: 0 });
        assert_eq!(tx.reads.index.capacity(), 0, "no index allocated");
        tx.discard();
        assert_eq!(tx.reads.filter, [EMPTY; READ_FILTER_WAYS]);
        assert_eq!(
            (tx.reads.floor, tx.reads.dedup),
            (0, Dedup::Filter { spilled: 0 })
        );
    }

    #[test]
    fn a_displaced_way_is_spilled_and_every_re_read_finds_its_entry() {
        // An entry whose way another entry holds is listed in the spill (WS-K74; until then it
        // built the exact index): the way keeps its first entry, every re-read is found, no index
        // is allocated. Eighty more cells of the same storage cannot all be named by 64 ways and
        // 8 listed entries, so the index is built and grows past INDEX_MIN's 16 entries.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let at = roots.oops.len();
        storages(&mut heap, &mut roots, 1, 80);
        let pairs = colliding_pairs(&mut heap, &mut roots);
        let wide = roots.oops[at];
        for (a, b) in pairs {
            let mut record = Record::new(1);
            let mut tx = record.tx();
            assert_eq!(tx.read(&tables, &heap, a), Ok(int(0)));
            assert_eq!(tx.reads.dedup, Dedup::Filter { spilled: 0 });
            assert_eq!(tx.read(&tables, &heap, b), Ok(int(0)));
            assert_eq!(
                tx.reads.dedup,
                Dedup::Filter { spilled: 1 },
                "{b:?} listed beside {a:?}"
            );
            for _ in 0..1000 {
                for location in [a, b, a, a, b] {
                    assert_eq!(tx.read(&tables, &heap, location), Ok(int(0)));
                }
            }
            assert_eq!(tx.reads.len(), 2);
            assert_eq!(tx.reads.index.capacity(), 0, "no index allocated");
            let (a, b) = (record.reads.entries[0], record.reads.entries[1]);
            let mut tx = record.tx();
            scan(&mut tx, &tables, &heap, wide, 80, 3);
            assert_eq!((tx.reads.len(), tx.reads.dedup), (82, Dedup::Indexed));
            assert!(tx.reads.index.len() >= 164, "grown to twice the entries");
            assert_eq!(tx.reads.entries[..2], [a, b], "kept in recording order");
        }
    }

    #[test]
    fn a_scan_keeps_one_entry_per_cell_in_an_outer_attempt_and_a_member() {
        // The brief's table: a transaction scanning N cells P times kept 64, 2 063, 72 028 and
        // 100 000 entries for N = 64, 65, 100 and 1 000 until WS-K71; now N each, in an outer
        // attempt and in a family member alike.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        for (cells, passes) in [(64, 1000), (65, 1000), (100, 1000), (1000, 100)] {
            let s = storages(&mut heap, &mut roots, 1, cells)[0];
            let mut outer = Record::new(1);
            scan(&mut outer.tx(), &tables, &heap, s, cells, passes);
            let family = TestFamily::default();
            family.rv.store(read_version(), Ordering::SeqCst);
            let mut member = Record::member(2, &family);
            let mut tx = member.view(&family, true);
            scan(&mut tx, &tables, &heap, s, cells, passes);
            assert_eq!(
                (outer.reads.len(), member.reads.len()),
                (cells, cells),
                "{cells} cells, {passes} passes"
            );
            if cells > READ_FILTER_WAYS + SPILL {
                assert_eq!(
                    outer.reads.dedup,
                    Dedup::Indexed,
                    "more cells than ways and the spill"
                );
            }
        }
    }

    #[test]
    fn a_member_re_reading_a_colliding_pair_past_the_bound_is_never_exhausted() {
        // ADR-020 F.6 as WS-K71 amends it: RETAINED_READS bounds a member's distinct reads, so
        // 2^20 + 10 reads of two cells of one way leave two entries and no exhaustion.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let [(a, b), _] = colliding_pairs(&mut heap, &mut roots);
        let family = TestFamily::default();
        family.rv.store(read_version(), Ordering::SeqCst);
        let mut member = Record::member(1, &family);
        let mut tx = member.view(&family, true);
        for n in 0..RETAINED_READS + 10 {
            let location = if n % 2 == 0 { a } else { b };
            assert_eq!(tx.read(&tables, &heap, location), Ok(int(0)), "read {n}");
        }
        assert_eq!(member.reads.len(), 2);
    }

    #[test]
    fn a_location_whose_version_moved_fails_the_extension_and_retries_with_one_entry() {
        // One version per location (D.3's note of WS-K71): cell 0 read at its version, then
        // another transaction's commit moves it; the re-read finds a version past rv, and the
        // extension's revalidation fails on the older entry, so the newer one is never recorded
        // beside it. The retry begins with empty logs and records the cell once, at its new
        // version, and commits.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 2);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(0)));
        let old = tx.reads.entries()[0];
        let mut b = Record::new(2);
        let mut writer = b.tx();
        writer.write(&heap, cell(s, 0), int(5)).unwrap();
        writer.commit(&tables, &heap).unwrap();
        assert_eq!(tx.read(&tables, &heap, cell(s, 0)), RETRY_READ);
        assert_eq!(
            tx.reads.entries(),
            [old],
            "the newer version is not recorded"
        );
        tx.begin();
        for _ in 0..3 {
            assert_eq!(tx.read(&tables, &heap, cell(s, 0)), Ok(int(5)));
        }
        assert_eq!(tx.reads.len(), 1);
        assert!(
            tx.reads.entries()[0].version() > old.version(),
            "the new version"
        );
        tx.write(&heap, cell(s, 1), int(6)).unwrap();
        assert!(matches!(
            tx.commit(&tables, &heap),
            Ok(Committed::Written { .. })
        ));
    }

    #[test]
    fn an_extension_and_a_commit_after_many_re_reads_validate_each_location_once() {
        // The validation's cost, counted (OREC_LOADS): 100 passes over 100 cells, then another
        // transaction's commit to cell 100 makes the next read extend. The extension loads the
        // 100 entries' orecs and the read's own once more (the recheck); the writing commit loads
        // its 101 entries' orecs. Until WS-K71 this scan kept 72 028 entries, each loaded by both.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 101);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        scan(&mut tx, &tables, &heap, s, 100, 100);
        assert_eq!(tx.reads.len(), 100);
        let mut b = Record::new(2);
        let mut writer = b.tx();
        writer.write(&heap, cell(s, 100), int(7)).unwrap();
        writer.commit(&tables, &heap).unwrap();
        let (loads, read) = orec_loads(|| tx.read(&tables, &heap, cell(s, 100)));
        assert_eq!((read, loads), (Ok(int(7)), 101), "the extension");
        tx.write(&heap, cell(s, 0), int(8)).unwrap();
        let entries = tx.reads.len() as u64;
        let (loads, committed) = orec_loads(|| tx.commit(&tables, &heap));
        assert!(matches!(committed, Ok(Committed::Written { .. })));
        assert_eq!((entries, loads), (101, 101), "the commit's validation");
    }

    #[test]
    fn an_extension_records_without_allocating_at_a_spill_a_build_a_thaw_and_a_doubling() {
        // ADR-020 F.6 with the review of WS-K71: an extension reserves the entry and the index
        // its record may need (`ReadSet::reserve`) before `rv := s`, and records after it inside
        // a debug build's `NoAllocZone` (`Tx::accept`), which aborts at an allocation. Four
        // extensions: one displacing a way, listed in the spill with no index reserved (WS-K74);
        // one the full spill cannot take (the index built); one at a doubling (the index grown);
        // one after a thaw (the stale index built). Each reservation the record needs allocates;
        // without it the zone aborts the record.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let at = roots.oops.len();
        storages(&mut heap, &mut roots, 1, 200);
        let [(a, b), _] = colliding_pairs(&mut heap, &mut roots);
        let wide = roots.oops[at];
        let heap = &heap;
        // Another transaction's commit to `location`, so that the next read of it extends.
        let moved = |location: Location, value: i64| {
            let mut other = Record::new(99);
            let mut writer = other.tx();
            writer.write(heap, location, int(value)).unwrap();
            writer.commit(&tables, heap).unwrap();
        };
        let mut record = Record::new(1);
        let mut tx = record.tx();
        assert_eq!(tx.read(&tables, heap, a), Ok(int(0)));
        moved(b, 1);
        let rv = *tx.rv;
        assert_eq!(
            tx.read(&tables, heap, b),
            Ok(int(1)),
            "{b:?} listed beside {a:?}"
        );
        assert!(*tx.rv > rv, "an extension");
        assert_eq!(
            (tx.reads.len(), tx.reads.dedup, tx.reads.index.capacity()),
            (2, Dedup::Filter { spilled: 1 }, 0)
        );
        // The wide storage's cells in turn up to the first the full spill cannot take: at most
        // 64 ways and 8 listed entries, so within 71 cells beside a and b.
        let full = Dedup::Filter {
            spilled: SPILL as u8,
        };
        let overflow = (0..200)
            .find(|&i| {
                let way = dedup_way(heap, cell(wide, i));
                if tx.reads.dedup == full && tx.reads.filter[way] != EMPTY {
                    return true;
                }
                assert_eq!(tx.read(&tables, heap, cell(wide, i)), Ok(int(0)));
                false
            })
            .expect("the spill fills");
        assert!(overflow <= 71, "cell {overflow}");
        assert_eq!(tx.reads.index.capacity(), 0, "no index before it");
        moved(cell(wide, overflow), 2);
        let rv = *tx.rv;
        assert_eq!(tx.read(&tables, heap, cell(wide, overflow)), Ok(int(2)));
        assert!(*tx.rv > rv, "an extension");
        assert_eq!(tx.reads.dedup, Dedup::Indexed, "built at cell {overflow}");
        let built = tx.reads.index.len();
        assert_eq!(built, index_slots(tx.reads.len()));
        let mut next = overflow + 1;
        while 2 * (tx.reads.len() + 1) <= tx.reads.index.len() {
            assert_eq!(tx.read(&tables, heap, cell(wide, next)), Ok(int(0)));
            next += 1;
        }
        assert_eq!(tx.reads.index.len(), built, "full to half");
        moved(cell(wide, next), 3);
        let rv = *tx.rv;
        assert_eq!(tx.read(&tables, heap, cell(wide, next)), Ok(int(3)));
        assert!(*tx.rv > rv, "an extension");
        assert_eq!(tx.reads.index.len(), 2 * built, "doubled");
        let len = tx.reads.len();
        for location in [a, b].into_iter().chain((0..=next).map(|i| cell(wide, i))) {
            assert!(tx.read(&tables, heap, location).is_ok());
        }
        assert_eq!(tx.reads.len(), len, "each found again");
        // A set of four neighbouring cells, an exact filter and no index, frozen and thawed: the
        // extension's reservation allocates the index the record then builds.
        let mut record = Record::new(2);
        let mut tx = record.tx();
        for i in 16..20 {
            assert_eq!(tx.read(&tables, heap, cell(wide, i)), Ok(int(0)));
        }
        assert_eq!(
            (tx.reads.dedup, tx.reads.index.capacity()),
            (Dedup::Filter { spilled: 0 }, 0)
        );
        let frozen = FrozenReads::freeze(tx.reads).unwrap();
        frozen.thaw(tx.reads, usize::MAX).unwrap();
        assert_eq!((tx.reads.len(), tx.reads.dedup), (4, Dedup::Stale));
        moved(cell(wide, 20), 3);
        let rv = *tx.rv;
        assert_eq!(tx.read(&tables, heap, cell(wide, 20)), Ok(int(3)));
        assert!(*tx.rv > rv, "an extension");
        assert_eq!((tx.reads.len(), tx.reads.dedup), (5, Dedup::Indexed));
        for i in 16..21 {
            assert!(tx.read(&tables, heap, cell(wide, i)).is_ok());
        }
        assert_eq!(tx.reads.len(), 5, "each found again");
    }

    #[test]
    fn the_floor_records_a_location_again_after_clear_filter_and_truncate() {
        // ADR-028 C.2, D.4: broader Level 0's later segment records a location again in its own
        // range; the filter, the spill and the index answer only from the floor on, an exact
        // filter's set as an indexed one's. Eighty cells pass 64 ways and the spill's 8 (WS-K74).
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 80);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        scan(&mut tx, &tables, &heap, s, 2, 2);
        assert_eq!(
            (tx.reads.len(), tx.reads.dedup),
            (2, Dedup::Filter { spilled: 0 })
        );
        tx.reads.clear_filter();
        scan(&mut tx, &tables, &heap, s, 2, 2);
        assert_eq!(tx.reads.len(), 4, "recorded again above the floor, once");
        scan(&mut tx, &tables, &heap, s, 80, 2);
        assert_eq!((tx.reads.len(), tx.reads.dedup), (82, Dedup::Indexed));
        tx.reads.clear_filter();
        scan(&mut tx, &tables, &heap, s, 80, 3);
        assert_eq!(
            tx.reads.len(),
            162,
            "every cell again above the floor, once"
        );
        tx.reads.truncate(100);
        assert_eq!(
            (tx.reads.floor, tx.reads.dedup),
            (100, Dedup::Filter { spilled: 0 })
        );
        scan(&mut tx, &tables, &heap, s, 80, 2);
        assert_eq!(
            tx.reads.len(),
            180,
            "recorded again above the truncated floor"
        );
        let entries = tx.reads.entries();
        assert_eq!(
            entries[2..82],
            entries[100..],
            "the second segment's cells, in its order"
        );
    }

    // WS-K74: up to SPILL entries recorded into a way another entry holds are listed beside the
    // filter, which stays exact; the index is built only for the entry the full spill cannot take.

    /// Reads cells of `s` in turn from cell 0 through `tx` until its spill lists `spilled`
    /// entries, and answers the cells read; the filter stays exact, no index is built.
    fn fill_spill(
        tx: &mut Tx<'_>,
        tables: &SharedTables,
        heap: &SharedHeap,
        s: Oop,
        spilled: u8,
    ) -> Vec<Location> {
        let mut read = Vec::new();
        while tx.reads.dedup != (Dedup::Filter { spilled }) {
            let location = cell(s, read.len());
            assert_eq!(tx.read(tables, heap, location), Ok(int(0)), "{location:?}");
            read.push(location);
            assert!(
                matches!(tx.reads.dedup, Dedup::Filter { .. }),
                "{} cells listed fewer than {spilled}",
                read.len()
            );
        }
        read
    }

    /// The first cell of `s` from `from` on whose way the exact filter's set holds already: the
    /// next new cell the spill must take, or, with the spill full, the one that builds the index.
    fn displacing(reads: &ReadSet, heap: &SharedHeap, s: Oop, from: usize) -> usize {
        (from..)
            .find(|&i| reads.filter[dedup_way(heap, cell(s, i))] != EMPTY)
            .unwrap()
    }

    /// The cells the entries from `from` on name, in order; each a cell entry.
    fn cells_from(reads: &ReadSet, from: usize) -> Vec<Location> {
        reads.entries()[from..]
            .iter()
            .map(|entry| match *entry {
                ReadEntry::Cell { storage, index, .. } => cell(storage, index as usize),
                other => unreachable!("{other:?}"),
            })
            .collect()
    }

    /// Asserts that the entries from `from` on name exactly `locations`, each once.
    fn once_each(reads: &ReadSet, from: usize, locations: &[Location], what: &str) {
        let mut held = cells_from(reads, from);
        let mut wanted = locations.to_vec();
        let key = |l: &Location| (l.object().raw(), l.unit());
        held.sort_by_key(key);
        wanted.sort_by_key(key);
        assert_eq!(held, wanted, "{what}: one entry per location");
    }

    #[test]
    fn a_small_colliding_set_keeps_one_entry_per_location_without_an_index() {
        // The brief's first forcing test: cells read in turn until 8 of them were recorded into a
        // way another cell held — the spill full —, then re-read in turn, backwards and the
        // displaced ones alone, 100 times: one entry each, the filter exact, no index allocated;
        // a re-read of a listed cell finds it in the spill, a first read of a displacing cell is
        // listed there. A discard empties the spill with the filter.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 200);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        let read = fill_spill(&mut tx, &tables, &heap, s, SPILL as u8);
        assert!(read.len() > SPILL, "{} cells", read.len());
        let listed: Vec<Location> = tx.reads.spill.iter().map(|&k| read[k as usize]).collect();
        for (k, location) in tx.reads.spill.iter().zip(&listed) {
            let way = dedup_way(&heap, *location);
            assert_ne!(
                tx.reads.filter[way], *k,
                "{location:?} keeps out of its way"
            );
            assert_eq!(tx.reads.spill_mask & (1 << way), 1 << way);
        }
        for _ in 0..100 {
            for location in read.iter().chain(read.iter().rev()).chain(&listed) {
                assert_eq!(tx.read(&tables, &heap, *location), Ok(int(0)));
            }
        }
        once_each(tx.reads, 0, &read, "re-read");
        assert_eq!(
            (tx.reads.dedup, tx.reads.index.capacity()),
            (
                Dedup::Filter {
                    spilled: SPILL as u8
                },
                0
            ),
            "no index"
        );
        tx.discard();
        assert_eq!(
            (tx.reads.len(), tx.reads.dedup),
            (0, Dedup::Filter { spilled: 0 })
        );
        // The set read again after the discard lists its displaced cells afresh, the stale mask
        // and positions of the first attempt answering nothing.
        let again = fill_spill(&mut tx, &tables, &heap, s, SPILL as u8);
        assert_eq!(again, read);
        once_each(tx.reads, 0, &read, "after the discard");
    }

    #[test]
    fn the_spill_scan_compares_a_flagged_neighbour_and_answers_only_its_entry() {
        // The spill's scan compares one word's bytes at once (slice WS-K74): a position whose way
        // differs from the one asked in the lowest bit, just above a match, is flagged too and
        // must be compared, not answered. Stripes of ways w and w ^ 1 listed in turn — positions
        // w, w ^ 1, w —, each found again once; a stripe of way w not listed is recorded.
        let heap = heap_with(1);
        let stripe = |stripe: u32| ReadEntry::Stripe { stripe, version: 0 };
        let way = |s: u32| read_way(read_key(&heap, stripe(s)));
        let w = way(0);
        let of = |target: usize, n: usize| -> Vec<u32> {
            (1..).filter(|&s| way(s) == target).take(n).collect()
        };
        let (same, other) = (of(w, 3), of(w ^ 1, 2));
        let mut reads = ReadSet::new();
        let record = |reads: &mut ReadSet, s: u32| {
            let entry = stripe(s);
            reads
                .record(&heap, entry, read_key(&heap, entry), usize::MAX)
                .unwrap();
        };
        let listed = [0, other[0], same[0], other[1], same[1]];
        for _ in 0..4 {
            for s in listed {
                record(&mut reads, s);
            }
        }
        assert_eq!(
            (reads.len(), reads.dedup),
            (5, Dedup::Filter { spilled: 3 })
        );
        let ways: Vec<usize> = reads.spill[..3]
            .iter()
            .map(|&k| match reads.entries[k as usize] {
                ReadEntry::Stripe { stripe, .. } => way(stripe),
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(ways, [w, w ^ 1, w]);
        assert_eq!(
            reads.spill_ways >> 24,
            u64::MAX >> 24,
            "no way past the listed ones"
        );
        record(&mut reads, same[2]);
        assert_eq!(
            (reads.len(), reads.dedup),
            (6, Dedup::Filter { spilled: 4 })
        );
        record(&mut reads, same[2]);
        assert_eq!(reads.len(), 6);
    }

    #[test]
    fn a_free_position_of_the_spill_never_answers_with_its_stale_number() {
        // The review of WS-K74: past the listed entries a position's byte is 0xFF, which the scan
        // never flags, so the number left there from before the floor moved is never compared.
        // Stripes a, c and x of one way: before the floor a holds the way and c and x are listed
        // at positions 0 and 1; after it a and c again — c at position 0 —, and then x, whose old
        // number still sits at position 1, is new above the floor and recorded.
        let heap = heap_with(1);
        let stripe = |stripe: u32| ReadEntry::Stripe { stripe, version: 0 };
        let way = |s: u32| read_way(read_key(&heap, stripe(s)));
        let w = way(0);
        let same: Vec<u32> = (1..).filter(|&s| way(s) == w).take(2).collect();
        let (a, c, x) = (0, same[0], same[1]);
        let mut reads = ReadSet::new();
        let record = |reads: &mut ReadSet, s: u32| {
            let entry = stripe(s);
            reads
                .record(&heap, entry, read_key(&heap, entry), usize::MAX)
                .unwrap();
        };
        for s in [a, c, x] {
            record(&mut reads, s);
        }
        assert_eq!(reads.dedup, Dedup::Filter { spilled: 2 });
        let stale = reads.spill[1];
        reads.clear_filter();
        record(&mut reads, a);
        record(&mut reads, c);
        assert_eq!(
            (reads.len(), reads.dedup, reads.spill[1]),
            (5, Dedup::Filter { spilled: 1 }, stale),
            "x's old number left at the free position"
        );
        record(&mut reads, x);
        assert_eq!(
            (reads.len(), reads.dedup),
            (6, Dedup::Filter { spilled: 2 }),
            "x recorded above the floor"
        );
    }

    #[test]
    fn the_full_spill_switches_to_the_index_exact_on_both_sides() {
        // The switch: with the spill full, the next cell whose way is held builds the index over
        // every entry — named by their ways or listed —, and from then on the index answers.
        // Before and after it, re-reads of every cell keep one entry each; an outer attempt and a
        // member alike.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 200);
        let family = TestFamily::default();
        family.rv.store(read_version(), Ordering::SeqCst);
        let mut outer = Record::new(1);
        let mut member = Record::member(2, &family);
        for tx in [outer.tx(), member.view(&family, true)].iter_mut() {
            let mut read = fill_spill(tx, &tables, &heap, s, SPILL as u8);
            scan_all(tx, &tables, &heap, &read, 3);
            once_each(tx.reads, 0, &read, "before the switch");
            assert_eq!(tx.reads.index.capacity(), 0);
            // The next cell whose way is held, the cells before it left out.
            let over = displacing(tx.reads, &heap, s, read.len());
            assert_eq!(tx.read(&tables, &heap, cell(s, over)), Ok(int(0)));
            read.push(cell(s, over));
            assert_eq!(tx.reads.dedup, Dedup::Indexed, "built at cell {over}");
            assert_eq!(tx.reads.index.len(), index_slots(read.len()));
            read.extend((over + 1..over + 101).map(|i| cell(s, i)));
            scan_all(tx, &tables, &heap, &read, 3);
            once_each(tx.reads, 0, &read, "after the switch");
        }
    }

    /// One read of each of `locations` in turn — distinct, none recorded since the floor —, each
    /// adding exactly one entry, which names it: a false hit, which a later pass could repair
    /// unnoticed in the final entries, fails at the read that took it (the review of WS-K74).
    fn read_each_new(
        tx: &mut Tx<'_>,
        tables: &SharedTables,
        heap: &SharedHeap,
        locations: &[Location],
        what: &str,
    ) {
        for &location in locations {
            let n = tx.reads.len();
            assert_eq!(tx.read(tables, heap, location), Ok(int(0)), "{location:?}");
            assert_eq!(
                cells_from(tx.reads, n),
                [location],
                "{what}: a first read records {location:?}, once"
            );
        }
    }

    /// `passes` reads of each of `locations` in turn, every read answering 0.
    fn scan_all(
        tx: &mut Tx<'_>,
        tables: &SharedTables,
        heap: &SharedHeap,
        locations: &[Location],
        passes: usize,
    ) {
        for _ in 0..passes {
            for &location in locations {
                assert_eq!(tx.read(tables, heap, location), Ok(int(0)), "{location:?}");
            }
        }
    }

    #[test]
    fn a_truncate_or_a_floor_below_listed_entries_keeps_one_entry_each() {
        // The integrator's condition on the spill (WS-K74): wherever the set shrinks or the floor
        // moves, a listed number at or past the end never answers a hit and no live entry is lost.
        // A spill filled, then (a) `truncate` — broader Level 0's recovery of a segment, ADR-028
        // D.4 — to a length below half the listed entries, (b) `clear_filter` — a chain's issue,
        // ADR-028 C.2 — after a spill was filled above the floor, (c) `truncate` to 0 — the
        // chain's first segment recovered —, each time the same cells read again: the entries
        // below the floor stay as they were, and the ones from it on name each cell once. The
        // spill is emptied each time, so the re-reads list the cells afresh.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 200);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        let read = fill_spill(&mut tx, &tables, &heap, s, SPILL as u8);
        // (a) below the fifth listed entry: four listed numbers pass the end.
        let cut = tx.reads.spill[4] as usize;
        let kept = tx.reads.entries()[..cut].to_vec();
        tx.reads.truncate(cut);
        assert_eq!(
            (tx.reads.len(), tx.reads.floor, tx.reads.dedup),
            (cut, cut, Dedup::Filter { spilled: 0 })
        );
        read_each_new(&mut tx, &tables, &heap, &read, "after the truncate");
        scan_all(&mut tx, &tables, &heap, &read, 2);
        assert_eq!(tx.reads.entries()[..cut], kept, "below the floor unchanged");
        once_each(tx.reads, cut, &read, "after the truncate");
        assert_eq!(
            tx.reads.dedup,
            Dedup::Filter {
                spilled: SPILL as u8
            }
        );
        // (b) a floor above a full spill, and the same cells again.
        let floor = tx.reads.len();
        tx.reads.clear_filter();
        assert_eq!(
            (tx.reads.floor, tx.reads.dedup),
            (floor, Dedup::Filter { spilled: 0 })
        );
        read_each_new(&mut tx, &tables, &heap, &read, "above the moved floor");
        scan_all(&mut tx, &tables, &heap, &read, 2);
        once_each(tx.reads, floor, &read, "above the moved floor");
        // (c) the whole set recovered: no number of the full spill answers.
        tx.reads.truncate(0);
        assert!(tx.reads.is_empty());
        read_each_new(&mut tx, &tables, &heap, &read, "after a truncate to 0");
        scan_all(&mut tx, &tables, &heap, &read, 2);
        once_each(tx.reads, 0, &read, "after a truncate to 0");
        // (d) a truncate inside an indexed set: the floor empties the index's answers too.
        let more: Vec<Location> = (0..120).map(|i| cell(s, i)).collect();
        scan_all(&mut tx, &tables, &heap, &more, 1);
        assert_eq!(tx.reads.dedup, Dedup::Indexed);
        tx.reads.truncate(10);
        read_each_new(
            &mut tx,
            &tables,
            &heap,
            &more,
            "after an indexed set's truncate",
        );
        scan_all(&mut tx, &tables, &heap, &more, 1);
        once_each(tx.reads, 10, &more, "after an indexed set's truncate");
    }

    #[test]
    fn a_thaw_over_a_listed_set_rebuilds_the_index_and_keeps_one_entry_each() {
        // ADR-020 C.6 with WS-K74: a set whose spill lists entries is frozen — the set empty, the
        // spill with it — and thawed: the filter names none of the thawed entries and the spill is
        // not consulted; the stale index is rebuilt at the next miss, and the same cells read
        // again keep one entry each. A member's set the same way, and then a fold's R_est.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 200);
        let mut a = Record::new(1);
        let mut tx = a.tx();
        let read = fill_spill(&mut tx, &tables, &heap, s, 5);
        let frozen = FrozenReads::freeze(tx.reads).unwrap();
        assert_eq!(
            (tx.reads.len(), tx.reads.dedup),
            (0, Dedup::Filter { spilled: 0 })
        );
        frozen.thaw(tx.reads, usize::MAX).unwrap();
        assert_eq!((tx.reads.len(), tx.reads.dedup), (read.len(), Dedup::Stale));
        scan_all(&mut tx, &tables, &heap, &read, 3);
        assert_eq!(tx.reads.dedup, Dedup::Indexed);
        once_each(tx.reads, 0, &read, "after the thaw");
        // A thawed set whose re-reads a full spill would have answered: the first re-read misses
        // the empty filter, rebuilds the index and is found in it; a new cell after it is indexed.
        let mut b = Record::new(2);
        let mut tx = b.tx();
        let read = fill_spill(&mut tx, &tables, &heap, s, SPILL as u8);
        let frozen = FrozenReads::freeze(tx.reads).unwrap();
        frozen.thaw(tx.reads, usize::MAX).unwrap();
        let last = *read.last().unwrap();
        assert_eq!(tx.read(&tables, &heap, last), Ok(int(0)));
        assert_eq!(
            (tx.reads.len(), tx.reads.dedup),
            (read.len(), Dedup::Indexed)
        );
        let mut all = read.clone();
        all.push(cell(s, read.len()));
        scan_all(&mut tx, &tables, &heap, &all, 2);
        once_each(tx.reads, 0, &all, "a new cell after the thaw");
    }

    #[test]
    fn a_member_at_its_bound_answers_exhausted_and_records_nothing_with_a_spill() {
        // ADR-020 F.6 with WS-K74, near the bound through the test hook `MEMBER_BOUND`: a member
        // whose set holds the bound's entries, some listed, re-reads each of them — listed ones
        // through the spill — without exhaustion; a new cell, of a held way (the spill's push)
        // or of a free one, answers `Conflict::Exhausted` and records nothing, the spill as it
        // was. With the spill full, the read that would build the index is refused the same way,
        // no index allocated; one more entry of bound lets it build.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 200);
        let family = TestFamily::default();
        family.rv.store(read_version(), Ordering::SeqCst);
        let mut member = Record::member(1, &family);
        let mut tx = member.view(&family, true);
        let read = fill_spill(&mut tx, &tables, &heap, s, 3);
        let bound = read.len();
        MEMBER_BOUND.with(|b| b.set(Some(bound)));
        let exhausted = Err(ModeFault::Conflict(Conflict::Exhausted));
        let next = read.len();
        let held = displacing(tx.reads, &heap, s, next);
        let free = (next..)
            .find(|&i| tx.reads.filter[dedup_way(&heap, cell(s, i))] == EMPTY)
            .unwrap();
        let before = (tx.reads.entries().to_vec(), tx.reads.dedup, tx.reads.spill);
        scan_all(&mut tx, &tables, &heap, &read, 3);
        for i in [held, free] {
            assert_eq!(tx.read(&tables, &heap, cell(s, i)), exhausted, "cell {i}");
        }
        assert_eq!(
            (tx.reads.entries().to_vec(), tx.reads.dedup, tx.reads.spill),
            before,
            "nothing recorded"
        );
        // The spill full at the bound: the index's build is refused, nothing allocated.
        MEMBER_BOUND.with(|b| b.set(None));
        let mut full = Record::member(2, &family);
        let mut tx = full.view(&family, true);
        let read = fill_spill(&mut tx, &tables, &heap, s, SPILL as u8);
        let over = displacing(tx.reads, &heap, s, read.len());
        MEMBER_BOUND.with(|b| b.set(Some(read.len())));
        assert_eq!(tx.read(&tables, &heap, cell(s, over)), exhausted);
        assert_eq!(
            (tx.reads.len(), tx.reads.dedup, tx.reads.index.capacity()),
            (
                read.len(),
                Dedup::Filter {
                    spilled: SPILL as u8
                },
                0
            )
        );
        scan_all(&mut tx, &tables, &heap, &read, 2);
        MEMBER_BOUND.with(|b| b.set(Some(read.len() + 1)));
        assert_eq!(tx.read(&tables, &heap, cell(s, over)), Ok(int(0)));
        assert_eq!(tx.reads.dedup, Dedup::Indexed);
        let mut all = read;
        all.push(cell(s, over));
        scan_all(&mut tx, &tables, &heap, &all, 2);
        once_each(tx.reads, 0, &all, "at the bound");
        MEMBER_BOUND.with(|b| b.set(None));
    }

    #[test]
    fn a_fold_joins_retained_reads_without_duplicating_the_thawed_ones() {
        // ADR-020 C.6 with WS-K71: R_P is thawed back — the index stale until the next miss — and
        // R_est recorded after it through the same key, so a cell the parent and a member both
        // read keeps one entry, and a re-read after the fold finds it.
        let _clock = shared::clock_lock();
        let mut heap = layered_heap();
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storages(&mut heap, &mut roots, 1, 4)[0];
        let mut parent = Record::new(1);
        scan(&mut parent.tx(), &tables, &heap, s, 3, 1);
        let family = TestFamily::admitted(&mut parent);
        assert!(parent.reads.is_empty());
        assert_eq!(parent.reads.filter, [EMPTY; READ_FILTER_WAYS]);
        let mut member = Record::member(2, &family);
        let mut tx = member.view(&family, true);
        for i in 1..4 {
            assert_eq!(tx.read(&tables, &heap, cell(s, i)), Ok(int(0)));
        }
        family.establish(&heap, &member);
        let rv = family.rv_now();
        let mut delta = family.delta.lock().unwrap();
        parent
            .tx()
            .fold(&heap, (&family.redo, &family.reads), &mut delta, rv, |_| {
                false
            })
            .unwrap();
        assert_eq!(parent.reads.len(), 4, "cells 0 to 3 once each");
        assert_eq!(parent.reads.dedup, Dedup::Indexed);
        scan(&mut parent.tx(), &tables, &heap, s, 4, 2);
        assert_eq!(parent.reads.len(), 4, "re-reads find their entries");
    }

    // The model-based fuzz of the WS-K74 review (ADR-019 D.3 as the slice amends it): reads,
    // extensions, floors, truncates, clears, freezes and thaws in random order over pools of
    // stripes clustered on a few filter ways, so that spills, overflows and index builds happen;
    // after every step the entries equal a model's — each location once since the floor, the ones
    // below it unchanged —, and the filter, the spill and the index hold their invariants. The
    // seed count keeps `cargo test` within a second or two; `MT_SPILL_FUZZ_SEEDS` raises it (the
    // review ran 40 000).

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

    fn fuzz_stripe(stripe: u32) -> ReadEntry {
        ReadEntry::Stripe { stripe, version: 0 }
    }

    /// The set against the model `m` with floor `f`: the entries equal; while the filter is exact,
    /// every way names an entry of its own way since the floor, every listed number is an entry
    /// since the floor whose way its byte and the mask hold, the free bytes are 0xFF, and every
    /// entry since the floor is named or listed; while indexed, the index finds every one.
    fn fuzz_check(reads: &ReadSet, heap: &SharedHeap, m: &[ReadEntry], f: usize, ctx: &str) {
        assert_eq!(reads.entries, m, "{ctx}: entries");
        assert_eq!(reads.floor, f, "{ctx}: floor");
        let n = m.len();
        match reads.dedup {
            Dedup::Filter { spilled } => {
                let s = usize::from(spilled);
                assert!(s <= SPILL);
                for (w, &k) in reads.filter.iter().enumerate() {
                    if k != EMPTY {
                        assert!((f..n).contains(&(k as usize)), "{ctx}: way {w} names {k}");
                        assert_eq!(read_way(read_key(heap, m[k as usize])), w, "{ctx}: way");
                    }
                }
                let mut mask = 0u64;
                for p in 0..s {
                    let k = reads.spill[p] as usize;
                    assert!(
                        (f..n).contains(&k),
                        "{ctx}: spill {p} names {k} (floor {f})"
                    );
                    let w = read_way(read_key(heap, m[k]));
                    let byte = (reads.spill_ways >> (8 * p)) & 0xFF;
                    assert_eq!(byte as usize, w, "{ctx}: byte {p}");
                    assert_ne!(reads.filter[w], EMPTY, "{ctx}: a listed way is named");
                    mask |= 1 << w;
                }
                if s > 0 {
                    assert_eq!(reads.spill_mask, mask, "{ctx}: mask");
                    for p in s..SPILL {
                        let byte = (reads.spill_ways >> (8 * p)) & 0xFF;
                        assert_eq!(byte, 0xFF, "{ctx}: free byte {p}");
                    }
                }
                for (k, &entry) in m.iter().enumerate().skip(f) {
                    let named = reads.filter[read_way(read_key(heap, entry))] as usize == k;
                    let listed = reads.spill[..s].iter().any(|&j| j as usize == k);
                    assert!(named || listed, "{ctx}: entry {k} neither named nor listed");
                }
            }
            Dedup::Indexed => {
                for (k, &entry) in m.iter().enumerate().skip(f) {
                    match reads.find(entry, read_key(heap, entry)) {
                        Ok(j) => assert_eq!(m[j as usize], entry, "{ctx}: index"),
                        Err(_) => panic!("{ctx}: entry {k} missing from the index"),
                    }
                }
            }
            Dedup::Stale => {}
        }
    }

    #[test]
    fn the_read_set_matches_a_model_under_random_reads_floors_and_thaws() {
        let heap = heap_with(1);
        let way_of = |s: u32| read_way(read_key(&heap, fuzz_stripe(s)));
        let mut by_way: Vec<Vec<u32>> = vec![Vec::new(); READ_FILTER_WAYS];
        for s in 0..40_000u32 {
            by_way[way_of(s)].push(s);
        }
        // Steps that met each case: an overflow's build, a full spill, a partial one, an index, a
        // truncate below a listed entry, a stale index.
        let mut met = [0u64; 6];
        for seed in 1..=fuzz_seeds(2000) {
            let mut rng = FuzzRng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
            let nways = [1usize, 2, 3, 5, 8, 16, 64][rng.below(7)];
            let ways: Vec<usize> = (0..nways).map(|_| rng.below(READ_FILTER_WAYS)).collect();
            let pool: Vec<u32> = (0..2 + rng.below(80))
                .map(|_| {
                    let w = ways[rng.below(ways.len())];
                    by_way[w][rng.below(by_way[w].len().min(400))]
                })
                .collect();
            let mut reads = ReadSet::new();
            let mut m: Vec<ReadEntry> = Vec::new();
            let mut f = 0usize;
            for step in 0..400 {
                let ctx = format!("seed {seed} step {step}");
                let before = reads.dedup;
                let op = rng.below(100);
                if op < 70 {
                    let e = fuzz_stripe(pool[rng.below(pool.len())]);
                    let key = read_key(&heap, e);
                    let limit = if rng.below(10) == 0 {
                        m.len() + rng.below(2)
                    } else {
                        usize::MAX
                    };
                    let present = m[f..].contains(&e);
                    if !present && rng.below(4) == 0 {
                        // An extension: `reserve`, then a record that allocates nothing.
                        let icap = reads.index.capacity();
                        let reserved = reads.reserve(key, limit);
                        if m.len() >= limit {
                            assert_eq!(reserved, Err(Conflict::Exhausted), "{ctx}");
                            fuzz_check(&reads, &heap, &m, f, &ctx);
                            continue;
                        }
                        reserved.unwrap();
                        if let Dedup::Filter { spilled } = before
                            && (reads.filter[read_way(key)] == EMPTY
                                || usize::from(spilled) < SPILL)
                        {
                            assert_eq!(reads.index.capacity(), icap, "{ctx}: index reserved");
                        }
                        let room = (
                            reads.entries.as_ptr(),
                            reads.entries.capacity(),
                            reads.index.as_ptr(),
                            reads.index.capacity(),
                        );
                        reads.record(&heap, e, key, limit).unwrap();
                        let after = (
                            reads.entries.as_ptr(),
                            reads.entries.capacity(),
                            reads.index.as_ptr(),
                            reads.index.capacity(),
                        );
                        assert_eq!(after, room, "{ctx}: the record allocated");
                        m.push(e);
                    } else {
                        let recorded = reads.record(&heap, e, key, limit);
                        if present {
                            assert_eq!(recorded, Ok(()), "{ctx}");
                        } else if m.len() >= limit {
                            assert_eq!(recorded, Err(Conflict::Exhausted), "{ctx}");
                        } else {
                            assert_eq!(recorded, Ok(()), "{ctx}");
                            m.push(e);
                        }
                    }
                } else if op < 76 {
                    reads.clear_filter();
                    f = m.len();
                } else if op < 84 {
                    let len = rng.below(m.len() + 3);
                    if let Dedup::Filter { spilled } = reads.dedup
                        && reads.spill[..usize::from(spilled)]
                            .iter()
                            .any(|&k| k as usize >= len)
                    {
                        met[4] += 1;
                    }
                    reads.truncate(len);
                    m.truncate(len);
                    f = m.len();
                } else if op < 87 {
                    reads.clear();
                    m.clear();
                    f = 0;
                } else if op < 92 {
                    let frozen = FrozenReads::freeze(&mut reads).unwrap();
                    assert!(reads.is_empty(), "{ctx}");
                    frozen.thaw(&mut reads, usize::MAX).unwrap();
                    f = 0;
                } else {
                    // Everything since the floor read again: nothing recorded.
                    for &e in &m[f..] {
                        reads
                            .record(&heap, e, read_key(&heap, e), usize::MAX)
                            .unwrap();
                    }
                }
                if before
                    == (Dedup::Filter {
                        spilled: SPILL as u8,
                    })
                    && reads.dedup == Dedup::Indexed
                {
                    met[0] += 1;
                }
                match reads.dedup {
                    Dedup::Filter { spilled } if usize::from(spilled) == SPILL => met[1] += 1,
                    Dedup::Filter { spilled } if spilled > 0 => met[2] += 1,
                    Dedup::Indexed => met[3] += 1,
                    Dedup::Stale => met[5] += 1,
                    Dedup::Filter { .. } => {}
                }
                fuzz_check(&reads, &heap, &m, f, &ctx);
            }
        }
        assert!(met.iter().all(|&n| n > 0), "every case met: {met:?}");
    }

    /// What a watcher's signals saw ([`watched`]): the cell's orec and value at each.
    type Seen = Arc<std::sync::Mutex<Vec<(Orec, Oop)>>>;

    /// Slice WS-K89 (`crate::watch`): a watcher of cell `index` of `s` whose signals record what a
    /// reader woken by each would read at that moment — the cell's orec and value.
    fn watched(heap: &Heap, s: Oop, index: usize) -> (Arc<crate::watch::tests::Recorder>, Seen) {
        let recorder = crate::watch::tests::Recorder::new();
        // Room reserved: the probe runs inside a store's allocation-free step (D.6).
        let seen = Arc::new(std::sync::Mutex::new(Vec::with_capacity(8)));
        drop(seen.lock().unwrap());
        let shared_heap = Arc::clone(heap.shared());
        let log = Arc::clone(&seen);
        *recorder.probe.lock().unwrap() = Some(Box::new(move || {
            let orec = shared::load_orec(&shared_heap, s, index).unwrap();
            let value = shared_heap.slot_seqcst(s, so::value_slot(index));
            log.lock().unwrap().push((orec, value));
        }));
        crate::watch::watch(heap, s, index, 1, recorder.weak());
        (recorder, seen)
    }

    #[test]
    fn every_store_path_of_a_cell_reaches_the_choke_point_once_the_value_is_visible() {
        // Slice WS-K89 (`crate::watch`, "The choke point"; ADR-019's note of the slice): the six
        // paths that store a cell's value — an ordinary write, a grant holder's write, a commit,
        // Level 0's release, a fold in place, a rollback's undo — each announce it once, after the
        // value is visible: the reader a signal wakes reads the new value and no held orec. Had a
        // path signalled before its release, that reader would have met the hold or the old value,
        // looked again at nothing new and waited: the wake lost.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let tables = SharedTables::new();
        let s = storage(&mut heap, &mut roots, 6);
        let watchers: Vec<_> = (0..6).map(|i| watched(&heap, s, i)).collect();
        let check = |i: usize, path: &str, expected: Oop, granted: bool| {
            let (recorder, seen) = &watchers[i];
            assert_eq!(recorder.count(), 1, "{path}: one announcement");
            let (orec, value) = seen.lock().unwrap()[0];
            assert_eq!(
                value, expected,
                "{path}: the new value is visible at the signal"
            );
            match orec {
                Orec::Unlocked(_) => assert!(!granted, "{path}"),
                Orec::Granted(_) => assert!(granted, "{path}: a grant's cell stays granted"),
                Orec::TxLocked(_) => panic!("{path}: signalled before the release"),
                Orec::Lent(_) => panic!("{path}: nothing lent is written so"),
            }
            assert_eq!(
                crate::watch::unannounced(),
                0,
                "{path}: nothing left unannounced"
            );
        };
        // 1. An ordinary write.
        shared::write_cell(&heap, s, 0, int(10)).unwrap();
        check(0, "write_cell", int(10), false);
        // 2. A grant holder's write in place.
        set_orec(&heap, s, 1, Orec::Granted(3));
        shared::write_granted_cell(&heap, s, 1, int(11)).unwrap();
        check(1, "write_granted_cell", int(11), true);
        set_orec(&heap, s, 1, Orec::Unlocked(0));
        // 3. A commit.
        let mut a = Record::new(1);
        let mut tx = a.tx();
        tx.write(&heap, cell(s, 2), int(12)).unwrap();
        assert!(matches!(
            tx.commit(&tables, &heap),
            Ok(Committed::Written { .. })
        ));
        check(2, "commit", int(12), false);
        // 4. Level 0's release of a segment.
        let mut b = Record::new(2);
        let mut tx = b.tx();
        tx.write(&heap, cell(s, 3), int(13)).unwrap();
        let end = tx.redo.len();
        assert_eq!(tx.release_level0(&tables, &heap, 0..end, 0..0), Ok(1));
        check(3, "release_level0", int(13), false);
        // 5. A fold's entry applied in place.
        let entry = RedoEntry {
            location: cell(s, 4),
            value: int(14),
            unit: None,
            hash: heap.ident_hash(s),
            shadows: EMPTY,
            locked: 0,
        };
        write_in_place(&heap, &entry);
        check(4, "write_in_place", int(14), false);
        // 6. A rollback's undo (`mt-interp`'s `replay_undo` calls it).
        shared::restore_value(&heap, s, 5, int(15));
        check(5, "restore_value", int(15), false);
        for (recorder, _) in &watchers {
            crate::watch::unwatch_all(1, &recorder.weak());
        }
    }

    #[test]
    fn a_store_nobody_watches_signals_nobody_and_a_withdrawn_watch_ends() {
        // Slice WS-K89: a cell's watcher is signalled for its own cell or, registered for every
        // cell, for each; a withdrawn registration is signalled no more.
        let _clock = shared::clock_lock();
        let mut heap = heap_with(1);
        let mut roots = RootSet::new();
        let s = storage(&mut heap, &mut roots, 3);
        let (one, _) = watched(&heap, s, 1);
        let every = crate::watch::tests::Recorder::new();
        crate::watch::watch(&heap, s, crate::watch::ANY_CELL, 2, every.weak());
        shared::write_cell(&heap, s, 0, int(1)).unwrap();
        shared::write_cell(&heap, s, 1, int(2)).unwrap();
        assert_eq!((one.count(), every.count()), (1, 2));
        crate::watch::unwatch(&heap, s, 1, 1, &one.weak());
        shared::write_cell(&heap, s, 1, int(3)).unwrap();
        assert_eq!((one.count(), every.count()), (1, 3), "withdrawn");
        assert_eq!(crate::watch::watched_by(2, &every.weak()), 1);
        crate::watch::unwatch_all(2, &every.weak());
        assert_eq!(crate::watch::watched_by(2, &every.weak()), 0);
        shared::write_cell(&heap, s, 2, int(4)).unwrap();
        assert_eq!(every.count(), 3);
        assert_eq!(crate::watch::unannounced(), 0);
    }
}
