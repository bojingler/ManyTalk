//! **The sliding compaction** (ADR-034 A; slice WS-RC1; spec §28.4, §28.5, §29, §29.1): a full
//! collection that compacts the active semispace in place instead of copying it into the other
//! one, so that a heap needs its live words and its side tables (2.2 % of the carved words, A.3)
//! where a copy needs twice the live words. Run where [`crate::HeapConfig::compaction`] says so —
//! `--gc-compact always` (B.1), every full and requested collection; an image's save and the
//! count-up's scratch heap still copy (A.8) — in the copy's round (`Heap::lead`), the world
//! stopped, by the leader and the helpers that take the seats of its job through the heap's
//! `JobSlot`: the stopped workers first, then the copy threads (ADR-032 B; A.1).
//!
//! **Four phases** (A.1), each a run of ADR-032's job — private stacks, donation deques, a
//! phase's end by the busy word (A.3) —, the serial steps between them on the leader (A.6):
//!
//! 1. **Mark** (A.2). Discarded chunks' objects get a forwarding header with address 0, as the
//!    copy gives them; the symbol table's array is marked with its slots untraced. The roots'
//!    **first visit** ([`Visit::Mark`]) marks every oop it is handed and writes nothing back. A
//!    thread claims an object by an atomic or of the bit of its first word in a **bitmap of live
//!    words**; the claimer **settles its header** — a deferred key's waiters released under the
//!    index's mutex, its true H1 written back, its GC mark cleared (the review's B1) — and pushes
//!    it, or leaves it claimed when its stack is full (**64 Ki items**, a judgement). A thread
//!    scans an object once, its claim of the H1 word's bit decides who; the scanner sets the bits
//!    of the object's other words, writes the object's end into the record of every region whose
//!    start lies inside it (A.2's first objects, the review's m1), notes its H1 tag for the census
//!    and visits its slots — a large pointer object's in pieces of 256, a piece that finds the
//!    stack full visited at once (the review's M2) —, a slot into a discarded chunk cleared to
//!    `nil` (§28.4). A phase that left claimed objects unpushed is followed by **a rescan** that
//!    walks the chunks' objects by their headers and scans every claimed, unscanned one, until none
//!    overflows. Then the ephemeron roots, the weak policy, the ephemerons' fixpoint by the bitmap
//!    (A.2: a key's state its bit, the leftovers the keys whose bit is clear), the symbol table
//!    settled in place — a large one in a phase of its own, its slots shared by the threads
//!    (`gc::SymbolPass`; ADR-038 H (d), slice WS-S3) — and the weak pass in place, as the
//!    copy runs them (A.6).
//! 2. **Summary** (A.3). Per region of [`REGION_WORDS`] its live words (popcounts) and per block of
//!    [`BLOCK_WORDS`] the live words before it in its region, by stripes of regions in parallel;
//!    each region's destination D(r) by an exclusive prefix sum (the stripes' totals scanned on the
//!    leader, the regions filled in parallel), so that **new(A) = D(r) + offset(b) + popcount(bits
//!    of b below A)**, with no forwarding word. Then on the leader the dense prefix, the regions
//!    below the first dead word, exact (question 5), and **the plan**, one sweep over the regions'
//!    records ([`plan_slides`]; A.4, since slice WS-RC6 as the administrator's decision D132
//!    amended it): the regions each waits for, the range each unblocks, and each region's chain of
//!    waits, **a region whose chain would pass [`SHADOW_CAP`] made a shadow** where its write
//!    range fits a buffer of two regions.
//! 3. **Slide** (A.4). The roots' **second visit** ([`Visit::Rewrite`]) on the leader before any
//!    slide starts — each oop mapped once, a discarded chunk's object to `nil`, an oop of the
//!    semispace to new(oop), its bit asserted in every build (A.3's guard) —, the two visits'
//!    records compared in every build (A.5, A.9), the named ephemeron roots' oops mapped, the
//!    `IdTable` rekeyed and the chunk table rebuilt (A.6, A.7). Then the regions slide in the order
//!    their waits allow: a region's objects in address order, each moved down to new(A) and each
//!    of its reference slots rewritten from the tables alone; a large object moved whole, its slots
//!    rewritten in pieces pushed as work; a region that finishes lowers the counts of those it
//!    unblocks and pushes those that reach zero. The dense prefix's regions move nothing. **A
//!    shadow** (D132) is taken, lowest first, by a thread with no other work and a free buffer of
//!    the shadow pool: it slides into the buffer, waiting for none, and unblocks the regions above
//!    it; once its own waits are done it is copied back (`Job::copy_back`), its objects past a
//!    piece rewritten in pieces after, and the buffer goes back to the pool. A shadow whose waits
//!    end before a thread takes it slides in place, as without shadows; one thread never takes a
//!    buffer. So the plan's chains are at most about the cap and two, and **with a buffer for
//!    each copy thread the run's chain of waits** — a buffer's reuse among its waits — **is about
//!    n ÷ T + k** for n regions slid at T threads (the integrator's ruling on the independent
//!    review's M1: the cap bounds the plan; the pool's size bounds the run). The words shadowed
//!    are copied twice. A region whose write range passes two regions (a large object's) is never
//!    shadowed, so a run of such regions still chains: each step one object's move, its slots
//!    rewritten in pieces off the chain.
//! 4. **Install**. No flip: the top lowered to the live words, the chunk table and the `IdTable`
//!    installed, the ephemeron roots settled, the census's hooks, the rule's threshold, the
//!    statistics; the bitmap and the regions' first-object records cleared by the job (see the
//!    departure below); in the test builds the roots' **third visit** ([`Visit::Read`]).
//!
//! **One layout at any thread count** (A.8): every survivor in address order from the base, chunk
//! by chunk, with no gap — a function of the heap before the collection and of reachability.
//! `crate::slide_oracle`, the serial compaction of the tests, gives the same heap word for word.
//!
//! **A panic aborts** (A.9; `or_abort`): from the first cleared slot on the heap is neither the
//! old one nor the new, at any thread count.
//!
//! **The side tables** (`SideTables`; A.3, C.4): the bitmap (one bit per word and one word more),
//! the block offsets (16 bits per block) and the region records (32 bytes since slice WS-RC6), 352
//! bytes per region of 16 KiB, and since slice WS-RC6 the shadow pool beside them, a buffer of two
//! regions for each copy thread the heap may run with — the start's count or the most a run-time
//! setting takes, whichever is more —, at most a 128th of its memory ([`shadow_buffers`]); made at
//! the heap's first compaction, the three over the semispace's reservation's share: off Windows'
//! reservation arm four zeroed allocations backed as touched; on the arm (slice WS-RC3; A.9, C.4)
//! four reservations of their own, nothing committed, the tables' share of the carved words and the
//! pool whole committed ahead of each compaction's mark (`SideTables::take_up`); under
//! `--zeroed-semispaces` four zeroed allocations committed whole. A refusal — of the tables, or on
//! the arm of that commit, whose pages are then given back — leaves the compaction impossible: the
//! collection copies within its reservation, the round at the copying bound (C.4; slice WS-RC2,
//! `SharedHeap::side_tables_refused`). Since slice WS-RC2 they are held while the heap compacts
//! alone, and given back on `auto`'s return, after a requested compaction and after any collection
//! that leaves the heap copying: since slice WS-RC2c, on macOS and Linux, by giving the pages of
//! their share in use back and keeping the tables, the next compaction taking back what it uses
//! (C.5; `SideTables`' documentation says what each table holds between compactions and why a page
//! given back may hold its words' values or zero); on the arm by decommitting every page and
//! keeping the reservations (slice WS-RC3); elsewhere — under `--zeroed-semispaces` and in the
//! measuring build `zeroed-semispaces` — and where the system refuses the give-back, by freeing
//! them, as WS-RC2 did everywhere (`SharedHeap::give_back_side_tables`).
//!
//! **A departure, said here** (A.6's last row): the bitmap and the first-object records are
//! cleared by the job's threads at the compaction's end, inside its pause, not between rounds by
//! copy thread 0; the side tables' pages between rounds are WS-RC2's (F.1).

use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use mt_core::{Branch, Format, Header0, Oop};

use crate::SharedHeap;
use crate::census::{FIRST_CENSUSED_TAG, TagCensus};
use crate::ephemeron::{self, EphemeronIndex, EphemeronRootTable, Waiter};
use crate::gc::{
    Cause, KeyState, Readings, Roots, SettledSlots, SymbolPass, SymbolTable, Visit,
    WeakPolicySource,
};
use crate::gc_par::Helpable;
use crate::handshake::{Backoff, WorkerSlot};
use crate::roots::{RootRecord, TEST_BUILD};
use crate::rule::Method;
use crate::space::{Chunk, Space, View};
use crate::weak::{self, DefaultWeakPolicy, LoadPolicy, WeakPolicy, WeakTreatment};

/// A.3's region: 2 048 words, 16 KiB (a judgement E.2 reads at 512 and 8 192).
#[cfg(not(feature = "compact-regions"))]
pub const REGION_WORDS: usize = 2048;

/// A.3's region in the measuring build `compact-regions` (ADR-034 E.2's `compact` row; slice
/// WS-P10.1; never shipped): `MANYTALK_COMPACT_REGION_WORDS` as the build was compiled, a power of
/// two from 512 to 8 192 words, 2 048 when it was unset (so that `--all-features` builds the
/// shipped size). The shipped build has no such knob: its region is a constant.
#[cfg(feature = "compact-regions")]
pub const REGION_WORDS: usize = region_words(option_env!("MANYTALK_COMPACT_REGION_WORDS"));

/// [`REGION_WORDS`] from the measuring build's variable, checked at compile time: 512 to 8 192
/// words keep a region's offsets within the records' 16 bits.
#[cfg(feature = "compact-regions")]
const fn region_words(text: Option<&str>) -> usize {
    let Some(text) = text else { return 2048 };
    let bytes = text.as_bytes();
    let mut words = 0usize;
    let mut i = 0;
    while i < bytes.len() {
        assert!(
            bytes[i].is_ascii_digit(),
            "MANYTALK_COMPACT_REGION_WORDS is a whole number of words"
        );
        words = words * 10 + (bytes[i] - b'0') as usize;
        i += 1;
    }
    assert!(
        words.is_power_of_two() && words >= 512 && words <= 8192,
        "MANYTALK_COMPACT_REGION_WORDS is a power of two from 512 to 8 192"
    );
    words
}

/// A.3's block: 64 words, one bitmap word.
pub const BLOCK_WORDS: usize = 64;

/// The blocks of a region.
const REGION_BLOCKS: usize = REGION_WORDS / BLOCK_WORDS;

/// A.2's bound of a thread's marking stack: 64 Ki items, 1 MiB (a judgement, E.2's `shapes`).
pub const MARK_STACK_ITEMS: usize = 64 << 10;

/// Slots of a pointer object visited, or rewritten, as one piece (ADR-032 A.3's, A.2's and
/// A.4's): a larger body is cut into such pieces, so that a wide object's slots spread over the
/// threads.
const PIECE: usize = 256;

/// Slots below which a range is not split in two for an idle thread.
const SPLIT_MIN: usize = 128;

/// The regions of one stripe of the summary and the clear (1 MiB of heap, 16 KiB of bitmap).
const STRIPE_REGIONS: usize = 64;

/// The words of chunks one item of a rescan walks, at least (128 Ki words, 1 MiB).
const RESCAN_WORDS: usize = 128 << 10;

/// A region record's first object when no marked object starts in it.
const NO_FIRST: u16 = u16::MAX;

/// **D132's cap k** (ADR-034 A.4 as amended 2026-11-21; slice WS-RC6), in regions: a region whose
/// chain of waits would pass it slides into a shadow, a buffer of its own, and the chain above it
/// starts again at one, so that every chain of the plan is at most about k + 2. 256, from WS-RC5's
/// what-ifs over the `switch` and `compact` rows' heaps: at 256 every chain read 257 or 258 where
/// it read up to 35 456, with 3 to 529 regions shadowed and 0.01 to 1.07 M words copied twice; at
/// 64 the chains read 65 or 66 with about four times the shadows and 2.5 times the words. A chain
/// of 258 regions at one thread's rate (0.33 to 0.56 ms per live MiB, WS-P10.2) is about 1.4 to
/// 2.3 ms, and the worst slide read, 35 456 regions, then offers about 137 chains' worth of
/// parallel work, past the 15 threads the slide's bandwidth already bounds (a judgement).
pub const SHADOW_CAP: usize = 256;

/// A shadow's buffer, in words: two regions, the longest write range a shadow may have (D132), so
/// that a large object's region, whose write range holds the object, is never shadowed.
pub const SHADOW_BUFFER_WORDS: usize = 2 * REGION_WORDS;

/// **The shadow pool's bound** (ADR-034 A.3, A.4 and C.1 as amended 2026-11-21; slice WS-RC6, the
/// integrator's ruling on the independent review's M1): the pool holds at most one 128th of the
/// heap's memory, its ceiling (or its fixed size, or its reservation), in buffers of
/// [`SHADOW_BUFFER_WORDS`]; at most 0.8 % of it.
pub const SHADOW_POOL_SHARE: usize = 128;

/// **The shadow pool's buffers** (ADR-034 A.4 as amended; the integrator's ruling on the review's
/// M1 and the re-check's m1): one for each copy thread the heap may run with (`threads`, at least
/// one: the start's count or the most a run-time setting takes, whichever is more,
/// `HeapConfig::shadow_pool_words`), at most [`SHADOW_POOL_SHARE`]'s share of `words`, the heap's
/// memory, and at most `MAX_SHADOW_BUFFERS` (4 095). A buffer is held from its shadow's take to its
/// copy back, which waits about [`SHADOW_CAP`] regions for the segment below; with a buffer for
/// every thread the slides of as many segments run at once, so that the run's chain of waits is
/// about n ÷ T + k regions for n regions slid at T threads, where fewer buffers leave it about n ÷
/// (B + 1). None below 128 buffers' words (4 MiB of a heap of 2 048-word regions), whose
/// compactions cannot have a chain past the cap. Made with the side tables, a table of its own
/// beside theirs, and counted, committed and given back with them (`SideTables`); C′ reserves it
/// ([`compacting_bound_words`]).
pub fn shadow_buffers(threads: usize, words: usize) -> usize {
    threads
        .clamp(1, crate::MAX_COPY_THREADS as usize)
        .min(words / SHADOW_POOL_SHARE / SHADOW_BUFFER_WORDS)
        .min(MAX_SHADOW_BUFFERS)
}

/// The most buffers one compaction's pool holds: the shadow state's twelve bits of buffer.
const MAX_SHADOW_BUFFERS: usize = (1 << 12) - 1;

/// A region's shadow state (`Region::shadow`; D132): its kind in the top three bits, a flag that
/// its buffer holds an object past a piece, the buffer in the low twelve. `NONE` for a region the
/// plan did not make a shadow.
const SHADOW_KIND: u16 = 7 << 13;
/// The buffer holds an object of more than [`PIECE`] slots, rewritten after the copy back.
const SHADOW_LARGE: u16 = 1 << 12;
/// The buffer's index.
const SHADOW_BUFFER: u16 = (1 << 12) - 1;
/// Not a shadow.
const NONE: u16 = 0;
/// A shadow of the plan, not yet taken: it waits for a thread with no other work and a buffer.
const PLANNED: u16 = 1 << 13;
/// Taken with a buffer, its slide into the buffer running.
const TAKEN: u16 = 2 << 13;
/// Its slide into the buffer done; A.4's waits not yet.
const SLID: u16 = 3 << 13;
/// A.4's waits done; its slide into the buffer not yet.
const READY: u16 = 4 << 13;
/// A.4's waits ended before a thread took it: it slides in place, waiting as without shadows.
const IN_PLACE: u16 = 5 << 13;
/// Copied back.
const COPIED: u16 = 6 << 13;

/// The test builds' poison of the side tables' words a compaction writes before it reads them
/// (`Job::clear`; ADR-034 C.5, slice WS-RC2c): a block offset or first object past every region's
/// words and not [`NO_FIRST`], waits never reached and ranges past every list, a destination past
/// every semispace.
#[cfg(any(test, feature = "heap-verify"))]
const POISON_16: u16 = 0x7E7E;
#[cfg(any(test, feature = "heap-verify"))]
const POISON_32: u32 = 0x7E7E_7E7E;
#[cfg(any(test, feature = "heap-verify"))]
const POISON_WORD: usize = 0x7E7E_7E7E_7E7E;

/// A phase word's busy count, its low 16 bits (ADR-032 A.3, `gc_par`'s).
const BUSY_MASK: u64 = 0xFFFF;
/// One more registered thread in a phase word (bits 16 to 31).
const REGISTERED_ONE: u64 = 1 << 16;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Which full collections compact (ADR-034 B.1; `--gc-compact`, `MANYTALK_GC_COMPACT`): the
/// heap's [`crate::HeapConfig::compaction`]. C is the ceiling, C′ the ceiling less the side tables
/// ([`compacting_bound_words`], C.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Compaction {
    /// None: every collection copies (the heap before ADR-034, the threshold's bound C/2);
    /// `RuntimeDiagnostics collectGarbageCompacting` copies too (B.4).
    Never,
    /// Those whose copy fails B.2's test, at each full collection's start in touched pages (the
    /// default since slice WS-RC2), under the threshold's bound C′ from the start (B.3: the
    /// administrator's decision D116; slice WS-RC2d, where `auto` took the meaning of the retired
    /// measuring setting `budget`). Its pages follow the copying bound (B.2, C.5): while E's
    /// threshold lies within it the heap copies and keeps ADR-032's pages; from the pause that
    /// places the threshold past it (the switch) until a copy places it within again (the return)
    /// the idle semispace is given back and the side tables kept. A heap without a ceiling, or held
    /// by `--heap-fixed`, always copies.
    #[default]
    Auto,
    /// Every full collection, requested ones included; an image's save and the count-up's scratch
    /// heap copy (A.8), and where the side tables are refused the collection copies where B.2's
    /// test passes (C.4). The bound C′, the pages a compacting heap's from the start.
    Always,
}

impl Compaction {
    /// The setting a word names (`never`, `auto`, `always`), as `--gc-compact` and
    /// `MANYTALK_GC_COMPACT` spell it.
    pub fn parse(word: &str) -> Option<Compaction> {
        match word.trim() {
            "never" => Some(Compaction::Never),
            "auto" => Some(Compaction::Auto),
            "always" => Some(Compaction::Always),
            _ => None,
        }
    }

    /// The setting's word.
    pub fn name(self) -> &'static str {
        match self {
            Compaction::Never => "never",
            Compaction::Auto => "auto",
            Compaction::Always => "always",
        }
    }

    /// Whether the threshold's bound is C′ from the start (`auto` since D116, `always`; B.1's
    /// table), not `never`'s C/2.
    pub(crate) fn bound_is_compacting(self) -> bool {
        match self {
            Compaction::Never => false,
            Compaction::Auto | Compaction::Always => true,
        }
    }

    /// Whether B.2's test chooses the method at each full collection's start (`auto`).
    pub(crate) fn tests_the_copy(self) -> bool {
        self == Compaction::Auto
    }

    /// The setting as one byte, for the setting in force (`gc::RuleCell`; slice WS-E10.2).
    pub(crate) fn code(self) -> u8 {
        match self {
            Compaction::Never => 0,
            Compaction::Auto => 1,
            Compaction::Always => 2,
        }
    }

    /// The setting [`code`](Self::code) encodes.
    pub(crate) fn from_code(code: u8) -> Compaction {
        match code {
            0 => Compaction::Never,
            2 => Compaction::Always,
            _ => Compaction::Auto,
        }
    }
}

/// C′ in words for a ceiling of `ceiling` words and a shadow pool of `pool` words (ADR-034 C.1, as
/// amended 2026-11-21 by slice WS-RC6): (C − P) × 16 384 ÷ 16 736 — the threshold and its side
/// tables (A.3's 352 bytes per region of 16 KiB) within the ceiling less the pool, all counted in
/// the ceiling's unit, the heap's memory. The pool is at most one 128th of the ceiling
/// ([`shadow_buffers`]), so C′ is at least about 0.971 C, about 0.979 C where the pool is small
/// against it (15 threads' 480 KiB at the release machine's 32 GiB).
pub fn compacting_bound_words(ceiling: usize, pool: usize) -> usize {
    let per_region = (REGION_WORDS * 8) as u128;
    let tables = (REGION_BLOCKS * 10 + size_of::<Region>()) as u128;
    let bound = (ceiling.saturating_sub(pool) as u128) * per_region / (per_region + tables);
    usize::try_from(bound).unwrap_or(usize::MAX)
}

/// Runs `f`, the part of a compaction that `who` runs, and **aborts the process when it panics**
/// (ADR-034 A.9, ADR-032 A.3's policy): from the first cleared slot on, the heap is neither the old
/// one nor the new, and every other thread of the job waits for a phase's end that the unwinding
/// thread would never give. The message names the panic, written by a write that cannot panic (as
/// `gc_par::or_abort`'s, whose message speaks of a copy). In the unit tests a seeded defect's
/// one-thread compaction may unwind instead ([`unwind_here`]), so that its check's panic is read.
pub(crate) fn or_abort<R>(who: &str, f: impl FnOnce() -> R) -> R {
    #[cfg(test)]
    if UNWIND.with(std::cell::Cell::get) {
        return f();
    }
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(payload) => {
            let message = payload
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
                .unwrap_or("a panic without a message");
            let _ = writeln!(
                std::io::stderr(),
                "mt-heap: a compaction's {who} panicked: {message}; from its first cleared slot on \
                 the heap is neither the old one nor the new, so the process aborts (ADR-034 A.9)"
            );
            std::process::abort();
        }
    }
}

#[cfg(test)]
thread_local! {
    /// A one-thread compaction this thread leads unwinds on a panic instead of aborting (the
    /// seeded defects' tests; [`unwind_here`]).
    static UNWIND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The seeded defect of the compactions this thread leads.
    static DEFECT: std::cell::Cell<Option<Defect>> = const { std::cell::Cell::new(None) };
    /// The ready regions this thread's compactions slide highest first (the adversarial order).
    static ADVERSARIAL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The marking stack's bound of the compactions this thread leads (a tiny one in the tests).
    static STACK_BOUND: std::cell::Cell<usize> = const { std::cell::Cell::new(MARK_STACK_ITEMS) };
    /// The side tables of the compactions this thread leads are refused (the tests of C.4).
    static REFUSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The test build's own checks after the compactions this thread leads are quiet — the third
    /// visit's walk of the compacted chunks and the heap verifier —, so that a seeded defect's heap
    /// reaches the layout oracle's comparison ([`quiet_here`]).
    static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// D132's cap of the compactions this thread leads ([`shadow_cap_here`]).
    static CAP: std::cell::Cell<usize> = const { std::cell::Cell::new(SHADOW_CAP) };
    /// A pool of so many buffers of its own for the compactions this thread leads, in place of the
    /// side tables' share ([`shadow_buffers_here`]).
    static BUFFERS: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    /// The compactions this thread leads take every shadow they can before other work
    /// ([`eager_here`]).
    static EAGER: std::cell::Cell<Eager> = const { std::cell::Cell::new(Eager::Off) };
    /// What the last compaction this thread led planned and did with its shadows
    /// ([`last_slide`]).
    static LAST_SLIDE: std::cell::RefCell<Option<SlideReadings>> =
        const { std::cell::RefCell::new(None) };
}

/// What a compaction planned and did with its shadows (D132; the tests, [`last_slide`]).
#[cfg(test)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SlideReadings {
    /// The plan's answers.
    pub(crate) plan: PlanReadings,
    /// The run's chain of waits (`Run`; the review's M1).
    pub(crate) run_chain: usize,
    /// The pool's buffers lent.
    pub(crate) buffers: usize,
    /// The shadows slid into a buffer, each copied back once.
    pub(crate) buffered: usize,
    /// The shadows slid in place, their waits done before a buffer was taken.
    pub(crate) in_place: usize,
    /// The compaction's threads, the leader's among them (slice WS-K84).
    pub(crate) threads: usize,
    /// For each thread that ran in the slide's phase, its seat (the leader's 0) and the most
    /// regions the others slid while it took no step — before its first, between two (a slide, a
    /// copy back, a turn of its idle wait), or after its last —, by seat (slice WS-K84 and its
    /// re-review). The run's chain of n ÷ T + k presumes the T threads at the slide side by side,
    /// which a machine whose processors are all busy may not grant: a thread it stops for a while
    /// misses the slides of the others meanwhile, and one that never ran in the phase has no entry.
    pub(crate) stalls: Vec<(usize, usize)>,
    /// For each thread that slid, its seat, the regions it slid and the nanoseconds its slides
    /// took, by seat (slice WS-K84's re-review): whether the threads slid alike.
    pub(crate) rates: Vec<(usize, usize, u64)>,
    /// The most regions one thread slid.
    pub(crate) busiest: usize,
    /// The threads that slid a region.
    pub(crate) sliders: usize,
}

/// Sets D132's cap of the compactions this thread leads (the tests), or [`SHADOW_CAP`].
#[cfg(test)]
pub(crate) fn shadow_cap_here(cap: usize) {
    CAP.with(|c| c.set(cap));
}

/// Gives the compactions this thread leads a pool of `buffers` buffers of their own in place of
/// the side tables' share (the tests: a small heap's share holds none), or the share again.
#[cfg(test)]
pub(crate) fn shadow_buffers_here(buffers: Option<usize>) {
    BUFFERS.with(|b| b.set(buffers));
}

