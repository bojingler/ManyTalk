//! The store site of ADR-033 B (the owner's decision D101; slice WS-Z0): the one function every
//! store of an oop slot passes, compiled to nothing in every shipped build.
//!
//! # The contract (ADR-033 B.1 to B.8)
//!
//! - **Every path** (B.1): the three physical stores of an oop slot call it —
//!   [`SharedHeap::set_slot`], [`SharedHeap::set_slot_seqcst`] and a
//!   [`SharedHeap::compare_exchange_slot`] that takes —, and through them every store B.1's table
//!   lists: the interpreter's, the primitives' and the runtime's bookkeeping, the copying
//!   primitives slot by slot, the shared locations' versioned protocol and a commit's write-back
//!   and in-place writes (`mt_authority`'s `tm.rs`, `write_back` and `write_in_place`), the
//!   exchanges, a rollback's restoring stores, the boot's builder and the values' descriptors. Not
//!   a store it sees: an allocation's fills, headers, byte and word accesses, the collector's own
//!   stores inside a stop, and the orecs (SmallIntegers) the versioned protocol writes through
//!   [`crate::PointerBody`] (B.8's exemption).
//! - **Its inputs** (B.2): the holder, already located — its space and its body's word index in
//!   hand —, the slot's index, the new value, and how the old value is read: a plain store's word
//!   loaded relaxed, a sequentially consistent store's loaded SeqCst, a compare-exchange's the
//!   word it found. The old value is loaded only inside a body that needs it, never by the
//!   shipped no-op. No worker handle: the paths that hold only `&SharedHeap` (`write_back`, the
//!   versioned writes) reach it as the others do, and an out-of-line path reaches its worker's
//!   buffer through a thread-local set in `Heap::register_idle_thread`, never in `attach` (B.4).
//! - **Where it runs**: before a plain or SeqCst store, while the old word is in place, and after
//!   a compare-exchange that took. Both of an interpreter's records and the store complete before
//!   the worker's next safepoint, which is all a stop-the-world reader of them needs (B.4).
//! - **Its halves** (B.3, B.6): a post-write young check (the holder and the new value) and a
//!   pre-write half for a concurrent marker (the old value, for every holder) have their place
//!   here and no body: zoning is not decided (ADR-033 F) and the marker is parked (D93). A zone or
//!   a marker adds a body, not a site.
//! - **The range form** (B.5): a run of stores into one holder means what this site means for
//!   each slot. No bulk oop store exists in the runtime today (the copying primitives and a
//!   rollback store slot by slot through this site, which meets the contract); the image's load is
//!   one range over the loaded words, which records nothing because no young object exists at
//!   load ([`SharedHeap::loaded_range`], where the bypass test's first interval begins).
//! - **The no-op** (B.8): an `#[inline(always)]` function whose whole body is behind features no
//!   shipped build enables — the census's store hook (`gc-census`, ADR-031 I.2, moved here
//!   unchanged) and the bypass test's recorder (`barrier-verify`, `crate::barrier_verify`).
//!   Default builds compile it to nothing: their `__TEXT,__text` is the base's byte for byte
//!   (ADR-033's notes of slice WS-Z0).
//!
//! # What J0 takes (B.9)
//!
//! The predicate of B.3 (record when the new value is a reference into the young zone and the
//! holder is not in it), both halves (the pre-write one for every holder, B.6), the young zone's
//! bounds as constants of the heap the compiled code serves, the out-of-line call's interface
//! (B.7) and what it may not do (B.4: allocate, reach a safepoint or poll, collect, take a lock a
//! collection's leader can hold, call Smalltalk, unwind, change the stored word), the range form
//! for compiled bulk stores (B.5), and every reference store emitted through one code-generation
//! helper, which compiles to nothing while this site is a no-op. The elisions allowed: a store
//! into a holder the same compiled region allocated with no GC point between, while every
//! allocation is young; a store of an immediate known as such; no other without §4.10's verified
//! construction. The bypass test (`barrier-verify`) runs with compiled code too.

use mt_core::Oop;

use crate::space::View;
use crate::{DomainId, SharedHeap, StoreForm};

