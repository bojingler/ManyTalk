//! Roots and the stop-the-world semispace copying collector (Cheney) that keeps the chunk
//! partition, rebuilds the `IdTable` and clears weak and discarded references. Since M2 slice 2
//! it runs over the atomic words of `crate::space` while every other worker is parked
//! (`crate::handshake`) and traces, beside the leader's own roots, the roots every parked or idle
//! worker has lent. Since slice WS-A12.3 (ADR-022 J row 5) the copy takes the **tag census** its
//! hooks ask for — the bit of every copied object's H1 tag ([`crate::census`]) — and hands it to
//! them after the copy, the world still stopped. Since slice WS-W2.1 (ADR-023 B.2, C, D.6; runtime
//! layout version 10) it applies the **weak policy** ([`crate::weak`]): each weak object's
//! referents are cleared, kept or traced strongly as its own H1 tag decides, for that collection.
//! Since slice WS-W2.2 (ADR-023 D.1, D.4) it runs the **indexed fixpoint** over the ephemerons
//! ([`crate::ephemeron`]) — deferred by their key, released when the key is copied, the ones whose
//! key nothing else reached cleared — and over the ephemeron roots the runtime's holders name.
//!
//! Since slice WS-W2.3 (ADR-023 D.3) the **symbol table** is weak on allocations: the array of
//! special object 5 (`mt_core::layout::symbol_table::SYMBOLS`) is copied without its slots being
//! traced, and once the strong edges are closed — after the weak policy's settlement and the
//! ephemerons' fixpoint, before the weak pass — a Symbol nothing else reached is dropped and the
//! array compacted in the same round, the order kept and `SIZE` lowered, so that no reader ever
//! meets a hole. The array keeps its pointer format: the weakness is the collector's treatment of
//! one well-known object, found from the image root as `mt-boot` lays it out ([`SymbolTable`]).
//!
//! **One collector, its copy parallel** (ADR-032 A, B, C; slice WS-R1P.1; the owner's decision
//! D94): since slice WS-R1P.1 the copy is `crate::gc_par`'s, run by the leader with the stopped
//! workers and the heap's parked copy threads in the same stop, its one-thread setting saving the
//! image and relocating it at load, the same roots, weak policy, fixpoint and symbol table in the
//! same round of the handshake; this module keeps what both copies share — the roots, the
//! statistics, the symbol table's finding and treatment, the ephemeron key's state, the weak pass —
//! and the collection around the copy ([`SharedHeap::collect_world`]), which since then reads the
//! live words the copy counted, never the to-space's top (C.3). Cheney's serial copy, the collector
//! before it, is `crate::copier::Copier`: the tests' oracle alone since slice WS-R1P.2 ported the
//! parallel copy to Windows' reservation arm (A.2, F item 4).

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use mt_core::layout::{special_objects, symbol_table};
use mt_core::{Branch, Format, Header0, Oop};

use crate::background::{Chore, GIVE_BACK_SHARE, MIN_GIVE_BACK_WORDS, MIN_TOUCH_WORDS, Step, Task};
use crate::census::{CollectionHooks, TagCensus};
use crate::ephemeron::EphemeronRootTable;
use crate::gc_par::MAX_COPY_THREADS;
use crate::handshake::WorkerSlot;
use crate::ids::IdTable;
use crate::rule::{Decision, Kind, Reading, Rule, RuleClock};
use crate::space::{Chunk, Space, View};
use crate::{HeapConfig, SharedHeap, lock};

/// Which visit of a collection's stop a holder's [`Roots::trace`] is (ADR-034 A.5; ADR-011 A.2 as
/// amended by slice WS-RC0): what the visitor does with the oops it is handed, and so whether the
/// holder rebuilds what it keys by oops.
///
/// A copy (ADR-032) visits every root once, [`Visit::Copy`]. A sliding compaction (ADR-034)
/// visits every root twice in its stop — [`Visit::Mark`], then [`Visit::Rewrite`] — and its test
/// builds a third time, [`Visit::Read`]. A holder hands the same locations in the same order in
/// every visit of one stop; only where [`Visit::rewrites`] does it rebuild a structure keyed by
/// oops, as `mt_interp`'s `World` rebuilds its table of resized objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Visit {
    /// A copy's one visit (ADR-032): the visitor replaces every oop by its object's new address
    /// (`nil` for an object of a discarded chunk). A holder rebuilds what it keys by oops.
    Copy,
    /// A compaction's first visit (ADR-034 A.5): the visitor marks the oops it is handed and
    /// writes nothing back. A holder rebuilds nothing.
    Mark,
    /// A compaction's second visit (ADR-034 A.5), on the leader before the slides start: the
    /// visitor maps each oop once — to its new address, `nil` for an object of a discarded
    /// chunk —, as a copy's does. A holder rebuilds what it keys by oops, here alone.
    Rewrite,
    /// A read-only visit: the visitor writes nothing back, and a holder rebuilds nothing. The test
    /// builds' third visit of a compaction (ADR-034 A.5, E.4), after the rewrite, whose oops must
    /// be the rewrite's mapping of the first visit's, element by element; and every look at the
    /// roots outside a collection (an image save's enumeration of its persisted roots, a test's).
    Read,
}

impl Visit {
    /// Whether the visitor may replace the oops it is handed ([`Visit::Copy`],
    /// [`Visit::Rewrite`]): exactly the visits in which a holder rebuilds a structure keyed by oops.
    #[inline]
    pub const fn rewrites(self) -> bool {
        matches!(self, Visit::Copy | Visit::Rewrite)
    }
}

/// Something outside the heap that holds references: process stacks, ledgers, caches, and later
/// transaction logs, witnesses and checkpoints (ADR-006 hook 11). The collector calls
/// [`Roots::trace`] on the leader of its stop, and the visitor may rewrite every visited oop in
/// place.
///
/// **The contract of the visits** (ADR-034 A.5; ADR-011 A.2 as amended by slice WS-RC0). A copy
/// visits each root once ([`Visit::Copy`]); a holder whose location is visited twice in one copy is
/// a bug (`SharedHeap::copy`'s from-space check). A sliding compaction visits every root twice in
/// its stop — to mark ([`Visit::Mark`]: the visitor writes nothing back) and to rewrite
/// ([`Visit::Rewrite`]: the visitor maps each oop once) — and its test builds once more, read-only
/// ([`Visit::Read`]). So every implementor:
///
/// - hands **the same locations in the same order** in every visit of one stop: nothing it traces
///   changes between them (the world is stopped), a location is handed once per visit, and no
///   choice of what to hand depends on what an earlier visit's visitor did. A location is known by
///   its place in that order, not by its address: a holder may hand a temporary, as long as it
///   writes back what the visitor left;
/// - **rebuilds a structure keyed by oops only where [`Visit::rewrites`]**, and keeps the order in
///   which it hands the keys across the rebuild, so that the third visit hands the rewrite's
///   mapping of the first visit's oops in the first visit's order;
/// - may report the owners inside attempts (`crate::weak::note_inside_attempt`) and name ephemeron
///   roots (`crate::EphemeronRoots::open`) in every visit: those contexts are open in each, and a
///   compaction uses the first visit's and drops the others';
/// - may empty caches that a collection would leave stale (`mt_interp`'s method cache) in every
///   visit, which changes no location.
///
/// Each visit records the oops it is handed, in order; a compaction compares the records (a count
/// and an order-sensitive digest in every build, the whole lists in the test builds) and aborts on
/// a difference ([`crate::RootRecord`]; ADR-034 A.9). [`crate::check_visits`] runs the three visits
/// over one holder for its own crate's tests.
pub trait Roots {
    /// Visits every oop the holder owns as `visit` (see the trait's contract); the visitor may
    /// replace it where [`Visit::rewrites`].
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop));
}

impl Roots for Oop {
    fn trace(&mut self, _visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        visitor(self);
    }
}

impl Roots for Vec<Oop> {
    fn trace(&mut self, _visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        self.iter_mut().for_each(visitor);
    }
}

impl<T: Roots + ?Sized> Roots for &mut T {
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        (**self).trace(visit, visitor);
    }
}

/// A plain vector of roots for tests and simple holders.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RootSet {
    /// The roots.
    pub oops: Vec<Oop>,
}

