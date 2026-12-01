//! The measuring feature `interp-stats`, its counters (the engine plan's step J0, the
//! administrator's decision D163; slice WS-J0A; never shipped): where the interpreter's steps go
//! by count — sends and the method cache, primitives, activations and returns, allocations, the
//! store site of ADR-033 B, the polls and safepoints — so that J0's division of an average step's
//! time among dispatch, sends, returns, barriers, primitives, allocation, polls and the method
//! cache has its counts beside the samples. `mt_interp::interp_stats` adds the counts by opcode,
//! by primitive and by send site, and writes the report under `MANYTALK_INTERP_STATS`.
//!
//! **Timing is never read from this build**: every count is a relaxed atomic add on a counter
//! shared by every thread. The counts are the program's, not the code's: a layout changes none.
//! The default build compiles none of this module and none of its hooks (`#[cfg]` on each).

use std::sync::atomic::{AtomicU64, Ordering};

/// The counters of the measuring build, by their index in [`NAMES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Counter {
    /// A bytecode executed by an interpreter step (`exec::step` after its decode); a step that
    /// is undone (the attention word, the chain's switch) and executed again counts twice.
    Bytecodes,
    /// A step of a native continuation frame (`Interpreter::step_native`).
    NativeSteps,
    /// A `sendSpecial` answered by its SmallInteger or identity fast path, no send made.
    SpecialFast,
    /// A `sendSpecial` whose fast path declined: an ordinary send follows.
    SpecialSlow,
    /// A send of a `send` or `superSend` bytecode (after its poll and safepoint).
    BytecodeSends,
    /// Every send that reaches `Interpreter::send_at` — the bytecodes', a special selector's
    /// fallback, a native frame's, a primitive's re-dispatch (`perform:`, a block's `value`
    /// fallback), `doesNotUnderstand:` and `mustBeBoolean`.
    Sends,
    /// A lookup that hit the method cache.
    CacheHits,
    /// A lookup that missed it: the class chain walked and the entry filled.
    CacheMisses,
    /// A send that found no method (`doesNotUnderstand:` sent).
    DoesNotUnderstand,
    /// A method activation (`activate_method`): a frame pushed for a compiled method's body.
    MethodActivations,
    /// A block activation: a frame pushed for a closure's or a safe callable's body.
    BlockActivations,
    /// A primitive called by a send.
    PrimitiveCalls,
    /// A primitive that failed: the method's body runs instead.
    PrimitiveFailures,
    /// A primitive that parked its process.
    PrimitiveParks,
    /// A frame left by a local return (`returnMethod`, `returnBlock`: `return_from_top`).
    LocalReturns,
    /// An unwind (`Interpreter::unwind`): a non-local return, a cancellation, an exception's
    /// unwinding.
    Unwinds,
    /// A `Context` materialised for a frame (its temporaries moved into the heap).
    ContextsMaterialised,
    /// A closure created (`createBlock`).
    ClosuresCreated,
    /// An object allocated by a mutator (the heap's allocation, whatever its origin).
    Allocations,
    /// The words of those objects, headers included.
    AllocatedWords,
    /// A call of the store site (ADR-033 B.1): a physical store of an oop slot by a mutator.
    StoreSite,
    /// A load of the worker's attention word at a send or a backward jump (ADR-011 A.2).
    AttentionPolls,
    /// A safepoint's cancellation check (§8.2–8.3) at a send or a backward jump.
    Safepoints,
    /// A quantum: a call of `Interpreter::run_for`.
    Quanta,
    /// An access through the barrier by an instruction of its own (`pushReceiverVariable`,
    /// `store[Pop]ReceiverVariable`, `pushGlobal`, `store[Pop]Global`); the rest of the barrier's
    /// checks come from primitives and the runtime.
    BytecodeBarrierAccesses,
    /// A step's fetch that located its frame's bytecodes object (slice WS-T0): the object had no
    /// valid place among the interpreter's known ones (`mt_interp`'s `fetch::CodePlaces`).
    CodeLocates,
}

/// Counters.
pub const COUNTERS: usize = Counter::CodeLocates as usize + 1;

/// The counters' names in the report, by index.
pub const NAMES: [&str; COUNTERS] = [
    "bytecodes",
    "native_steps",
    "special_fast",
    "special_slow",
    "bytecode_sends",
    "sends",
    "cache_hits",
    "cache_misses",
    "does_not_understand",
    "method_activations",
    "block_activations",
    "primitive_calls",
    "primitive_failures",
    "primitive_parks",
    "local_returns",
    "unwinds",
    "contexts_materialised",
    "closures_created",
    "allocations",
    "allocated_words",
    "store_site",
    "attention_polls",
    "safepoints",
    "quanta",
    "bytecode_barrier_accesses",
    "code_locates",
];

static COUNTS: [AtomicU64; COUNTERS] = [const { AtomicU64::new(0) }; COUNTERS];

/// Counts one event.
#[inline]
pub fn count(counter: Counter) {
    COUNTS[counter as usize].fetch_add(1, Ordering::Relaxed);
}

/// Counts `n` events.
#[inline]
pub fn add(counter: Counter, n: u64) {
    COUNTS[counter as usize].fetch_add(n, Ordering::Relaxed);
}

/// Every counter's total.
pub fn totals() -> [u64; COUNTERS] {
    let mut out = [0u64; COUNTERS];
    for (total, counter) in out.iter_mut().zip(&COUNTS) {
        *total = counter.load(Ordering::Relaxed);
    }
    out
}

/// Zeroes every counter (a test's start).
pub fn reset() {
    for counter in &COUNTS {
        counter.store(0, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_follow_the_counters() {
        assert_eq!(NAMES.len(), COUNTERS);
        assert_eq!(NAMES[Counter::Bytecodes as usize], "bytecodes");
        assert_eq!(
            NAMES[Counter::BytecodeBarrierAccesses as usize],
            "bytecode_barrier_accesses"
        );
        assert_eq!(NAMES[Counter::CodeLocates as usize], "code_locates");
        let before = totals()[Counter::StoreSite as usize];
        count(Counter::StoreSite);
        add(Counter::StoreSite, 2);
        assert!(totals()[Counter::StoreSite as usize] >= before + 3);
    }
}