/// The tests' eager orders of the shadows' take (D132): a one-thread compaction, which otherwise
/// slides every shadow in place, then slides its shadows into buffers.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Eager {
    /// The job's order: a thread takes a shadow when it has no other work.
    #[default]
    Off,
    /// A thread takes every shadow it can before its other work and slides it at once, so that a
    /// copy back pushed too soon overwrites what the regions below have yet to read.
    First,
    /// A thread takes every shadow it can before its other work and slides it behind that work, so
    /// that the regions below finish first, its copy back returns its buffer and the next shadow
    /// takes it.
    Behind,
}

/// Has the compactions this thread leads take their shadows in the eager order `eager` (the
/// tests).
#[cfg(test)]
pub(crate) fn eager_here(eager: Eager) {
    EAGER.with(|e| e.set(eager));
}

/// What the last compaction this thread led planned and did with its shadows (the tests).
#[cfg(test)]
pub(crate) fn last_slide() -> Option<SlideReadings> {
    LAST_SLIDE.with(|l| l.borrow().clone())
}

/// Quiets the test build's own checks after the compactions this thread leads (the third visit's
/// walk of the compacted chunks, the heap verifier), so that a seeded defect is shown to the layout
/// oracle (the review's m1); the roots' records are still compared.
#[cfg(test)]
pub(crate) fn quiet_here(on: bool) {
    QUIET.with(|q| q.set(on));
}

/// Whether the test build's own checks after a compaction are quiet ([`quiet_here`]; never outside
/// the unit tests).
#[cfg(any(test, feature = "heap-verify"))]
pub(crate) fn checks_quiet() -> bool {
    #[cfg(test)]
    {
        QUIET.with(std::cell::Cell::get)
    }
    #[cfg(not(test))]
    false
}

/// Has the system refuse the side tables of the compactions this thread leads, or not (the tests of
/// C.4's refusal; the integrator's ruling on the review's m1).
#[cfg(test)]
pub(crate) fn refuse_side_tables_here(on: bool) {
    REFUSE.with(|r| r.set(on));
}

/// Has the one-thread compactions this thread leads unwind on a panic instead of aborting (the
/// tests of the seeded defects, whose checks panic inside the compaction).
#[cfg(test)]
pub(crate) fn unwind_here(on: bool) {
    UNWIND.with(|u| u.set(on));
}

/// A seeded defect of the compaction (ADR-034 E.4's table; the tests), each of which a named check
/// must catch.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Defect {
    /// Every region that waits for others counts one wait short: it may slide before them.
    WaitsOneShort,
    /// The slide leaves the first reference slot whose target moved as it was.
    SlotNotRewritten,
    /// The mark visit's visitor clears a root into a discarded chunk to `nil`.
    MarkClearsDiscardedRoot,
    /// The rewrite visit's visitor leaves a root into a discarded chunk as it was.
    RewriteKeepsDiscardedRoot,
    /// A deferred key's claim leaves its threaded H1 in place.
    KeyH1NotRestored,
    /// A deferred key's claim leaves its GC mark set.
    KeyMarkNotCleared,
    /// A piece of a large object that finds the stack full is dropped.
    PieceDropped,
    /// The dense prefix is one region too high.
    DensePrefixTooHigh,
    /// The scanner of an object over three or more regions writes its end into the first two
    /// regions' records only.
    FirstObjectMissed,
    /// Discarded chunks' objects are not forwarded to address 0 first, so they are marked.
    DiscardedMarked,
    /// The weak pass keeps dead referents.
    DeadWeakKept,
    /// A deferred key's claim releases none of its waiters.
    EphemeronNotReleased,
    /// The bitmap is not cleared after the compaction.
    BitmapNotCleared,
    /// The regions' first-object records are not cleared after the compaction (slice WS-RC2c).
    StartNotCleared,
    /// A phase that overflowed is not followed by a rescan.
    RescanSkipped,
    /// The `IdTable`'s rekeying drops its first entry.
    IdDropped,
    /// The chunk table's rebuild drops every label.
    LabelLost,
    /// The pieces of a large object's slots after the first are not rewritten.
    PiecesNotRewritten,
    /// A shadow's slide pushes its copy back at its end, its waits not awaited (D132).
    ShadowNotJoined,
    /// A shadow's buffer goes back to the pool at its slide's end, before its copy back (D132).
    BufferReleasedEarly,
}

/// Seeds `defect` into the compactions this thread leads, or none (the tests).
#[cfg(test)]
pub(crate) fn seed_defect(defect: Option<Defect>) {
    DEFECT.with(|d| d.set(defect));
}

/// Has the compactions this thread leads slide the ready region highest first (the adversarial
/// order of E.4: a missing wait then overwrites deterministically).
#[cfg(test)]
pub(crate) fn adversarial_here(on: bool) {
    ADVERSARIAL.with(|a| a.set(on));
}

/// Sets the marking stack's bound of the compactions this thread leads (the tests' tiny stack).
#[cfg(test)]
pub(crate) fn stack_bound_here(items: usize) {
    STACK_BOUND.with(|b| b.set(items.max(1)));
}

/// The words of `space` one operation borrows (ADR-027 B.1 (ii)): nothing is carved during a
/// compaction, so one view serves its whole stop (A.9). The install lowers the top by a carve of
/// the live words (`Space::lower_top`), after the last slide; the test builds' third visit takes a
/// view of its own after it.
fn view(space: &Space) -> View<'_> {
    #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
    {
        space
    }
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    {
        space.view()
    }
}

// SAFETY: a region record holds naturally aligned atomic integers alone (`repr(C)`, its padding
// no value), each valid at zero: zeroed it is valid, and a page given back leaves each of its
// atomics its value or zero (`mt_platform::Atomics`; ADR-034 C.5, slice WS-RC2c).
unsafe impl mt_platform::Atomics for Region {}

/// One side table's elements as the tables hold them: off Windows' reservation arm a zeroed
/// allocation (`try_zeroed`), on it a [`Table`].
#[cfg(any(not(windows), feature = "zeroed-semispaces"))]
type Storage<T> = Box<[T]>;

/// One side table's elements as the tables hold them on the arm: a [`Table`].
#[cfg(all(windows, not(feature = "zeroed-semispaces")))]
type Storage<T> = Table<T>;

/// One side table on Windows' reservation arm (ADR-034 A.9, C.4, C.5; slice WS-RC3): a
/// reservation of its own over the semispace's reservation's share (`mt_platform::ReservedTable`),
/// committed ahead of a compaction's mark up to the share of the words it covers, touched ahead
/// between rounds with a commit first, and decommitted when the heap gives the tables back
/// (`Reservation::decommit_from`, D94's `VirtualFree`); or, under `--zeroed-semispaces`
/// (`HeapConfig::zeroed_semispaces`, ADR-027 B.2), a zeroed allocation committed whole when made,
/// as that switch's semispaces are (C.4), freed when given back; or, for a table of no elements —
/// the shadow pool of a heap under 128 buffers' words ([`shadow_buffers`]) —, nothing at all: a
/// reservation of no bytes is refused (`mt_platform::ReservedTable::new`), and the tables would
/// never be made (slice WS-K35, found by slice WS-W1).
#[cfg(all(windows, not(feature = "zeroed-semispaces")))]
enum Table<T: mt_platform::Atomics> {
    Reserved(mt_platform::ReservedTable<T>),
    Plain(Box<[T]>),
    /// No elements: nothing reserved, committed or given back.
    Empty,
}

#[cfg(all(windows, not(feature = "zeroed-semispaces")))]
impl<T: mt_platform::Atomics> Table<T> {
    /// `n` elements: reserved, none committed, where `plain` is false — at most `limit` of them
    /// committable in the tests of a refused commit ([`side_commit_limit_here`]) —; a zeroed
    /// allocation of them where it is true; [`Table::Empty`] for none, whatever `plain` says
    /// (slice WS-K35). `None` when the system refuses a reservation or an allocation.
    fn new(n: usize, plain: bool, limit: Option<usize>) -> Option<Table<T>> {
        if n == 0 {
            return Some(Table::Empty);
        }
        if plain {
            return try_zeroed(n).map(Table::Plain);
        }
        let reserved = match limit {
            Some(limit) => mt_platform::ReservedTable::with_commit_limit(n, limit),
            None => mt_platform::ReservedTable::new(n),
        };
        reserved.ok().map(Table::Reserved)
    }

    /// The elements reserved (or allocated; the tests).
    #[cfg(test)]
    fn len(&self) -> usize {
        match self {
            Table::Reserved(table) => table.len(),
            Table::Plain(table) => table.len(),
            Table::Empty => 0,
        }
    }

    /// The elements committed: an allocation's whole (ADR-034 C.6, the heap's commit charge).
    fn committed(&self) -> usize {
        match self {
            Table::Reserved(table) => table.committed(),
            Table::Plain(table) => table.len(),
            Table::Empty => 0,
        }
    }

    /// The elements a compaction or a touch may reach: the committed prefix, or the whole
    /// allocation. Borrowed once for a compaction's stop ([`SideTables::view`]).
    #[inline]
    fn lent(&self) -> &[T] {
        match self {
            Table::Reserved(table) => table.committed_elements(),
            Table::Plain(table) => table,
            Table::Empty => &[],
        }
    }

    /// Commits the first `n` elements (at most the table's) unless they are: whether they are
    /// committed. An allocation is committed whole.
    fn commit_to(&self, n: usize) -> bool {
        match self {
            Table::Reserved(table) => table.commit_to(n.min(table.len())).is_ok(),
            Table::Plain(_) | Table::Empty => true,
        }
    }

    /// Decommits every committed element and answers the bytes the system took back — 0 for
    /// [`Table::Empty`], which keeps the tables —; `None` where it cannot — an allocation, or a
    /// decommit the system refused —, for the caller to free the tables
    /// (`SharedHeap::give_back_side_tables`).
    ///
    /// # Safety
    ///
    /// `mt_platform::ReservedTable::decommit_from`'s contract, from the call until the elements
    /// are committed again: no slice this table lent ([`lent`](Self::lent)) is used, and no
    /// other thread commits it while the call runs.
    unsafe fn decommit(&self) -> Option<usize> {
        match self {
            // SAFETY: the caller keeps `decommit_from`'s contract over every element.
            Table::Reserved(table) => unsafe { table.decommit_from(0) }.ok(),
            Table::Plain(_) => None,
            Table::Empty => Some(0),
        }
    }
}

#[cfg(all(test, windows, not(feature = "zeroed-semispaces")))]
thread_local! {
    /// The heap words whose share each side table this thread makes may commit — the bitmap, the
    /// block offsets, the region records —, and the shadow pool's words it may commit (slice
    /// WS-RC6, the review's n4), or `None` for no limit
    /// ([`side_commit_limit_here`], [`side_table_commit_limits_here`]).
    static SIDE_COMMIT_LIMITS: std::cell::Cell<[Option<usize>; 4]> =
        const { std::cell::Cell::new([None; 4]) };
}

/// Has the side tables this thread makes on the reservation's arm refuse every commit past the
/// share of `words` heap words, as the system refuses one at its commit limit, or none: the tests
/// of C.4's refusal on the arm (ADR-034 C.4, A.9; WS-RC2's review n2; slice WS-RC3).
#[cfg(all(test, windows, not(feature = "zeroed-semispaces")))]
pub(crate) fn side_commit_limit_here(words: Option<usize>) {
    side_table_commit_limits_here([words, words, words, None]);
}

/// [`side_commit_limit_here`] for each table of its own — the bitmap, the block offsets, the
/// region records, in heap words, and the shadow pool, in its own words (slice WS-RC6) —, so that
/// a commit ahead may be granted for one table and refused for a later one (WS-RC3's review m3).
#[cfg(all(test, windows, not(feature = "zeroed-semispaces")))]
pub(crate) fn side_table_commit_limits_here(words: [Option<usize>; 4]) {
    SIDE_COMMIT_LIMITS.with(|l| l.set(words));
}

/// `n` zeroed elements, or `None` when the system refuses them (ADR-032 E.9's form, as
/// `space::try_zeroed_words`): the allocator's zeroed path, which the operating system backs as
/// the pages are touched off Windows. The elements are atomics alone (`mt_platform::Atomics`), so
/// all bytes zero is a valid value of each.
fn try_zeroed<T: mt_platform::Atomics>(n: usize) -> Option<Box<[T]>> {
    if n == 0 {
        return Some(Vec::new().into_boxed_slice());
    }
    let layout = std::alloc::Layout::array::<T>(n).ok()?;
    // SAFETY: the layout's size is not zero (`n > 0`, and no element type here is zero-sized).
    let raw = unsafe { std::alloc::alloc_zeroed(layout) }.cast::<T>();
    if raw.is_null() {
        return None;
    }
    // SAFETY: `raw` is a fresh allocation of the global allocator for `Layout::array` of `n`
    // elements, zeroed — a valid value of every `Atomics` type —, and the box takes it once with
    // that length, so that its drop frees it with the same layout.
    Some(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(raw, n)) })
}

/// The system's page in bytes as the side tables' touch ahead steps by it (C.5; the review's n3):
/// 16 KiB on macOS on Apple silicon, 4 KiB elsewhere (x86-64, Windows' ARM64, and the smallest of
/// Linux's on ARM64), a touch at every such page touching a larger page more than once.
const PAGE_BYTES: usize = if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    16 << 10
} else {
    4 << 10
};

/// Calls `touch` on the first element of `slice` and on the first element at or after every page
/// boundary inside it (`PAGE_BYTES`, aligned to the address space, not to the slice), so that every
/// page the slice's elements lie on is touched once.
fn touch_pages<T>(slice: &[T], touch: impl Fn(&T)) {
    let size = size_of::<T>().max(1);
    let Some(first) = slice.first() else {
        return;
    };
    touch(first);
    let start = slice.as_ptr() as usize;
    let mut page = (start / PAGE_BYTES + 1) * PAGE_BYTES;
    let end = start + slice.len() * size;
    while page < end {
        if let Some(element) = slice.get((page - start).div_ceil(size)) {
            touch(element);
        }
        page += PAGE_BYTES;
    }
}

/// One region's record (A.3, A.4): 32 bytes since slice WS-RC6 (D132), the shadow state in its
/// old padding: the plan's one sweep no longer keeps the range each region waits for.
#[derive(Debug)]
#[repr(C)]
pub(crate) struct Region {
    /// D(r): the live words below the region's start (in the summary first the region's live
    /// words, then their prefix sum).
    dest: AtomicUsize,
    /// While marking, the end of the marked object whose words cover the region's start (0 when
    /// none does: A.2's first objects); from the summary on, where the objects that start at or
    /// after the region's start begin: the larger of the region's start and that end. Zero again
    /// after the compaction.
    start: AtomicUsize,
    /// The regions it waits for (A.4), lowered as they finish: a shadow's gate its copy back's.
    waits: AtomicU32,
    /// The regions it unblocks, `from..to` in the list of the regions that hold an object. While
    /// the plan's sweep runs, `unblock_to` holds the region's chain until the sweep knows the
    /// range's end ([`SlidePlan::set_chain`]).
    unblock_from: AtomicU32,
    unblock_to: AtomicU32,
    /// The first word of the first marked object that starts in the region, less the region's
    /// start; [`NO_FIRST`] when none does.
    first: AtomicU16,
    /// Whether the plan made the region a shadow and where its slide stands (D132; `PLANNED` and
    /// the others), written by the plan for every region that holds an object.
    shadow: AtomicU16,
}

/// The side tables of a compaction (A.3; see the module documentation): the bitmap of live words,
/// the block offsets, the region records and the shadow pool (D132; slice WS-RC6), beside the heap
/// and kept from one compaction to the next.
///
/// **What they hold between compactions** (ADR-034 C.5; slice WS-RC2c), word by word:
///
/// - *the bitmap*: zero, every word a compaction set cleared at its end by its job (`Job::clear`,
///   A.6's departure);
/// - *the regions' first-object records* (`Region::start`): zero, cleared with the bitmap;
/// - *the block offsets and the records' other fields* (the destination, the first object, the
///   waits, the range and the shadow state): the last compaction's values where one wrote them —
///   a poison in the test builds, written at the clear —, zero where none did, which a compaction
///   writes before it reads them, for every block and region up to its carved top: the count
///   writes each region's live words, its blocks' offsets and its first object; the prefix sum
///   its destination; the plan's sweep the waits, the range and the shadow state of the regions
///   that hold an object, the only ones read;
/// - *the shadow pool* (D132; slice WS-RC6): whatever the last shadows left, a buffer's words
///   written by its shadow's slide before its copy back reads them.
///
/// So the mark needs zero in the first two alone, and a give-back that leaves each word its value
/// or zero — macOS's `MADV_FREE_REUSABLE`, Linux's zero (`mt_platform::give_back`), the zero of a
/// page Windows commits again after a decommit — leaves every table as a compaction may find it.
/// The test builds check the first two at every compaction's start over what its count reads
/// (`verify_zero`).
///
/// **Their pages** (C.5): made at the heap's first compaction over the semispace's reservation's
/// share, the share of the heap words in use (`used`) touched by the compactions and the work
/// between rounds. On macOS and Linux they are zeroed allocations backed as touched; a give-back
/// keeps the tables and gives the pages of that share back ([`give_back`](Self::give_back)); the
/// next compaction, or the touch ahead, takes back what it uses first ([`take_up`](Self::take_up))
/// and pays its first touch once more. **On Windows' reservation arm** (A.9, C.4; slice WS-RC3)
/// each table is a reservation of its own ([`Table`]): [`take_up`](Self::take_up) commits the
/// share of whole regions ahead of the mark and of the work between rounds' touch, a refusal
/// answered (C.4), and a give-back decommits every committed page and keeps the reservations; the
/// next commit hands the pages out zeroed. Elsewhere, under `--zeroed-semispaces`, and where the
/// system refuses a give-back, they are freed instead (`SharedHeap::give_back_side_tables`). **The
/// shadow pool** (slice WS-RC6) is taken up, committed and given back whole with the tables' first
/// share, and counted whole with them wherever they are counted (`gc::side_table_words`).
///
/// **One borrow for a compaction's stop** (A.9; slice WS-RC3): a compaction reads and writes the
/// tables through [`Side`], borrowed once after its commit ahead ([`view`](Self::view)): on the
/// arm the four committed prefixes, elsewhere the tables themselves.
///
/// **The last region's tail** (the review's n2, accepted): a compaction's count and clear write
/// the blocks of the region that holds its top whole, up to 31 bitmap and block-offset words past
/// the share it takes up. The take-back is widened to whole granules, so they lie on a page taken
/// back unless the share ends within those words of a granule's end; then, on macOS, that page —
/// at most one in each of the two tables, and only where an earlier give-back reached it — is
/// written without its take-back and left out of the footprint until a later take-up reaches it.
/// Its words' values are not at stake: the count writes the offsets and the clear zeroes the bits.
/// On the reservation's arm the commit covers whole regions, that tail included: a word past the
/// committed prefix is past the borrow, which its bounds check stops.
pub(crate) struct SideTables {
    /// One bit per word of the covered words and one word more (A.2).
    bits: Storage<AtomicU64>,
    /// Per block, the live words before it within its region (A.3).
    offsets: Storage<AtomicU16>,
    /// Per region, its record.
    regions: Storage<Region>,
    /// The shadow pool (D132): the heap's [`shadow_buffers`] buffers of [`SHADOW_BUFFER_WORDS`], a
    /// compaction's those of its copy threads, a table of its own beside the others, in use with
    /// them and given back with them whole.
    pool: Storage<AtomicU64>,
    /// The pool's words, committed whole on the arm.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pool_words: usize,
    /// The words the tables cover: a semispace's carved words up to it.
    words: usize,
    /// The heap words whose share of the tables is in use: taken up by a compaction or the touch
    /// ahead since the tables were made or last given back (C.5).
    used: AtomicUsize,
    /// The heap words below which the share was given back: the pages of the share of the words
    /// from `used` up to it are given back and not yet taken back (none when it is not above
    /// `used`).
    given: AtomicUsize,
    /// The bytes the system took back so far (the tests: a give-back's `madvise` gave pages back;
    /// the review's m2).
    #[cfg(test)]
    given_bytes: AtomicUsize,
}

/// The side tables as a compaction borrows them for its stop (A.9; slice WS-RC3): off Windows'
/// reservation arm the tables themselves, so that every body reads them as it did before.
#[cfg(any(not(windows), feature = "zeroed-semispaces"))]
pub(crate) type Side<'a> = &'a SideTables;

/// The side tables as a compaction borrows them for its stop on Windows' reservation arm (A.9;
/// slice WS-RC3): each table's committed prefix, borrowed once after the compaction committed the
/// share it covers ([`SideTables::take_up`]), with the reads the compaction makes of the tables
/// elsewhere (`side_reads!`), so that one text of them serves both. Nothing commits or decommits
/// the tables while a compaction runs: the work between rounds is cancelled and joined before its
/// round, and a give-back follows its last use of the borrow.
#[cfg(all(windows, not(feature = "zeroed-semispaces")))]
#[derive(Clone, Copy)]
pub(crate) struct Side<'a> {
    bits: &'a [AtomicU64],
    offsets: &'a [AtomicU16],
    regions: &'a [Region],
    pool: &'a [AtomicU64],
}

/// The elements of a table that hold the heap words `from..to`, `per` words an element (a block's
/// or a region's).
#[cfg(any(not(windows), feature = "zeroed-semispaces"))]
fn share<T>(table: &[T], per: usize, from: usize, to: usize) -> &[T] {
    let end = to.div_ceil(per).min(table.len());
    &table[(from / per).min(end)..end]
}

/// `part`, a part of `table`, widened to the whole granules (`mt_platform::GRANULE`) it lies on
/// within `table`, so that a take-back reaches every page a given-back granule shares with it:
/// a give-back advises only the granules wholly inside what it is handed (C.5).
#[cfg(any(not(windows), feature = "zeroed-semispaces"))]
fn widened<'t, T>(table: &'t [T], part: &[T]) -> &'t [T] {
    let size = size_of::<T>().max(1);
    let base = table.as_ptr() as usize;
    let start = part.as_ptr() as usize;
    let low = start / mt_platform::GRANULE * mt_platform::GRANULE;
    let high = (start + size_of_val(part)).next_multiple_of(mt_platform::GRANULE);
    let to = (high - base).div_ceil(size).min(table.len());
    let from = (low.saturating_sub(base) / size).min(to);
    &table[from..to]
}

/// The reads and writes a compaction makes of its side tables, one text for the tables themselves
/// (off Windows' reservation arm) and for [`Side`], the arm's borrow of them (slice WS-RC3): each
/// body reaches `self.bits`, `self.offsets` and `self.regions` by index alone.
macro_rules! side_reads {
    () => {
        /// The test builds' check before a compaction's mark (ADR-034 C.5, E.4; slice WS-RC2c):
        /// what its count reads of the bitmap — the blocks of every region up to the one that
        /// holds `top`, that region's whole (the review's n1) — and of the regions' first-object
        /// records reads zero, whatever left them — the last compaction's clear, a give-back that
        /// keeps a word its value or zero, a take-back. A fault names the first word that does
        /// not.
        #[cfg(any(test, feature = "heap-verify"))]
        fn verify_zero(&self, top: usize) -> Result<(), String> {
            let regions = (top / REGION_WORDS + 1).min(self.regions.len());
            let blocks = (regions * REGION_BLOCKS).min(self.bits.len());
            for (b, word) in self.bits[..blocks].iter().enumerate() {
                let v = word.load(Ordering::Relaxed);
                if v != 0 {
                    return Err(format!("the bitmap's word {b} reads {v:#x}, not 0"));
                }
            }
            for (r, region) in self.regions[..regions].iter().enumerate() {
                let v = region.start.load(Ordering::Relaxed);
                if v != 0 {
                    return Err(format!("region {r}'s first-object record reads {v}, not 0"));
                }
            }
            Ok(())
        }

        /// Whether the word `i` is marked.
        #[inline(always)]
        fn marked(&self, i: usize) -> bool {
            self.bits[i / BLOCK_WORDS].load(Ordering::Relaxed) & (1 << (i % BLOCK_WORDS)) != 0
        }

        /// Sets word `i`'s bit; `true` when this call set it (a claim, A.2).
        #[inline(always)]
        fn claim(&self, i: usize) -> bool {
            let bit = 1u64 << (i % BLOCK_WORDS);
            self.bits[i / BLOCK_WORDS].fetch_or(bit, Ordering::AcqRel) & bit == 0
        }

        /// Sets the bits of the words `from..to` (A.2: an atomic or on each bitmap word an object
        /// shares with a neighbour, a store on the words wholly inside it).
        fn set_range(&self, from: usize, to: usize) {
            if from >= to {
                return;
            }
            let (first, last) = (from / BLOCK_WORDS, (to - 1) / BLOCK_WORDS);
            let low = !0u64 << (from % BLOCK_WORDS);
            let high = !0u64 >> (BLOCK_WORDS - 1 - (to - 1) % BLOCK_WORDS);
            if first == last {
                self.bits[first].fetch_or(low & high, Ordering::Relaxed);
                return;
            }
            self.bits[first].fetch_or(low, Ordering::Relaxed);
            for word in &self.bits[first + 1..last] {
                word.store(!0, Ordering::Relaxed);
            }
            self.bits[last].fetch_or(high, Ordering::Relaxed);
        }

        /// The first set bit at or after `from`, below `to`.
        fn next_set(&self, from: usize, to: usize) -> Option<usize> {
            if from >= to {
                return None;
            }
            let mut w = from / BLOCK_WORDS;
            let mut bits = self.bits[w].load(Ordering::Relaxed) & (!0u64 << (from % BLOCK_WORDS));
            loop {
                if bits != 0 {
                    let i = w * BLOCK_WORDS + bits.trailing_zeros() as usize;
                    return (i < to).then_some(i);
                }
                w += 1;
                if w * BLOCK_WORDS >= to {
                    return None;
                }
                bits = self.bits[w].load(Ordering::Relaxed);
            }
        }

        /// new(A) (A.3): the live words below word `a`, its new index when it is an object's first
        /// word; three loads and a popcount, defined for every word up to the carved top.
        #[inline(always)]
        fn new_index(&self, a: usize) -> usize {
            let b = a / BLOCK_WORDS;
            let below = self.bits[b].load(Ordering::Relaxed) & ((1u64 << (a % BLOCK_WORDS)) - 1);
            self.regions[a / REGION_WORDS].dest.load(Ordering::Relaxed)
                + usize::from(self.offsets[b].load(Ordering::Relaxed))
                + below.count_ones() as usize
        }

        /// The first word of the first marked object starting in region `r`, if one does.
        #[inline]
        fn first(&self, r: usize) -> Option<usize> {
            let f = self.regions[r].first.load(Ordering::Relaxed);
            (f != NO_FIRST).then(|| r * REGION_WORDS + usize::from(f))
        }
    };
}