impl RootSet {
    /// An empty set.
    pub fn new() -> RootSet {
        RootSet::default()
    }
}

impl std::ops::Deref for RootSet {
    type Target = Vec<Oop>;

    fn deref(&self) -> &Vec<Oop> {
        &self.oops
    }
}

impl std::ops::DerefMut for RootSet {
    fn deref_mut(&mut self) -> &mut Vec<Oop> {
        &mut self.oops
    }
}

impl Roots for RootSet {
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        self.oops.trace(visit, visitor);
    }
}

/// Why a collection runs. Only a space that filled up says anything about the allocation rate,
/// so only [`Cause::Full`] may grow the threshold by the time-based rule of
/// `SharedHeap::collect_world`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cause {
    /// An allocation found the active space above the threshold.
    Full,
    /// Requested: [`crate::Heap::collect`] (`RuntimeDiagnostics collectGarbage`), the stress
    /// mode, the test runner's collection, the actor table's.
    Requested,
    /// An image's save (`Heap::save`): requested, and copied at one thread, so that the saved
    /// heap and its restored image lay their objects out alike (ADR-032 A.2, C.4).
    Save,
    /// A copy of the count-up's scratch heap at this many threads (ADR-032 D.4; slice WS-R1P.4):
    /// requested, and never recorded by the measuring build `gc-log`, the scratch heap being no
    /// program's.
    CountUp(usize),
}

/// Whether a collection is running (ADR-029 A.3, `level0-bound` only): the timed run's sampler
/// counts its time among `π`'s collections, apart from the primitives'.
#[cfg(feature = "level0-bound")]
pub static LEVEL0_BOUND_IN_GC: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Collection statistics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GcStats {
    /// Collections so far.
    pub collections: u64,
    /// Objects copied over all collections.
    pub objects_copied: u64,
    /// Words copied over all collections: the copied objects' words, exactly (since slice
    /// WS-R1P.1, ADR-032 C.3; before it the to-space's tops).
    pub words_copied: u64,
    /// Weak slots cleared to `nil` because nothing else reached their referent — the runtime's
    /// tables' and the application's weak objects alike (ADR-023 B.2, D.5: `RuntimeDiagnostics
    /// weakReferences`' `cleared`).
    pub weak_refs_cleared: u64,
    /// Weak objects and, since slice WS-W2.2, ephemerons the collections' weak policy held strongly
    /// (ADR-023 B.2, C.2, C.3, D.1; slice WS-W2.1): those of tag 1, region 0, a shared region, a
    /// lent region and of an owner inside a transaction attempt, each counted once per collection
    /// that copied it.
    pub weak_held_strongly: u64,
    /// Value referents an application-weak object kept (ADR-023 B.2: "a value referent kept"; the
    /// collector's defence, which no store reaches since D47 refuses values at the store).
    pub weak_values_kept: u64,
    /// Ephemerons cleared — key and value part set to `nil` together — because nothing but
    /// ephemerons' value parts reached their key, or their key lay in a discarded chunk (ADR-023
    /// D.1, D.5: `RuntimeDiagnostics weakReferences`' `ephemeronsCleared`; slice WS-W2.2). The
    /// runtime's ephemeron roots are told apart, by their holders (D.4).
    pub ephemerons_cleared: u64,
    /// Ephemerons and ephemeron roots the fixpoint deferred by their key — each at most once per
    /// collection, and released at most once (ADR-023 D.1): the fixpoint's work beyond a scan,
    /// zero for a heap whose ephemerons' keys were all reached before they were decided.
    pub ephemerons_deferred: u64,
    /// Strong references into discarded chunks cleared to `nil` (zero when undo logs did their
    /// job).
    pub discarded_refs_cleared: u64,
    /// Wall-clock time of the last collection.
    pub last_pause: Duration,
    /// Wall-clock time of all collections.
    pub total_pause: Duration,
    /// The longest pause of any collection (ADR-021 E.1, `RuntimeDiagnostics collections`'
    /// `maxMillis`; slice A11.1).
    pub max_pause: Duration,
    /// The words the survivors of the last collection occupy — the live heap after it (E.1's
    /// `lastLiveWords`; §29.1 measures pauses against it). Since slice WS-R1P.1 the words the copy
    /// copied, exactly, as [`words_copied`](Self::words_copied) counts them (ADR-032 C.3); before
    /// it the to-space's top, with the copy chunks' tails.
    pub last_live_words: u64,
    /// The root slots the last collection visited — the heap's own roots (`nil`, the image root,
    /// the class table), the leader's holders and the roots the other workers lent (E.1's
    /// `lastRootsVisited`; §29.1 measures pauses against the root set).
    pub last_roots: u64,
    /// The collections that took a tag census for their hooks (ADR-022 J row 5; slice WS-A12.3):
    /// those whose hooks had retired tags awaiting a proof.
    pub censuses: u64,
    /// Symbols dropped from the symbol table because nothing else reached them (ADR-023 D.3,
    /// D.5; slice WS-W2.3: `RuntimeDiagnostics weakReferences`' `symbolsDropped`).
    pub symbols_dropped: u64,
    /// The collections that compacted the active semispace in place instead of copying it
    /// (ADR-034; slice WS-RC1: `--gc-compact always`), counted among
    /// [`collections`](Self::collections); their live words are counted in
    /// [`words_copied`](Self::words_copied) and [`last_live_words`](Self::last_live_words) as a
    /// copy's are (A.8: the same live words).
    pub compactions: u64,
    /// The words the compactions moved: the live words above each one's dense prefix that lay
    /// above their destination (ADR-034 A.4).
    pub words_moved: u64,
    /// The rescans of the compactions' marking after a thread's stack overflowed (ADR-034 A.2, E.2's
    /// `shapes`).
    pub mark_rescans: u64,
    /// The last compaction's dense prefix in words: the regions below its first dead word, whose
    /// objects it did not move (ADR-034 A.4, question 5).
    pub last_dense_prefix_words: u64,
    /// The threads that copied in the last collection, the leader included (ADR-032 B, D.5; slice
    /// WS-R1P.1): the stopped workers and copy threads that took a seat and copied an object (a
    /// seat taken too late copies nothing), 1 for a serial copy; for a compaction (ADR-034; slice
    /// WS-RC1) the threads that did any of its work.
    pub last_copy_threads: u32,
    /// The threads the last collection was offered, the leader included (ADR-032 D.4; slice
    /// WS-R1P.4): the knee, one below the break-even volume, min(knee, ⌊L ÷ V₀⌋) above it, and at
    /// most the leader, the stopped workers and the copy threads woken.
    pub last_planned_threads: u32,
    /// The full collections over 64 MiB live the observer compared with the count-up (ADR-032
    /// D.5; slice WS-R1P.4; `count_up::observe`).
    pub observed: u64,
    /// The last observed collection's nanoseconds per live word over the count-up's at the threads
    /// that copied it, per mille: 1 000 as the scratch heap's copy went, more where the heap's
    /// copy was slower (D.5).
    pub last_slowdown_permille: u32,
    /// The last eight observed collections, bit 0 the latest, set where the slowdown passed the
    /// observer's factor (`count_up::OBSERVER_FACTOR`, 2.5 times: the release machine's reading).
    pub observed_window: u8,
    /// Whether at least 4 of the last 8 observed collections passed the factor: the mismatch D.5
    /// reports. Observation only: nothing changes on it.
    pub copy_mismatch: bool,
    /// The probe's collections so far (the owner's decision D108; slice WS-R1P.9; the measuring
    /// build `count-up-knobs` under `MANYTALK_GC_PROBE=1`, `count_up::GcProbe`): those that
    /// copied at the count-up's next step to compare it with the count in use.
    #[cfg(feature = "count-up-knobs")]
    pub probes: u32,
    /// Of them, those kept: their count became the count in use (D108).
    #[cfg(feature = "count-up-knobs")]
    pub probes_kept: u32,
    /// The count in use after the last collection, before V₀'s rule: the knee until a probe is
    /// kept, then the probe's step (D108); 0 with the probe off.
    #[cfg(feature = "count-up-knobs")]
    pub probe_in_use: u32,
    /// The last probe's reading (D108): its collection, threads, live words and pause, the
    /// comparison's, the gain and the outcome.
    #[cfg(feature = "count-up-knobs")]
    pub last_probe: Option<crate::count_up::ProbeReading>,
    /// The observed collections the probe passed over, neither probe nor comparison, because their
    /// from-space held an open attempt's chunk (D108; the integrator's addition of 2026-11-14).
    #[cfg(feature = "count-up-knobs")]
    pub probes_passed: u64,
}