/// How the site reads the word a store overwrites (ADR-033 B.2), only inside a body that needs it.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(feature = "gc-census"), allow(dead_code))]
pub(crate) enum Overwritten {
    /// A plain store's (`set_slot`): the word loaded relaxed, before the store.
    Relaxed,
    /// A sequentially consistent store's (`set_slot_seqcst`): the word loaded SeqCst, before the
    /// store.
    SeqCst,
    /// A compare-exchange's that took (`compare_exchange_slot`): the word it found.
    Exchanged(Oop),
}

impl SharedHeap {
    /// The store site (ADR-033 B.1 to B.8; the module's documentation): the store of `value` into
    /// slot `index` of `holder`, whose body begins at word `body` of `space`, the old word read as
    /// `old` says, by a worker running `domain`. Called by the three physical stores of an oop
    /// slot, its arguments already in registers; its body is behind features no shipped build
    /// enables but for ADR-037's post-write half in form `F` (C.3, F.3; slice WS-Y2), which
    /// [`Unengaged`](crate::Unengaged)'s form compiles to nothing, so that the off twins' stores
    /// are the shipped no-op's.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    #[cfg_attr(not(feature = "gc-census"), allow(unused_variables))]
    pub(crate) fn store_site<F: StoreForm>(
        &self,
        holder: Oop,
        space: View<'_>,
        body: usize,
        index: usize,
        value: Oop,
        old: Overwritten,
        domain: DomainId,
    ) {
        // ADR-031 I.2 (measuring build `gc-census`): a store a barrier would see, with the word it
        // overwrites — the census's store hook, moved here unchanged (ADR-033 B.8).
        #[cfg(feature = "gc-census")]
        {
            let (old, path) = match old {
                Overwritten::Relaxed => (
                    Oop::from_raw(space.load(body + index)),
                    crate::gc_census::Path::Plain,
                ),
                Overwritten::SeqCst => (
                    Oop::from_raw(
                        space.words[body + index].load(std::sync::atomic::Ordering::SeqCst),
                    ),
                    crate::gc_census::Path::SeqCst,
                ),
                Overwritten::Exchanged(old) => (old, crate::gc_census::Path::Cas),
            };
            crate::gc_census::store(self, holder, index, old, value, path);
        }
        // ADR-037 C.3 (slice WS-Y2): the post-write half in form `F`, before the store that
        // publishes `value` — nothing in `Unengaged`'s form, the predicate in `Engaged`'s, one
        // test of the switch first in `ByFlag`'s.
        self.local_half::<F>(holder, value, domain);
        // ADR-033 B.8 (test build `barrier-verify`): the bypass test's recorder, the slot's word
        // in its space. A holder in space 3 (ADR-037 A.4) is not recorded: the interval's
        // snapshot is the active space's, so its word would mark the active space's word at the
        // same index — hiding a bypass there — and, the stores into local objects being most of a
        // `--low-latency` run's and its global stops few, fill the worker's log until the
        // interval overflows (slice WS-Y5's check on 6cee240d: worker 0's log lost 238 212
        // records past its 4 194 304, the verifier's abort). The local space's own check
        // (`MANYTALK_LOCAL_VERIFY`) covers its objects.
        #[cfg(feature = "barrier-verify")]
        if !self.in_space3(holder) {
            crate::barrier_verify::record(self, body + index);
        }
        // The measuring build `interp-stats` (slice WS-J0A; ADR-033 B.9's input to J0): the call.
        #[cfg(feature = "interp-stats")]
        crate::interp_stats::count(crate::interp_stats::Counter::StoreSite);
    }

    /// The range form of the store site for the image's load (ADR-033 B.5): the loaded words
    /// `first..first + count` of the active space, stored by the loader's relocation, which records
    /// nothing because no young object exists at load. Its whole body is behind a feature no
    /// shipped build enables: in the test build `barrier-verify` the snapshot the first interval
    /// is compared with.
    #[inline(always)]
    #[cfg_attr(not(feature = "barrier-verify"), allow(unused_variables))]
    pub(crate) fn loaded_range(&self, first: usize, count: usize) {
        #[cfg(feature = "barrier-verify")]
        self.barrier_verify_snapshot(first + count, 0);
    }
}