#[cfg(any(not(windows), feature = "zeroed-semispaces"))]
impl SideTables {
    side_reads!();
}

#[cfg(all(windows, not(feature = "zeroed-semispaces")))]
impl Side<'_> {
    side_reads!();
}

impl SideTables {
    /// Tables over `words` words and a shadow pool of `pool` words, or `None` when the system
    /// refuses them (C.4).
    #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
    pub(crate) fn try_new(words: usize, pool: usize) -> Option<SideTables> {
        let blocks = words / BLOCK_WORDS + 1;
        let regions = words / REGION_WORDS + 1;
        Some(SideTables {
            bits: try_zeroed(blocks)?,
            offsets: try_zeroed(blocks)?,
            regions: try_zeroed(regions)?,
            pool: try_zeroed(pool)?,
            words,
            used: AtomicUsize::new(0),
            given: AtomicUsize::new(0),
            #[cfg(test)]
            given_bytes: AtomicUsize::new(0),
        })
    }

    /// Tables over `words` words and a shadow pool of `pool` words on Windows' reservation arm
    /// (A.9, C.4; slice WS-RC3, the pool since WS-RC6): four reservations, none of it committed,
    /// or under `--zeroed-semispaces` (`plain`) four zeroed allocations committed whole (C.4);
    /// `None` when the system refuses them.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn try_new(words: usize, pool: usize, plain: bool) -> Option<SideTables> {
        let blocks = words / BLOCK_WORDS + 1;
        let regions = words / REGION_WORDS + 1;
        // The tests of a refused commit (`side_table_commit_limits_here`): each table's share of
        // so many words, the pool's so many of its own words.
        #[cfg(test)]
        let limits = SIDE_COMMIT_LIMITS.with(std::cell::Cell::get);
        #[cfg(not(test))]
        let limits: [Option<usize>; 4] = [None; 4];
        let [bits_limit, offsets_limit, regions_limit, pool_limit] = limits;
        let blocks_of = |w: usize| w / BLOCK_WORDS + 1;
        Some(SideTables {
            bits: Table::new(blocks, plain, bits_limit.map(blocks_of))?,
            offsets: Table::new(blocks, plain, offsets_limit.map(blocks_of))?,
            regions: Table::new(regions, plain, regions_limit.map(|w| w / REGION_WORDS + 1))?,
            pool: Table::new(pool, plain, pool_limit)?,
            pool_words: pool,
            words,
            used: AtomicUsize::new(0),
            given: AtomicUsize::new(0),
            #[cfg(test)]
            given_bytes: AtomicUsize::new(0),
        })
    }

    /// The heap words the tables cover.
    pub(crate) fn words(&self) -> usize {
        self.words
    }

    /// The tables as a compaction borrows them for its stop ([`Side`]; A.9): the tables
    /// themselves.
    #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
    #[inline]
    pub(crate) fn view(&self) -> Side<'_> {
        self
    }

    /// The tables as a compaction borrows them for its stop on the reservation's arm ([`Side`];
    /// A.9; slice WS-RC3): each table's committed prefix, which covers the share the compaction
    /// committed ahead of its mark ([`take_up`](Self::take_up)).
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    #[inline]
    pub(crate) fn view(&self) -> Side<'_> {
        Side {
            bits: self.bits.lent(),
            offsets: self.offsets.lent(),
            regions: self.regions.lent(),
            pool: self.pool.lent(),
        }
    }

    /// Takes the tables' share of the heap words below `to` into use (ADR-034 C.5; slice
    /// WS-RC2c): the pages of it a give-back gave back are taken back first
    /// (`mt_platform::take_back`: macOS counts them in the footprint again as they are touched;
    /// nothing elsewhere), so that whoever touches them pays their first touch alone, and the
    /// share in use rises to `to`. By a compaction's leader in its pause, before the mark (the
    /// share of its carved words and the word at its top), and by the work between rounds before
    /// its touch ahead: never while another thread uses the tables. Always `true` here: nothing
    /// is committed (the reservation's arm's answers a refusal).
    #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
    pub(crate) fn take_up(&self, to: usize) -> bool {
        let to = to.min(self.words + 1);
        let used = self.used.load(Ordering::Relaxed);
        if to <= used {
            return true;
        }
        let given = self.given.load(Ordering::Relaxed).min(to);
        if given > used {
            let _ = mt_platform::take_back(widened(
                &self.bits,
                share(&self.bits, BLOCK_WORDS, used, given),
            ));
            let _ = mt_platform::take_back(widened(
                &self.offsets,
                share(&self.offsets, BLOCK_WORDS, used, given),
            ));
            let _ = mt_platform::take_back(widened(
                &self.regions,
                share(&self.regions, REGION_WORDS, used, given),
            ));
            // The pool, given back whole with the tables, taken back whole with their first share.
            if used == 0 {
                let _ = mt_platform::take_back(&self.pool[..]);
            }
        }
        self.used.store(to, Ordering::Relaxed);
        true
    }

    /// Takes the tables' share of the heap words below `to` into use on Windows' reservation arm
    /// (ADR-034 A.9, C.4, C.5; slice WS-RC3): **commits it ahead** — each table's elements up to
    /// the end of the region that holds word `to − 1`, so that a compaction's count and clear,
    /// which write that region's blocks whole, stay within the commit — and answers whether the
    /// system granted it; a refusal leaves what was committed before as it was and the share in
    /// use unchanged, for the caller to give the tables back (C.4: the compaction impossible).
    /// Pages committed again after a give-back are zeroed. By a compaction's leader in its pause,
    /// before the mark, and by the work between rounds before its touch ahead: never two at once.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn take_up(&self, to: usize) -> bool {
        let to = to.min(self.words + 1);
        if to <= self.used.load(Ordering::Relaxed) {
            return true;
        }
        let regions = to.div_ceil(REGION_WORDS);
        let granted = self.bits.commit_to(regions * REGION_BLOCKS)
            && self.offsets.commit_to(regions * REGION_BLOCKS)
            && self.regions.commit_to(regions)
            && self.pool.commit_to(self.pool_words);
        if granted {
            self.used.store(to, Ordering::Relaxed);
        }
        granted
    }

    /// Gives the pages of the tables' share in use back to the system and keeps the tables
    /// (ADR-034 C.5, B.4; slice WS-RC2c): `mt_platform::give_back` over each table's share,
    /// `madvise(MADV_FREE_REUSABLE)` on macOS and `MADV_DONTNEED` on Linux, the semispaces' own
    /// path (ADR-032 E.3). Answers the bytes given back, or `None` when the system refused a
    /// table's `madvise`: then pages of the share may still be backed while the rule's marks count
    /// none, so the caller frees the tables (the review's n5; `SharedHeap::give_back_side_tables`).
    /// Valid because each word left its value or zero is a word a compaction may find (the type's
    /// documentation).
    ///
    /// # Safety
    ///
    /// Inside a collection's pause, the work between rounds cancelled and joined and the
    /// compaction's threads gone: no other thread uses the tables while the call runs, and no
    /// borrow of them ([`view`](Self::view)) is used after it (a store racing it may be lost to
    /// zero; on Windows' reservation arm a borrow over decommitted pages would fault).
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub(crate) unsafe fn give_back(&self) -> Option<usize> {
        let used = self.used.swap(0, Ordering::Relaxed);
        if used == 0 {
            return Some(0);
        }
        self.given.fetch_max(used, Ordering::Relaxed);
        let bits = mt_platform::give_back(share(&self.bits, BLOCK_WORDS, 0, used));
        let offsets = mt_platform::give_back(share(&self.offsets, BLOCK_WORDS, 0, used));
        let regions = mt_platform::give_back(share(&self.regions, REGION_WORDS, 0, used));
        let pool = mt_platform::give_back(&self.pool[..]);
        let bytes = bits.ok()? + offsets.ok()? + regions.ok()? + pool.ok()?;
        #[cfg(test)]
        self.given_bytes.fetch_add(bytes, Ordering::Relaxed);
        Some(bytes)
    }

    /// Gives the tables' pages back on Windows' reservation arm and keeps the tables (ADR-034
    /// A.9, C.4, C.5, B.4; slice WS-RC3): every committed page of each table decommitted
    /// (`Reservation::decommit_from`, D94's `VirtualFree` with `MEM_DECOMMIT`), under ADR-032
    /// E.3's argument — the tables have no bump pointer, nothing lies below one, and no borrow of
    /// them is used after the call —, whatever the share in use says, so that a refused commit's
    /// partial work goes too. Answers the bytes decommitted, or `None` where nothing can be
    /// decommitted — `--zeroed-semispaces`' allocations — or the system refused it, for the caller
    /// to free the tables, as elsewhere.
    ///
    /// # Safety
    ///
    /// As on macOS and Linux: inside a collection's pause, the work between rounds cancelled and
    /// joined and the compaction's threads gone, no borrow of the tables ([`view`](Self::view)) is
    /// used after the call until they are committed again, and nothing commits them meanwhile.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) unsafe fn give_back(&self) -> Option<usize> {
        let used = self.used.swap(0, Ordering::Relaxed);
        self.given.fetch_max(used, Ordering::Relaxed);
        // SAFETY: the caller's contract is `decommit_from`'s for every slice these tables lent
        // (`view`): none is used after the call until a commit, and no other thread commits them.
        let bytes = unsafe {
            self.bits.decommit()?
                + self.offsets.decommit()?
                + self.regions.decommit()?
                + self.pool.decommit()?
        };
        #[cfg(test)]
        self.given_bytes.fetch_add(bytes, Ordering::Relaxed);
        Some(bytes)
    }

    /// The share in use, the words below which it was given back, and the bytes the system took
    /// back so far (the tests).
    #[cfg(test)]
    pub(crate) fn marks(&self) -> (usize, usize, usize) {
        (
            self.used.load(Ordering::Relaxed),
            self.given.load(Ordering::Relaxed),
            self.given_bytes.load(Ordering::Relaxed),
        )
    }

    /// The bytes the tables hold committed on the reservation's arm: each table's committed
    /// elements, or an allocation's whole — four acquire loads, no system call.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn committed_bytes(&self) -> usize {
        self.bits.committed() * 8
            + self.offsets.committed() * 2
            + self.regions.committed() * size_of::<Region>()
            + self.pool.committed() * 8
    }

    /// The words the tables hold committed on the reservation's arm, their part of the heap's
    /// commit charge (ADR-034 C.6; the administrator's decision D124, slice WS-RC4).
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn committed_words(&self) -> usize {
        self.committed_bytes().div_ceil(8)
    }

    /// Touches the pages of the tables' share of the heap words `from..to` for writing without
    /// changing a value (ADR-034 C.5: the work between rounds touches them ahead as the carved
    /// range grows; ADR-032 F item 3's compare-and-swap of a word with its own value, a word a
    /// 4 KiB page of each table), what a give-back gave back of it taken back first
    /// ([`take_up`](Self::take_up)) — on Windows' reservation arm committed first, as a
    /// semispace's touch commits first (`Space::touch`; slice WS-RC3). A compare-and-swap with its
    /// own value keeps every value (the type's documentation: zero, or a value a compaction writes
    /// before it reads). `false` when the system refuses the commit, nothing touched.
    pub(crate) fn touch(&self, from: usize, to: usize) -> bool {
        let to = to.min(self.words);
        if from >= to {
            return true;
        }
        if !self.take_up(to) {
            return false;
        }
        let side = self.view();
        let (b0, b1) = (
            from / BLOCK_WORDS,
            to.div_ceil(BLOCK_WORDS).min(side.bits.len()),
        );
        touch_pages(&side.bits[b0..b1], |word| {
            let v = word.load(Ordering::Relaxed);
            let _ = word.compare_exchange(v, v, Ordering::Relaxed, Ordering::Relaxed);
        });
        touch_pages(&side.offsets[b0..b1.min(side.offsets.len())], |word| {
            let v = word.load(Ordering::Relaxed);
            let _ = word.compare_exchange(v, v, Ordering::Relaxed, Ordering::Relaxed);
        });
        let (r0, r1) = (
            from / REGION_WORDS,
            to.div_ceil(REGION_WORDS).min(side.regions.len()),
        );
        touch_pages(&side.regions[r0..r1], |region| {
            let v = region.dest.load(Ordering::Relaxed);
            let _ = region
                .dest
                .compare_exchange(v, v, Ordering::Relaxed, Ordering::Relaxed);
        });
        // The shadow pool is touched by the shadows that take its buffers, in the pause; on the
        // arm the take-up above committed it.
        true
    }

    /// The bytes the tables reserve (A.3: about 2.2 % of the covered words; the tests).
    #[cfg(test)]
    pub(crate) fn bytes(&self) -> usize {
        self.bits.len() * 8
            + self.offsets.len() * 2
            + self.regions.len() * size_of::<Region>()
            + self.pool.len() * 8
    }
}

/// The compaction's own place in the heap (in the heap rule's boxed cell, so that the allocation
/// path's fields keep their offsets in [`SharedHeap`]): the side tables, made at the first
/// compaction.
#[derive(Default)]
pub(crate) struct Compactor {
    side: Mutex<Option<SideTables>>,
    /// The side tables made so far (the tests of C.5's give-back; slice WS-RC2c).
    #[cfg(test)]
    made: AtomicUsize,
}

impl Compactor {
    /// The bytes of the side tables made so far (0 before the first compaction; the tests).
    #[cfg(test)]
    pub(crate) fn side_table_bytes(&self) -> usize {
        lock(&self.side).as_ref().map_or(0, SideTables::bytes)
    }

    /// How many times the side tables were made (the tests).
    #[cfg(test)]
    pub(crate) fn side_tables_made(&self) -> usize {
        self.made.load(Ordering::Relaxed)
    }

    /// The side tables' share in use, the heap words below which it was given back and the bytes
    /// the system took back (`SideTables`' marks), `(0, 0, 0)` while no tables are held (the tests
    /// of C.5's give-back).
    #[cfg(test)]
    pub(crate) fn side_table_marks(&self) -> (usize, usize, usize) {
        lock(&self.side)
            .as_ref()
            .map_or((0, 0, 0), SideTables::marks)
    }

    /// The side tables' committed bytes on Windows' reservation arm, 0 while none are held (the
    /// tests of A.9, C.4 and C.5 there; slice WS-RC3).
    #[cfg(all(test, windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn side_table_committed(&self) -> usize {
        lock(&self.side)
            .as_ref()
            .map_or(0, SideTables::committed_bytes)
    }
}

/// One step of work of a compaction's phase (A.2 to A.4), on a thread's private stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Work {
    /// A claimed object to scan, by its first word.
    Object(usize),
    /// A marked object of space 3 to scan, by its first word (ADR-037 H; slice WS-Y4).
    Local(usize),
    /// The slots `start..end` of a scanned pointer object, to visit.
    Slots(usize, usize),
    /// The chunks `from..to` of the collection's table, walked for claimed, unscanned objects.
    Rescan(usize, usize),
    /// The slots `start..end` of the symbol table's array, to settle ([`SymbolPass`]; ADR-038 H
    /// (d), slice WS-S3): the work of a phase of its own, after the marking's last.
    Symbols(usize, usize),
    /// Stripe `k` of the summary's count: live words, block offsets, first objects.
    Count(usize),
    /// Stripe `k` of the summary's fill: the regions' destinations.
    Fill(usize),
    /// The region at position `j` of the list of regions that hold an object, to slide in place.
    Slide(usize),
    /// The shadow at position `j`, taken with a buffer, to slide into it (D132).
    Shadow(usize),
    /// The shadow at position `j`, slid into its buffer and its waits done, to copy back (D132).
    Back(usize),
    /// The slots `start..end` of a moved large object, at its destination, to rewrite.
    Rewrite(usize, usize),
    /// Stripe `k` of the side tables, cleared after the slide.
    Clear(usize),
}

/// One thread's own state in a compaction: its private stack — no lock —, the waiters its claims
/// released, and what it collects for the leader's steps.
struct Lane {
    /// Its donation deque's index in the job.
    me: usize,
    work: Vec<Work>,
    released: Vec<Waiter>,
    weak: Vec<usize>,
    tags: Vec<u32>,
    last_tag: u32,
    objects: u64,
    words: u64,
    discarded_cleared: u64,
    slid: usize,
    /// The shadows it slid into a buffer, and those it copied back (D132).
    buffered: usize,
    copied_back: usize,
    /// The shadows of the plan it slid in place, their waits ended before a buffer was taken.
    in_place: usize,
    moved: u64,
    busy: bool,
    /// Every slid object's old and new address and its words (measuring build `gc-census`).
    #[cfg(feature = "gc-census")]
    census_moves: Vec<(u64, u64, u64)>,
    /// In the slide's phase, the regions slid at its first step, at its last, and the most between
    /// two (slice WS-K84's readings, [`SlideReadings::stalls`]).
    #[cfg(test)]
    steps: Option<(usize, usize, usize)>,
    /// The time its slides took, the regions [`slid`](Self::slid) (slice WS-K84's re-review: the
    /// threads at a slide sliding alike, [`SlideReadings::rates`]).
    #[cfg(test)]
    slide_time: std::time::Duration,
}

impl Lane {
    fn new(me: usize) -> Lane {
        Lane {
            me,
            work: Vec::new(),
            released: Vec::new(),
            weak: Vec::new(),
            tags: Vec::new(),
            last_tag: 0,
            objects: 0,
            words: 0,
            discarded_cleared: 0,
            slid: 0,
            buffered: 0,
            copied_back: 0,
            in_place: 0,
            moved: 0,
            busy: false,
            #[cfg(feature = "gc-census")]
            census_moves: Vec::new(),
            #[cfg(test)]
            steps: None,
            #[cfg(test)]
            slide_time: std::time::Duration::ZERO,
        }
    }

    fn has_work(&self) -> bool {
        !self.released.is_empty() || !self.work.is_empty()
    }

    /// Notes a scanned object's tag for the census, as `TagCensus::note` filters it.
    #[inline]
    fn note(&mut self, tag: u32, span: u32) {
        if tag.wrapping_sub(FIRST_CENSUSED_TAG) < span && tag != self.last_tag {
            self.last_tag = tag;
            self.tags.push(tag);
        }
    }
}

/// A thread's donation deque (ADR-032 A.3, `gc_par`'s): the older half of its stack, moved there
/// while another thread is idle, behind its own mutex; `len` a hint the idle threads read without
/// it.
#[repr(align(128))]
struct Donation {
    work: Mutex<Vec<Work>>,
    len: AtomicUsize,
}

impl Donation {
    fn new() -> Donation {
        Donation {
            work: Mutex::new(Vec::new()),
            len: AtomicUsize::new(0),
        }
    }

    fn pop(&self) -> Option<Work> {
        if self.len.load(Ordering::Relaxed) == 0 {
            return None;
        }
        let mut work = lock(&self.work);
        let w = work.pop();
        self.len.store(work.len(), Ordering::Relaxed);
        w
    }

    fn take(&self, into: &mut Vec<Work>) -> bool {
        if self.len.load(Ordering::Relaxed) == 0 {
            return false;
        }
        let mut work = lock(&self.work);
        let any = !work.is_empty();
        into.append(&mut work);
        self.len.store(0, Ordering::Relaxed);
        any
    }

    fn give(&self, give: impl IntoIterator<Item = Work>) {
        let mut work = lock(&self.work);
        work.extend(give);
        self.len.store(work.len(), Ordering::Relaxed);
    }
}

/// What the seeded defects and the tests' switches set for one compaction (the leader's thread's,
/// copied into the job so that every thread sees them).
#[derive(Clone, Copy, Debug, Default)]
struct Switches {
    #[cfg(test)]
    defect: Option<Defect>,
    #[cfg(test)]
    adversarial: bool,
    #[cfg(test)]
    eager: Eager,
}

impl Switches {
    fn here() -> Switches {
        Switches {
            #[cfg(test)]
            defect: DEFECT.with(std::cell::Cell::get),
            #[cfg(test)]
            adversarial: ADVERSARIAL.with(std::cell::Cell::get),
            #[cfg(test)]
            eager: EAGER.with(std::cell::Cell::get),
        }
    }

    #[cfg(test)]
    fn seeded(&self, defect: Defect) -> bool {
        self.defect == Some(defect)
    }
}

/// Whether `defect` is seeded in `switches` (always `false` outside the tests).
macro_rules! seeded {
    ($switches:expr, $defect:ident) => {{
        #[cfg(test)]
        let seeded = $switches.seeded(Defect::$defect);
        #[cfg(not(test))]
        let seeded = {
            let _ = &$switches;
            false
        };
        seeded
    }};
}

/// **The run's chain of waits** (D132 as the independent review's M1 reads it; the test and
/// `gc-log` builds): the depth each slide, slide into a buffer and copy back reaches as the run
/// makes it — one more than the latest of what it waited for: a slide its waits' reads, a shadow's
/// slide into its buffer the copy back that last returned that buffer, a copy back its waits' reads
/// and its own slide —, so that a buffer's reuse counts as the wait it is. The plan's chain
/// ([`PlanReadings::chain`]) counts no buffer.
#[cfg(any(test, feature = "gc-log"))]
struct Run {
    /// Per region of the list, the latest depth of the reads it waits for (and, for a shadow, of
    /// its own slide into its buffer).
    ready: std::sync::OnceLock<Box<[AtomicU32]>>,
    /// Per buffer, the depth of the copy back that last returned it.
    buffers: Box<[AtomicU32]>,
    /// The deepest so far, in shards by region (no word shared by the slides: `RunShard`).
    longest: Box<[RunShard]>,
    /// While the slide's phase is open (slice WS-K84's readings, [`SlideReadings::stalls`]).
    #[cfg(test)]
    sliding: AtomicBool,
    /// The regions slid so far.
    #[cfg(test)]
    slides: AtomicUsize,
    /// For each thread that ran in the slide's phase, its seat, the regions slid before its first
    /// step and the most between two of its steps or after its last.
    #[cfg(test)]
    steps: Mutex<Vec<(usize, usize, usize)>>,
}

/// **Space 3 in a compaction** (ADR-037 H; ADR-034's amendment of slice WS-Y4): under
/// `--low-latency` the mark marks space 3's objects where they lie, in a bitmap of its own (a bit a
/// word, an object's first word's, made for the compaction), and scans them as any object; after
/// the mark, the weak pass and the ephemerons' fixpoint, the leader evacuates them, in address
/// order, to the tail carved above the semispace's top — each copy's words marked, its old header
/// a forwarding one —, so that the summary and the slide take them as the semispace's last
/// objects and every reference into space 3 maps through its forwarding header to new(copy). One
/// layout at any thread count (A.8) holds: the tail's order is space 3's address order.
struct LocalPart<'a> {
    /// Space 3, one view for the stop.
    view: View<'a>,
    /// Its carved words.
    top: usize,
    /// The compaction's bitmap over them: a bit a word, an object's first word's.
    marks: Box<[AtomicU64]>,
    /// The tail's first word in the semispace: the semispace's top when the collection started.
    tail: usize,
}

impl LocalPart<'_> {
    /// Whether `w`'s bits lie in space 3's stride.
    #[inline(always)]
    fn covers(&self, w: Oop) -> bool {
        w.raw().wrapping_sub(self.view.base) < crate::space::SPACE_STRIDE
    }

    /// Word index of `w`, a reference into space 3 below its top.
    #[inline]
    fn index(&self, w: Oop) -> usize {
        let j = ((w.raw() - self.view.base) >> 3) as usize;
        assert!(
            j < self.top,
            "{w:?} lies above space 3's carved words (ADR-037 H)"
        );
        j
    }

    #[inline]
    fn marked(&self, j: usize) -> bool {
        self.marks[j / 64].load(Ordering::Relaxed) >> (j % 64) & 1 == 1
    }

    /// Sets object `j`'s bit; `true` when this call set it.
    #[inline]
    fn claim(&self, j: usize) -> bool {
        let bit = 1u64 << (j % 64);
        self.marks[j / 64].fetch_or(bit, Ordering::AcqRel) & bit == 0
    }

    /// The copy of the evacuated object `w` (its forwarding header's address).
    #[inline]
    fn forwarded(&self, w: Oop) -> Oop {
        let j = self.index(w);
        match Header0::from_raw(self.view.load(j)).forwarding_address() {
            Some(a) if a != 0 => Oop::from_raw(a),
            _ => panic!(
                "ADR-037 H: a reference {w:?} into space 3 to an object the compaction did not \
                 evacuate"
            ),
        }
    }
}