/// The image's symbol table as a copy finds it before anything moves (ADR-023 D.3): special
/// object 5 of the image root, `{ SYMBOLS. SIZE }` (`mt_core::layout::symbol_table`), whose
/// `SYMBOLS` array the collection treats as weak on allocations. Found by the layout `mt-boot`
/// gives an image — a special-objects array of exactly `special_objects::COUNT` slots whose slot
/// 5 is a pointer object of `symbol_table::SLOT_COUNT` slots holding a pointer array and a
/// `SIZE` within it —, so a heap without an image (a test's, the builder's before it installs the
/// root) has none and its collections treat nothing so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SymbolTable {
    /// The table object `{ SYMBOLS. SIZE }`, in from-space.
    pub(crate) table: Oop,
    /// Its `SYMBOLS` array, in from-space.
    pub(crate) array: Oop,
    /// Its `SIZE`: the entries in use, sorted by their bytes; the slots past it are `nil`.
    pub(crate) size: usize,
}

impl SymbolTable {
    /// The symbol table under `root`, the image root, in `space` (from-space before the copy:
    /// no header is a forwarding one yet but a discarded chunk's, which fails the check), or
    /// `None` when `root` is no special-objects array as `mt-boot` lays it out.
    pub(crate) fn find(space: View<'_>, root: Oop) -> Option<SymbolTable> {
        /// The index and shape of a pointer object of `space` referenced by `oop`.
        fn pointers(space: View<'_>, oop: Oop) -> Option<(usize, crate::space::Shape)> {
            if !oop.is_reference() || !space.covers(oop.raw()) {
                return None;
            }
            let i = ((oop.raw() - space.base) >> 3) as usize;
            if i >= space.top()
                || Header0::from_raw(space.load(i))
                    .forwarding_address()
                    .is_some()
            {
                return None;
            }
            let shape = space.shape_at(i)?;
            (shape.format == Format::Pointers).then_some((i, shape))
        }
        let slot = |at: usize, shape: crate::space::Shape, k: usize| {
            Oop::from_raw(space.load(at + shape.body_offset + k))
        };
        let (r, root_shape) = pointers(space, root)?;
        if root_shape.len != special_objects::COUNT {
            return None;
        }
        let table = slot(r, root_shape, special_objects::SYMBOL_TABLE);
        let (t, table_shape) = pointers(space, table)?;
        if table_shape.len != symbol_table::SLOT_COUNT {
            return None;
        }
        let array = slot(t, table_shape, symbol_table::SYMBOLS);
        let (_, array_shape) = pointers(space, array)?;
        let size = slot(t, table_shape, symbol_table::SIZE)
            .small_integer_value()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|&n| n <= array_shape.len)?;
        Some(SymbolTable { table, array, size })
    }
}

/// Where the fixpoint stands with an ephemeron's key ([`key_state`]; ADR-023 D.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyState {
    /// An immediate, `nil`, a value or a key already copied: the ephemeron is scanned at once.
    Reached,
    /// In a discarded chunk (forwarding address 0): the ephemeron is cleared at once (§28.4).
    Discarded,
    /// An identity object not yet copied, at this from-space word index: the ephemeron waits.
    Pending(usize),
}

/// Where the fixpoint stands with an ephemeron's `key` (ADR-023 D.1), read from its from-space
/// header in `from`: reached — an immediate, `nil` (copied first), a key already copied, or a
/// value, which the scan copies (the collector's defence: no store places a value key since D47)
/// —; in a discarded chunk; or an identity object not yet copied, at the from-space word index it
/// answers. Read on the leader between scans, by either copy.
pub(crate) fn key_state(from: View<'_>, key: Oop) -> KeyState {
    if !key.is_reference() {
        return KeyState::Reached;
    }
    let ki = from.index(key);
    let h0 = Header0::from_raw(from.load(ki));
    match h0.forwarding_address() {
        Some(0) => KeyState::Discarded,
        Some(_) => KeyState::Reached,
        None if h0.branch() == Branch::Value => KeyState::Reached,
        None => KeyState::Pending(ki),
    }
}

/// The symbol table's treatment (ADR-023 D.3), once the strong edges are closed — after the weak
/// policy's settlement and, with ephemerons, their fixpoint — and before the weak pass, on the
/// leader by either copy: each of the first `table.size` entries of the array copied to `at` in
/// `to` is kept when something else copied its Symbol — a method's literal or selector, a
/// binding's key, a class's name, a field of any object, a traced root such as the interpreter's
/// `KnownSelectors` — and dropped otherwise; the survivors move down in their order (byte order, so
/// the binary searches stay valid), every slot after them becomes `nil` and the table's `SIZE`
/// their count. So no reader — `find_symbol`, `intern`, the live compiler, `inspect`, `verify`, a
/// saved image — meets a hole. Copies nothing; answers the Symbols dropped. A Symbol is a value
/// with no lifetime of its own: interned again later, it is `==` to every Symbol of its spelling
/// (§1.1) and hashes alike.
pub(crate) fn settle_symbols(
    from: View<'_>,
    to: View<'_>,
    nil: Oop,
    table: SymbolTable,
    at: usize,
) -> u64 {
    let shape = to.shape_at(at).expect("copied objects have valid headers");
    let body = at + shape.body_offset;
    let mut kept = 0;
    let mut dropped = 0;
    for i in 0..table.size {
        let w = Oop::from_raw(to.load(body + i));
        let survivor = if w.is_reference() {
            // A Symbol something else reached is forwarded; one in a discarded chunk (forwarding
            // address 0) cannot be — the table's Symbols are allocated outside every attempt
            // (ADR-019 C.6) — and goes with the dead ones.
            match Header0::from_raw(from.load(from.index(w))).forwarding_address() {
                Some(addr) if addr != 0 => Some(addr),
                _ => None,
            }
        } else {
            Some(w.raw())
        };
        match survivor {
            Some(word) => {
                to.store(body + kept, word);
                kept += 1;
            }
            None => dropped += 1,
        }
    }
    // The slots past the survivors — the dropped entries' and those past the old `SIZE`, which
    // still hold from-space words — become the new `nil`.
    for i in kept..shape.len {
        to.store(body + i, nil.raw());
    }
    let h0 = Header0::from_raw(from.load(from.index(table.table)));
    if let Some(addr) = h0.forwarding_address().filter(|&addr| addr != 0) {
        let t = to.index(Oop::from_raw(addr));
        let t_shape = to.shape_at(t).expect("copied objects have valid headers");
        let size = Oop::small_integer(kept as i64).expect("a table size fits a SmallInteger");
        to.store(t + t_shape.body_offset + symbol_table::SIZE, size.raw());
    }
    dropped
}

/// The weak pass (ADR-023 B.2) over the allocation-weak and application-weak objects copied to
/// `weak_pass`, on the leader by either copy: a forwarded referent is followed — something else
/// reached it, or it is a value an application-weak object kept —, anything else is cleared to
/// `nil`: dead, or in a discarded chunk (§28.4: a discarded allocation is never exposed). A strong
/// weak object's slots were forwarded when it was decided. Answers the slots cleared.
pub(crate) fn process_weak(from: View<'_>, to: View<'_>, nil: Oop, weak_pass: &[usize]) -> u64 {
    let mut cleared = 0;
    for &at in weak_pass {
        let shape = to.shape_at(at).expect("copied objects have valid headers");
        for s in at + shape.body_offset..at + shape.total_words() {
            let w = Oop::from_raw(to.load(s));
            if !w.is_reference() {
                continue;
            }
            let h0 = Header0::from_raw(from.load(from.index(w)));
            match h0.forwarding_address() {
                Some(addr) if addr != 0 => to.store(s, addr),
                _ => {
                    to.store(s, nil.raw());
                    cleared += 1;
                }
            }
        }
    }
    cleared
}