/// One compaction, shared by its threads.
pub(crate) struct Job<'a> {
    /// The active semispace, one view for the whole stop (A.9).
    space: View<'a>,
    /// Its carved words when the collection started — under `--low-latency` with space 3's
    /// carved words as the tail above them ([`LocalPart`]).
    top: usize,
    /// Space 3 under `--low-latency` ([`LocalPart`]); `None` otherwise.
    local: Option<LocalPart<'a>>,
    /// The side tables, one borrow for the whole stop (A.9; slice WS-RC3).
    side: Side<'a>,
    /// The chunk table when the collection started, for the rescan's walk.
    chunks: &'a [Chunk],
    /// The symbol table as the compaction found it, and its pass where the threads share it
    /// (ADR-038 H (d); slice WS-S3).
    symbols: Option<SymbolTable>,
    pass: SymbolPass,
    /// The `nil` before the compaction: slots cleared while marking hold it until the slide
    /// rewrites them.
    nil: Oop,
    census_span: u32,
    /// The marking stack's bound.
    bound: usize,
    switches: Switches,
    deferred: Mutex<EphemeronIndex>,
    roots: Mutex<EphemeronRootTable>,
    /// A claimed object was left unpushed in the current marking phase.
    overflowed: AtomicBool,
    /// The summary: per stripe its live words, then their exclusive prefix sum.
    stripes: Box<[AtomicUsize]>,
    /// Per stripe the first region whose words are not all live, `usize::MAX` when none.
    not_full: Box<[AtomicUsize]>,
    /// The regions of the summary (the carved words and one word more).
    regions: usize,
    /// The regions below the first dead word: their slides move nothing (A.4).
    dense_regions: AtomicUsize,
    /// The same list for the slides to read, set before the slide phase.
    ne: std::sync::OnceLock<Box<[u32]>>,
    /// The live words, set by the summary (the last region's write range ends there).
    live: AtomicUsize,
    /// D132's cap in force: [`SHADOW_CAP`], or the tests' ([`shadow_cap_here`]).
    cap: usize,
    /// The shadow pool's words: the side tables' share of the carved regions, or the tests'.
    pool: &'a [AtomicU64],
    /// Its buffers of [`SHADOW_BUFFER_WORDS`].
    buffers: usize,
    /// The buffers free, and how many (a hint read without the lock).
    free: Mutex<Vec<u16>>,
    free_count: AtomicUsize,
    /// The buffers the pool hands out: its buffers, the plan's shadows at most; set by the summary.
    lent: AtomicUsize,
    /// The plan's shadows, positions in `ne`, ascending; set with `ne`.
    shadows: std::sync::OnceLock<Box<[u32]>>,
    /// The run's chain of waits (the test and `gc-log` builds; the review's M1).
    #[cfg(any(test, feature = "gc-log"))]
    run: Run,
    /// The first of them a thread may still take: those below it are taken or slid in place.
    next_shadow: AtomicUsize,
    deques: Box<[Donation]>,
    next_seat: AtomicUsize,
    /// The phase: `generation << 32 | registered << 16 | busy` (ADR-032 A.3).
    phase: AtomicU64,
    /// The helpers that left the current phase.
    left: AtomicUsize,
    /// The threads idle in the current phase (a hint the busy ones donate on).
    idle: AtomicUsize,
    /// The weak objects the helpers scanned in a phase.
    weak_in: Mutex<Vec<usize>>,
    finished: AtomicBool,
    lanes: Mutex<Vec<Lane>>,
}

impl<'a> Job<'a> {
    // ---------------------------------------------------------------------------------------
    // Marking (A.2).

    /// A reference's visit (A.2): its target's bit set, nothing more; clear, the target's H0 read
    /// — a discarded chunk's object answers `true`, for the caller to clear a heap slot —, any
    /// other claimed.
    #[inline]
    fn visit(&self, lane: &mut Lane, w: Oop) -> bool {
        if !w.is_reference() {
            return false;
        }
        // Outside the semispace's stride: the frozen region (ADR-033 stage C, G.3), neither marked
        // nor traced, or space 3 under `--low-latency` (ADR-037 H; slice WS-Y4), marked in place;
        // anything else fails the index's assertion, as before.
        if w.raw().wrapping_sub(self.space.base) >= crate::space::SPACE_STRIDE {
            if crate::space::in_region_range(self.space.base, w.raw()) {
                return false;
            }
            if let Some(local) = &self.local
                && local.covers(w)
            {
                self.visit_local(lane, local, w);
                return false;
            }
        }
        let i = self.space.index(w);
        if self.side.marked(i) {
            return false;
        }
        let h0 = Header0::from_raw(self.space.load(i));
        match h0.forwarding_address() {
            Some(0) => true,
            Some(_) => panic!("a forwarding header in a compaction's semispace at word {i}"),
            None => {
                self.claim(lane, i);
                false
            }
        }
    }

    /// Claims the object at `i` (A.2) unless another thread did: its first word's bit; its header
    /// settled — a deferred key's waiters released, its true H1 written back and its GC mark
    /// cleared (the review's B1) —; pushed for its scan, or left claimed for the rescan when the
    /// stack is full.
    fn claim(&self, lane: &mut Lane, i: usize) {
        if !self.side.claim(i) {
            return;
        }
        let h0 = Header0::from_raw(self.space.load(i));
        if h0.gc_mark() {
            let threaded = self.space.load(i + 1);
            let h1 = {
                let mut index = lock(&self.deferred);
                if seeded!(self.switches, EphemeronNotReleased) {
                    index.release(threaded, &mut Vec::new())
                } else {
                    index.release(threaded, &mut lane.released)
                }
            };
            if !seeded!(self.switches, KeyH1NotRestored) {
                self.space.store(i + 1, h1);
            }
            if !seeded!(self.switches, KeyMarkNotCleared) {
                // Release: a rescan that reads the settled H0 with acquire reads the settled H1.
                self.space.words[i].store(h0.with_gc_mark(false).raw(), Ordering::Release);
            }
        }
        if lane.work.len() < self.bound {
            lane.work.push(Work::Object(i));
        } else {
            self.overflowed.store(true, Ordering::Relaxed);
        }
    }

    /// A reference into space 3 (ADR-037 H; slice WS-Y4): its object's bit claimed in space 3's
    /// mark bitmap and the object pushed for its scan — always, past the stack's bound too, so
    /// that no rescan walks space 3, which is parsable only by its domains' records (its holes,
    /// its abandoned tails).
    #[cold]
    #[inline(never)]
    fn visit_local(&self, lane: &mut Lane, local: &LocalPart<'_>, w: Oop) {
        let j = local.index(w);
        if local.claim(j) {
            lane.work.push(Work::Local(j));
        }
    }

    /// Scans space 3's object at `j` (ADR-037 H; slice WS-Y4): counted and noted as a semispace
    /// object's scan is — it becomes one of the tail's live objects —, its slots visited, a
    /// slot into a discarded chunk cleared to `nil` (§28.4). No weak object or ephemeron is local
    /// (B.3), and none passes the size cut (8 KiB), so its slots are visited at once.
    fn scan_local(&self, lane: &mut Lane, j: usize) {
        let local = self
            .local
            .as_ref()
            .expect("space 3's work only with space 3");
        let shape = local
            .view
            .shape_at(j)
            .expect("space 3's marked objects have valid headers");
        let n = shape.total_words();
        lane.objects += 1;
        lane.words += n as u64;
        lane.note((local.view.load(j + 1) >> 32) as u32, self.census_span);
        match shape.format {
            Format::Pointers | Format::CompiledCode => {
                for s in j + shape.body_offset..j + n {
                    if self.visit(lane, Oop::from_raw(local.view.load(s))) {
                        local.view.store(s, self.nil.raw());
                        lane.discarded_cleared += 1;
                    }
                }
            }
            Format::Weak | Format::Ephemeron => {
                panic!("ADR-037 B.3: a weak object or an ephemeron at word {j} of space 3")
            }
            Format::Bytes | Format::Words => {}
        }
    }

    /// Scans the claimed object at `i` unless another thread does (its H1 word's bit decides).
    fn scan(&self, lane: &mut Lane, i: usize) {
        if self.side.claim(i + 1) {
            self.scan_claimed(lane, i);
        }
    }

    /// Scans the object at `i`, whose H1 word's bit this thread set (A.2): the bits of its other
    /// words, its end into the record of every region whose start lies inside it, its tag into the
    /// census, its slots visited — a weak object's and an ephemeron's left to the policy.
    fn scan_claimed(&self, lane: &mut Lane, i: usize) {
        let shape = self
            .space
            .shape_at(i)
            .expect("marked objects have valid headers");
        let n = shape.total_words();
        let end = i + n;
        self.side.set_range(i + 2, end);
        // A.2's first objects (the review's m1): every region whose start lies inside the object.
        let mut r = i / REGION_WORDS + 1;
        let mut spanned = 0;
        while r * REGION_WORDS < end {
            spanned += 1;
            if !(spanned > 2 && seeded!(self.switches, FirstObjectMissed)) {
                self.side.regions[r].start.store(end, Ordering::Relaxed);
            }
            r += 1;
        }
        lane.objects += 1;
        lane.words += n as u64;
        lane.note((self.space.load(i + 1) >> 32) as u32, self.census_span);
        match shape.format {
            Format::Pointers | Format::CompiledCode => {
                self.slots(lane, i + shape.body_offset, end);
            }
            Format::Weak | Format::Ephemeron => lane.weak.push(i),
            Format::Bytes | Format::Words => {}
        }
    }

    /// Visits the slots `start..end` a piece at a time, the rest pushed as one item; when the
    /// stack is full the rest is visited here, never left (the review's M2).
    fn slots(&self, lane: &mut Lane, mut start: usize, end: usize) {
        loop {
            let piece = (start + PIECE).min(end);
            if piece < end {
                if lane.work.len() < self.bound {
                    lane.work.push(Work::Slots(piece, end));
                    self.visit_range(lane, start, piece);
                    return;
                }
                if seeded!(self.switches, PieceDropped) {
                    self.visit_range(lane, start, piece);
                    return;
                }
            }
            self.visit_range(lane, start, piece);
            if piece == end {
                return;
            }
            start = piece;
        }
    }

    /// Visits the slots `start..end`, a slot into a discarded chunk cleared to `nil` (§28.4).
    fn visit_range(&self, lane: &mut Lane, start: usize, end: usize) {
        for s in start..end {
            if self.visit(lane, Oop::from_raw(self.space.load(s))) {
                self.space.store(s, self.nil.raw());
                lane.discarded_cleared += 1;
            }
        }
    }

    /// The symbol table's pass over the slots `slots` of its array, by the bitmap
    /// ([`Leader::settle_symbols`]): each slot once, by one thread, no other slot read.
    fn settle_slots(&self, slots: std::ops::Range<usize>) -> SettledSlots {
        let table = self.symbols.as_ref().expect("its slots are settled");
        let empty = table.nil.raw();
        let mut settled = SettledSlots {
            slots: slots.len(),
            ..SettledSlots::default()
        };
        for s in slots {
            let w = self.space.load(s);
            // ADR-033 stage C: a Symbol in the frozen region is always kept, told by its address
            // before any load (ADR-038 H (c)); an empty slot shares its branch, as in the copy's
            // pass (`gc::settle_slots`).
            let (hole, frozen) = (
                w == empty,
                crate::space::in_region_range(self.space.base, w),
            );
            if hole | frozen {
                settled.kept += usize::from(frozen & !hole);
                continue;
            }
            let Some(w) = table.symbol(w) else {
                continue;
            };
            if self.side.marked(self.space.index(w)) {
                settled.kept += 1;
            } else {
                self.space.store(s, crate::symbols::TOMBSTONE.raw());
                settled.dropped += 1;
            }
        }
        settled
    }

    /// A released waiter (ADR-023 D.1, D.4): an ephemeron's slots visited, or an ephemeron root's
    /// key and value part marked.
    fn release(&self, lane: &mut Lane, waiter: Waiter) {
        match waiter {
            Waiter::Heap(at) => {
                let shape = self
                    .space
                    .shape_at(at)
                    .expect("marked objects have valid headers");
                self.visit_range(lane, at + shape.body_offset, at + shape.total_words());
            }
            Waiter::Root(k) => self.reach_root(lane, k as usize),
        }
    }

    /// Ephemeron root `k`'s key is reached: its key and value part are marked; their oops are
    /// mapped after the summary (a value in a discarded chunk to `nil` there).
    fn reach_root(&self, lane: &mut Lane, k: usize) {
        let (key, values) = {
            let mut t = lock(&self.roots);
            t.reached[k] = true;
            let values: Vec<Oop> = t.value_range(k).map(|v| t.values[v]).collect();
            (t.keys[k], values)
        };
        self.visit(lane, key);
        for value in values {
            self.visit(lane, value);
        }
    }

    /// One item of a rescan (A.2): the objects of the chunks `from..to`, walked by their headers —
    /// which no thread changes but in their GC mark and H1 while marking —, every claimed object
    /// whose H1 word's bit is clear scanned, unless its H0 still carries a deferred key's mark: its
    /// claimer is settling it, and pushes it or leaves it for the next rescan.
    fn rescan(&self, lane: &mut Lane, from: usize, to: usize) {
        for c in &self.chunks[from..to] {
            if c.discarded {
                continue;
            }
            let mut i = c.start;
            while i < c.top {
                let shape = self
                    .space
                    .shape_at(i)
                    .expect("heap invariant: valid header");
                if self.side.marked(i) && !self.side.marked(i + 1) {
                    let h0 = Header0::from_raw(self.space.words[i].load(Ordering::Acquire));
                    if !h0.gc_mark() && self.side.claim(i + 1) {
                        self.scan_claimed(lane, i);
                    }
                }
                i += shape.total_words();
            }
        }
    }

    // ---------------------------------------------------------------------------------------
    // The summary (A.3).

    /// The regions of stripe `k`.
    fn stripe(&self, k: usize) -> std::ops::Range<usize> {
        k * STRIPE_REGIONS..((k + 1) * STRIPE_REGIONS).min(self.regions)
    }

    /// The words of region `r` below the carved top.
    fn region_words(&self, r: usize) -> usize {
        self.top.saturating_sub(r * REGION_WORDS).min(REGION_WORDS)
    }

    /// Stripe `k`'s count: each region's live words (left in its `dest`) and its blocks' offsets,
    /// where its objects begin and its first object (A.2's records read and replaced); the
    /// stripe's live words and its first region whose words are not all live.
    fn count(&self, k: usize) {
        let side = self.side;
        let blocks = side.bits.len();
        let mut total = 0;
        let mut not_full = usize::MAX;
        for r in self.stripe(k) {
            let mut within = 0u16;
            for b in r * REGION_BLOCKS..((r + 1) * REGION_BLOCKS).min(blocks) {
                side.offsets[b].store(within, Ordering::Relaxed);
                within += side.bits[b].load(Ordering::Relaxed).count_ones() as u16;
            }
            let live = usize::from(within);
            let region = &side.regions[r];
            region.dest.store(live, Ordering::Relaxed);
            total += live;
            if not_full == usize::MAX && live < self.region_words(r) {
                not_full = r;
            }
            let base = r * REGION_WORDS;
            let start = region.start.load(Ordering::Relaxed).max(base).min(self.top);
            region.start.store(start, Ordering::Relaxed);
            let first = side
                .next_set(start, (base + REGION_WORDS).min(self.top))
                .map_or(NO_FIRST, |f| (f - base) as u16);
            region.first.store(first, Ordering::Relaxed);
        }
        self.stripes[k].store(total, Ordering::Relaxed);
        self.not_full[k].store(not_full, Ordering::Relaxed);
    }

    /// Stripe `k`'s fill: each region's destination, the live words below it (its stripe's base
    /// from the leader's scan, then the regions' live words before it).
    fn fill(&self, k: usize) {
        let mut below = self.stripes[k].load(Ordering::Relaxed);
        for r in self.stripe(k) {
            let dest = &self.side.regions[r].dest;
            let live = dest.load(Ordering::Relaxed);
            dest.store(below, Ordering::Relaxed);
            below += live;
        }
    }

    /// Stripe `k` of the side tables cleared (the bitmap and the regions' first-object records),
    /// so that the next compaction finds them zero. In the test builds the stripe's other words —
    /// the block offsets, the records' destinations, first objects, waits and ranges, which the
    /// next compaction writes before it reads them — are given a poison instead of the values
    /// this one left (`SideTables`' documentation; ADR-034 C.5, slice WS-RC2c): a word read before
    /// its write would meet the poison where it would meet this compaction's value — in tables
    /// kept to the next compaction, and on macOS after a give-back that kept the value —, a value
    /// past every table and space. Where such a word reads zero instead (fresh tables, the share
    /// past this compaction's top, Linux after a give-back) the poison changes nothing; no seeded
    /// defect shows it catching a read (the review's n3): a guard, not a demonstrated check.
    fn clear(&self, k: usize) {
        let side = self.side;
        let regions = self.stripe(k);
        let blocks =
            regions.start * REGION_BLOCKS..(regions.end * REGION_BLOCKS).min(side.bits.len());
        #[cfg(any(test, feature = "heap-verify"))]
        for offset in &side.offsets[blocks.clone()] {
            offset.store(POISON_16, Ordering::Relaxed);
        }
        for word in &side.bits[blocks] {
            word.store(0, Ordering::Relaxed);
        }
        for region in &side.regions[regions] {
            if !seeded!(self.switches, StartNotCleared) {
                region.start.store(0, Ordering::Relaxed);
            }
            #[cfg(any(test, feature = "heap-verify"))]
            {
                region.dest.store(POISON_WORD, Ordering::Relaxed);
                region.first.store(POISON_16, Ordering::Relaxed);
                region.shadow.store(POISON_16, Ordering::Relaxed);
                for field in [&region.waits, &region.unblock_from, &region.unblock_to] {
                    field.store(POISON_32, Ordering::Relaxed);
                }
            }
        }
    }

    // ---------------------------------------------------------------------------------------
    // The slide (A.4).

    /// The region at position `j` of the list of regions that hold an object.
    fn holding(&self, j: usize) -> usize {
        self.ne.get().expect("the slide's list is set")[j] as usize
    }

    /// Slides region `ne[j]` (A.4): its objects in address order, each read where it lies, moved
    /// down to new(A) (an overlapping move, its destination never above its source) unless the
    /// region lies in the dense prefix, and its reference slots rewritten to new(target) — a large
    /// object's in pieces pushed as work —; then the regions it unblocks whose count reaches zero
    /// are pushed.
    fn slide(&self, lane: &mut Lane, j: usize) {
        #[cfg(test)]
        let started = std::time::Instant::now();
        let side = self.side;
        let s = self.holding(j);
        let base = s * REGION_WORDS;
        let end = (base + REGION_WORDS).min(self.top);
        let moves = s >= self.dense_regions.load(Ordering::Relaxed);
        let mut at = side.first(s).expect("a region in the list holds an object");
        loop {
            let shape = self
                .space
                .shape_at(at)
                .expect("marked objects have valid headers");
            let n = shape.total_words();
            let new = side.new_index(at);
            debug_assert!(new <= at, "a destination never above its source (A.4)");
            // The dense prefix's objects stay (there new(A) is A): their slots are rewritten where
            // they lie.
            let dst = if moves { new } else { at };
            if dst != at {
                for k in 0..n {
                    self.space.store(dst + k, self.space.load(at + k));
                }
                lane.moved += n as u64;
            }
            #[cfg(feature = "gc-census")]
            lane.census_moves.push((
                self.space.address(at).raw(),
                self.space.address(dst).raw(),
                n as u64,
            ));
            if shape.format.holds_oops() {
                let (b, e) = (dst + shape.body_offset, dst + n);
                if e - b > PIECE {
                    lane.work.push(Work::Rewrite(b, e));
                } else {
                    self.rewrite_range(b, e);
                }
            }
            match side.next_set(at + n, end) {
                Some(next) => at = next,
                None => break,
            }
        }
        lane.slid += 1;
        #[cfg(test)]
        {
            self.run.slides.fetch_add(1, Ordering::Relaxed);
            lane.slide_time += started.elapsed();
        }
        if side.regions[s].shadow.load(Ordering::Relaxed) == IN_PLACE {
            lane.in_place += 1;
        }
        let depth = self.run_depth(j, 0);
        self.unblock(lane, j, depth);
    }

    /// The run's depth of an item of the `j`-th region (`Run`; the test and `gc-log` builds): one
    /// more than the latest of its waits' reads and `after`; 0 elsewhere.
    #[inline]
    fn run_depth(&self, j: usize, after: u32) -> u32 {
        #[cfg(any(test, feature = "gc-log"))]
        {
            let ready = self
                .run
                .ready
                .get()
                .map_or(0, |r| r[j].load(Ordering::Acquire));
            let depth = ready.max(after) + 1;
            self.run.longest[j % RUN_SHARDS].note(depth);
            depth
        }
        #[cfg(not(any(test, feature = "gc-log")))]
        {
            let _ = (j, after);
            0
        }
    }

    /// Records that the `d`-th region waits for a read of the run's depth `depth` (`Run`).
    #[inline]
    fn run_waits(&self, d: usize, depth: u32) {
        #[cfg(any(test, feature = "gc-log"))]
        if let Some(ready) = self.run.ready.get() {
            ready[d].fetch_max(depth, Ordering::AcqRel);
        }
        #[cfg(not(any(test, feature = "gc-log")))]
        let _ = (d, depth);
    }

    /// Lowers the counts of the regions the `j`-th one unblocks, its read range read at the run's
    /// depth `depth` (`Run`), and hands those that reach zero on
    /// ([`waits_done`](Self::waits_done)), so that the lowest is taken first (the highest under the
    /// tests' adversarial order).
    fn unblock(&self, lane: &mut Lane, j: usize, depth: u32) {
        let side = self.side;
        let region = &side.regions[self.holding(j)];
        let (from, to) = (
            region.unblock_from.load(Ordering::Relaxed) as usize,
            region.unblock_to.load(Ordering::Relaxed) as usize,
        );
        let mut unblock = |d: usize| {
            self.run_waits(d, depth);
            if side.regions[self.holding(d)]
                .waits
                .fetch_sub(1, Ordering::AcqRel)
                == 1
            {
                self.waits_done(lane, d);
            }
        };
        if self.adversarial() {
            (from..to).for_each(&mut unblock);
        } else {
            (from..to).rev().for_each(&mut unblock);
        }
    }

    /// The `d`-th region's waits are done (A.4), seen by the slide that lowered its count to zero:
    /// a region the plan did not shadow slides in place; **a shadow** (D132) not yet taken slides
    /// in place too, waiting as without shadows; one taken whose slide into its buffer still runs
    /// is marked so, for that slide's end to push its copy back; one slid into its buffer is
    /// copied back. The join is the shadow state's: whichever of its slide's end and its waits'
    /// end comes second pushes the copy back, once.
    fn waits_done(&self, lane: &mut Lane, d: usize) {
        let state = &self.side.regions[self.holding(d)].shadow;
        let mut now = state.load(Ordering::Acquire);
        loop {
            let next = match now & SHADOW_KIND {
                NONE => {
                    lane.work.push(Work::Slide(d));
                    return;
                }
                PLANNED => IN_PLACE,
                TAKEN => now & !SHADOW_KIND | READY,
                SLID => {
                    lane.work.push(Work::Back(d));
                    return;
                }
                // The seeded defect `ShadowNotJoined`: its copy back ran, or was pushed, already.
                _ if seeded!(self.switches, ShadowNotJoined) => return,
                kind => unreachable!("ADR-034 A.4 (D132): a shadow's waits end once ({kind:#x})"),
            };
            match state.compare_exchange_weak(now, next, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) if next == IN_PLACE => {
                    lane.work.push(Work::Slide(d));
                    return;
                }
                Ok(_) => return,
                Err(seen) => now = seen,
            }
        }
    }

    /// The `j`-th region's write range W (A.4): where its first object goes, and where the next
    /// region's goes, the live words for the last.
    fn write_range(&self, j: usize) -> (usize, usize) {
        let ne = self.ne.get().expect("the slide's list is set");
        let new_first = |j: usize| {
            let s = ne[j] as usize;
            let region = &self.side.regions[s];
            region.dest.load(Ordering::Relaxed) + region.start.load(Ordering::Relaxed)
                - s * REGION_WORDS
        };
        let end = if j + 1 < ne.len() {
            new_first(j + 1)
        } else {
            self.live.load(Ordering::Relaxed)
        };
        (new_first(j), end)
    }

    /// The words of buffer `b` of the pool.
    fn buffer(&self, b: usize) -> &[AtomicU64] {
        &self.pool[b * SHADOW_BUFFER_WORDS..(b + 1) * SHADOW_BUFFER_WORDS]
    }

    /// **A shadow's slide** (D132): the `j`-th region, taken with a buffer, slides into it — its
    /// objects in address order, each read where it lies and written to its place in the buffer,
    /// W's start at the buffer's, and each reference slot of an object within a piece rewritten
    /// there; an object past a piece is flagged, its slots rewritten after the copy back —, so that
    /// it writes nothing of the heap and waits for none. Then the regions it unblocks, its read
    /// range read, and the join (a copy back pushed where the region's waits are done).
    fn shadow(&self, lane: &mut Lane, j: usize) {
        #[cfg(test)]
        let started = std::time::Instant::now();
        let side = self.side;
        let s = self.holding(j);
        let state = &side.regions[s].shadow;
        let b = usize::from(state.load(Ordering::Acquire) & SHADOW_BUFFER);
        let buffer = self.buffer(b);
        let end = (s * REGION_WORDS + REGION_WORDS).min(self.top);
        let mut at = side.first(s).expect("a region in the list holds an object");
        let base = side.new_index(at);
        let mut large = false;
        loop {
            let shape = self
                .space
                .shape_at(at)
                .expect("marked objects have valid headers");
            let n = shape.total_words();
            let dst = side.new_index(at) - base;
            debug_assert!(
                dst + n <= SHADOW_BUFFER_WORDS,
                "D132: a shadow's write range fits its buffer"
            );
            for k in 0..n {
                buffer[dst + k].store(self.space.load(at + k), Ordering::Relaxed);
            }
            lane.moved += n as u64;
            #[cfg(feature = "gc-census")]
            lane.census_moves.push((
                self.space.address(at).raw(),
                self.space.address(base + dst).raw(),
                n as u64,
            ));
            if shape.format.holds_oops() {
                let (from, to) = (dst + shape.body_offset, dst + n);
                if to - from > PIECE {
                    large = true;
                } else {
                    self.rewrite_words(&buffer[from..to]);
                }
            }
            match side.next_set(at + n, end) {
                Some(next) => at = next,
                None => break,
            }
        }
        lane.slid += 1;
        lane.buffered += 1;
        #[cfg(test)]
        {
            self.run.slides.fetch_add(1, Ordering::Relaxed);
            lane.slide_time += started.elapsed();
        }
        if large {
            state.fetch_or(SHADOW_LARGE, Ordering::AcqRel);
        }
        if seeded!(self.switches, BufferReleasedEarly) {
            self.give_buffer(b);
        }
        // The run's depth: one more than the copy back that last returned the buffer, and the
        // copy back's wait for this slide.
        #[cfg(any(test, feature = "gc-log"))]
        let depth = {
            let depth = self.run.buffers[b].load(Ordering::Acquire) + 1;
            self.run.longest[j % RUN_SHARDS].note(depth);
            self.run_waits(j, depth);
            depth
        };
        #[cfg(not(any(test, feature = "gc-log")))]
        let depth = 0;
        self.unblock(lane, j, depth);
        // The join: the second of this slide's end and the waits' end pushes the copy back, on
        // top of the regions just unblocked, so that the buffer comes back first.
        let mut now = state.load(Ordering::Acquire);
        loop {
            match now & SHADOW_KIND {
                _ if seeded!(self.switches, ShadowNotJoined) => {
                    lane.work.push(Work::Back(j));
                    break;
                }
                TAKEN => match state.compare_exchange_weak(
                    now,
                    now & !SHADOW_KIND | SLID,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                ) {
                    Ok(_) => break,
                    Err(seen) => now = seen,
                },
                READY => {
                    lane.work.push(Work::Back(j));
                    break;
                }
                kind => unreachable!("ADR-034 A.4 (D132): a shadow's slide ends once ({kind:#x})"),
            }
        }
    }

    /// **A shadow's copy back** (D132): its buffer's words copied into its write range W, its
    /// waits done — every region whose read range W meets has read it —, then the slots of each
    /// object past a piece rewritten there, in pieces pushed as work, as a large object's are;
    /// the buffer returned to the pool. Nothing waits for it: the regions above waited for the
    /// read alone, and no other slide reads or writes W.
    fn copy_back(&self, lane: &mut Lane, j: usize) {
        let state = &self.side.regions[self.holding(j)].shadow;
        let now = state.load(Ordering::Acquire);
        let b = usize::from(now & SHADOW_BUFFER);
        let (start, end) = self.write_range(j);
        for (k, word) in self.buffer(b)[..end - start].iter().enumerate() {
            self.space.store(start + k, word.load(Ordering::Relaxed));
        }
        if now & SHADOW_LARGE != 0 {
            let mut at = start;
            while at < end {
                let shape = self
                    .space
                    .shape_at(at)
                    .expect("a shadow copies whole objects back");
                let n = shape.total_words();
                if shape.format.holds_oops() && n - shape.body_offset > PIECE {
                    lane.work
                        .push(Work::Rewrite(at + shape.body_offset, at + n));
                }
                at += n;
            }
        }
        state.store(COPIED | (now & SHADOW_BUFFER), Ordering::Release);
        lane.copied_back += 1;
        // The run's depth: one more than its waits' reads and its own slide; the buffer's next
        // shadow waits for it.
        let depth = self.run_depth(j, 0);
        #[cfg(any(test, feature = "gc-log"))]
        self.run.buffers[b].store(depth, Ordering::Release);
        #[cfg(not(any(test, feature = "gc-log")))]
        let _ = depth;
        if !seeded!(self.switches, BufferReleasedEarly) {
            self.give_buffer(b);
        }
    }

    /// Takes the next shadow of the plan a thread may take with a buffer (D132), for a thread
    /// with no other work: those below it slid in place are passed, ascending, so that the lowest
    /// segments of a long chain run first and each buffer comes back soon; `false` when none is
    /// left or no buffer is free. A thread never goes idle while it could take one
    /// ([`run_phase`](Self::run_phase), [`idle_wait`](Self::idle_wait)): where every buffer is
    /// held, the lowest holder's waits depend on regions below it alone, every shadow below it
    /// taken or slid in place, so some thread is busy until its copy back returns a buffer.
    fn take_shadow(&self, lane: &mut Lane) -> bool {
        let Some(shadows) = self.shadows.get() else {
            return false;
        };
        loop {
            let c = self.next_shadow.load(Ordering::Acquire);
            let Some(&j) = shadows.get(c) else {
                return false;
            };
            let j = j as usize;
            let state = &self.side.regions[self.holding(j)].shadow;
            if state.load(Ordering::Acquire) == PLANNED {
                let Some(b) = self.take_buffer() else {
                    return false;
                };
                if state
                    .compare_exchange(
                        PLANNED,
                        TAKEN | b as u16,
                        Ordering::AcqRel,
                        Ordering::Acquire,
                    )
                    .is_ok()
                {
                    let _ = self.next_shadow.compare_exchange(
                        c,
                        c + 1,
                        Ordering::AcqRel,
                        Ordering::Relaxed,
                    );
                    lane.work.push(Work::Shadow(j));
                    return true;
                }
                self.give_buffer(b);
            }
            let _ =
                self.next_shadow
                    .compare_exchange(c, c + 1, Ordering::AcqRel, Ordering::Relaxed);
        }
    }

    /// Whether a shadow may be there to take: one left, and a buffer free (hints).
    fn shadow_offered(&self) -> bool {
        self.free_count.load(Ordering::Relaxed) > 0
            && self
                .shadows
                .get()
                .is_some_and(|s| self.next_shadow.load(Ordering::Relaxed) < s.len())
    }

    /// A free buffer of the pool, if one is.
    fn take_buffer(&self) -> Option<usize> {
        if self.free_count.load(Ordering::Relaxed) == 0 {
            return None;
        }
        let mut free = lock(&self.free);
        let b = free.pop()?;
        self.free_count.store(free.len(), Ordering::Relaxed);
        Some(usize::from(b))
    }

    /// Returns buffer `b` to the pool.
    fn give_buffer(&self, b: usize) {
        let mut free = lock(&self.free);
        free.push(b as u16);
        self.free_count.store(free.len(), Ordering::Release);
    }

    /// The tests' eager orders ([`eager_here`]): a thread takes every shadow it can before its
    /// other work, and slides it at once or behind that work.
    #[cfg(test)]
    fn eager_take(&self, lane: &mut Lane) {
        match self.switches.eager {
            Eager::Off => {}
            Eager::First => {
                self.take_shadow(lane);
            }
            Eager::Behind => {
                if self.take_shadow(lane) {
                    let shadow = lane.work.pop().expect("the shadow taken");
                    lane.work.insert(0, shadow);
                }
            }
        }
    }

    /// Whether the ready regions are taken highest first (the tests' adversarial order).
    fn adversarial(&self) -> bool {
        #[cfg(test)]
        {
            self.switches.adversarial
        }
        #[cfg(not(test))]
        false
    }

    /// Rewrites the slots `start..end` a piece at a time, the rest pushed as one item.
    fn rewrite(&self, lane: &mut Lane, start: usize, end: usize) {
        let piece = (start + PIECE).min(end);
        if piece < end && !seeded!(self.switches, PiecesNotRewritten) {
            lane.work.push(Work::Rewrite(piece, end));
        }
        self.rewrite_range(start, piece);
    }

    /// Rewrites each reference slot of `start..end` to new(target), from the tables alone.
    fn rewrite_range(&self, start: usize, end: usize) {
        for s in start..end {
            let mut w = Oop::from_raw(self.space.load(s));
            if !w.is_reference() {
                continue;
            }
            if w.raw().wrapping_sub(self.space.base) >= crate::space::SPACE_STRIDE {
                // ADR-033 stage C: a reference into the frozen region stays as it is.
                if crate::space::in_region_range(self.space.base, w.raw()) {
                    continue;
                }
                // ADR-037 H (slice WS-Y4): a reference into space 3 maps through its object's
                // copy in the tail.
                if let Some(local) = &self.local
                    && local.covers(w)
                {
                    w = local.forwarded(w);
                }
            }
            let j = self.space.index(w);
            debug_assert!(
                self.side.marked(j),
                "ADR-034 A.2: a marked object's reference {w:?} to an unmarked word"
            );
            if seeded!(self.switches, SlotNotRewritten) && j != self.side.new_index(j) {
                continue;
            }
            self.space
                .store(s, self.space.address(self.side.new_index(j)).raw());
        }
    }

    /// [`rewrite_range`](Self::rewrite_range) over words of a shadow's buffer (D132).
    fn rewrite_words(&self, words: &[AtomicU64]) {
        for word in words {
            let mut w = Oop::from_raw(word.load(Ordering::Relaxed));
            if !w.is_reference() {
                continue;
            }
            if w.raw().wrapping_sub(self.space.base) >= crate::space::SPACE_STRIDE {
                // ADR-033 stage C: a reference into the frozen region stays as it is, in a
                // shadow's buffer as in place (slice WS-FC4: its gate's compacting comparison at
                // 4 threads and more found the address test missing here, where only a helper's
                // shadow slides).
                if crate::space::in_region_range(self.space.base, w.raw()) {
                    continue;
                }
                // ADR-037 H (slice WS-Y4): space 3's references through their copies, as in
                // place.
                if let Some(local) = &self.local
                    && local.covers(w)
                {
                    w = local.forwarded(w);
                }
            }
            let j = self.space.index(w);
            debug_assert!(
                self.side.marked(j),
                "ADR-034 A.2: a marked object's reference {w:?} to an unmarked word"
            );
            if seeded!(self.switches, SlotNotRewritten) && j != self.side.new_index(j) {
                continue;
            }
            word.store(
                self.space.address(self.side.new_index(j)).raw(),
                Ordering::Relaxed,
            );
        }
    }

    // ---------------------------------------------------------------------------------------
    // The phases (ADR-032 A.3: `gc_par`'s protocol, the same steps, checked by `copy_model.rs`).

    fn process(&self, lane: &mut Lane, work: Work) {
        match work {
            Work::Object(i) => self.scan(lane, i),
            Work::Local(j) => self.scan_local(lane, j),
            Work::Slots(b, e) => self.slots(lane, b, e),
            Work::Rescan(from, to) => self.rescan(lane, from, to),
            Work::Symbols(b, e) => {
                let end = self.pass.piece(b, e);
                if end < e {
                    lane.work.push(Work::Symbols(end, e));
                }
                self.pass.add(lane.me, self.settle_slots(b..end));
            }
            Work::Count(k) => self.count(k),
            Work::Fill(k) => self.fill(k),
            Work::Slide(j) => self.slide(lane, j),
            Work::Shadow(j) => self.shadow(lane, j),
            Work::Back(j) => self.copy_back(lane, j),
            Work::Rewrite(b, e) => self.rewrite(lane, b, e),
            Work::Clear(k) => self.clear(k),
        }
    }

    /// Half of `w`, for an idle thread, at a slot.
    fn split(w: Work) -> Option<(Work, Work)> {
        match w {
            Work::Slots(b, e) if e - b >= SPLIT_MIN => {
                let mid = b + (e - b) / 2;
                Some((Work::Slots(b, mid), Work::Slots(mid, e)))
            }
            Work::Symbols(b, e) if e - b >= SPLIT_MIN => {
                let mid = b + (e - b) / 2;
                Some((Work::Symbols(b, mid), Work::Symbols(mid, e)))
            }
            Work::Rewrite(b, e) if e - b >= SPLIT_MIN => {
                let mid = b + (e - b) / 2;
                Some((Work::Rewrite(b, mid), Work::Rewrite(mid, e)))
            }
            _ => None,
        }
    }

    /// While another thread is idle and this thread's deque is empty: the older half of its stack,
    /// or half of its one item, into its deque.
    fn donate(&self, lane: &mut Lane) {
        let deque = &self.deques[lane.me];
        if deque.len.load(Ordering::Relaxed) > 0 {
            return;
        }
        if lane.work.len() >= 2 {
            let n = lane.work.len() / 2;
            deque.give(lane.work.drain(..n));
        } else if let Some(w) = lane.work.pop() {
            match Self::split(w) {
                Some((keep, give)) => {
                    lane.work.push(keep);
                    deque.give([give]);
                }
                None => lane.work.push(w),
            }
        }
    }

    fn steal(&self, lane: &mut Lane) -> bool {
        let n = self.deques.len();
        for k in 1..n {
            if let Some(w) = self.deques[(lane.me + k) % n].pop() {
                lane.work.push(w);
                return true;
            }
        }
        false
    }

    fn busy_up(&self) -> bool {
        self.phase
            .try_update(Ordering::AcqRel, Ordering::Acquire, |w| {
                (w & BUSY_MASK != 0).then_some(w + 1)
            })
            .is_ok()
    }

    fn busy_down(&self) -> bool {
        self.phase.fetch_sub(1, Ordering::AcqRel) & BUSY_MASK == 1
    }

    fn idle_wait(&self, lane: &mut Lane) -> bool {
        self.idle.fetch_add(1, Ordering::Relaxed);
        let found = 'wait: {
            if self.busy_down() {
                break 'wait false;
            }
            let n = self.deques.len();
            let mut backoff = Backoff::new();
            loop {
                if self.phase.load(Ordering::Acquire) & BUSY_MASK == 0 {
                    break 'wait false;
                }
                for k in 1..n {
                    let d = &self.deques[(lane.me + k) % n];
                    if d.len.load(Ordering::Relaxed) == 0 {
                        continue;
                    }
                    if !self.busy_up() {
                        break 'wait false;
                    }
                    if let Some(w) = d.pop() {
                        lane.work.push(w);
                        break 'wait true;
                    }
                    if self.busy_down() {
                        break 'wait false;
                    }
                }
                // A shadow to take with a free buffer (D132), as a deque's work.
                if self.shadow_offered() {
                    if !self.busy_up() {
                        break 'wait false;
                    }
                    if self.take_shadow(lane) {
                        break 'wait true;
                    }
                    if self.busy_down() {
                        break 'wait false;
                    }
                }
                #[cfg(test)]
                self.step(lane);
                backoff.snooze();
            }
        };
        self.idle.fetch_sub(1, Ordering::Relaxed);
        found
    }

    /// Notes a step of `lane`'s thread in the slide's phase (slice WS-K84's readings).
    #[cfg(test)]
    fn step(&self, lane: &mut Lane) {
        if !self.run.sliding.load(Ordering::Relaxed) {
            return;
        }
        let now = self.run.slides.load(Ordering::Relaxed);
        lane.steps = Some(match lane.steps {
            None => (now, now, 0),
            Some((first, last, gap)) => (first, now, gap.max(now - last)),
        });
    }

    /// One thread's part of a phase: its released waiters and its own work, its donations back, a
    /// steal, and the idle wait, until no thread is busy.
    fn run_phase(&self, lane: &mut Lane) {
        #[cfg(test)]
        self.step(lane);
        self.run_phase_steps(lane);
        #[cfg(test)]
        if self.run.sliding.load(Ordering::Relaxed) {
            self.step(lane);
            if let Some((first, _, gap)) = lane.steps.take() {
                lock(&self.run.steps).push((lane.me, first, gap));
            }
        }
    }

    /// [`run_phase`](Self::run_phase)'s loop.
    fn run_phase_steps(&self, lane: &mut Lane) {
        loop {
            loop {
                #[cfg(test)]
                self.step(lane);
                #[cfg(test)]
                self.eager_take(lane);
                if let Some(waiter) = lane.released.pop() {
                    self.release(lane, waiter);
                } else if let Some(w) = lane.work.pop() {
                    self.process(lane, w);
                } else {
                    break;
                }
                lane.busy = true;
                if self.idle.load(Ordering::Relaxed) > 0 {
                    self.donate(lane);
                }
            }
            if self.deques[lane.me].take(&mut lane.work)
                || self.steal(lane)
                || self.take_shadow(lane)
            {
                continue;
            }
            if !self.idle_wait(lane) {
                return;
            }
        }
    }

    /// The leader's phase (`gc_par`'s `Job::scan`): one every thread of the job may join, once the
    /// leader has work; it returns when no thread is busy and every helper that joined has left,
    /// the weak objects they scanned added to `weak`.
    fn lead_phase(&self, lane: &mut Lane, weak: &mut Vec<usize>) {
        weak.append(&mut lane.weak);
        if !lane.has_work() {
            return;
        }
        self.left.store(0, Ordering::Relaxed);
        let generation = (self.phase.load(Ordering::Relaxed) >> 32) + 1;
        self.phase
            .store(generation << 32 | REGISTERED_ONE | 1, Ordering::Release);
        if self.deques.len() > 1 && lane.work.len() >= 2 {
            let n = lane.work.len() / 2;
            self.deques[lane.me].give(lane.work.drain(..n));
        }
        self.run_phase(lane);
        let registered = ((self.phase.load(Ordering::Acquire) >> 16) & BUSY_MASK) as usize;
        let mut backoff = Backoff::new();
        while self.left.load(Ordering::Acquire) + 1 < registered {
            backoff.snooze();
        }
        weak.append(&mut lock(&self.weak_in));
        weak.append(&mut lane.weak);
    }
}

/// Ends the job when the leader's part ends and withdraws it from the heap's job slot
/// ([`Finish::end`]). Deliberately no drop guard: a panic of the leader must reach [`or_abort`]
/// before anything waits for the helpers, which spin in a phase the leader will never end — a
/// retraction run by an unwinding would wait for them for ever (the copy's review finding M1,
/// ADR-032's notes of slice WS-R1P.1; the copy keeps its guard outside its `or_abort`).
struct Finish<'j, 'a> {
    job: &'j Job<'a>,
    slot: Option<&'j crate::gc_par::JobSlot>,
}

impl Finish<'_, '_> {
    /// No phase opens any more, the helpers leave, and the job is withdrawn once none is inside.
    fn end(self) {
        self.job.finished.store(true, Ordering::Release);
        if let Some(slot) = self.slot {
            slot.retract();
        }
    }
}

impl Helpable for Job<'_> {
    fn participate(&self) -> bool {
        or_abort("helper", || {
            if self.finished.load(Ordering::Acquire) {
                return false;
            }
            let me = self.next_seat.fetch_add(1, Ordering::Relaxed);
            if me >= self.deques.len() {
                return false;
            }
            let mut lane = Lane::new(me);
            let mut seen = 0;
            loop {
                let mut backoff = Backoff::new();
                loop {
                    if self.finished.load(Ordering::Acquire) {
                        if lane.busy {
                            lock(&self.lanes).push(lane);
                        }
                        return true;
                    }
                    let w = self.phase.load(Ordering::Acquire);
                    let generation = w >> 32;
                    if generation != seen {
                        if w & BUSY_MASK == 0 {
                            seen = generation;
                        } else if self
                            .phase
                            .compare_exchange_weak(
                                w,
                                w + REGISTERED_ONE + 1,
                                Ordering::AcqRel,
                                Ordering::Acquire,
                            )
                            .is_ok()
                        {
                            seen = generation;
                            break;
                        } else {
                            continue;
                        }
                    }
                    backoff.snooze();
                }
                self.run_phase(&mut lane);
                lock(&self.weak_in).append(&mut lane.weak);
                self.left.fetch_add(1, Ordering::Release);
            }
        })
    }

    fn what(&self) -> &'static str {
        "a compaction"
    }
}

/// The roots of a collection's stop visited once as `visit` (ADR-034 A.5), in the copy's order —
/// `nil`, the image root, the class table, the leader's holders `roots`, the lent roots —, the
/// weak policy's reports and the ephemeron roots' naming open on this thread; answers what they
/// collected.
fn visit_roots(
    heap: &SharedHeap,
    roots: &mut [&mut dyn Roots],
    lent: &[&WorkerSlot],
    visit: Visit,
    visitor: &mut dyn FnMut(&mut Oop),
) -> (Vec<weak::AttemptOwner>, Vec<ephemeron::NamedGroup>) {
    weak::begin_reports();
    ephemeron::begin_naming();
    let mut nil = heap.nil();
    visitor(&mut nil);
    let mut root = heap.image_root();
    visitor(&mut root);
    if visit.rewrites() {
        heap.nil.store(nil.raw(), Ordering::Relaxed);
        heap.image_root.store(root.raw(), Ordering::Relaxed);
    }
    heap.classes.trace(visitor);
    // ADR-033 stage C (G.3): the frozen region's outward list, marked in the first visit and
    // mapped and stored back in the second.
    heap.trace_outward(visit, visitor);
    for r in roots.iter_mut() {
        r.trace(visit, visitor);
    }
    for slot in lent {
        slot.trace_lent(visit, visitor);
    }
    (weak::end_reports(), ephemeron::end_naming())
}

/// What a compaction does to one root it is handed in its rewrite visit (A.5): a discarded chunk's
/// object becomes `new_nil` (counted), an oop of the semispace new(oop) — its bit asserted in every
/// build (A.3's guard) —, anything else stays.
struct Mapping<'a, 'l> {
    space: View<'a>,
    side: Side<'a>,
    /// Space 3 under `--low-latency` (ADR-037 H; slice WS-Y4): a root into it maps through its
    /// object's copy in the tail.
    local: Option<&'l LocalPart<'a>>,
    new_nil: Oop,
    discarded: u64,
}

impl Mapping<'_, '_> {
    fn map(&mut self, mut o: Oop) -> Oop {
        if !o.is_reference() {
            return o;
        }
        if let Some(local) = self.local
            && local.covers(o)
        {
            o = local.forwarded(o);
        }
        if !self.space.covers(o.raw()) {
            return o;
        }
        let i = self.space.index(o);
        if Header0::from_raw(self.space.load(i)).forwarding_address() == Some(0) {
            self.discarded += 1;
            return self.new_nil;
        }
        assert!(
            self.side.marked(i),
            "ADR-034 A.5: a root's target {o:?} is unmarked in the rewrite visit (new()'s guard, \
             A.3): a root rewritten twice, or one the mark visit was not handed"
        );
        self.space.address(self.side.new_index(i))
    }
}

/// The leader's side of a compaction: its own lane and the serial steps.
struct Leader<'j, 'a> {
    job: &'j Job<'a>,
    lane: Lane,
    weak: Vec<usize>,
    settled: usize,
    weak_pass: Vec<usize>,
    ephemerons_strong: bool,
    weak_strong: u64,
    weak_values: u64,
    ephemerons_cleared: u64,
    ephemerons_deferred: u64,
    symbols_dropped: u64,
    weak_cleared: u64,
    rescans: u64,
    /// The ephemerons and ephemeron roots whose key is a space 3 object not marked yet, by its
    /// word (ADR-037 H; slice WS-Y4): released by the leader between marking phases once the key
    /// is marked, cleared or left unreached at the fixpoint's end.
    local_pending: Vec<(usize, Waiter)>,
    /// Space 3's words the evacuation copied into the tail (ADR-037 H; slice WS-Y4).
    evacuated: usize,
    /// What the plan answered (A.4, D132; B.4's record, the tests).
    plan: PlanReadings,
    /// Slice WS-RC5's what-ifs (measuring build `gc-log`; [`what_if`]).
    #[cfg(feature = "gc-log")]
    what_if: Option<[u64; crate::gc_log::WHAT_IF_FIELDS]>,
}

impl Leader<'_, '_> {
    /// A marking phase, then a rescan after each one that overflowed, until none does (A.2).
    fn mark(&mut self) {
        loop {
            self.mark_phases();
            if !self.release_local() {
                return;
            }
        }
    }

    /// The waiters on space 3 keys marked since they waited released into the leader's lane
    /// (ADR-037 H; slice WS-Y4): `true` when one was, for another marking phase.
    fn release_local(&mut self) -> bool {
        let Some(local) = &self.job.local else {
            return false;
        };
        let mut released = false;
        let mut k = 0;
        while k < self.local_pending.len() {
            let (j, waiter) = self.local_pending[k];
            if local.marked(j) {
                self.local_pending.swap_remove(k);
                self.job.release(&mut self.lane, waiter);
                released = true;
            } else {
                k += 1;
            }
        }
        released
    }

    /// A marking phase and its rescans (A.2).
    fn mark_phases(&mut self) {
        let job = self.job;
        job.lead_phase(&mut self.lane, &mut self.weak);
        while job.overflowed.swap(false, Ordering::AcqRel) {
            if seeded!(job.switches, RescanSkipped) {
                break;
            }
            self.rescans += 1;
            let mut from = 0;
            let mut words = 0;
            let mut items = Vec::new();
            for (k, c) in job.chunks.iter().enumerate() {
                words += c.end - c.start;
                if words >= RESCAN_WORDS {
                    items.push(Work::Rescan(from, k + 1));
                    from = k + 1;
                    words = 0;
                }
            }
            if from < job.chunks.len() {
                items.push(Work::Rescan(from, job.chunks.len()));
            }
            self.lane.work.extend(items.into_iter().rev());
            job.lead_phase(&mut self.lane, &mut self.weak);
        }
    }