/// Where a copy takes its weak policy from (ADR-023 B.2, D.6; slice WS-W2.1): `copy`'s policy
/// parameter.
pub(crate) enum WeakPolicySource<'h> {
    /// A collection: the hooks' policy ([`CollectionHooks::weak_policy`]), given the owners the
    /// traced processes reported inside attempts, or B.2's table without the tables
    /// ([`DefaultWeakPolicy`](crate::weak::DefaultWeakPolicy)) when the runtime registered no
    /// hooks.
    Collection(Option<&'h dyn CollectionHooks>),
    /// An image's relocation (`Heap::load`): [`LoadPolicy`](crate::weak::LoadPolicy), every weak
    /// object strong but the runtime's tables (D.6).
    Load,
}

/// What one collection produced, for the caller to install.
pub(crate) struct Collected {
    pub(crate) chunks: Vec<Chunk>,
    pub(crate) ids: IdTable,
    pub(crate) objects: u64,
    /// The words of the copied objects, exactly (ADR-031 I.1; ADR-032 C.3): the live words, which
    /// the threshold rule, the TLAB size and the diagnostics read, never the to-space's top.
    pub(crate) live_words: u64,
    /// The threads that copied, the leader included (ADR-032 B; 1 for the serial copy).
    pub(crate) threads: usize,
    /// Every copied object's old and new address and, since slice WS-Z1, its words (measuring
    /// build `gc-census`, ADR-031 I.2, ADR-033 D.2).
    #[cfg(feature = "gc-census")]
    pub(crate) census_moves: Vec<(u64, u64, u64)>,
    pub(crate) weak_cleared: u64,
    /// The weak objects the policy held strongly (ADR-023 B.2; slice WS-W2.1).
    pub(crate) weak_strong: u64,
    /// The value referents application-weak objects kept (ADR-023 B.2).
    pub(crate) weak_values: u64,
    /// The ephemerons cleared and the ephemerons and ephemeron roots deferred (ADR-023 D.1).
    pub(crate) ephemerons_cleared: u64,
    pub(crate) ephemerons_deferred: u64,
    pub(crate) discarded_cleared: u64,
    /// The Symbols dropped from the symbol table (ADR-023 D.3; slice WS-W2.3).
    pub(crate) symbols_dropped: u64,
    /// The root slots visited (ADR-021 E.1).
    pub(crate) roots: u64,
    /// The runtime's ephemeron roots of the collection, relocated or unreached, for their holders
    /// once the new space is installed ([`EphemeronRootTable::settle`]; ADR-023 D.4).
    pub(crate) ephemeron_roots: EphemeronRootTable,
    /// The parallel copy's threads and steps (measuring build `gc-log`; `None` for the serial
    /// copy).
    #[cfg(feature = "gc-log")]
    pub(crate) par: Option<crate::gc_log::ParLog>,
}

/// The heap rule's cell (ADR-032 E; slice WS-R1P.3), boxed in the [`SharedHeap`]: the step
/// counter the reference executor adds to (E.7), the index allocation may reach after a
/// collection (E.8), and the rule's state with the bookkeeping of the work between rounds.
pub(crate) struct RuleCell {
    /// E.7: the interpreter steps since the last collection, added at each quantum's end.
    steps: AtomicU64,
    /// [`SharedHeap::allocation_bound`]'s index.
    pub(crate) bound: AtomicUsize,
    state: Mutex<RuleState>,
    /// The sliding compaction's place (ADR-034; slice WS-RC1): its side tables, made at the
    /// heap's first compaction. Here, boxed with the rule, so that the fields the allocation path
    /// loads keep their offsets in [`SharedHeap`] (ADR-032's notes of slice WS-R1P.1).
    pub(crate) compactor: crate::compact::Compactor,
}

/// The rule's state between collections, under [`RuleCell`]'s lock (the leader's alone).
pub(crate) struct RuleState {
    rule: Rule,
    /// The last collection's end, or the heap's creation or load (E.1's M under the wall clock).
    last_end: Instant,
    /// t: the last copy's top (or the load's), from which A is counted.
    last_top: usize,
    /// L of the last copy (or the load), for the next copy's expected extent (F item 3).
    last_live: usize,
    /// The words each semispace has had touched (`plan_pages`).
    touched: [usize; 2],
    /// The threshold's high-water mark, an index (E.3).
    hwm: usize,
    /// A semispace whose pages above the threshold are to be given back once it is idle (E.3).
    due: [bool; 2],
    /// Each semispace's words given back and not yet taken back (macOS's footprint).
    given: [Option<(usize, usize)>; 2],
    /// The work the last collection planned, for its leader to post.
    pending: Option<Task>,
}

impl RuleCell {
    /// The cell of a heap made as `config` says, its logical threshold `capacity` with `live`
    /// words live.
    pub(crate) fn new(config: &HeapConfig, capacity: usize, live: usize) -> RuleCell {
        RuleCell {
            steps: AtomicU64::new(0),
            bound: AtomicUsize::new(if config.held() {
                config.bound_words()
            } else {
                config.max_words
            }),
            state: Mutex::new(RuleState {
                rule: Rule::new(config.clock, config.initial_words, capacity, live),
                last_end: Instant::now(),
                last_top: 0,
                last_live: live,
                touched: [0; 2],
                hwm: capacity,
                due: [false; 2],
                given: [None; 2],
                pending: None,
            }),
            compactor: crate::compact::Compactor::default(),
        }
    }

    /// The rule after an image's load (E.5): the logical threshold `capacity` over `live` words,
    /// the copy's top `top` in the active semispace `active`, the clock started.
    pub(crate) fn loaded(
        &self,
        config: &HeapConfig,
        capacity: usize,
        live: usize,
        top: usize,
        active: usize,
    ) {
        let mut state = lock(&self.state);
        state.rule = Rule::new(config.clock, config.initial_words, capacity, live);
        state.last_end = Instant::now();
        state.last_top = top;
        state.last_live = live;
        state.touched[active] = state.touched[active].max(top);
        state.hwm = capacity.saturating_add(top.saturating_sub(live));
        self.steps.store(0, Ordering::Relaxed);
    }

    /// Touches the lock once (`SharedHeap::warm_locks`).
    pub(crate) fn warm_locks(&self) {
        drop(lock(&self.state));
    }

    /// Adds steps to the clock (E.7).
    #[inline]
    pub(crate) fn add_steps(&self, steps: u64) {
        self.steps.fetch_add(steps, Ordering::Relaxed);
    }

    /// [`SharedHeap::allocation_bound`].
    #[inline]
    pub(crate) fn allocation_bound(&self) -> usize {
        self.bound.load(Ordering::Acquire)
    }

    /// The budget in force and the clock (the tests).
    #[cfg(test)]
    pub(crate) fn budget(&self) -> (usize, RuleClock) {
        let state = lock(&self.state);
        (state.rule.budget(), state.rule.clock())
    }
}