    fn visit_slots(&mut self, at: usize) {
        let shape = self
            .job
            .space
            .shape_at(at)
            .expect("marked objects have valid headers");
        self.job.visit_range(
            &mut self.lane,
            at + shape.body_offset,
            at + shape.total_words(),
        );
    }

    /// Marks the symbol table's array (ADR-023 D.3) as the first object, its slots never traced.
    fn mark_unscanned(&mut self, w: Oop) {
        let job = self.job;
        let i = job.space.index(w);
        let claimed = job.side.claim(i) && job.side.claim(i + 1);
        debug_assert!(claimed, "the symbol array is the first object marked");
        let shape = job
            .space
            .shape_at(i)
            .expect("marked objects have valid headers");
        let n = shape.total_words();
        job.side.set_range(i + 2, i + n);
        let mut r = i / REGION_WORDS + 1;
        while r * REGION_WORDS < i + n {
            job.side.regions[r].start.store(i + n, Ordering::Relaxed);
            r += 1;
        }
        self.lane.objects += 1;
        self.lane.words += n as u64;
        self.lane
            .note((job.space.load(i + 1) >> 32) as u32, job.census_span);
    }

    /// Where the fixpoint stands with an ephemeron's key (ADR-023 D.1), its state read from its bit
    /// (A.2): reached when set or a value, discarded, pending.
    fn key_state(&self, key: Oop) -> KeyState {
        if !key.is_reference() {
            return KeyState::Reached;
        }
        let job = self.job;
        // ADR-033 stage C: a key in the frozen region is always reached.
        if crate::space::in_region_range(job.space.base, key.raw()) {
            return KeyState::Reached;
        }
        // ADR-037 H (slice WS-Y4): a key in space 3 is reached when marked or a value; otherwise
        // the caller holds its waiter in `local_pending` ([`Leader::local_key`]).
        if let Some(local) = &job.local
            && local.covers(key)
        {
            let j = local.index(key);
            let h0 = Header0::from_raw(local.view.load(j));
            return if local.marked(j) || h0.branch() == Branch::Value {
                KeyState::Reached
            } else {
                KeyState::Pending(usize::MAX)
            };
        }
        let ki = job.space.index(key);
        if job.side.marked(ki) {
            return KeyState::Reached;
        }
        let h0 = Header0::from_raw(job.space.load(ki));
        match h0.forwarding_address() {
            Some(0) => KeyState::Discarded,
            Some(_) => panic!("a forwarding header in a compaction's semispace at word {ki}"),
            None if h0.branch() == Branch::Value => KeyState::Reached,
            None => KeyState::Pending(ki),
        }
    }

    fn defer(&mut self, ki: usize, waiter: Waiter) {
        lock(&self.job.deferred).defer(self.job.space, None, ki, waiter);
        self.ephemerons_deferred += 1;
    }

    /// Defers `waiter` on `key`, an unmarked identity object of space 3 (ADR-037 H; slice WS-Y4):
    /// held by the leader, never threaded through the key's header (space 3's objects are
    /// evacuated with their headers as they are).
    fn defer_local(&mut self, key: Oop, waiter: Waiter) {
        let local = self.job.local.as_ref().expect("a space 3 key with space 3");
        self.local_pending.push((local.index(key), waiter));
        self.ephemerons_deferred += 1;
    }

    fn clear_ephemeron(&mut self, at: usize) {
        let job = self.job;
        let shape = job
            .space
            .shape_at(at)
            .expect("marked objects have valid headers");
        for s in at + shape.body_offset..at + shape.total_words() {
            job.space.store(s, job.nil.raw());
        }
        self.ephemerons_cleared += 1;
    }

    fn decide_ephemeron(&mut self, at: usize) {
        let job = self.job;
        let shape = job
            .space
            .shape_at(at)
            .expect("marked objects have valid headers");
        if shape.len == 0 {
            return;
        }
        let key = Oop::from_raw(job.space.load(at + shape.body_offset));
        match self.key_state(key) {
            KeyState::Reached => self.visit_slots(at),
            KeyState::Discarded => self.clear_ephemeron(at),
            KeyState::Pending(usize::MAX) => self.defer_local(key, Waiter::Heap(at)),
            KeyState::Pending(ki) => self.defer(ki, Waiter::Heap(at)),
        }
    }

    /// The ephemeron roots the holders named in the first visit (ADR-023 D.4): reached, discarded
    /// or deferred by their key, as the copy takes them.
    fn take_roots(&mut self, roots: EphemeronRootTable) {
        let keys: Vec<Oop> = roots.keys[..roots.len()].to_vec();
        *lock(&self.job.roots) = roots;
        for (k, key) in keys.into_iter().enumerate() {
            match self.key_state(key) {
                KeyState::Reached => self.job.reach_root(&mut self.lane, k),
                KeyState::Discarded => {}
                KeyState::Pending(usize::MAX) => self.defer_local(key, Waiter::Root(k as u32)),
                KeyState::Pending(ki) => self.defer(ki, Waiter::Root(k as u32)),
            }
        }
    }

    /// The weak policy's decisions (ADR-023 B.2), as the copy's `settle_weak`, "copied" read as
    /// "marked"; a marking phase after each round of them.
    fn settle_weak(&mut self, policy: &mut dyn WeakPolicy) {
        let job = self.job;
        let mut last: Option<(u32, WeakTreatment)> = None;
        while self.settled < self.weak.len() {
            while self.settled < self.weak.len() {
                let at = self.weak[self.settled];
                self.settled += 1;
                let tag = (job.space.load(at + 1) >> 32) as u32;
                let treatment = match last {
                    Some((seen, treatment)) if seen == tag => treatment,
                    _ => {
                        let treatment = policy.treatment(tag);
                        last = Some((tag, treatment));
                        treatment
                    }
                };
                let shape = job
                    .space
                    .shape_at(at)
                    .expect("marked objects have valid headers");
                if shape.format == Format::Ephemeron {
                    if self.ephemerons_strong || treatment == WeakTreatment::Strong {
                        self.weak_strong += 1;
                        self.visit_slots(at);
                    } else {
                        self.decide_ephemeron(at);
                    }
                    continue;
                }
                match treatment {
                    WeakTreatment::Strong => {
                        self.weak_strong += 1;
                        self.visit_slots(at);
                    }
                    WeakTreatment::Application => {
                        for s in at + shape.body_offset..at + shape.total_words() {
                            let w = Oop::from_raw(job.space.load(s));
                            if !w.is_reference() {
                                continue;
                            }
                            // ADR-033 stage C: a referent in the frozen region is always reached.
                            if crate::space::in_region_range(job.space.base, w.raw()) {
                                continue;
                            }
                            // ADR-037 H (slice WS-Y4): an unmarked value in space 3 is kept here
                            // as one in the semispace is.
                            if let Some(local) = &job.local
                                && local.covers(w)
                            {
                                let j = local.index(w);
                                let h0 = Header0::from_raw(local.view.load(j));
                                if !local.marked(j) && h0.branch() == Branch::Value {
                                    self.weak_values += 1;
                                    job.visit(&mut self.lane, w);
                                }
                                continue;
                            }
                            // A referent marked already, or in a discarded chunk, is the weak
                            // pass's; an unmarked value is kept here.
                            let i = job.space.index(w);
                            let h0 = Header0::from_raw(job.space.load(i));
                            if !job.side.marked(i)
                                && h0.forwarding_address().is_none()
                                && h0.branch() == Branch::Value
                            {
                                self.weak_values += 1;
                                job.visit(&mut self.lane, w);
                            }
                        }
                        self.weak_pass.push(at);
                    }
                    WeakTreatment::Allocation => self.weak_pass.push(at),
                }
            }
            self.mark();
        }
    }

    /// The end of the fixpoint (ADR-023 D.1, A.2): the ephemerons whose key's bit is still clear
    /// are cleared; the roots still deferred stay unreached.
    fn finish_ephemerons(&mut self) {
        let job = self.job;
        // ADR-037 H (slice WS-Y4): the waiters on space 3 keys still unmarked.
        for (_, waiter) in std::mem::take(&mut self.local_pending) {
            if let Waiter::Heap(at) = waiter {
                self.clear_ephemeron(at);
            }
        }
        let left = {
            let mut deferred = lock(&job.deferred);
            if deferred.is_empty() {
                return;
            }
            deferred.drain_unmarked(job.space, |key| job.side.marked(key))
        };
        for waiter in left {
            if let Waiter::Heap(at) = waiter {
                self.clear_ephemeron(at);
            }
        }
    }

    /// The symbol table settled in place (A.6; ADR-023 D.3; ADR-038 B, slice WS-S1): an unmarked
    /// Symbol's slot becomes the tombstone, `SIZE` and `TOMBSTONES` the counts; every other slot
    /// keeps its word — a Symbol's old address and the old `nil` of an empty slot —, which the
    /// slide rewrites as any pointer object's. No entry moves. The job's threads share the pass
    /// over a large table, in a phase of their own ([`SymbolPass`]; ADR-038 H (d), slice WS-S3).
    fn settle_symbols(&mut self, table: &SymbolTable) {
        let job = self.job;
        let slots = table.body..table.body + table.slots;
        let settled = match job.pass.ranges(slots.clone(), job.deques.len()) {
            Some(ranges) => {
                debug_assert!(
                    !self.lane.has_work(),
                    "nothing is left to mark before the symbol table's pass"
                );
                let ranges = ranges.rev().map(|(b, e)| Work::Symbols(b, e));
                self.lane.work.extend(ranges);
                job.lead_phase(&mut self.lane, &mut self.weak);
                job.pass.total(table.slots)
            }
            None => job.settle_slots(slots),
        };
        self.symbols_dropped += settled.dropped as u64;
        let t = job.space.index(table.table);
        if job.side.marked(t) {
            let t_shape = job
                .space
                .shape_at(t)
                .expect("marked objects have valid headers");
            crate::gc::store_counts(
                job.space,
                t + t_shape.body_offset,
                settled.kept,
                table.tombstones + settled.dropped,
            );
        }
    }

    /// The weak pass in place (ADR-023 B.2): an unmarked referent — dead, or in a discarded chunk —
    /// cleared to `nil`.
    fn process_weak(&mut self) {
        let job = self.job;
        if seeded!(job.switches, DeadWeakKept) {
            return;
        }
        for &at in &self.weak_pass {
            let shape = job
                .space
                .shape_at(at)
                .expect("marked objects have valid headers");
            for s in at + shape.body_offset..at + shape.total_words() {
                let w = Oop::from_raw(job.space.load(s));
                // ADR-033 stage C: a referent in the frozen region is always reached.
                if w.is_reference() && crate::space::in_region_range(job.space.base, w.raw()) {
                    continue;
                }
                // ADR-037 H (slice WS-Y4): a referent in space 3 by its own bitmap; a marked one
                // maps through its copy at the slide.
                if let Some(local) = &job.local
                    && w.is_reference()
                    && local.covers(w)
                {
                    if !local.marked(local.index(w)) {
                        job.space.store(s, job.nil.raw());
                        self.weak_cleared += 1;
                    }
                    continue;
                }
                if w.is_reference() && !job.side.marked(job.space.index(w)) {
                    job.space.store(s, job.nil.raw());
                    self.weak_cleared += 1;
                }
            }
        }
    }

    /// **The evacuation** (ADR-037 H; ADR-034's amendment of slice WS-Y4), after the mark, the weak
    /// pass and the ephemerons' fixpoint, before the summary, on the leader: space 3's marked
    /// objects, in address order, copied to the tail above the semispace's top — each copy's
    /// words marked as a scan marks them and its end recorded for every region whose start lies
    /// inside it (A.2's first objects) —, each old header made a forwarding one to its copy,
    /// which every later reference into space 3 maps through. Answers the tail's end: the
    /// semispace's top when the collection started without the switch.
    fn evacuate(&mut self) -> usize {
        let job = self.job;
        let Some(local) = &job.local else {
            return job.top;
        };
        let side = job.side;
        let mut dest = local.tail;
        for (k, word) in local.marks.iter().enumerate() {
            let mut bits = word.load(Ordering::Relaxed);
            while bits != 0 {
                let j = k * 64 + bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let n = local
                    .view
                    .shape_at(j)
                    .expect("space 3's marked objects have valid headers")
                    .total_words();
                let end = dest + n;
                assert!(
                    end <= job.top,
                    "ADR-037 H: space 3's marked words pass the tail carved for them"
                );
                for w in 0..n {
                    job.space.store(dest + w, local.view.load(j + w));
                }
                side.claim(dest);
                side.claim(dest + 1);
                side.set_range(dest + 2, end);
                let mut r = dest / REGION_WORDS + 1;
                while r * REGION_WORDS < end {
                    side.regions[r].start.store(end, Ordering::Relaxed);
                    r += 1;
                }
                local
                    .view
                    .store(j, Header0::forwarding(job.space.address(dest).raw()).raw());
                dest = end;
            }
        }
        self.evacuated = dest - local.tail;
        dest
    }

    /// The marked objects' first words, in address order (the check before the slide).
    #[cfg(any(test, feature = "heap-verify"))]
    fn marked_objects(&self) -> Vec<usize> {
        let job = self.job;
        let mut out = Vec::new();
        let mut i = 0;
        while let Some(at) = job.side.next_set(i, job.top) {
            out.push(at);
            i = at
                + job
                    .space
                    .shape_at(at)
                    .expect("marked objects have valid headers")
                    .total_words();
        }
        out
    }

    /// The summary (A.3, A.4): the stripes counted and filled in parallel, the stripes' totals
    /// scanned on the leader; then on the leader the dense prefix and the two sweeps over the
    /// regions that hold an object — the regions each waits for, then the range each unblocks —,
    /// and the slide's first work, the regions that wait for none. Answers the live words.
    fn summarize(&mut self) -> usize {
        let job = self.job;
        let side = job.side;
        let stripes = job.stripes.len();
        self.lane.work.extend((0..stripes).rev().map(Work::Count));
        job.lead_phase(&mut self.lane, &mut self.weak);
        let mut live = 0;
        for total in job.stripes.iter() {
            let t = total.load(Ordering::Relaxed);
            total.store(live, Ordering::Relaxed);
            live += t;
        }
        // The dense prefix (A.4; exact, question 5): the regions below the first dead word.
        let dense_end = job
            .not_full
            .iter()
            .map(|r| r.load(Ordering::Relaxed))
            .find(|&r| r != usize::MAX)
            .map_or(job.top, |r| {
                let base = r * REGION_WORDS;
                (base..(base + REGION_WORDS).min(job.top))
                    .find(|&i| !side.marked(i))
                    .unwrap_or(job.top)
            });
        let mut dense = dense_end / REGION_WORDS;
        if seeded!(job.switches, DensePrefixTooHigh) {
            dense += 1;
        }
        job.dense_regions.store(dense, Ordering::Relaxed);
        self.lane.work.extend((0..stripes).rev().map(Work::Fill));
        job.lead_phase(&mut self.lane, &mut self.weak);
        // The regions that hold an object, ascending.
        let mut ne: Vec<u32> = Vec::new();
        ne.extend(
            (0..job.regions)
                .filter(|&r| side.first(r).is_some())
                .map(|r| r as u32),
        );
        // A.4's sweep over them: the regions each waits for, the range each unblocks, and the
        // shadows' cut at D132's cap, none without a buffer to take.
        let cap = if job.buffers == 0 {
            usize::MAX
        } else {
            job.cap
        };
        let mut plan = Plan {
            side,
            ne: &ne,
            short: seeded!(job.switches, WaitsOneShort),
            shadows: Vec::new(),
        };
        self.plan = plan_slides(&mut plan, live, cap);
        let shadows = plan.shadows;
        // The slide's first work: the regions that wait for none, the lowest taken first (the
        // highest under the tests' adversarial order). A shadow always waits (its chain passed
        // the cap) but under the seeded defect `WaitsOneShort`, which slides it in place.
        let ready: Vec<Work> = (0..ne.len())
            .filter(|&j| {
                let region = &side.regions[ne[j] as usize];
                let ready = region.waits.load(Ordering::Relaxed) == 0;
                if ready && region.shadow.load(Ordering::Relaxed) == PLANNED {
                    region.shadow.store(IN_PLACE, Ordering::Relaxed);
                }
                ready
            })
            .map(Work::Slide)
            .collect();
        if job.adversarial() {
            self.lane.work.extend(ready);
        } else {
            self.lane.work.extend(ready.into_iter().rev());
        }
        // Slice WS-RC5's what-ifs of a dense prefix with dead words (measuring build `gc-log`).
        #[cfg(feature = "gc-log")]
        {
            self.what_if = what_if_on(side, &ne, live, job.top, job.regions, dense);
        }
        job.live.store(live, Ordering::Relaxed);
        // The buffers lent: the pool's, the plan's shadows at most (the integrator's ruling).
        let lent = job.buffers.min(shadows.len());
        {
            let mut free = lock(&job.free);
            free.retain(|&b| usize::from(b) < lent);
            job.free_count.store(free.len(), Ordering::Relaxed);
        }
        job.lent.store(lent, Ordering::Relaxed);
        #[cfg(any(test, feature = "gc-log"))]
        let _ = job
            .run
            .ready
            .set((0..ne.len()).map(|_| AtomicU32::new(0)).collect());
        let _ = job.ne.set(ne.into_boxed_slice());
        let _ = job.shadows.set(shadows.into_boxed_slice());
        live
    }
}

/// What A.4's plan answers (ADR-034 A.4 as amended 2026-11-21, D132; slice WS-RC6), for B.4's
/// `gc-log` record and the tests: its longest chain of waits with the shadows' cut, the regions it
/// made shadows and their write ranges' words, and in the test and `gc-log` builds the chain the
/// plan would have without shadows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlanReadings {
    /// The longest chain of waits among the slides, in regions, a shadow's copy back among them:
    /// a shadow's slide into its buffer waits for none, its copy back for A.4's waits.
    pub chain: usize,
    /// The longest chain without shadows, A.4's as before D132 (0 but in the test builds and under
    /// the measuring build `gc-log`'s `MANYTALK_GC_WHATIF=1`).
    pub uncut: usize,
    /// The regions the plan made shadows.
    pub shadows: usize,
    /// Their write ranges' words: each copied twice where its shadow takes a buffer.
    pub shadow_words: usize,
}

/// The longest chain in a window of the regions that hold an object, `from..to`, both bounds
/// rising with the region whose waits they are (A.4's two pointers): a monotone deque of
/// positions and their chains, its front the window's longest, so that a sweep is linear.
#[derive(Default)]
struct Window {
    deque: std::collections::VecDeque<(usize, u32)>,
    /// The positions below it have entered the window.
    pushed: usize,
}

impl Window {
    /// The longest chain among the positions `from..to`, those not yet entered read from `chain`
    /// as they enter (0 for an empty window).
    fn longest(&mut self, from: usize, to: usize, chain: impl Fn(usize) -> u32) -> u32 {
        while self.pushed < to {
            let c = chain(self.pushed);
            while self.deque.back().is_some_and(|&(_, b)| b <= c) {
                self.deque.pop_back();
            }
            self.deque.push_back((self.pushed, c));
            self.pushed += 1;
        }
        while self.deque.front().is_some_and(|&(k, _)| k < from) {
            self.deque.pop_front();
        }
        if from < to {
            self.deque.front().map_or(0, |&(_, c)| c)
        } else {
            0
        }
    }
}

/// The regions that hold an object, ascending, as A.4's plan reads and writes them
/// ([`plan_slides`]): the compaction's region records, and the bounded model check's layouts
/// (`mt-conformance`'s `tests/compact_model.rs`, E.4).
pub trait SlidePlan {
    /// How many regions hold an object.
    fn regions(&self) -> usize;
    /// first(j): the first word of the first object of the `j`-th region that holds one.
    fn first(&self, j: usize) -> usize;
    /// new(first(j)): where that object goes, the start of the region's write range W.
    fn new_first(&self, j: usize) -> usize;
    /// Records the `j`-th region's waits: the regions `from..to` (positions in the same list), and
    /// their count `waits` to lower as they finish — for a shadow the gate of its copy back.
    fn set_waits(&mut self, j: usize, waits: u32, from: u32, to: u32);
    /// Records where the range of the regions the `i`-th one unblocks begins (a position).
    fn set_unblock_from(&mut self, i: usize, from: u32);
    /// Records where that range ends: called once for every `i`, after
    /// [`set_unblock_from`](Self::set_unblock_from).
    fn set_unblock_to(&mut self, i: usize, to: u32);
    /// Keeps the `j`-th region's chain for the sweep, which reads it back
    /// ([`chain`](Self::chain)) only before it calls [`set_unblock_to`](Self::set_unblock_to) for
    /// `j`, so that the two may share a word.
    fn set_chain(&mut self, j: usize, chain: u32);
    /// The chain [`set_chain`](Self::set_chain) kept.
    fn chain(&self, j: usize) -> u32;
    /// Makes the `j`-th region a shadow (D132): it slides into a buffer of its own, its copy back
    /// gated by its waits. Called at most once for a `j`, after its waits are set.
    fn set_shadow(&mut self, j: usize);
    /// A buffer's words, the longest write range a shadow may have: [`SHADOW_BUFFER_WORDS`] (the
    /// model check's regions are smaller).
    fn buffer_words(&self) -> usize {
        SHADOW_BUFFER_WORDS
    }
}

/// **A.4's plan, one sweep** over the regions that hold an object (`plan` ascending, `live` the
/// live words; amended 2026-11-21 by D132, slice WS-RC6), with **the shadows' cut at `cap`**
/// regions (`usize::MAX`: none).
///
/// - *The waits*: each region s waits for the regions s' below it whose read range R(s') =
///   [first(s'), first(next)) meets its write range W(s) = [new(first(s)), new(first(next))) — a
///   range of the list, both of whose bounds rise with s, found by two pointers. No slide then
///   writes a word another region has not read: W(s) lies below first(next) ≤ the read ranges
///   above s, and s waits for every region below it whose read range W(s) meets. The dense
///   prefix's regions, whose W(s) is R(s), wait for none.
/// - *The ranges each region unblocks*, those whose waits hold it, from the same pointers as they
///   pass it: the range of a region i begins at the first region whose waits end past it and ends
///   at the first whose waits begin past it (the second sweep before D132, folded in).
/// - *The chain*: a region's is one more than the longest of the regions it waits for (a monotone
///   deque over the window). **A region whose chain would pass `cap`** becomes a shadow where its
///   waits are not empty and its write range is at most a buffer's words
///   ([`SlidePlan::buffer_words`], two regions), so that a large object's region never does: its
///   slide into its buffer reads R(s) and writes nothing of the heap, so it waits for none, and the
///   regions above that wait for it see a chain of one; its copy back, gated by its waits, ends a
///   chain of at most about the cap plus one. Every chain of the plan is then at most about `cap` +
///   2 but where unshadowed large objects' regions follow one another. The answers are
///   [`PlanReadings`].
pub fn plan_slides(plan: &mut impl SlidePlan, live: usize, cap: usize) -> PlanReadings {
    let n = plan.regions();
    let cap = cap.max(1);
    let buffer_words = plan.buffer_words();
    let mut readings = PlanReadings::default();
    let (mut cp, mut cq) = (0, 0);
    let mut window = Window::default();
    // The regions whose unblocked range's start, and end, the sweep has not yet passed.
    let (mut opened, mut closed) = (0, 0);
    #[cfg(any(test, feature = "gc-log"))]
    let (mut uncut, mut uncut_window) = (Vec::<u32>::new(), Window::default());
    for j in 0..n {
        let w_start = plan.new_first(j);
        let w_end = if j + 1 < n {
            plan.new_first(j + 1)
        } else {
            live
        };
        // cp: the regions whose first object starts at or below W's start, the last of them the
        // one whose read range holds it; cq: those whose first object starts below W's end.
        while cp < n && plan.first(cp) <= w_start {
            cp += 1;
        }
        while cq < n && plan.first(cq) < w_end {
            cq += 1;
        }
        let from = cp.saturating_sub(1);
        let to = cq.min(j).max(from);
        plan.set_waits(j, (to - from) as u32, from as u32, to as u32);
        let chain = window.longest(from, to, |i| plan.chain(i)) + 1;
        readings.chain = readings.chain.max(chain as usize);
        let words = w_end - w_start;
        if chain as usize > cap && from < to && words <= buffer_words {
            plan.set_shadow(j);
            readings.shadows += 1;
            readings.shadow_words += words;
            plan.set_chain(j, 1);
        } else {
            plan.set_chain(j, chain);
        }
        #[cfg(any(test, feature = "gc-log"))]
        if what_ifs() {
            let c = uncut_window.longest(from, to, |i| uncut[i]) + 1;
            uncut.push(c);
            readings.uncut = readings.uncut.max(c as usize);
        }
        // The regions whose range of waiting regions begins here: those below `to` the waits of
        // no region before held; and ends here: those below `from`, which no region from here on
        // waits for.
        while opened < to {
            plan.set_unblock_from(opened, j as u32);
            opened += 1;
        }
        while closed < from {
            plan.set_unblock_to(closed, j as u32);
            closed += 1;
        }
    }
    while opened < n {
        plan.set_unblock_from(opened, n as u32);
        opened += 1;
    }
    while closed < n {
        plan.set_unblock_to(closed, n as u32);
        closed += 1;
    }
    readings
}

/// The compaction's [`SlidePlan`]: the region records of the regions in `ne`, the shadows it makes
/// listed ascending for the slide's take (D132).
struct Plan<'a> {
    side: Side<'a>,
    ne: &'a [u32],
    /// The seeded defect `WaitsOneShort` (the tests): every region that waits counts one short.
    short: bool,
    /// The shadows, positions in `ne`, ascending.
    shadows: Vec<u32>,
}