impl SharedHeap {
    /// Copies everything reachable from the heap's own roots (`nil`, the image root, the class
    /// table), from `roots` and from the roots lent by `lent` out of `from` into `to`, with
    /// `threads` copying threads, the leader included (ADR-032 B; `crate::gc_par`); `from_chunks`
    /// is the chunk partition of `from` (discarded chunks are dropped, attempt labels preserved),
    /// `old_ids` the `IdTable` to rebuild. The caller has stopped the world. Every root location
    /// must be visited once: a second visit finds a to-space reference and fails the from-space
    /// check of the copy (a holder traced twice is a bug). `census` takes the H1 tag of every
    /// object copied (ADR-022 J row 5), within the range its [`TagCensus::begin`] opened — none for
    /// an empty census. `weak_policy` says where the weak policy comes from (ADR-023 B.2, D.6): the
    /// processes the roots hold report the owners inside transaction attempts while they are
    /// traced (`crate::weak`), and once the roots are traced and the scan has drained, a copy that
    /// met a weak object asks its policy for each weak object's tag; one that met none asks
    /// nothing. The ephemerons the copy meets are decided by the same policy and run the indexed
    /// fixpoint (ADR-023 D.1; [`crate::ephemeron`]), every one strong under
    /// [`WeakPolicySource::Load`] (D.6); the ephemeron roots the holders name while they are traced
    /// join it (D.4), and the answer carries them for their holders, whom the caller settles once
    /// the new space is installed ([`EphemeronRootTable::settle`]). The image's symbol table, when
    /// the image root has one ([`SymbolTable::find`]), is weak on allocations under every source —
    /// a collection's and the load's alike (D.3, D.6) —: its array is copied first with its slots
    /// untraced, and compacted after the fixpoint and before the weak pass ([`settle_symbols`]).
    ///
    /// **Which copy** (ADR-032 A.2, F item 4): the parallel copy on every platform, Windows'
    /// reservation arm included since slice WS-R1P.2, its one-thread setting when `threads` is 1;
    /// and where the oracle is compiled (the tests, the measuring feature `copier-oracle`), the
    /// serial `Copier` for a heap whose `HeapConfig::copy_threads` is 0.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn copy(
        &self,
        from: &Space,
        to: &Space,
        from_chunks: &[Chunk],
        old_ids: &IdTable,
        roots: &mut [&mut dyn Roots],
        lent: &[&WorkerSlot],
        census: &mut TagCensus,
        weak_policy: WeakPolicySource<'_>,
        threads: usize,
        #[cfg(feature = "gc-log")] started: Instant,
    ) -> Collected {
        #[cfg(any(test, feature = "copier-oracle"))]
        if self.config.copy_threads == 0 {
            return self.copy_serial(
                from,
                to,
                from_chunks,
                old_ids,
                roots,
                lent,
                census,
                weak_policy,
            );
        }
        let live = usize::try_from(lock(&self.stats).last_live_words).unwrap_or(usize::MAX);
        self.copy_parallel(
            from,
            to,
            from_chunks,
            old_ids,
            roots,
            lent,
            census,
            weak_policy,
            threads,
            live,
            #[cfg(feature = "gc-log")]
            started,
        )
    }

    /// Places the next collection (ADR-032 C.3, E.6 (4)): `capacity` is the logical threshold, the
    /// words the rule counts — the live words and the budget B above them —, which the TLAB size
    /// and the diagnostics read; the threshold allocation compares with is the copy's top plus that
    /// budget, `capacity` plus the chunks' `tails`, so the tails neither add nor take allocation
    /// and a collection falls at the same word whatever the copy's interleaving. The reservation
    /// bounds it. With it the index allocation may reach after a collection: under a ceiling or a
    /// fixed heap the bound plus the tails (the bound less the live words above the copy's top,
    /// E.8: `--heap-fixed` counted from the copy's top, M3), otherwise the reservation.
    pub(crate) fn place_threshold(&self, capacity: usize, tails: usize) {
        let max = self.config.max_words;
        let threshold = capacity.saturating_add(tails).min(max);
        let bound = if self.config.held() {
            self.config.bound_words().saturating_add(tails).min(max)
        } else {
            max
        };
        self.capacity.store(capacity, Ordering::Release);
        self.threshold.store(threshold, Ordering::Release);
        self.rule.bound.store(bound, Ordering::Release);
    }

    /// The heap rule after a collection (ADR-032 E; `crate::rule`): its readings — the cause, the
    /// live words `live`, the words carved since the last copy (the from-space's top `carved_to`
    /// at the start less the last copy's top), the pause `pause` and the mutators' time since the
    /// last collection's end on the heap's clock — give the budget B, and the answer is the
    /// logical threshold L + B; under a fixed heap B is the fixed heap less L (E.8). With
    /// [`HeapConfig::pages`](crate::HeapConfig::pages) it also leaves the round's work between
    /// rounds for the leader to post ([`SharedHeap::post_pages`]).
    ///
    /// **The nursery knob** (measuring builds `gc-log` and `gc-census`; ADR-033 D.2, A.8; slice
    /// WS-Z1; `crate::nursery`): with `MANYTALK_GC_NURSERY` set, B is B_Y = max(N_Y, U) whatever
    /// the rule or a fixed heap says, `labelled` being U, the words of labelled objects this
    /// collection copied; the ceiling's bound still last.
    #[allow(clippy::too_many_arguments)]
    fn rule_after(
        &self,
        cause: Cause,
        from_i: usize,
        carved_to: usize,
        live: usize,
        top: usize,
        started: Instant,
        pause: Duration,
        #[cfg(any(feature = "gc-log", feature = "gc-census"))] labelled: usize,
    ) -> usize {
        let mut state = lock(&self.rule.state);
        let carved = carved_to.saturating_sub(state.last_top);
        let mutator = match self.config.clock {
            RuleClock::Off => 0.0,
            RuleClock::Wall => started
                .saturating_duration_since(state.last_end)
                .as_secs_f64(),
            // E.7: the steps the executor added at its quanta's ends since the last collection.
            RuleClock::Steps => self.rule.steps.swap(0, Ordering::Relaxed) as f64,
        };
        let reading = Reading {
            kind: match cause {
                Cause::Full => Kind::Full,
                Cause::Requested | Cause::Save | Cause::CountUp(_) => Kind::Requested,
            },
            live,
            carved,
            pause: pause.as_secs_f64(),
            mutator,
        };
        let decision = match self.config.fixed_words {
            Some(fixed) => Decision {
                budget: fixed.saturating_sub(live),
                grew: false,
                shrank: false,
            },
            None => state.rule.after(reading, self.config.bound_words()),
        };
        // ADR-033 D.2 (measuring builds): the nursery knob's spacing replaces the budget.
        #[cfg(any(feature = "gc-log", feature = "gc-census"))]
        let decision = match crate::nursery::budget(labelled) {
            Some(budget) => Decision {
                budget: budget.min(self.config.bound_words().saturating_sub(live)),
                grew: false,
                shrank: false,
            },
            None => decision,
        };
        let capacity = live.saturating_add(decision.budget);
        if self.config.pages {
            self.plan_pages(
                &mut state,
                from_i,
                carved_to,
                live,
                top,
                capacity,
                decision.shrank,
            );
        }
        state.last_top = top;
        state.last_live = live;
        state.last_end = Instant::now();
        capacity
    }

    /// [`rule_after`](Self::rule_after) for a compaction (ADR-034 A.8, C.2; slice WS-RC1) and for
    /// the layout oracle's (E.4; the test builds): the same readings and decision over the
    /// compacted live words `live`, the top after it, and no work between rounds planned (C.5: no
    /// touch ahead of the idle semispace while the heap compacts; the compaction's pages are
    /// WS-RC2's).
    pub(crate) fn rule_after_compaction(
        &self,
        cause: Cause,
        carved_to: usize,
        live: usize,
        started: Instant,
        pause: Duration,
    ) -> usize {
        let mut state = lock(&self.rule.state);
        let carved = carved_to.saturating_sub(state.last_top);
        let mutator = match self.config.clock {
            RuleClock::Off => 0.0,
            RuleClock::Wall => started
                .saturating_duration_since(state.last_end)
                .as_secs_f64(),
            RuleClock::Steps => self.rule.steps.swap(0, Ordering::Relaxed) as f64,
        };
        let reading = Reading {
            kind: match cause {
                Cause::Full => Kind::Full,
                Cause::Requested | Cause::Save | Cause::CountUp(_) => Kind::Requested,
            },
            live,
            carved,
            pause: pause.as_secs_f64(),
            mutator,
        };
        let budget = match self.config.fixed_words {
            Some(fixed) => fixed.saturating_sub(live),
            None => state.rule.after(reading, self.config.bound_words()).budget,
        };
        state.last_top = live;
        state.last_live = live;
        state.last_end = Instant::now();
        live.saturating_add(budget)
    }

    /// The copy's chunk tails a collection may leave, as the work between rounds estimates them: a
    /// copy chunk for each copying thread and one more for the labels (ADR-032 A.4).
    fn copy_tails(&self) -> usize {
        (self.collection_threads(Cause::Full) + 1)
            .saturating_mul(crate::space::copy_chunk_words_for(self.config.max_words))
    }

    /// Plans the collection's work between rounds (ADR-032 E.3, F item 3; `crate::background`),
    /// the semispace `from_i` — reset, the idle one until the next collection — its object:
    ///
    /// - after a shrink (`shrank`) that lowers the threshold's high-water mark by a quarter and
    ///   64 MiB, its pages above the threshold and the copy's tails are given back, and the other
    ///   semispace's after the next flip;
    /// - otherwise, when the next copy is expected to reach 1 MiB or more past what the semispace
    ///   has had touched — the live words grown as the last two collections read them grow, and
    ///   the tails, at most the threshold —, it is touched up to there, its given-back pages there
    ///   taken back first.
    ///
    /// The active semispace's given-back pages below the threshold and its tails — which this copy
    /// may have written, and its mutators will carve — are taken back first.
    ///
    /// What a semispace has had touched, and what of it is given back, are marks per semispace,
    /// kept by what was done, not by what was planned (the review's m2): the highest top a copy or
    /// the mutators reached and how far a touch got, lowered by how far a give-back got; a
    /// take-back clears what it reached. The steps' records are read at the next collection, after
    /// its leader cancelled and joined the task.
    #[allow(clippy::too_many_arguments)]
    fn plan_pages(
        &self,
        state: &mut RuleState,
        from_i: usize,
        carved_to: usize,
        live: usize,
        top: usize,
        capacity: usize,
        shrank: bool,
    ) {
        let (idle, active) = (from_i, 1 - from_i);
        let max = self.config.max_words;
        // The review's m2 of slice WS-R1P.3: the marks follow what the last task did — its steps'
        // records, final since this round's leader cancelled and joined it —, then what this
        // collection's copy and the mutators reached.
        for done in self.copiers.background().take_done() {
            let i = done.index;
            match done.chore {
                Chore::Touch => state.touched[i] = state.touched[i].max(done.reached),
                Chore::GiveBack if done.reached < done.to => {
                    state.touched[i] = state.touched[i].min(done.reached);
                    state.given[i] = Some(match state.given[i] {
                        Some((lo, hi)) => (lo.min(done.reached), hi.max(done.to)),
                        None => (done.reached, done.to),
                    });
                }
                Chore::TakeBack => {
                    state.given[i] = match state.given[i] {
                        Some((lo, hi)) if done.from <= lo && done.reached > lo => {
                            (done.reached < hi).then_some((done.reached, hi))
                        }
                        given => given,
                    };
                }
                _ => {}
            }
        }
        state.touched[active] = state.touched[active].max(top);
        state.touched[idle] = state.touched[idle].max(carved_to);
        let tails = self.copy_tails();
        let index = capacity.saturating_add(top.saturating_sub(live)).min(max);
        let keep = index.saturating_add(tails).min(max);
        let lowered = state.hwm.saturating_sub(index);
        if shrank && lowered >= (state.hwm / GIVE_BACK_SHARE).max(MIN_GIVE_BACK_WORDS) {
            state.due = [true, true];
            state.hwm = index;
        } else {
            state.hwm = state.hwm.max(index);
        }
        let mut task = Task::new();
        // Given-back pages the active semispace uses again — this copy wrote them, or its mutators
        // will carve them below the threshold — are taken back first.
        if let Some((lo, hi)) = state.given[active]
            && lo < keep
        {
            task.push(Step::new(
                Chore::TakeBack,
                &self.spaces[active],
                active,
                lo,
                hi.min(keep),
            ));
        }
        let space = &self.spaces[idle];
        if std::mem::take(&mut state.due[idle]) {
            let touched = state.touched[idle];
            if touched > keep {
                task.push(Step::new(Chore::GiveBack, space, idle, keep, touched));
            }
        } else {
            let grown = live
                .saturating_add(live.saturating_sub(state.last_live))
                .saturating_add(tails);
            let expected = grown.min(keep);
            let from = state.touched[idle];
            if expected >= from.saturating_add(MIN_TOUCH_WORDS) {
                if let Some((lo, hi)) = state.given[idle]
                    && lo < expected
                {
                    task.push(Step::new(
                        Chore::TakeBack,
                        space,
                        idle,
                        lo,
                        hi.min(expected),
                    ));
                }
                task.push(Step::new(Chore::Touch, space, idle, from, expected));
            }
        }
        state.pending = (!task.is_empty()).then_some(task);
    }

    /// Posts the work between rounds the last collection planned (`Heap::lead`, before the round
    /// closes); `true` when there was some.
    pub(crate) fn post_pages(&self) -> bool {
        let Some(task) = lock(&self.rule.state).pending.take() else {
            return false;
        };
        self.copiers.background().post(task);
        true
    }

    /// The copying threads of a collection for `cause` (ADR-032 A.2, D.4, D.6): one for an image's
    /// save, whose layout the loader's relocation reproduces; the count-up's own for its scratch
    /// copies; one for a copy under `HeapConfig::serial_copies` (a compaction takes the count
    /// below, ADR-034 question 7); otherwise the heap's `HeapConfig::copy_threads` k, at least one and at most
    /// [`MAX_COPY_THREADS`], and with a break-even volume V₀
    /// (`HeapConfig::copy_break_even_words`; slice WS-R1P.4) one thread while the last copy's
    /// live words L lie below V₀ and min(k, ⌊L ÷ V₀⌋) above it — L the image's at the first
    /// collection, an exact count (C.3), so the count follows the program and not the layout.
    pub(crate) fn collection_threads(&self, cause: Cause) -> usize {
        match cause {
            Cause::Save => 1,
            Cause::CountUp(threads) => threads.clamp(1, MAX_COPY_THREADS as usize),
            Cause::Full | Cause::Requested => {
                // ADR-034 A.8, question 7 (slice WS-RC1): where every copy runs at one thread (the
                // reference executor with a Level 0 form), a compaction still takes the
                // collection's threads, its layout the same at any count.
                if self.config.serial_copies && !self.compacts(cause) {
                    return 1;
                }
                let k = self.config.copy_threads.clamp(1, MAX_COPY_THREADS) as usize;
                // D108 (measuring build `count-up-knobs`, `count_up::GcProbe`): the count in use,
                // or the probe's step for the full collection that probes it, V₀'s rule after.
                // An open attempt's chunk in the space (the integrator's addition): no probe. Read
                // under the chunk table's own lock, before the probe's, and exact once the world
                // is stopped, as the leader's second call reads it.
                #[cfg(feature = "count-up-knobs")]
                let labelled = cause == Cause::Full && lock(&self.chunks).has_labels();
                // A compaction takes no probe's count (the review's n4): the probe compares copies,
                // and its reading runs on the copy's path alone.
                #[cfg(feature = "count-up-knobs")]
                let k = if self.compacts(cause) {
                    k
                } else {
                    lock(&self.probe)
                        .count_for(
                            cause,
                            k,
                            self.config.copy_break_even_words,
                            self.live.load(Ordering::Acquire),
                            labelled,
                        )
                        .clamp(1, MAX_COPY_THREADS as usize)
                };
                crate::count_up::per_collection_threads(
                    k,
                    self.config.copy_break_even_words,
                    self.live.load(Ordering::Acquire),
                )
            }
        }
    }

    /// The probe after a collection (the owner's decision D108; slice WS-R1P.9; the measuring
    /// build `count-up-knobs`, `count_up::GcProbe`), under the statistics' lock, the world still
    /// stopped and the pause already read: its rule over `seen`, the counts and the last probe
    /// into `stats`; the probe's reading when the collection was one, and whether the probe passed
    /// over it for an open attempt's chunk.
    #[cfg(feature = "count-up-knobs")]
    fn probe_after(
        &self,
        stats: &mut GcStats,
        seen: crate::count_up::ProbeInput,
    ) -> (Option<crate::count_up::ProbeReading>, bool) {
        let knee = self.config.copy_threads.clamp(1, MAX_COPY_THREADS) as usize;
        let mut probe = lock(&self.probe);
        if !probe.is_on() {
            return (None, false);
        }
        let passed = probe.passed();
        let reading = probe.after(knee, self.config.copy_break_even_words, seen);
        let passed = probe.passed() > passed;
        stats.probes_passed = probe.passed();
        if let Some(r) = reading {
            stats.probes += 1;
            stats.probes_kept += u32::from(r.outcome == crate::count_up::ProbeOutcome::Kept);
            stats.last_probe = Some(r);
        }
        stats.probe_in_use = u32::try_from(probe.in_use(knee)).unwrap_or(u32::MAX);
        (reading, passed)
    }

    /// Creates the copy threads the next full collection's probe takes beside `others` stopped
    /// workers, when one is armed and L lets it probe (D108; the measuring build `count-up-knobs`):
    /// after the round that armed it, never inside one (B.4), placed as the pool places every copy
    /// thread. A probe that does not keep its count leaves them parked: no round wakes them.
    #[cfg(feature = "count-up-knobs")]
    pub(crate) fn ensure_probe_threads(&self, others: usize) {
        let knee = self.config.copy_threads.clamp(1, MAX_COPY_THREADS) as usize;
        let wanted = lock(&self.probe).wanted(
            knee,
            self.config.copy_break_even_words,
            self.live.load(Ordering::Acquire),
        );
        if let Some(threads) = wanted {
            self.copiers
                .ensure(threads.saturating_sub(1).saturating_sub(others));
        }
    }

    /// One stop-the-world collection of the active space into the other one, copied by `threads`
    /// threads, the leader included ([`SharedHeap::copy`]; ADR-032 B). The leader has stopped the
    /// world (every other worker is parked or held with its roots lent in `lent`); `roots` are the
    /// leader's own holders. Rebuilds the chunk table and the `IdTable`, flips the active space,
    /// and places the next collection by the heap rule.
    ///
    /// **The heap rule** (ADR-032 E; slice WS-R1P.3; `crate::rule`): the budget B above the copy's
    /// top from the collection's own readings — the live words, the words carved since the last
    /// copy, the pause and the mutators' time, on the heap's clock ([`crate::RuleClock`]: the wall
    /// clock, or steps and κ under the reference executor, E.7) —, the floor of twice the live
    /// words, a target of 2.5 % of the time in pauses, shrinking with hysteresis, requested
    /// collections kept out of the rate, the ceiling's bound last. It replaced (E.6) the space
    /// branch that doubled the threshold once the top passed half of it, `busy`'s doubling by
    /// time and its cap of the initial threshold per worker. **Under a fixed heap**
    /// (`--heap-fixed`, E.8) the rule is inert: B is the fixed heap less the live words.
    ///
    /// **Exact counts** (ADR-032 C.3; slice WS-R1P.1): the rule reads the live words the copy
    /// counted, not the to-space's top, and the next collection is placed as a budget above the
    /// copy's top ([`place_threshold`](Self::place_threshold)), so the chunks' tails, which vary
    /// with the threads' interleaving, move no collection; `GcStats`' `words_copied` and
    /// `last_live_words` (`RuntimeDiagnostics collections`' `lastLiveWords`) report the live words.
    ///
    /// **The work between rounds** (E.3, F item 3; `crate::background`): a heap with
    /// [`HeapConfig::pages`](crate::HeapConfig::pages) leaves its leader a task for copy thread 0
    /// — the idle semispace touched ahead of the next copy, or its pages given back after a shrink
    /// —, posted before the round closes and cancelled before the next one opens (`Heap::lead`).
    ///
    /// **The tag census** (ADR-022 J row 5; slice WS-A12.3): when the heap has hooks
    /// ([`SharedHeap::set_collection_hooks`]) and they ask for a census before the copy
    /// ([`CollectionHooks::census_limit`](crate::CollectionHooks::census_limit)), the copy notes
    /// every survivor's H1 tag in the heap's [`TagCensus`], and once the new space is installed —
    /// the world still stopped, nothing moved since the copy — the hooks are told what it found
    /// ([`CollectionHooks::census_taken`](crate::CollectionHooks::census_taken)): the authority
    /// tables reissue the retired tags it proves absent. Both calls are part of the pause.
    ///
    /// **The weak policy** (ADR-023 B.2, C; slice WS-W2.1): when the copy meets a weak object, the
    /// hooks answer the collection's policy once the roots are traced
    /// ([`CollectionHooks::weak_policy`](crate::CollectionHooks::weak_policy), given the owners
    /// the traced processes reported inside transaction attempts), and each weak object's
    /// referents are cleared, kept or traced strongly as its tag's treatment says; without hooks,
    /// B.2's table without the tables ([`crate::weak::DefaultWeakPolicy`]). Part of the pause too.
    ///
    /// **Ephemerons** (ADR-023 D.1, D.4; slice WS-W2.2): the same policy decides each ephemeron
    /// the copy meets, and the indexed fixpoint ([`crate::ephemeron`]) clears those whose key
    /// nothing but ephemerons' value parts reached ([`GcStats::ephemerons_cleared`]); the
    /// ephemeron roots the holders named while they were traced join the fixpoint, and once the
    /// new space is installed — the world still stopped, before the census's hooks — each holder
    /// is told its pairs' fates ([`crate::EphemeronRootHolder::settle`]).
    pub(crate) fn collect_world(
        &self,
        roots: &mut [&mut dyn Roots],
        lent: &[&WorkerSlot],
        cause: Cause,
        threads: usize,
    ) {
        // ADR-034 E.4 (the test builds): the layout oracle's compaction in place of the copy, when
        // asked for (`crate::slide_oracle`), the heap verifier after it.
        #[cfg(any(test, feature = "heap-verify"))]
        if crate::slide_oracle::compacts(cause) {
            // ADR-033 B.8 (with the test build `barrier-verify`, both verifiers in one build): the
            // interval that ends here compared before anything moves, the next one's snapshot
            // taken over the compacted space.
            #[cfg(feature = "barrier-verify")]
            self.barrier_verify_check(&self.spaces[self.active.load(Ordering::Acquire)]);
            self.collect_world_by_slide_oracle(roots, lent, cause);
            #[cfg(feature = "barrier-verify")]
            self.barrier_verify_snapshot(self.active_space().top(), self.collections());
            self.verify_after_collection("the layout oracle's compaction");
            return;
        }
        // ADR-034 B.1 (slice WS-RC1): under `--gc-compact always` every full and requested
        // collection compacts the active semispace in place (`crate::compact`), the copy only
        // where its side tables are refused (C.4); the heap verifier after it in the test builds.
        if self.compacts(cause) {
            // ADR-029 A.3 (measuring build `level0-bound`; the review's n3): a compaction's time is
            // the collections', as a copy's is.
            #[cfg(feature = "level0-bound")]
            LEVEL0_BOUND_IN_GC.store(true, Ordering::Relaxed);
            // ADR-033 B.8 (with the test build `barrier-verify`): the interval that ends here
            // compared before anything moves, the next one's snapshot taken over the compacted
            // space.
            #[cfg(feature = "barrier-verify")]
            self.barrier_verify_check(&self.spaces[self.active.load(Ordering::Acquire)]);
            if self.collect_world_by_compaction(roots, lent, cause, threads) {
                #[cfg(feature = "barrier-verify")]
                self.barrier_verify_snapshot(self.active_space().top(), self.collections());
                #[cfg(any(test, feature = "heap-verify"))]
                if !crate::compact::checks_quiet() {
                    self.verify_after_collection("a compaction");
                }
                #[cfg(feature = "level0-bound")]
                LEVEL0_BOUND_IN_GC.store(false, Ordering::Relaxed);
                return;
            }
        }
        // A copy in a compaction's place (its side tables refused, C.4) keeps one thread where
        // copies do (ADR-034 question 7).
        let threads = if self.config.serial_copies {
            1
        } else {
            threads
        };
        #[cfg(feature = "level0-bound")]
        LEVEL0_BOUND_IN_GC.store(true, Ordering::Relaxed);
        // ADR-031 I.2 (measuring build `gc-census`): the collector's own work counts nothing.
        #[cfg(feature = "gc-census")]
        crate::gc_census::collection_begins();
        let started = Instant::now();
        // D108 (measuring build): L, the last copy's live words, from which the probe chose.
        #[cfg(feature = "count-up-knobs")]
        let prev_live = self.live.load(Ordering::Acquire);
        let from_i = self.active.load(Ordering::Acquire);
        let (from, to) = (&self.spaces[from_i], &self.spaces[1 - from_i]);
        // ADR-032 E.1 (and ADR-031 I.1's `gc-log`): the words carved when the collection starts.
        let used_words_before = from.top();
        let from_chunks = lock(&self.chunks).take_chunks();
        // ADR-033 D.2 (measuring build `gc-census`; slice WS-Z1): the interval ends, and the old
        // weak objects and the second trace are read from the intact from-space.
        #[cfg(feature = "gc-census")]
        crate::gc_census::zones::collection_starts(
            from,
            &from_chunks,
            match cause {
                Cause::Full => crate::gc_census::GcKind::Threshold,
                Cause::Requested | Cause::Save => crate::gc_census::GcKind::Requested,
                Cause::CountUp(_) => crate::gc_census::GcKind::Scratch,
            },
        );
        // D108 (measuring build; the integrator's addition): an open attempt's chunk in from-space,
        // as the copy routes its objects (ADR-032 A.4).
        #[cfg(feature = "count-up-knobs")]
        let labelled = from_chunks
            .iter()
            .any(|c| c.attempt.is_some() && !c.discarded);
        let old_ids = std::mem::take(&mut *lock(&self.ids));
        // The census the hooks ask for: the heap's bitmap, lent to the copy for the round; an
        // empty one, which covers nothing, otherwise.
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
        // ADR-023 B.2: the hooks also answer the weak policy, inside the copy once the roots are
        // traced.
        let policy = WeakPolicySource::Collection(hooks.map(|hooks| &**hooks));
        // ADR-033 B.8 (test build `barrier-verify`): the interval that ends here, compared with its
        // snapshot before anything is copied.
        #[cfg(feature = "barrier-verify")]
        self.barrier_verify_check(from);
        let collected = self.copy(
            from,
            to,
            &from_chunks,
            &old_ids,
            roots,
            lent,
            census,
            policy,
            threads,
            #[cfg(feature = "gc-log")]
            started,
        );
        // ADR-033 D.2 (measuring build `gc-census`): the second trace's objects left uncopied,
        // read before from-space is reset.
        #[cfg(feature = "gc-census")]
        crate::gc_census::zones::copied(from);
        // ADR-033 A.8, D.2 (measuring builds; slice WS-Z1): U, the words of labelled objects the
        // copy placed, its label chunks holding them back to back, and those chunks' ranges.
        #[cfg(any(feature = "gc-log", feature = "gc-census"))]
        let labelled_ranges: Vec<(usize, usize)> = collected
            .chunks
            .iter()
            .filter(|c| c.attempt.is_some() && !c.discarded)
            .map(|c| (c.start, c.top))
            .collect();
        #[cfg(any(feature = "gc-log", feature = "gc-census"))]
        let labelled_words: usize = labelled_ranges.iter().map(|&(s, t)| t - s).sum();
        // The chunk lists per label are rebuilt from the new table (ADR-020 A.5).
        lock(&self.chunks).replace(collected.chunks);
        *lock(&self.ids) = collected.ids;
        *lock(&self.spare_ids) = old_ids;
        self.active.store(1 - from_i, Ordering::Release);
        from.reset();
        // ADR-023 D.4: the holders of ephemeron roots learn their pairs' fates, the world still
        // stopped and the new space installed, before the census's hooks.
        collected.ephemeron_roots.settle();
        let censused = census.is_taken();
        if censused && let Some(hooks) = hooks {
            hooks.census_taken(census);
        }
        census.end();
        drop(census_bits);
        // ADR-032 C.3: the live words, exactly, and the chunks' tails above them.
        let live = usize::try_from(collected.live_words).unwrap_or(usize::MAX);
        let top = to.top();
        let pause = started.elapsed();
        #[cfg(feature = "gc-log")]
        let workers = self.worker_count() as usize;
        // ADR-032 E: the rule's logical threshold, L + B, and the work between rounds.
        let target = self.rule_after(
            cause,
            from_i,
            used_words_before,
            live,
            top,
            started,
            pause,
            #[cfg(any(feature = "gc-log", feature = "gc-census"))]
            labelled_words,
        );
        self.place_threshold(target, top.saturating_sub(live));
        self.live.store(live, Ordering::Release);
        let mut stats = lock(&self.stats);
        stats.collections += 1;
        stats.objects_copied += collected.objects;
        stats.words_copied += collected.live_words;
        stats.weak_refs_cleared += collected.weak_cleared;
        stats.weak_held_strongly += collected.weak_strong;
        stats.weak_values_kept += collected.weak_values;
        stats.ephemerons_cleared += collected.ephemerons_cleared;
        stats.ephemerons_deferred += collected.ephemerons_deferred;
        stats.discarded_refs_cleared += collected.discarded_cleared;
        stats.symbols_dropped += collected.symbols_dropped;
        stats.last_pause = pause;
        stats.total_pause += pause;
        stats.max_pause = stats.max_pause.max(pause);
        stats.last_live_words = collected.live_words;
        stats.last_roots = collected.roots;
        stats.last_copy_threads = u32::try_from(collected.threads).unwrap_or(u32::MAX);
        stats.last_planned_threads = u32::try_from(threads).unwrap_or(u32::MAX);
        stats.censuses += u64::from(censused);
        // ADR-032 D.5 (slice WS-R1P.4): the observer, observation only.
        let observed = crate::count_up::observe(
            &mut stats,
            self.copiers.count_up(),
            cause,
            live,
            pause,
            collected.threads,
        );
        // D108 (measuring build `count-up-knobs`): the probe, after the observer, on its readings.
        #[cfg(feature = "count-up-knobs")]
        let collection = stats.collections - 1;
        #[cfg(feature = "count-up-knobs")]
        let (probed, passed) = self.probe_after(
            &mut stats,
            crate::count_up::ProbeInput {
                cause,
                prev_live,
                offered: threads,
                joined: collected.threads,
                live,
                pause,
                observed: observed.is_some(),
                cap: self.copiers.count_up().map_or(1, |c| c.cap),
                collection,
                labelled,
            },
        );
        #[cfg(all(feature = "count-up-knobs", not(feature = "gc-log")))]
        let _ = (probed, passed);
        #[cfg(not(feature = "gc-log"))]
        let _ = observed;
        drop(stats);
        // The installation's step, from the copy's last lap to the pause's end (`gc-log`).
        #[cfg(feature = "gc-log")]
        let par = collected.par.map(|mut p| {
            if let Some(last) = p.last.take() {
                p.install_ns = started.checked_add(pause).map_or(0, |end| {
                    end.saturating_duration_since(last).as_nanos() as u64
                });
            }
            p
        });
        #[cfg(feature = "gc-log")]
        if !matches!(cause, Cause::CountUp(_)) {
            crate::gc_log::record(crate::gc_log::GcRecord {
                // Slice WS-P8.0d: a requested collection under a `gc_log::Label` takes its
                // cause; an image's save is a requested one.
                cause: crate::gc_log::cause(match cause {
                    Cause::Full => "full",
                    Cause::Requested | Cause::Save | Cause::CountUp(_) => "requested",
                }),
                pause,
                used_words_before,
                copied_words: collected.live_words,
                to_top_words: top,
                threshold_after_words: target,
                workers: workers as u32,
                weak_cleared: collected.weak_cleared,
                ephemerons_cleared: collected.ephemerons_cleared,
                symbols_dropped: collected.symbols_dropped,
                par,
                planned_threads: u32::try_from(threads).unwrap_or(u32::MAX),
                nursery_words: crate::nursery::budget(labelled_words),
                labelled_words: labelled_words as u64,
                slowdown_permille: observed.map(|o| o.slowdown_permille),
                mismatch: observed.is_some_and(|o| o.mismatch),
                #[cfg(feature = "count-up-knobs")]
                probe: probed,
                #[cfg(feature = "count-up-knobs")]
                probe_passed: passed,
            });
        }
        self.collections.fetch_add(1, Ordering::Release);
        // ADR-033 B.8 (test build `barrier-verify`): the next interval's snapshot, the world still
        // stopped and every store of this collection made.
        #[cfg(feature = "barrier-verify")]
        self.barrier_verify_snapshot(top, self.collections());
        // ADR-034 E.4, ADR-033 D.4 (the test builds): the heap verifier after every collection.
        #[cfg(any(test, feature = "heap-verify"))]
        self.verify_after_collection("a copy");
        // ADR-031 I.2 (measuring build `gc-census`): the census's records follow the copy.
        #[cfg(feature = "gc-census")]
        crate::gc_census::collection_ends(&collected.census_moves, to.base, &labelled_ranges);
        #[cfg(feature = "level0-bound")]
        LEVEL0_BOUND_IN_GC.store(false, Ordering::Relaxed);
    }
}