impl Plan<'_> {
    fn region(&self, j: usize) -> &Region {
        &self.side.regions[self.ne[j] as usize]
    }
}

impl SlidePlan for Plan<'_> {
    fn regions(&self) -> usize {
        self.ne.len()
    }

    fn first(&self, j: usize) -> usize {
        self.side
            .first(self.ne[j] as usize)
            .expect("a region in the list holds an object")
    }

    fn new_first(&self, j: usize) -> usize {
        // new(first(s)) = D(s) and the words of the object that covers the region's start, the
        // words between its end and first(s) being dead (A.2's first objects, A.3).
        let s = self.ne[j] as usize;
        let region = &self.side.regions[s];
        region.dest.load(Ordering::Relaxed) + region.start.load(Ordering::Relaxed)
            - s * REGION_WORDS
    }

    fn set_waits(&mut self, j: usize, waits: u32, _from: u32, _to: u32) {
        let waits = if self.short {
            waits.saturating_sub(1)
        } else {
            waits
        };
        let region = self.region(j);
        region.waits.store(waits, Ordering::Relaxed);
        region.shadow.store(NONE, Ordering::Relaxed);
    }

    fn set_unblock_from(&mut self, i: usize, from: u32) {
        self.region(i).unblock_from.store(from, Ordering::Relaxed);
    }

    fn set_unblock_to(&mut self, i: usize, to: u32) {
        self.region(i).unblock_to.store(to, Ordering::Relaxed);
    }

    // The chain shares `unblock_to`, which the sweep sets after its last read of the chain.
    fn set_chain(&mut self, j: usize, chain: u32) {
        self.region(j).unblock_to.store(chain, Ordering::Relaxed);
    }

    fn chain(&self, j: usize) -> u32 {
        self.region(j).unblock_to.load(Ordering::Relaxed)
    }

    fn set_shadow(&mut self, j: usize) {
        self.region(j).shadow.store(PLANNED, Ordering::Relaxed);
        self.shadows.push(j as u32);
    }
}

/// Slice WS-RC5's prototype, kept (measuring build `gc-log`): a [`SlidePlan`] over vectors for
/// [`what_if`], which reads the chain alone.
#[cfg(feature = "gc-log")]
struct VecPlan<'a> {
    first: &'a [usize],
    new_first: &'a [usize],
    chain: Vec<u32>,
}

#[cfg(feature = "gc-log")]
impl SlidePlan for VecPlan<'_> {
    fn regions(&self) -> usize {
        self.first.len()
    }

    fn first(&self, j: usize) -> usize {
        self.first[j]
    }

    fn new_first(&self, j: usize) -> usize {
        self.new_first[j]
    }

    fn set_waits(&mut self, _j: usize, _waits: u32, _from: u32, _to: u32) {}

    fn set_unblock_from(&mut self, _i: usize, _from: u32) {}

    fn set_unblock_to(&mut self, _i: usize, _to: u32) {}

    fn set_chain(&mut self, j: usize, chain: u32) {
        self.chain[j] = chain;
    }

    fn chain(&self, j: usize) -> u32 {
        self.chain[j]
    }

    fn set_shadow(&mut self, _j: usize) {}
}

/// Slice WS-RC5's what-ifs of a dense prefix that leaves dead words in place (measuring build
/// `gc-log`; ADR-034 B.6, still its choice by readings after D132): this compaction's chain of
/// waits under that choice, from its plan alone — nothing slides differently. `dense` the exact
/// dense prefix in regions. For each budget (4 regions' words, 0.1 % and 1 % of the live words)
/// the highest region p from the exact prefix up, below the region of the last object, whose dead
/// words below stay within it: below p nothing moves, above it new(x) is the plan's new(x) plus
/// those dead words. Its words, the dead words it leaves, about the words that would move (the
/// live words from the first region at or above p that is not full) and the chain without
/// shadows, A.4's sweep over the changed write ranges. The fields are `gc_log::WHAT_IF_NAMES`'.
/// WS-RC5's shadow what-ifs are gone: the shadows built report their own chain and counts.
#[cfg(feature = "gc-log")]
fn what_if(
    side: Side<'_>,
    ne: &[u32],
    live: usize,
    top: usize,
    regions: usize,
    dense: usize,
) -> [u64; crate::gc_log::WHAT_IF_FIELDS] {
    let mut out = [0u64; crate::gc_log::WHAT_IF_FIELDS];
    let n = ne.len();
    if n == 0 {
        return out;
    }
    let plan = Plan {
        side,
        ne,
        short: false,
        shadows: Vec::new(),
    };
    let first: Vec<usize> = (0..n).map(|j| plan.first(j)).collect();
    let new_first: Vec<usize> = (0..n).map(|j| plan.new_first(j)).collect();
    // D(r), the live words below region r's start; the live words past the last region.
    let dest = |r: usize| {
        if r >= regions {
            live
        } else {
            side.regions[r].dest.load(Ordering::Relaxed)
        }
    };
    let dead_below = |r: usize| (r * REGION_WORDS).min(top) - dest(r);
    let full =
        |r: usize| dest(r + 1) - dest(r) == REGION_WORDS.min(top.saturating_sub(r * REGION_WORDS));
    // The prefix never takes the region of the last object: past it lies only garbage, which a
    // prefix would keep for nothing.
    let last = ne[n - 1] as usize;
    for (k, budget) in [(0, 4 * REGION_WORDS), (4, live / 1000), (8, live / 100)] {
        let mut p = dense.min(regions);
        while p < last && dead_below(p + 1) <= budget {
            p += 1;
        }
        let left = dead_below(p);
        let mut q = p;
        while q < regions && full(q) {
            q += 1;
        }
        let moved = live - dest(q);
        let news: Vec<usize> = (0..n)
            .map(|j| {
                if (ne[j] as usize) < p {
                    first[j]
                } else {
                    new_first[j] + left
                }
            })
            .collect();
        let mut vp = VecPlan {
            first: &first,
            new_first: &news,
            chain: vec![0; n],
        };
        let chain = plan_slides(&mut vp, live + left, usize::MAX).chain;
        out[k] = (p * REGION_WORDS).min(top) as u64;
        out[k + 1] = left as u64;
        out[k + 2] = moved as u64;
        out[k + 3] = chain as u64;
    }
    out
}

/// What the leader's steps under the job leave for the install.
struct Slid {
    mark_record: RootRecord,
    mapped_record: RootRecord,
    discarded_roots: u64,
    live: usize,
    new_ids: crate::IdTable,
    chunks: Vec<Chunk>,
    dense_prefix_words: usize,
    /// The regions that held an object, every one of which slid.
    holding: usize,
    /// The ends of the mark, the summary, the slide and the clear (measuring build `gc-log`).
    #[cfg(feature = "gc-log")]
    phases: [Instant; 4],
    /// The symbol table's pass, in nanoseconds (measuring build `gc-log`).
    #[cfg(feature = "gc-log")]
    symbols_ns: u64,
}

impl SharedHeap {
    /// Whether a collection for `cause` compacts whatever B.2's test finds (ADR-034 B.1, B.4; the
    /// setting in force, [`SharedHeap::compaction`]): every full and requested one under `always`,
    /// a requested compaction under every setting but `never`; an image's save and the count-up's
    /// copies never (A.8). The thread count reads it before the round opens (question 7): under
    /// `auto` a collection the test sends to the compaction takes the copy's count.
    pub(crate) fn compacts(&self, cause: Cause) -> bool {
        match cause {
            // ADR-033 H.9 (slice WS-FC3): a re-form's request is a requested collection where the
            // re-form is declined or no region is formed; a re-form itself copies.
            Cause::Full | Cause::Requested | Cause::CodeGarbage => {
                self.compaction() == Compaction::Always
            }
            Cause::Compacting => self.compaction() != Compaction::Never,
            Cause::Save | Cause::CountUp(_) => false,
        }
    }

    /// Gives the side tables' pages back (ADR-034 C.5: on `auto`'s return to the copy and after
    /// any collection that leaves the heap copying; B.4: after a requested compaction) and answers
    /// the words given back and the nanoseconds it took, for the pause's note (`gc-log`'s
    /// `given_back_words`, the stop's pause). Inside a collection's pause, the
    /// work between rounds cancelled and joined, so that no step holds them; the caller holds no
    /// lock of theirs.
    ///
    /// **On macOS and Linux the tables are kept** (slice WS-RC2c) and the pages of their share in
    /// use given back ([`SideTables::give_back`]); the next compaction takes back the share it
    /// uses and pays its first touch alone (C.5). WS-RC2 freed them, and the next compaction made
    /// them again by the allocator's zeroed path, which on macOS handed back the freed, dirty
    /// region and zero-filled it whole: about 0.7 GiB at the default ceiling, some 30 ms and as
    /// much footprint (WS-P10.1's finding). **Where the system refuses the give-back** (a `madvise`
    /// that fails) the tables are freed, so that no page stays backed that the rule's marks no
    /// longer count, and the next compaction makes them again (the review's n5).
    ///
    /// **On Windows' reservation arm the tables are kept too** (slice WS-RC3; A.9, C.4, C.5):
    /// each a reservation of its own, their committed pages decommitted
    /// ([`SideTables::give_back`]); the next compaction commits the share it uses again, zeroed.
    ///
    /// **Elsewhere they are freed**, as WS-RC2 built it — under `--zeroed-semispaces`, whose
    /// tables are zeroed allocations committed whole (C.4), and in the measuring build
    /// `zeroed-semispaces` —: `mt_platform::give_back` gives nothing back there, so kept tables
    /// would keep their pages.
    pub(crate) fn give_back_side_tables(&self) -> (usize, u64) {
        lock(&self.stats).side_table_words = 0;
        let mut held = lock(&self.rule.compactor.side);
        #[cfg(any(
            target_os = "macos",
            target_os = "linux",
            all(windows, not(feature = "zeroed-semispaces"))
        ))]
        if let Some(side) = held.as_ref()
            // SAFETY: inside a collection's pause, the work between rounds cancelled and joined
            // by its leader before the round opened and the collection's threads gone: no other
            // thread uses the tables, and no borrow of them exists — a compaction's ends with its
            // `compact`, and this lock, held to the end of the call, is the one place they are
            // reached from (ADR-034 C.5; ADR-032 E.3's argument).
            && let Some(given) = unsafe { self.side_tables_given_back(side) }
        {
            return given;
        }
        *held = None;
        (0, 0)
    }

    /// The words the side tables hold committed on Windows' reservation arm, 0 before the first
    /// compaction (ADR-034 C.6; the administrator's decision D124, slice WS-RC4): their part of
    /// the heap's commit charge. Takes the tables' lock, so never under the rule's: the leader
    /// reads it before a copy's commit ahead and before a copy's rule step, a compaction from the
    /// tables it holds.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn side_committed_words(&self) -> usize {
        lock(&self.rule.compactor.side)
            .as_ref()
            .map_or(0, SideTables::committed_words)
    }

    /// Frees the side tables (B.4, C.5): elsewhere than on macOS, Linux and Windows' reservation
    /// arm, or after a give-back the system refused, where a compaction's rule step gave them
    /// back; the caller holds no lock of theirs
    /// ([`give_back_side_tables`](Self::give_back_side_tables)).
    fn free_side_tables(&self) {
        *lock(&self.rule.compactor.side) = None;
        lock(&self.stats).side_table_words = 0;
    }

    /// [`SideTables::give_back`] inside a pause, timed and counted with the pages the pauses give
    /// back (`Background::note_given_back`): the words given back and the nanoseconds, or `None`
    /// when the system refused it, for the caller to free the tables.
    ///
    /// # Safety
    ///
    /// [`SideTables::give_back`]'s: inside a collection's pause, no other thread using the
    /// tables, no borrow of them used after the call.
    #[cfg(any(
        target_os = "macos",
        target_os = "linux",
        all(windows, not(feature = "zeroed-semispaces"))
    ))]
    unsafe fn side_tables_given_back(&self, side: &SideTables) -> Option<(usize, u64)> {
        let started = Instant::now();
        // SAFETY: the caller's contract is `give_back`'s.
        let words = unsafe { side.give_back() }? / 8;
        self.copiers.background().note_given_back(words);
        Some((words, started.elapsed().as_nanos() as u64))
    }

    /// The side tables refused at a compaction's start (C.4, as the integrator ruled on the
    /// review's m1): under every setting the collection copies within its reservation, which
    /// always holds it — the ceiling may be passed during that one copy, C.4's case —; for that
    /// round the bound is the copying bound and no switch is made in its pause, so that a request
    /// that led it past the copying bound is out of memory (C.4's "out of memory" read as the
    /// request's); the next full collection asks for the tables again.
    pub(crate) fn side_tables_refused(&self) {
        self.rule.refuse();
    }

    /// One compacting collection with `threads` threads, the leader included (see the module
    /// documentation), in place of the copy inside `collect_world`'s round: `roots` the leader's
    /// holders, `lent` the stopped workers' slots. `false` when the side tables are refused, for
    /// the caller to copy instead (C.4); nothing was done then.
    pub(crate) fn collect_world_by_compaction(
        &self,
        roots: &mut [&mut dyn Roots],
        lent: &[&WorkerSlot],
        cause: Cause,
        threads: usize,
        request: usize,
    ) -> bool {
        let started = Instant::now();
        let active = &self.spaces[self.active.load(Ordering::Acquire)];
        let carved = active.top();
        // ADR-037 H (slice WS-Y4): under `--low-latency` a tail of space 3's carved words above
        // the semispace's top, where the evacuation copies space 3's marked objects (A.3 as built:
        // the two carves stay within the allocation bound together, so the tail fits the
        // reservation); the compaction runs over both.
        let tail = if self.low_latency() {
            self.local_space().top()
        } else {
            0
        };
        let top = carved + tail;
        // The side tables (A.3, C.4): made at the first compaction over the semispace's
        // reservation's share — on Windows' reservation arm a reservation of their own (slice
        // WS-RC3) —, a refusal leaving the collection to the copy.
        let mut held = lock(&self.rule.compactor.side);
        // The tests' refusal (C.4; [`refuse_side_tables_here`]).
        #[cfg(test)]
        if REFUSE.with(std::cell::Cell::get) {
            *held = None;
            return false;
        }
        if held.as_ref().is_none_or(|side| side.words < top) {
            *held = None;
            let words = active.max_words().max(top);
            #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
            let made = SideTables::try_new(words, self.config.shadow_pool_words());
            // On the arm (A.9, C.4): reserved, nothing committed; under `--zeroed-semispaces`
            // zeroed allocations committed whole, as its semispaces are (ADR-027 B.2).
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            let made = SideTables::try_new(
                words,
                self.config.shadow_pool_words(),
                self.config.zeroed_semispaces,
            );
            match made {
                Some(side) => *held = Some(side),
                None => return false,
            }
            #[cfg(test)]
            self.rule.compactor.made.fetch_add(1, Ordering::Relaxed);
        }
        let side = held.as_ref().expect("the side tables were made");
        // C.5 (slice WS-RC2c): the share of the carved words and the word at the top taken into
        // use, what a give-back gave back of it taken back first; the first touch is the mark's.
        // On Windows' reservation arm (A.9, C.4; slice WS-RC3) the share committed ahead of the
        // mark: a refusal leaves the compaction impossible, the tables' pages are given back —
        // what this call committed of them with the rest, so that no page stays committed that
        // the rule's marks, reset in the refused round's pause, no longer count (WS-RC2's review
        // n2) — and the collection copies (C.4; `collect_world`).
        // ADR-037 H (slice WS-Y4): the tail carved off the semispace (committed first on Windows'
        // reservation arm), a refusal leaving the collection to the copy as the tables' does.
        let refused = !side.take_up(top + 1)
            || (tail > 0
                && active
                    .acquire(tail, usize::MAX)
                    .inspect(|&start| {
                        assert_eq!(start, carved, "the tail lies on the semispace's top");
                    })
                    .is_none());
        if refused {
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            {
                // SAFETY: inside the pause, the work between rounds cancelled and joined before
                // the round opened, the collection's threads not yet started: no other thread
                // uses the tables, and no borrow of them exists (`compact` has not run).
                match unsafe { self.side_tables_given_back(side) } {
                    // Counted with the pages the pauses give back, and in this pause's note: the
                    // copy's rule step takes it (`RuleState::given_now`; WS-RC3's review n2).
                    // The order of the locks is `compact`'s, whose rule step runs under `held`.
                    Some((words, ns)) => self.rule.note_given_now(words, ns),
                    None => *held = None,
                }
            }
            return false;
        }
        #[cfg(feature = "gc-census")]
        crate::gc_census::collection_begins();
        let free_side = or_abort("leader", || {
            self.compact(
                active, top, carved, side, roots, lent, cause, threads, request, started,
            )
        });
        drop(held);
        // C.5, B.4: the side tables freed where the rule step gave them back and `compact` did
        // not give their pages back, the tables kept (elsewhere than on macOS, Linux and Windows'
        // reservation arm, or a give-back the system refused).
        if free_side {
            self.free_side_tables();
        }
        true
    }

    /// [`SharedHeap::collect_world_by_compaction`]'s body, under [`or_abort`]; `true` when the
    /// caller is to free the side tables: the rule step gave them back (B.4, C.5) and their pages
    /// could not be given back in the pause, the tables kept — elsewhere than on macOS, Linux and
    /// Windows' reservation arm, or where the system refused the give-back.
    ///
    /// **One view of the active semispace and one borrow of the side tables for the whole stop**
    /// (A.9; slice WS-RC3, as built): both are taken here, before the mark — the tables' share
    /// committed ahead by the caller —, and serve every phase; nothing carves the semispace or
    /// commits the tables until the install, whose `lower_top` carves the live words again after
    /// the last slide. The give-backs of the rule step's pause (the active semispace's pages above
    /// the threshold, C.5; the tables', B.4) follow the last use of either: on the arm they lower
    /// the committed prefixes the two were taken over, which nothing reads again (ADR-032 E.3's
    /// argument); the test builds' third visit takes a view of its own.
    #[allow(clippy::too_many_arguments)]
    fn compact(
        &self,
        active: &Space,
        top: usize,
        carved: usize,
        tables: &SideTables,
        roots: &mut [&mut dyn Roots],
        lent: &[&WorkerSlot],
        cause: Cause,
        threads: usize,
        request: usize,
        started: Instant,
    ) -> bool {
        let threads = threads.clamp(1, crate::MAX_COPY_THREADS as usize);
        // A.9: the side tables borrowed once for the stop, after the caller's commit ahead.
        let side = tables.view();
        // The review's n2: a compaction unwinds instead of aborting only at one thread (the tests'
        // seeded defects); with helpers an unwinding leader would leave the frame that owns the job.
        #[cfg(test)]
        debug_assert!(
            threads == 1 || !UNWIND.with(std::cell::Cell::get),
            "a compaction with helpers never unwinds (ADR-034 A.9)"
        );
        // ADR-034 C.5, E.4 (the test builds; slice WS-RC2c): the mark finds the bitmap and the
        // regions' first-object records zero over the share it uses.
        #[cfg(any(test, feature = "heap-verify"))]
        if let Err(fault) = side.verify_zero(top) {
            panic!("heap-verify (ADR-034 C.5) before the mark: {fault}");
        }
        let space = view(active);
        let switches = Switches::here();
        let from_chunks = lock(&self.chunks).take_chunks();
        // ADR-033 D.2 (measuring build `gc-census`; slice WS-Z1's hook): the interval ends, its
        // old weak objects and second trace read from the heap before anything moves. Its
        // `copied`, which reads a copy's forwarding headers, has nothing to read in a compaction.
        #[cfg(feature = "gc-census")]
        crate::gc_census::zones::collection_starts(active, &from_chunks, cause.census_kind());
        let old_ids = std::mem::take(&mut *lock(&self.ids));
        let hooks = self.hooks.get();
        let limit = hooks.and_then(|hooks| hooks.census_limit());
        let mut census_bits = limit.map(|_| lock(&self.census));
        let mut empty = TagCensus::new();
        let census: &mut TagCensus = match census_bits.as_deref_mut() {
            Some(bits) => bits,
            None => &mut empty,
        };
        if let Some(limit) = limit {
            census.begin(limit);
        }
        let policy = WeakPolicySource::Collection(hooks.map(|hooks| &**hooks));
        // Discarded chunks' objects forwarded to address 0 first, as the copy does, so that every
        // visit reads them as discarded (§28.4).
        if !seeded!(switches, DiscardedMarked) {
            for c in from_chunks.iter().filter(|c| c.discarded) {
                let mut i = c.start;
                while i < c.top {
                    let n = space
                        .shape_at(i)
                        .expect("heap invariant: valid header")
                        .total_words();
                    space.store(i, Header0::FORWARDED);
                    i += n;
                }
            }
        }
        let symbols = SymbolTable::find(space, self.image_root(), self.nil());
        let regions = top / REGION_WORDS + 1;
        let stripes = regions.div_ceil(STRIPE_REGIONS);
        #[cfg(test)]
        let bound = STACK_BOUND.with(std::cell::Cell::get);
        #[cfg(not(test))]
        let bound = MARK_STACK_ITEMS;
        // D132: the shadow pool, the side tables' share of the carved regions (A.3 as amended),
        // or in the tests a pool of their own.
        #[cfg(test)]
        let own_pool: Option<Box<[AtomicU64]>> = BUFFERS.with(std::cell::Cell::get).map(|n| {
            (0..n * SHADOW_BUFFER_WORDS)
                .map(|_| AtomicU64::new(0))
                .collect()
        });
        let pool = &side.pool[..(threads * SHADOW_BUFFER_WORDS)
            .min(side.pool.len() / SHADOW_BUFFER_WORDS * SHADOW_BUFFER_WORDS)];
        #[cfg(test)]
        let pool = own_pool.as_deref().unwrap_or(pool);
        let buffers = (pool.len() / SHADOW_BUFFER_WORDS).min(MAX_SHADOW_BUFFERS);
        #[cfg(test)]
        let cap = CAP.with(std::cell::Cell::get);
        #[cfg(not(test))]
        let cap = SHADOW_CAP;
        // ADR-037 H (slice WS-Y4): space 3, viewed once, under `--low-latency` alone; its tail
        // `carved..top`.
        let local = self.low_latency().then(|| {
            let view = self.local_space().view();
            LocalPart {
                view,
                top: top - carved,
                marks: (0..(top - carved).div_ceil(64))
                    .map(|_| AtomicU64::new(0))
                    .collect(),
                tail: carved,
            }
        });
        let job = Job {
            space,
            top,
            local,
            side,
            chunks: &from_chunks,
            symbols,
            pass: SymbolPass::new(),
            nil: self.nil(),
            census_span: census.span(),
            bound,
            switches,
            deferred: Mutex::new(EphemeronIndex::default()),
            roots: Mutex::new(EphemeronRootTable::default()),
            overflowed: AtomicBool::new(false),
            stripes: (0..stripes).map(|_| AtomicUsize::new(0)).collect(),
            not_full: (0..stripes).map(|_| AtomicUsize::new(usize::MAX)).collect(),
            regions,
            dense_regions: AtomicUsize::new(0),
            ne: std::sync::OnceLock::new(),
            live: AtomicUsize::new(0),
            cap,
            pool,
            buffers,
            free: Mutex::new((0..buffers as u16).rev().collect()),
            free_count: AtomicUsize::new(buffers),
            lent: AtomicUsize::new(0),
            shadows: std::sync::OnceLock::new(),
            next_shadow: AtomicUsize::new(0),
            #[cfg(any(test, feature = "gc-log"))]
            run: Run {
                ready: std::sync::OnceLock::new(),
                buffers: (0..buffers).map(|_| AtomicU32::new(0)).collect(),
                longest: (0..RUN_SHARDS).map(|_| RunShard::default()).collect(),
                #[cfg(test)]
                sliding: AtomicBool::new(false),
                #[cfg(test)]
                slides: AtomicUsize::new(0),
                #[cfg(test)]
                steps: Mutex::new(Vec::new()),
            },
            deques: (0..threads).map(|_| Donation::new()).collect(),
            next_seat: AtomicUsize::new(1),
            phase: AtomicU64::new(0),
            left: AtomicUsize::new(0),
            idle: AtomicUsize::new(0),
            weak_in: Mutex::new(Vec::new()),
            finished: AtomicBool::new(false),
            lanes: Mutex::new(Vec::new()),
        };
        let mut leader = Leader {
            job: &job,
            lane: Lane::new(0),
            weak: Vec::new(),
            settled: 0,
            weak_pass: Vec::new(),
            ephemerons_strong: matches!(policy, WeakPolicySource::Load),
            weak_strong: 0,
            weak_values: 0,
            ephemerons_cleared: 0,
            ephemerons_deferred: 0,
            symbols_dropped: 0,
            weak_cleared: 0,
            rescans: 0,
            local_pending: Vec::new(),
            evacuated: 0,
            plan: PlanReadings::default(),
            #[cfg(feature = "gc-log")]
            what_if: None,
        };
        // SAFETY: `job`, once published, lives on this frame until `retract` returns below
        // (`Finish::end`), which waits until no helper is inside it, or until the process aborts
        // on a panic ([`or_abort`]). A slot another heap's job holds leaves the compaction to the
        // leader (`JobSlot::publish`).
        let slot = (threads > 1)
            .then(|| self.copiers.slot())
            .filter(|slot| unsafe { slot.publish(&job, threads - 1) });
        if slot.is_some() {
            for slot in lent {
                slot.wake_for_seats();
            }
        }
        let finish = Finish { job: &job, slot };
        // The leader's steps while helpers may be inside the job, under `or_abort` in the frame
        // that owns `job`, so that a panic aborts before the frame could be left (A.9; the copy's
        // review finding M1).
        let Slid {
            mark_record,
            mapped_record,
            discarded_roots,
            live,
            new_ids,
            chunks,
            dense_prefix_words,
            holding,
            #[cfg(feature = "gc-log")]
            phases,
            #[cfg(feature = "gc-log")]
            symbols_ns,
        } = or_abort("leader", || {
            // Step 1, the mark (A.2): the symbol table's array first, its slots never traced.
            if let Some(table) = symbols {
                leader.mark_unscanned(table.array);
            }
            // The roots' first visit: marks, writes nothing back (A.5).
            let mut mark_record = RootRecord::new(TEST_BUILD);
            let (inside_attempts, named) = visit_roots(self, roots, lent, Visit::Mark, &mut |o| {
                mark_record.note(*o);
                if seeded!(switches, MarkClearsDiscardedRoot)
                    && o.is_reference()
                    && Header0::from_raw(space.load(space.index(*o))).forwarding_address()
                        == Some(0)
                {
                    *o = job.nil;
                    return;
                }
                job.visit(&mut leader.lane, *o);
            });
            leader.mark();
            if !named.is_empty() {
                leader.take_roots(EphemeronRootTable::from_groups(named));
                leader.mark();
            }
            if !leader.weak.is_empty() {
                match policy {
                    WeakPolicySource::Collection(Some(hooks)) => {
                        let mut policy = hooks.weak_policy(&inside_attempts);
                        leader.settle_weak(&mut *policy);
                    }
                    WeakPolicySource::Collection(None) => {
                        leader.settle_weak(&mut DefaultWeakPolicy)
                    }
                    WeakPolicySource::Load => leader.settle_weak(&mut LoadPolicy),
                }
            }
            leader.finish_ephemerons();
            #[cfg(feature = "gc-log")]
            let symbols_start = Instant::now();
            if let Some(table) = &symbols {
                leader.settle_symbols(table);
            }
            #[cfg(feature = "gc-log")]
            let symbols_ns = symbols_start.elapsed().as_nanos() as u64;
            leader.process_weak();
            // ADR-037 H (slice WS-Y4): space 3's marked objects to the tail.
            let tail_end = leader.evacuate();
            // ADR-034 A.2, E.4 (the test builds): the check before the slide.
            #[cfg(any(test, feature = "heap-verify"))]
            let marked = leader.marked_objects();
            #[cfg(any(test, feature = "heap-verify"))]
            if let Err(fault) = crate::verify::verify_marked(
                space,
                top,
                marked.iter().copied(),
                &|i| side.marked(i),
                &|o| match &job.local {
                    Some(local) if local.covers(o) => local.forwarded(o),
                    _ => o,
                },
            ) {
                panic!("heap-verify (ADR-034 A.2, E.4) before the slide: {fault}");
            }
            #[cfg(feature = "gc-log")]
            let mark_end = Instant::now();
            // Step 2, the summary (A.3, A.4).
            let live = leader.summarize();
            #[cfg(feature = "gc-log")]
            let summary_end = Instant::now();
            // ADR-034 A.2, E.4 (the test builds; the review's m1): every region's first-object
            // record, which its slide starts from, is the first marked object that a walk by
            // headers finds in it.
            #[cfg(any(test, feature = "heap-verify"))]
            {
                let mut k = 0;
                for r in 0..job.regions {
                    let (base, end) = (r * REGION_WORDS, ((r + 1) * REGION_WORDS).min(top));
                    while k < marked.len() && marked[k] < base {
                        k += 1;
                    }
                    let walked = (k < marked.len() && marked[k] < end).then(|| marked[k]);
                    let recorded = side.first(r);
                    if recorded != walked {
                        panic!(
                            "heap-verify (ADR-034 A.2, E.4) before the slide: region {r}'s first \
                             object is recorded at {recorded:?}, the marked objects' walk finds \
                             {walked:?}"
                        );
                    }
                }
            }
            let old_nil = job.nil;
            // ADR-033 stage C: `nil` lies in the frozen region and stays there.
            let in_space = !crate::space::in_region_range(space.base, old_nil.raw());
            let new_nil = if old_nil.is_reference() && in_space {
                space.address(side.new_index(space.index(old_nil)))
            } else {
                old_nil
            };
            // Step 3, the roots' second visit (A.5), before any slide starts: each oop mapped once.
            let mut mapping = Mapping {
                space,
                side,
                local: job.local.as_ref(),
                new_nil,
                discarded: 0,
            };
            let mut rewrite_record = RootRecord::new(TEST_BUILD);
            let mut mapped_record = RootRecord::new(TEST_BUILD);
            let _ = visit_roots(self, roots, lent, Visit::Rewrite, &mut |o| {
                rewrite_record.note(*o);
                if seeded!(switches, RewriteKeepsDiscardedRoot)
                    && o.is_reference()
                    && Header0::from_raw(space.load(space.index(*o))).forwarding_address()
                        == Some(0)
                {
                    mapped_record.note(*o);
                    return;
                }
                *o = mapping.map(*o);
                mapped_record.note(*o);
            });
            if let Some(d) = mark_record.compare(&rewrite_record) {
                panic!(
                    "ADR-034 A.5, A.9: the roots' records differ between the mark and the rewrite \
                     visit: {d}"
                );
            }
            // The named ephemeron roots' oops, mapped for their holders.
            {
                let mut table = lock(&job.roots);
                for k in 0..table.len() {
                    if table.reached[k] {
                        table.keys[k] = mapping.map(table.keys[k]);
                        for v in table.value_range(k) {
                            table.values[v] = mapping.map(table.values[v]);
                        }
                    }
                }
            }
            let discarded_roots = mapping.discarded;
            // The `IdTable` rekeyed (A.6): new(k) for every marked key.
            let mut new_ids = std::mem::take(&mut *lock(&self.spare_ids));
            new_ids.clear_for(old_ids.len());
            let mut drop_id = seeded!(switches, IdDropped);
            for (oop, id) in old_ids.iter() {
                // ADR-033 stage C: the frozen region's objects keep their IDs where they lie.
                if crate::space::in_region_range(space.base, oop.raw()) {
                    new_ids.insert(oop, id);
                    continue;
                }
                // ADR-037 H (slice WS-Y4): an object of space 3 by its copy if it was evacuated
                // (marked); a dead one's ID goes with it.
                let oop = match &job.local {
                    Some(local) if local.covers(oop) => {
                        let j = local.index(oop);
                        if Header0::from_raw(local.view.load(j))
                            .forwarding_address()
                            .is_none()
                        {
                            continue;
                        }
                        local.forwarded(oop)
                    }
                    _ => oop,
                };
                let i = space.index(oop);
                if side.marked(i) {
                    if drop_id {
                        drop_id = false;
                        continue;
                    }
                    new_ids.insert(space.address(side.new_index(i)), id);
                }
            }
            // The chunk table rebuilt (A.6, A.7): [new(start), new(top)), empty ones dropped,
            // neighbours of one label merged.
            let mut chunks: Vec<Chunk> = Vec::new();
            // ADR-037 H (slice WS-Y4): the tail, space 3's evacuated objects, after the chunks.
            let tail_chunk = (tail_end > carved).then_some(Chunk {
                start: carved,
                end: tail_end,
                top: tail_end,
                attempt: None,
                discarded: false,
            });
            for c in from_chunks
                .iter()
                .filter(|c| !c.discarded)
                .chain(tail_chunk.iter())
            {
                let (start, end) = (side.new_index(c.start), side.new_index(c.top));
                if end == start {
                    continue;
                }
                let attempt = if seeded!(switches, LabelLost) {
                    None
                } else {
                    c.attempt
                };
                match chunks.last_mut() {
                    Some(last) if last.attempt == attempt && last.end == start => {
                        last.end = end;
                        last.top = end;
                    }
                    _ => chunks.push(Chunk {
                        start,
                        end,
                        top: end,
                        attempt,
                        discarded: false,
                    }),
                }
            }
            // The slides (A.4), in the order their waits allow.
            #[cfg(test)]
            job.run.sliding.store(true, Ordering::Release);
            job.lead_phase(&mut leader.lane, &mut leader.weak);
            #[cfg(test)]
            job.run.sliding.store(false, Ordering::Release);
            // The test builds (D132): every shadow of the plan copied back or slid in place, every
            // buffer back in the pool, before the clear poisons the records.
            #[cfg(any(test, feature = "heap-verify"))]
            if let (Some(shadows), Some(ne)) = (job.shadows.get(), job.ne.get()) {
                for &j in shadows.iter() {
                    let state = side.regions[ne[j as usize] as usize]
                        .shadow
                        .load(Ordering::Relaxed);
                    assert!(
                        matches!(state & SHADOW_KIND, COPIED | IN_PLACE),
                        "ADR-034 A.4 (D132): the shadow at {j} ended in state {state:#x}"
                    );
                }
                assert_eq!(
                    lock(&job.free).len(),
                    job.lent.load(Ordering::Relaxed),
                    "D132: every buffer back in the pool"
                );
            }
            #[cfg(feature = "gc-log")]
            let slide_end = Instant::now();
            let ne_len = job.ne.get().map_or(0, |ne| ne.len());
            let dense_prefix_words = job.dense_regions.load(Ordering::Relaxed) * REGION_WORDS;
            // The side tables cleared for the next compaction (see the module documentation).
            if !seeded!(switches, BitmapNotCleared) {
                leader
                    .lane
                    .work
                    .extend((0..job.stripes.len()).rev().map(Work::Clear));
                job.lead_phase(&mut leader.lane, &mut leader.weak);
            }
            Slid {
                mark_record,
                mapped_record,
                discarded_roots,
                live,
                new_ids,
                chunks,
                dense_prefix_words,
                holding: ne_len,
                #[cfg(feature = "gc-log")]
                phases: [mark_end, summary_end, slide_end, Instant::now()],
                #[cfg(feature = "gc-log")]
                symbols_ns,
            }
        });
        finish.end();
        // Step 4, the install: no flip; the top lowered to the live words.
        let mut lanes = std::mem::take(&mut *lock(&job.lanes));
        let Leader {
            lane,
            weak_strong,
            weak_values,
            ephemerons_cleared,
            ephemerons_deferred,
            symbols_dropped,
            weak_cleared,
            rescans,
            plan,
            evacuated,
            #[cfg(feature = "gc-log")]
            what_if,
            ..
        } = leader;
        lanes.push(lane);
        let slid: usize = lanes.iter().map(|l| l.slid).sum();
        assert_eq!(
            slid, holding,
            "ADR-034 A.4: every region that holds an object slid, once"
        );
        // D132: every shadow slid into a buffer was copied back before the phase ended.
        let buffered: usize = lanes.iter().map(|l| l.buffered).sum();
        let copied_back: usize = lanes.iter().map(|l| l.copied_back).sum();
        assert_eq!(
            copied_back, buffered,
            "ADR-034 A.4 (D132): every shadow copied back before the slide's phase ended"
        );
        let in_place: usize = lanes.iter().map(|l| l.in_place).sum();
        #[cfg(test)]
        LAST_SLIDE.with(|l| {
            *l.borrow_mut() = Some(SlideReadings {
                plan,
                run_chain: run_longest(&job.run) as usize,
                buffers: job.lent.load(Ordering::Relaxed),
                buffered,
                in_place,
                threads: job.deques.len(),
                stalls: {
                    let mut stalls: Vec<(usize, usize)> = lock(&job.run.steps)
                        .iter()
                        .map(|&(seat, first, gap)| (seat, first.max(gap)))
                        .collect();
                    stalls.sort_unstable();
                    stalls
                },
                rates: {
                    let mut rates: Vec<(usize, usize, u64)> = lanes
                        .iter()
                        .filter(|l| l.slid > 0)
                        .map(|l| {
                            let nanos = u64::try_from(l.slide_time.as_nanos()).unwrap_or(u64::MAX);
                            (l.me, l.slid, nanos)
                        })
                        .collect();
                    rates.sort_unstable();
                    rates
                },
                busiest: lanes.iter().map(|l| l.slid).max().unwrap_or(0),
                sliders: lanes.iter().filter(|l| l.slid > 0).count(),
            })
        });
        #[cfg(not(any(test, feature = "gc-log")))]
        let _ = (plan, in_place);
        let (mut objects, mut words, mut moved, mut discarded_cleared) = (0, 0, 0, 0);
        for lane in &lanes {
            objects += lane.objects;
            words += lane.words;
            moved += lane.moved;
            discarded_cleared += lane.discarded_cleared;
            for &tag in &lane.tags {
                census.note(tag);
            }
        }
        assert_eq!(
            words, live as u64,
            "the bitmap counts the live words the scans counted"
        );
        let used = lanes.iter().filter(|l| l.busy).count().max(1);
        // The labelled chunks' ranges after the slide, U their words (the measuring builds' records;
        // ADR-033 A.8, slice WS-Z1's).
        #[cfg(any(feature = "gc-log", feature = "gc-census"))]
        let labelled_ranges: Vec<(usize, usize)> = chunks
            .iter()
            .filter(|c| c.attempt.is_some())
            .map(|c| (c.start, c.top))
            .collect();
        #[cfg(feature = "gc-log")]
        let labelled_words: usize = labelled_ranges.iter().map(|&(s, t)| t - s).sum();
        active.lower_top(live);
        lock(&self.chunks).replace(chunks);
        *lock(&self.ids) = new_ids;
        *lock(&self.spare_ids) = old_ids;
        // ADR-037 E.3 (a), H (slice WS-Y4): the compaction took the local spaces, as a copy does;
        // space 3 is emptied, the words it evacuated counted.
        self.local_note_stop_words(evacuated);
        self.local_note_compaction();
        self.local_after_stop();
        // ADR-023 D.4: the holders of ephemeron roots learn their pairs' fates.
        std::mem::take(&mut *lock(&job.roots)).settle();
        let censused = census.is_taken();
        if censused && let Some(hooks) = hooks {
            hooks.census_taken(census);
        }
        census.end();
        drop(census_bits);
        let pause = started.elapsed();
        // ADR-032 E, ADR-034 B.2, C (slice WS-RC2): the rule over the compacted live words, the
        // bound in force, `auto`'s switch, and the pages (C.5).
        let placed = self.rule_after(Readings {
            cause,
            method: Method::Compact,
            request,
            from_i: self.active.load(Ordering::Acquire),
            // The semispace's carved words, as a copy reads its from-space's: the tail carved
            // for space 3 under `--low-latency` is not the mutator's allocation of the semispace
            // (ADR-037 H; the review RV-Y4's N2).
            carved_to: carved,
            live,
            top: live,
            started,
            pause,
            // The nursery knob spaces copies alone (WS-RC1's departure).
            #[cfg(any(feature = "gc-log", feature = "gc-census"))]
            labelled: 0,
            side: Some(tables),
            // C.6 (slice WS-RC4): read here, under the tables' lock the rule step may not take.
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            side_committed: tables.committed_words(),
        });
        // C.5, B.4 (slice WS-RC2c): on macOS and Linux the side tables' pages are given back
        // inside the pause where the rule step says so, the tables kept (`give_back_side_tables`),
        // and on Windows' reservation arm decommitted (slice WS-RC3); elsewhere, or where the
        // system refuses it, the caller frees them once it holds no lock of theirs.
        #[cfg(any(
            target_os = "macos",
            target_os = "linux",
            all(windows, not(feature = "zeroed-semispaces"))
        ))]
        let (placed, free_side) = {
            let mut placed = placed;
            let mut free_side = false;
            if placed.drop_side {
                // SAFETY: inside the pause, after the job's end (`finish.end()`: the helpers have
                // left) and after the last use of `side`, this stop's one borrow of the tables
                // (A.9); the work between rounds was cancelled and joined before the round and
                // runs again only after it, committing what it touches first (`take_up`).
                match unsafe { self.side_tables_given_back(tables) } {
                    Some((words, ns)) => {
                        placed.given_back.0 += words;
                        placed.given_back.1 += ns;
                    }
                    None => free_side = true,
                }
            }
            (placed, free_side)
        };
        #[cfg(not(any(
            target_os = "macos",
            target_os = "linux",
            all(windows, not(feature = "zeroed-semispaces"))
        )))]
        let free_side = placed.drop_side;
        let target = placed.capacity;
        self.place_threshold(target, 0, placed.bound);
        self.note_low_space_bound(placed.bound);
        self.live.store(live, Ordering::Release);
        // The stop's pause: the compaction's and the pages given back in it (B.2's switch, B.4's
        // requested compaction, C.5's shrink, the side tables' share); the rule read the
        // compaction's alone.
        let pause = pause + std::time::Duration::from_nanos(placed.given_back.1);
        {
            let mut stats = lock(&self.stats);
            stats.collections += 1;
            stats.compactions += 1;
            stats.objects_copied += objects;
            stats.words_copied += words;
            stats.words_moved += moved;
            stats.weak_refs_cleared += weak_cleared;
            stats.weak_held_strongly += weak_strong;
            stats.weak_values_kept += weak_values;
            stats.ephemerons_cleared += ephemerons_cleared;
            stats.ephemerons_deferred += ephemerons_deferred;
            stats.discarded_refs_cleared += discarded_cleared + discarded_roots;
            stats.symbols_dropped += symbols_dropped;
            stats.mark_rescans += rescans;
            stats.last_pause = pause;
            stats.total_pause += pause;
            stats.max_pause = stats.max_pause.max(pause);
            stats.last_live_words = words;
            stats.last_roots = mark_record.count();
            stats.last_copy_threads = u32::try_from(used).unwrap_or(u32::MAX);
            stats.last_planned_threads = u32::try_from(threads).unwrap_or(u32::MAX);
            stats.last_dense_prefix_words = dense_prefix_words.min(live) as u64;
            stats.censuses += u64::from(censused);
            // B.4 (slice WS-RC2): `RuntimeDiagnostics compactions`' readings.
            stats.last_compaction_pause = pause;
            stats.max_compaction_pause = stats.max_compaction_pause.max(pause);
            stats.last_compaction_live_words = words;
            stats.last_words_moved = moved;
            stats.last_compaction_threads = u32::try_from(used).unwrap_or(u32::MAX);
            stats.compaction_switches += u64::from(placed.switched);
            stats.compaction_returns += u64::from(placed.returned);
            stats.side_table_words = placed.side_words as u64;
            stats.note_charge(&placed);
        }
        #[cfg(feature = "gc-log")]
        if !matches!(cause, Cause::CountUp(_)) {
            let ns =
                |from: Instant, to: Instant| to.saturating_duration_since(from).as_nanos() as u64;
            let [mark_end, summary_end, slide_end, clear_end] = phases;
            crate::gc_log::record(crate::gc_log::GcRecord {
                cause: cause.logged(),
                method: Method::Compact.name(),
                compact: Some(crate::gc_log::CompactLog {
                    threads: u32::try_from(used).unwrap_or(u32::MAX),
                    moved_words: moved,
                    dense_prefix_words: dense_prefix_words.min(live) as u64,
                    chain: plan.chain as u64,
                    chain_uncut: what_ifs().then_some(plan.uncut as u64),
                    shadows: plan.shadows as u64,
                    shadow_words: plan.shadow_words as u64,
                    shadows_buffered: buffered as u64,
                    shadows_in_place: in_place as u64,
                    shadow_buffers: job.lent.load(Ordering::Relaxed) as u64,
                    chain_run: u64::from(run_longest(&job.run)),
                    rescans,
                    mark_ns: ns(started, mark_end),
                    symbols_ns,
                    symbol_slots: symbols.map_or(0, |table| table.slots as u64),
                    summary_ns: ns(mark_end, summary_end),
                    slide_ns: ns(summary_end, slide_end),
                    clear_ns: ns(slide_end, clear_end),
                    install_ns: started
                        .checked_add(pause)
                        .map_or(0, |end| ns(clear_end, end)),
                    what_if,
                }),
                switched: placed.switched,
                returned: placed.returned,
                given_back_words: placed.given_back.0 as u64,
                give_back_ns: placed.given_back.1,
                charge_words: placed.charge.map(|(p, a)| (p as u64, a as u64)),
                reform: None,
                // Slice WS-PF7: the leader amends them after its round's close.
                stop_ns: 0,
                timeout_wakes: 0,
                pause,
                used_words_before: top,
                copied_words: words,
                to_top_words: live,
                threshold_after_words: target,
                workers: self.worker_count(),
                weak_cleared,
                ephemerons_cleared,
                symbols_dropped,
                par: None,
                planned_threads: u32::try_from(threads).unwrap_or(u32::MAX),
                // The nursery knob (slice WS-Z1's, ADR-033 D.2) spaces copies alone.
                nursery_words: None,
                labelled_words: labelled_words as u64,
                slowdown_permille: None,
                mismatch: false,
                idle: None,
                low_space: None,
                #[cfg(feature = "count-up-knobs")]
                probe: None,
                #[cfg(feature = "count-up-knobs")]
                probe_passed: false,
            });
        }
        self.collections.fetch_add(1, Ordering::Release);
        // The test builds' third visit (A.5): read-only, the rewrite's mapping of the first
        // visit's oops, element by element, each reference a live object's first word.
        #[cfg(any(test, feature = "heap-verify"))]
        let quiet = checks_quiet();
        #[cfg(not(any(test, feature = "heap-verify")))]
        let quiet = false;
        if TEST_BUILD && !quiet {
            let space = view(active);
            let starts = Self::object_starts(space, &lock(&self.chunks).chunks, live);
            let mut read_record = RootRecord::new(true);
            let mut stray = None;
            let _ = visit_roots(self, roots, lent, Visit::Read, &mut |o| {
                read_record.note(*o);
                if stray.is_none() && o.is_reference() && space.covers(o.raw()) {
                    let i = ((o.raw() - space.base) >> 3) as usize;
                    if i >= live || starts[i / 64] & (1 << (i % 64)) == 0 {
                        stray = Some(*o);
                    }
                }
            });
            if let Some(d) = mapped_record.compare(&read_record) {
                panic!(
                    "ADR-034 A.5: the third visit differs from the rewrite's mapping of the first: \
                     {d}"
                );
            }
            if let Some(o) = stray {
                panic!("ADR-034 A.5: the third visit is handed {o:?}, no live object's first word");
            }
        }
        #[cfg(feature = "gc-census")]
        {
            let moves: Vec<(u64, u64, u64)> = lanes
                .iter_mut()
                .flat_map(|l| std::mem::take(&mut l.census_moves))
                .collect();
            crate::gc_census::collection_ends(&moves, active.base, &labelled_ranges);
        }
        free_side
    }

    /// The first words of the objects of `chunks` below `top`, a bit each, from one walk by the
    /// headers (the third visit's check, the test builds).
    fn object_starts(space: View<'_>, chunks: &[Chunk], top: usize) -> Vec<u64> {
        let mut starts = vec![0u64; top / 64 + 1];
        for c in chunks {
            let mut at = c.start;
            while at < c.top {
                starts[at / 64] |= 1 << (at % 64);
                at += space
                    .shape_at(at)
                    .expect("a compacted chunk holds whole objects")
                    .total_words();
            }
        }
        starts
    }
}

/// The side tables' share of `words` carved words, in bytes (A.3: 352 bytes per region of 16 KiB
/// since slice WS-RC6, about 2.15 %): the bitmap, the block offsets and the region records, the
/// shadow pool apart ([`shadow_buffers`]).
pub fn side_table_bytes(words: usize) -> usize {
    (words / BLOCK_WORDS + 1) * 10 + (words / REGION_WORDS + 1) * size_of::<Region>()
}

/// The run counter's shards (`Run::longest`; the test and `gc-log` builds): one 128-byte line each,
/// a region's depth kept in the shard of its position, so that no word is shared by the slides
/// (WS-RC6's first timed `compact` row read the slide up to 3 ms longer at 127 threads with one).
#[cfg(any(test, feature = "gc-log"))]
const RUN_SHARDS: usize = 64;

/// One shard of the run counter, alone on its line.
#[cfg(any(test, feature = "gc-log"))]
#[derive(Default)]
#[repr(align(128))]
struct RunShard(AtomicU32);

#[cfg(any(test, feature = "gc-log"))]
impl RunShard {
    /// Keeps `depth` if it is the deepest so far.
    fn note(&self, depth: u32) {
        self.0.fetch_max(depth, Ordering::Relaxed);
    }
}

/// The deepest of the run's depths, over the shards (`Run`).
#[cfg(any(test, feature = "gc-log"))]
fn run_longest(run: &Run) -> u32 {
    run.longest
        .iter()
        .map(|s| s.0.load(Ordering::Relaxed))
        .max()
        .unwrap_or(0)
}

/// Whether the compactions read their what-ifs (the test builds, and the measuring build `gc-log`
/// under `MANYTALK_GC_WHATIF=1`): the plan's chain without shadows ([`PlanReadings::uncut`]) and
/// WS-RC5's dense-prefix what-ifs (`what_if`), measuring work kept off the measured pause by
/// default (WS-RC6's first timed `compact` row read the summary 2 to 4 ms longer with them).
#[cfg(any(test, feature = "gc-log"))]
fn what_ifs() -> bool {
    #[cfg(test)]
    {
        true
    }
    #[cfg(not(test))]
    {
        static WHAT_IFS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *WHAT_IFS.get_or_init(|| std::env::var_os("MANYTALK_GC_WHATIF").is_some_and(|v| v == "1"))
    }
}

/// [`what_if`] where the compactions read their what-ifs ([`what_ifs`]), else nothing.
#[cfg(feature = "gc-log")]
fn what_if_on(
    side: Side<'_>,
    ne: &[u32],
    live: usize,
    top: usize,
    regions: usize,
    dense: usize,
) -> Option<[u64; crate::gc_log::WHAT_IF_FIELDS]> {
    what_ifs().then(|| what_if(side, ne, live, top, regions, dense))
}
