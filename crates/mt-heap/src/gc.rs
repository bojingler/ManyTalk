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
//! ephemerons' fixpoint, before the weak pass — a Symbol nothing else reached is dropped, its slot
//! a tombstone since the table is hashed (ADR-038 B; slice WS-S1: until then the sorted array was
//! compacted), `SIZE` and `TOMBSTONES` counted in the same round; no entry moves and no hash is
//! computed. Since slice WS-S3 the collection's threads share a large table's slots
//! ([`SymbolPass`]). The array keeps its pointer format: the weakness is the collector's treatment of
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
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use mt_core::layout::{special_objects, symbol_table};
use mt_core::{Branch, Format, Header0, Header1, Oop};

use crate::background::{Chore, GIVE_BACK_SHARE, MIN_GIVE_BACK_WORDS, MIN_TOUCH_WORDS, Step, Task};
use crate::census::{CollectionHooks, TagCensus};
use crate::compact::{Compaction, SideTables, side_table_bytes};
use crate::ephemeron::EphemeronRootTable;
use crate::gc_par::MAX_COPY_THREADS;
use crate::handshake::WorkerSlot;
use crate::holders::{Held, Reached};
use crate::ids::IdTable;
use crate::reshape::Reshaping;
use crate::rule::{Decision, Kind, Method, Reading, Rule, RuleClock};
use crate::space::{Chunk, Space, View};
use crate::{HeapConfig, SettingRefused, SharedHeap, lock};

/// Which visit of a collection's stop a holder's [`Roots::trace`] is (ADR-034 A.5; ADR-011 A.2 as
/// amended by slice WS-RC0): what the visitor does with the oops it is handed, and so whether the
/// holder rebuilds what it keys by oops.
///
/// A copy (ADR-032) visits every root once, [`Visit::Copy`]. A sliding compaction (ADR-034)
/// visits every root twice in its stop — [`Visit::Mark`], then [`Visit::Rewrite`] — and its test
/// builds a third time, [`Visit::Read`]. A holder hands the same locations in the same order in
/// every visit of one stop; only where [`Visit::rewrites`] does it rebuild a structure keyed by
/// oops, as `mt_interp`'s `World` rebuilt its table of resized objects until slice WS-PF6 (D205:
/// a resized object carries its logical length since).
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

    /// Hands `see` what the holder holds in the established execution (§4.12.4), and what its open attempts have
    /// displaced. Asked in a stop, and nothing is replaced. Who says no more than what the collector visits
    /// counts as holding all of it; a holder of several others asks each of them.
    fn held(&mut self, see: &mut dyn FnMut(Held)) {
        self.trace(Visit::Read, &mut |oop| see(Held::Any(*oop)));
    }

    /// A transfer has left objects out, and nothing may yield them again. An open attempt of this holder whose own
    /// state reaches one, by the answer of `reaches`, is run again; and published contents that it has displaced
    /// and that lead to one become `nil`. Only a weak slot and a variable of an activation that has ended can
    /// have such contents.
    fn recall(&mut self, _nil: Oop, _reaches: &mut dyn FnMut(Reached) -> bool) {}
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

    fn held(&mut self, see: &mut dyn FnMut(Held)) {
        (**self).held(see);
    }

    fn recall(&mut self, nil: Oop, reaches: &mut dyn FnMut(Reached) -> bool) {
        (**self).recall(nil, reaches);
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
    /// `RuntimeDiagnostics collectGarbageCompacting` (ADR-034 B.4; slice WS-RC2;
    /// [`crate::Heap::collect_compacting`]): requested, and compacting whatever the setting but
    /// `never`, where it copies; the idle semispace's pages given back before the side tables are
    /// touched, the active one's above the threshold and the side tables' after it.
    Compacting,
    /// `RuntimeDiagnostics collectCodeGarbage` (ADR-033 G.7, H.9; the administrator's decision
    /// D136; slice WS-FC3; [`crate::Heap::collect_code_garbage`]): requested, and a re-form of the
    /// frozen region where the load formed one — its dead objects reclaimed, surviving new code
    /// folded in — before the stop's copy; without a region, or where B.2's test declines the
    /// re-form under a ceiling, a requested collection.
    CodeGarbage,
    /// A change of a class's instance variables (§28.3; slice WS-LY1;
    /// [`crate::WorldStop::collect_with`]): requested, and always the copy, which gives the
    /// instances their new shape, whatever the setting and the ceiling say — the room was tested
    /// before ([`crate::WorldStop::room_for`]) —, without a re-form.
    Reshape,
}

impl Cause {
    /// Whether the rule reads it as requested (ADR-032 E.4): every cause but a full space.
    pub(crate) fn kind(self) -> Kind {
        match self {
            Cause::Full => Kind::Full,
            Cause::Requested
            | Cause::Save
            | Cause::CountUp(_)
            | Cause::Compacting
            | Cause::CodeGarbage
            | Cause::Reshape => Kind::Requested,
        }
    }

    /// The cause `gc-log` records (ADR-031 I.1): `full`, `requested` (a label's in its place,
    /// `gc_log::cause`), or since slice WS-RC2 `compacting`, `RuntimeDiagnostics
    /// collectGarbageCompacting`'s, never labelled, so that a compaction it asked for is told from
    /// one `auto`'s test chose (ADR-034 B.4, E.5 (ii)).
    #[cfg(feature = "gc-log")]
    pub(crate) fn logged(self) -> &'static str {
        match self {
            Cause::Full => "full",
            Cause::Compacting => "compacting",
            Cause::CodeGarbage => "code-garbage",
            Cause::Reshape => "reshape",
            Cause::Requested | Cause::Save | Cause::CountUp(_) => crate::gc_log::cause("requested"),
        }
    }

    /// The census's kind of collection (measuring build `gc-census`; ADR-033 D.2).
    #[cfg(feature = "gc-census")]
    pub(crate) fn census_kind(self) -> crate::gc_census::GcKind {
        match self {
            Cause::Full => crate::gc_census::GcKind::Threshold,
            Cause::Requested
            | Cause::Save
            | Cause::Compacting
            | Cause::CodeGarbage
            | Cause::Reshape => crate::gc_census::GcKind::Requested,
            Cause::CountUp(_) => crate::gc_census::GcKind::Scratch,
        }
    }
}

/// What asked for a global collection, as the System view counts it (ADR-032 E, E.10; ADR-037;
/// slice WS-E11, the counters' plan's group C): a counter of the statistics, never an input of the
/// collector — the `Cause` decides how the collection runs and what the heap rule reads, the
/// trigger only where it is counted ([`CollectionCounts::by_trigger`]). Counted once per
/// collection, at its end inside the round ([`crate::Heap`]'s leader), so that the triggers sum to
/// [`GcStats::collections`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trigger {
    /// The heap rule's threshold: an allocation found the active space past it (`Cause::Full`).
    Threshold = 0,
    /// A request: `RuntimeDiagnostics collectGarbage`, `collectGarbageCompacting`,
    /// `collectCodeGarbage`, the test runner's collection between two tests, GC stress, the actor
    /// table's — every requested cause no other trigger names.
    Requested = 1,
    /// The idle trigger's collection of a quiet image (ADR-032 E.10;
    /// [`crate::Heap::collect_idle`]).
    Idle = 2,
    /// An image's save (`Cause::Save`).
    Save = 3,
    /// The idle trigger's memory backstop: a requested compaction after minutes of quiet that gives
    /// the idle semispace back (E.10; [`crate::Heap::collect_idle`] with `compacting`).
    Backstop = 4,
    /// The process-local young space's refill refused (ADR-037 A.3, B.1's build notes 1; slice
    /// WS-Y3): space 3 carved out to the allocation bound — the ceiling's copying bound, the
    /// reservation without one — and no pooled chunk or orphan with room, so the allocation asks
    /// a global stop, which empties the space, before it tries the local route again
    /// ([`crate::Heap::collect_for_local_space`]). Only under `--low-latency`.
    LocalSpaceFull = 5,
    /// A change of a class's instance variables (`Cause::Reshape`; §28.3; slice WS-LY1).
    Reshape = 6,
}

/// How many [`Trigger`]s there are: [`CollectionCounts::by_trigger`]'s length.
pub const TRIGGERS: usize = 7;

/// The pause buckets' upper bounds, exclusive (slice WS-E11; the counters' plan's group C): below 1
/// ms, 1 to 10, 10 to 50, 50 to 100, and 100 ms or more — 50 ms and more the holds' measure of a
/// hiccup. [`CollectionCounts::pause_buckets`] has one more bucket than bounds.
pub const PAUSE_BOUNDS: [Duration; 4] = [
    Duration::from_millis(1),
    Duration::from_millis(10),
    Duration::from_millis(50),
    Duration::from_millis(100),
];

/// How many pause buckets there are: [`CollectionCounts::pause_buckets`]' length.
pub const PAUSE_BUCKETS: usize = PAUSE_BOUNDS.len() + 1;

impl Trigger {
    /// The trigger a collection of `cause` counts under when its leader names none of its own: a
    /// full space's the threshold, a save's the save, every other cause a request (the count-up's
    /// copies of its scratch heap too, a heap no reading of the program's counts).
    pub(crate) fn of(cause: Cause) -> Trigger {
        match cause {
            Cause::Full => Trigger::Threshold,
            Cause::Save => Trigger::Save,
            Cause::Requested | Cause::CountUp(_) | Cause::Compacting | Cause::CodeGarbage => {
                Trigger::Requested
            }
            Cause::Reshape => Trigger::Reshape,
        }
    }

    /// The bucket of [`CollectionCounts::pause_buckets`] a pause of `pause` counts in.
    pub fn bucket(pause: Duration) -> usize {
        PAUSE_BOUNDS
            .iter()
            .position(|&bound| pause < bound)
            .unwrap_or(PAUSE_BOUNDS.len())
    }
}

/// The collections by what asked for them and by their pause (slice WS-E11; ADR-032 E as amended),
/// as [`SharedHeap::collection_counts`] reads them: each set sums to [`GcStats::collections`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CollectionCounts {
    /// The collections by [`Trigger`], indexed by its value: `RuntimeDiagnostics collections`'
    /// `byThreshold` to `byLayoutChange`.
    pub by_trigger: [u64; TRIGGERS],
    /// The collections by their pause, `GcStats::last_pause` as each left it, in the buckets of
    /// [`PAUSE_BOUNDS`]: below 1 ms, 1 to 10, 10 to 50, 50 to 100, 100 ms or more.
    pub pause_buckets: [u64; PAUSE_BUCKETS],
}

/// The counts behind [`CollectionCounts`], kept in the heap rule's box ([`RuleCell`]) — not in
/// [`GcStats`], whose size would move the fields of `SharedHeap` the allocation path and the
/// interpreter's step load (slice WS-E11: the hot paths' listings identical). Written by a
/// collection's leader at its end, inside its round, read relaxed.
#[derive(Debug, Default)]
pub(crate) struct TriggerCounts {
    by_trigger: [AtomicU64; TRIGGERS],
    pause_buckets: [AtomicU64; PAUSE_BUCKETS],
}

impl TriggerCounts {
    /// Counts one collection that ended under `trigger` with a pause of `pause`.
    pub(crate) fn note(&self, trigger: Trigger, pause: Duration) {
        self.by_trigger[trigger as usize].fetch_add(1, Ordering::Relaxed);
        self.pause_buckets[Trigger::bucket(pause)].fetch_add(1, Ordering::Relaxed);
    }

    /// The counts now.
    pub(crate) fn snapshot(&self) -> CollectionCounts {
        CollectionCounts {
            by_trigger: self
                .by_trigger
                .each_ref()
                .map(|n| n.load(Ordering::Relaxed)),
            pause_buckets: self
                .pause_buckets
                .each_ref()
                .map(|n| n.load(Ordering::Relaxed)),
        }
    }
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
    /// The last compaction's pause (ADR-034 B.4; slice WS-RC2: `RuntimeDiagnostics compactions`'
    /// `lastMillis`); zero before the first.
    pub last_compaction_pause: Duration,
    /// The longest compaction's pause (B.4's `maxMillis`), counted in
    /// [`max_pause`](Self::max_pause) too.
    pub max_compaction_pause: Duration,
    /// The last compaction's live words (B.4's `lastLiveWords`).
    pub last_compaction_live_words: u64,
    /// The words the last compaction moved (B.4's `lastMovedWords`).
    pub last_words_moved: u64,
    /// The threads that did any of the last compaction's work, the leader included (B.4's
    /// `lastThreads`).
    pub last_compaction_threads: u32,
    /// The switches of `auto` so far (ADR-034 B.2, B.4's `switches`; since the administrator's
    /// decision D116 a change of its pages, not of its bound): the collections whose pause placed
    /// E's threshold, or the live words and the request that led the round, past the copying
    /// bound, so that the idle semispace was given back and the side tables kept (C.5); a load
    /// whose threshold lies past it counts one, and since slice WS-E10.2 so does a setting change
    /// that switched the heap (`SharedHeap::redecide_switch`). A switch that a change to `always`
    /// ended is not counted among the returns.
    pub compaction_switches: u64,
    /// `auto`'s returns so far (B.2): the copies that placed E's threshold within the copying
    /// bound again, ADR-032's pages from them on.
    pub compaction_returns: u64,
    /// The words of the side tables' pages touched and held now (ADR-034 A.3, C.5; B.4's
    /// `sideTableWords`): their share of the highest carved range a compaction covered since they
    /// were made, 0 before the first compaction and after they were given back.
    pub side_table_words: u64,
    /// The give-backs the collections made for the heap's commit charge so far (ADR-034 C.6; the
    /// administrator's decision D124, slice WS-RC4): on Windows' reservation arm, one for each
    /// decommit call a pause made because its charge passed the ceiling — at a copy's commit
    /// ahead or at its rule step —; 0 for a heap within its ceiling, and always 0 elsewhere.
    pub charge_give_backs: u64,
    /// The words those give-backs gave back (C.6).
    pub charge_given_back_words: u64,
    /// The heap's commit charge in words after the last collection's rule step (C.6): both
    /// semispaces' committed words and the side tables' kept, on Windows' reservation arm under a
    /// ceiling; 0 elsewhere.
    pub last_charge_words: u64,
    /// The highest charge a collection's pause reached so far (C.6): the larger of what its
    /// copy's commit ahead found and what it held at its rule step, before its give-backs.
    pub peak_charge_words: u64,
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

impl GcStats {
    /// Counts what a pause's rule step reports of the commit charge (ADR-034 C.6; slice WS-RC4).
    pub(crate) fn note_charge(&mut self, placed: &Placed) {
        self.charge_give_backs += placed.charge_cuts.0;
        self.charge_given_back_words += placed.charge_cuts.1 as u64;
        if let Some((peak, after)) = placed.charge {
            self.last_charge_words = after as u64;
            self.peak_charge_words = self.peak_charge_words.max(peak as u64);
        }
    }
}

/// The image's symbol table as a copy finds it before anything moves (ADR-023 D.3): special
/// object 5 of the image root, `{ SYMBOLS. SIZE. TOMBSTONES }` (`mt_core::layout::symbol_table`;
/// ADR-038 B, slice WS-S1), whose `SYMBOLS` array the collection treats as weak on allocations.
/// Found by the layout `mt-boot` gives an image — a special-objects array of exactly
/// `special_objects::COUNT` slots whose slot 5 is a pointer object of `symbol_table::SLOT_COUNT`
/// slots holding a pointer array and two counts within it —, so a heap without an image (a
/// test's, the builder's before it installs the root) has none and its collections treat nothing
/// so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SymbolTable {
    /// The table object `{ SYMBOLS. SIZE. TOMBSTONES }`, in from-space.
    pub(crate) table: Oop,
    /// Its `SYMBOLS` array, in from-space.
    pub(crate) array: Oop,
    /// The array's first slot, its word index in from-space.
    pub(crate) body: usize,
    /// The array's slots, 2^k of them: each `nil`, the tombstone or a Symbol.
    pub(crate) slots: usize,
    /// Its `TOMBSTONES`.
    pub(crate) tombstones: usize,
    /// The heap's `nil` before anything moved, the word of an empty slot.
    pub(crate) nil: Oop,
}

impl SymbolTable {
    /// The symbol table under `root`, the image root, in `space` (from-space before the copy:
    /// no header is a forwarding one yet but a discarded chunk's, which fails the check), or
    /// `None` when `root` is no special-objects array as `mt-boot` lays it out. `nil` is the
    /// heap's, before anything moves.
    pub(crate) fn find(space: View<'_>, root: Oop, nil: Oop) -> Option<SymbolTable> {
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
        let (a, array_shape) = pointers(space, array)?;
        let count = |k: usize| {
            slot(t, table_shape, k)
                .small_integer_value()
                .and_then(|n| usize::try_from(n).ok())
                .filter(|&n| n <= array_shape.len)
        };
        count(symbol_table::SIZE)?;
        Some(SymbolTable {
            table,
            array,
            body: a + array_shape.body_offset,
            slots: array_shape.len,
            tombstones: count(symbol_table::TOMBSTONES)?,
            nil,
        })
    }

    /// The words of the array, its headers among them, in `space`, where it was found.
    pub(crate) fn words(&self, space: View<'_>) -> usize {
        self.body + self.slots - space.index(self.array)
    }

    /// The Symbol the word `w` of a slot is, or `None` for an empty slot and a tombstone.
    #[inline]
    pub(crate) fn symbol(&self, w: u64) -> Option<Oop> {
        let o = Oop::from_raw(w);
        (o != self.nil && o.is_reference()).then_some(o)
    }

    /// **A re-form's table** (ADR-038 H (b)): makes the array in from-space `slots` slots long, at
    /// most its own, so that the copy lays the smaller one out for [`settle_symbols`] to fill. The
    /// entries stay where they are ([`SymbolTable::body`], [`SymbolTable::slots`]); from-space is
    /// read by its references from here on, never object by object.
    pub(crate) fn shorten(&self, from: View<'_>, slots: usize) {
        debug_assert!(slots <= self.slots);
        let at = from.index(self.array);
        let h0 = Header0::from_raw(from.load(at));
        if h0.overflow_length() {
            from.store(self.body - 1, slots as u64);
        } else {
            let size = u32::try_from(slots).expect("no longer than the array was");
            from.store(at, h0.with_size(size).raw());
        }
    }
}

/// What [`settle_symbols`] did, for the statistics and the measuring build `gc-log`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SymbolsSettled {
    /// The Symbols dropped: nothing but the table reached them.
    pub(crate) dropped: u64,
    /// The slots read (ADR-038 H (d)).
    pub(crate) slots: u64,
}

/// Slots of the symbol table's array settled, and what became of them ([`settle_slots`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SettledSlots {
    /// How many: empty ones and tombstones too.
    pub(crate) slots: usize,
    /// The Symbols kept.
    pub(crate) kept: usize,
    /// The Symbols dropped, each slot a tombstone since.
    pub(crate) dropped: usize,
}

/// The slots a thread settles at a stretch in the shared pass ([`SymbolPass`]), 64 KiB of words:
/// between two pieces it looks whether another thread is idle and gives it half of what is left.
/// The pass is shared only where every thread of the collection has at least a piece to settle —
/// 65 536 slots, today's image, at 8 threads —, a count, so that a seed repeats: a phase costs some
/// 4 µs a thread to open and to leave, about what a thread's pass over 5 000 slots takes (ADR-038's
/// notes of slice WS-S3).
pub(crate) const SYMBOL_PIECE: usize = 8192;

/// **The symbol table's pass, shared by a collection's threads** (ADR-038 H (d); slice WS-S3): the
/// copy's ([`settle_slots`]) and the compaction's, in the job's own phases (ADR-032 A.3) — no
/// thread and no wait of its own. The leader cuts the array's slots into a range for each thread
/// ([`SymbolPass::ranges`]) and opens one more phase with them as its work; the threads take them
/// through the donation deques as they take any other, settle a piece of [`SYMBOL_PIECE`] slots at a
/// time ([`SymbolPass::piece`]), a range split for an idle thread between two, and add what they
/// settled here; the leader sums it and stores `SIZE` and `TOMBSTONES`. A slot's decision depends
/// on no other slot's, so the table is the serial pass's at every thread count and in every order.
///
/// **It stays on the leader** in a collection at one thread, for a table of fewer slots than a piece
/// a thread, and in a re-form's copy, whose rebuild places each Symbol by those placed before it. In
/// the copy the helpers leave the job meanwhile (`gc_par`'s `Leader::settle_alone`; slice WS-S3c).
///
/// **Why every thread sees every survivor.** A slot's Symbol lives when its header holds a
/// forwarding address (the copy) or its bit is set in the bitmap (the compaction). Each was stored
/// by the thread that reached the Symbol: by the leader between two phases, or by a thread the
/// phase word counted busy in an earlier phase. That thread then lowered the busy count, a
/// read-modify-write that releases; the leader read the count at zero, which acquires, and
/// published the pass's phase by a store of the same word that releases; a helper registers in the
/// phase by a compare-and-swap of that word that acquires. So every such store happens before every
/// read of the pass, though the reads themselves are relaxed. The copy's pass reads two things more:
/// the slots in from-space, which the mutators stored before the stop and the leader holds since,
/// and [`SymbolPass::first`], which the leader stores before it publishes the phase; the same store
/// and compare-and-swap hand them on.
/// `mt-conformance`'s `copy_model.rs` checks it over every interleaving (its property V).
///
/// **Why it cannot begin before the last copy.** Until the strong edges are closed and the
/// ephemerons' fixpoint is done, a Symbol nothing has reached yet looks like a dead one, and one
/// another thread is copying holds no address. The leader opens the pass's phase after the
/// fixpoint's last phase has ended — no thread busy, every helper that joined it left —, and the
/// pass itself reaches nothing: it stores in the array's own slots alone, which nothing traces.
///
/// **What the array holds until then** (the copy; slice WS-S3b). The leader reserves the array's
/// place as the copy's first object and stores its headers, its length and its forwarding, no slot:
/// the pass reads each slot where it lay, in from-space — where a copy overwrites headers alone,
/// never a slot — and stores the settled word in to-space, so that the table is read once, by all
/// the threads. In between the slots in to-space hold what the semispace held there before, an
/// older collection's words or zero (in the test builds `UNSETTLED`), and nothing reads them:
///
/// - the scans: the array's range is no thread's work, so none is donated either; whoever meets a
///   reference to the array takes its new address from the forwarding header; and the one range
///   that walks a chunk object by object holds the objects after it;
/// - the settling steps before the pass — the weak policy, the ephemerons' fixpoint — read weak
///   objects and ephemerons, and a key's state from its header;
/// - the verifiers, the censuses and the mutators come after the pass: the to-space becomes the
///   heap's once the copy has returned, and a copy that panics before ends the process or, where
///   its leader is alone in the stop and has no helper, unwinds with the to-space still nobody's.
///
/// A slot settled twice takes the same word twice, though its count goes wrong; one never settled
/// keeps the old word.
///
/// **Why it cannot end after the release.** The leader leaves the phase once no thread is busy and
/// every helper that joined has left; a thread settles its pieces and adds their counts while it is
/// busy, so the sums are whole then, and the slots it stored are the leader's to read, and the
/// mutators' once the leader ends the stop. The array, the headers and the bitmap are given up later
/// still: the job is retracted from the heap's slot, which waits until no helper is inside it.
pub(crate) struct SymbolPass {
    /// The least slots a thread the pass is shared for, and a piece's: both [`SYMBOL_PIECE`], or
    /// the tests' ([`share_symbols_here`]).
    least: usize,
    piece: usize,
    /// The index of the array's first slot where the pass stores ([`SymbolPass::first`]).
    first: AtomicUsize,
    slots: AtomicUsize,
    kept: AtomicUsize,
    dropped: AtomicUsize,
    /// The pieces the helpers settled (the tests, [`last_symbol_pass`]).
    #[cfg(test)]
    helped: AtomicUsize,
    /// Whether the helpers are held at their exit while the leader settles, those held, and
    /// whether they may go (the tests, [`hold_helpers_here`]).
    #[cfg(test)]
    holds: bool,
    #[cfg(test)]
    held: AtomicUsize,
    #[cfg(test)]
    over: std::sync::atomic::AtomicBool,
}

impl SymbolPass {
    /// The pass of a collection this thread leads.
    pub(crate) fn new() -> SymbolPass {
        #[cfg(not(test))]
        let (least, piece) = (SYMBOL_PIECE, SYMBOL_PIECE);
        #[cfg(test)]
        let (least, piece) = SHARING.with(std::cell::Cell::get);
        SymbolPass {
            least,
            piece,
            first: AtomicUsize::new(0),
            slots: AtomicUsize::new(0),
            kept: AtomicUsize::new(0),
            dropped: AtomicUsize::new(0),
            #[cfg(test)]
            helped: AtomicUsize::new(0),
            #[cfg(test)]
            holds: HELD.with(std::cell::Cell::get).is_some(),
            #[cfg(test)]
            held: AtomicUsize::new(0),
            #[cfg(test)]
            over: std::sync::atomic::AtomicBool::new(false),
        }
    }

    /// A helper at its exit from the job, its lane still its own: held until the leader has
    /// settled the table, where the test asks it ([`hold_helpers_here`]). A leader that waited for
    /// the helpers' end first would wait for ever: the minute ends the test.
    #[cfg(test)]
    pub(crate) fn hold(&self) {
        if self.holds {
            self.held.fetch_add(1, Ordering::Relaxed);
            hold_until("a held helper", || self.over.load(Ordering::Relaxed));
        }
    }

    /// The leader before its pass, where the test holds helpers: until the `helpers` that took a
    /// seat are held.
    #[cfg(test)]
    pub(crate) fn await_held(&self, helpers: usize) {
        if self.holds {
            hold_until("the leader", || {
                self.held.load(Ordering::Relaxed) >= helpers
            });
            HELD.with(|h| h.set(h.get().max(Some(helpers))));
        }
    }

    /// The leader after its pass: the held helpers go. Relaxed, so that the test hands on nothing
    /// the code does not.
    #[cfg(test)]
    pub(crate) fn let_go(&self) {
        self.over.store(true, Ordering::Relaxed);
    }

    /// The ranges `threads` threads start on the slots `slots` with, ascending, each slot in
    /// exactly one: one a thread, fewer where a table has fewer slots. `None` when the pass stays
    /// on the leader.
    pub(crate) fn ranges(
        &self,
        slots: std::ops::Range<usize>,
        threads: usize,
    ) -> Option<impl DoubleEndedIterator<Item = (usize, usize)>> {
        (threads > 1 && slots.len() >= threads * self.least).then(|| {
            let (start, end) = (slots.start, slots.end);
            self.first.store(start, Ordering::Relaxed);
            let each = slots.len().div_ceil(threads).max(1);
            (0..slots.len().div_ceil(each)).map(move |k| {
                let b = start + k * each;
                (b, (b + each).min(end))
            })
        })
    }

    /// The first slot of the array whose ranges [`SymbolPass::ranges`] answered, for a thread of
    /// the pass: stored by the leader before it published the phase.
    #[inline]
    pub(crate) fn first(&self) -> usize {
        self.first.load(Ordering::Relaxed)
    }

    /// The end of the piece a thread settles next of the range `b..e`: the rest stays its work.
    #[inline]
    pub(crate) fn piece(&self, b: usize, e: usize) -> usize {
        (b + self.piece).min(e)
    }

    /// Adds a piece the thread at seat `me` settled, while it is counted busy.
    pub(crate) fn add(&self, me: usize, settled: SettledSlots) {
        self.slots.fetch_add(settled.slots, Ordering::Relaxed);
        self.kept.fetch_add(settled.kept, Ordering::Relaxed);
        self.dropped.fetch_add(settled.dropped, Ordering::Relaxed);
        #[cfg(test)]
        self.helped
            .fetch_add(usize::from(me != 0), Ordering::Relaxed);
        #[cfg(not(test))]
        let _ = me;
    }

    /// The pieces' sums, on the leader after their phase.
    ///
    /// # Panics
    ///
    /// Panics, in every build, when the slots settled are not as many as the array's, `slots`. A
    /// slot left out keeps its old word — in the compaction the reference before the slide, in the
    /// copy whatever the semispace held there — and makes the sum too small; one settled twice makes
    /// it too large, and `SIZE` or `TOMBSTONES` with it. It is a count, no more: a slot left out and
    /// another settled twice pass it. What rules both out is the partition: the ranges are cut end
    /// to end ([`SymbolPass::ranges`]), a piece is a range's front and leaves the rest as work, and
    /// a range split for an idle thread gives its back half away, so that at any time each slot not
    /// yet settled lies in one range. The forcing tests compare every slot with the serial copy's.
    pub(crate) fn total(&self, slots: usize) -> SettledSlots {
        let settled = SettledSlots {
            slots: self.slots.load(Ordering::Relaxed),
            kept: self.kept.load(Ordering::Relaxed),
            dropped: self.dropped.load(Ordering::Relaxed),
        };
        assert_eq!(
            settled.slots, slots,
            "ADR-038 H (d): the pass settles as many slots as the symbol table has"
        );
        #[cfg(test)]
        LAST_PASS.with(|l| l.set(Some(self.helped.load(Ordering::Relaxed))));
        settled
    }
}

/// The test builds' word of a slot of the symbol table's array between its reservation and the pass
/// (slice WS-S3b): a reference no space covers, so that a reader before the pass, and a slot the
/// pass left out, fail at once, where the words the semispace held before could be the right ones
/// by chance.
#[cfg(any(test, feature = "heap-verify"))]
pub(crate) const UNSETTLED: u64 = 0x7E7E_7E7E_7E7E_7E78;

#[cfg(test)]
thread_local! {
    /// [`SymbolPass::least`] and [`SymbolPass::piece`] of the collections this thread leads.
    static SHARING: std::cell::Cell<(usize, usize)> =
        const { std::cell::Cell::new((SYMBOL_PIECE, SYMBOL_PIECE)) };
    /// The pieces the helpers settled in the last pass this thread's collections shared.
    static LAST_PASS: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    /// The most helpers held through one pass of this thread's collections, `None` while none is
    /// to be ([`hold_helpers_here`]).
    static HELD: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// Has the copies this thread leads hold each helper at its exit until the leader has settled the
/// symbol table alone (`hold`), or no longer; answers the most held through one pass since.
#[cfg(test)]
pub(crate) fn hold_helpers_here(hold: bool) -> Option<usize> {
    HELD.with(|h| h.replace(hold.then_some(0)))
}

/// Yields until `ready`, a minute at most.
#[cfg(test)]
fn hold_until(who: &str, ready: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !ready() {
        assert!(Instant::now() < deadline, "{who} waited a minute");
        std::thread::yield_now();
    }
}

/// Has the collections this thread leads share the pass over a table of `least` slots a thread, 0
/// for every table, in pieces of `piece` (the tests: a small corpus's table is shared too).
#[cfg(test)]
pub(crate) fn share_symbols_here(least: usize, piece: usize) {
    SHARING.with(|s| s.set((least, piece)));
}

/// The pieces the helpers settled in the last pass the threads shared in a collection this thread
/// led since the last call, or `None` when it led none.
#[cfg(test)]
pub(crate) fn last_symbol_pass() -> Option<usize> {
    LAST_PASS.with(std::cell::Cell::take)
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
///
/// Since slice WS-Y3 (ADR-037 E.3 (a)) a key may lie in space 3, `local` (a global stop takes the
/// local spaces): its index is answered tagged with [`LOCAL_KEY`], which the deferral's index reads
/// in `local` ([`source_of_key`]).
pub(crate) fn key_state(from: View<'_>, local: Option<View<'_>>, key: Oop) -> KeyState {
    if !key.is_reference() {
        return KeyState::Reached;
    }
    // ADR-033 stage C (G.3): a key in the frozen region is always reached.
    if crate::space::in_region_range(from.base, key.raw()) {
        return KeyState::Reached;
    }
    let (space, ki, is_local) = source(from, local, key);
    let h0 = Header0::from_raw(space.load(ki));
    match h0.forwarding_address() {
        Some(0) => KeyState::Discarded,
        Some(_) => KeyState::Reached,
        None if h0.branch() == Branch::Value => KeyState::Reached,
        None if is_local => KeyState::Pending(ki | LOCAL_KEY),
        None => KeyState::Pending(ki),
    }
}

/// A deferred key's index in space 3 (ADR-037 E.3 (a); slice WS-Y3): [`KeyState::Pending`]'s index
/// tagged, so that the deferral's index reads the key's words where they lie.
pub(crate) const LOCAL_KEY: usize = 1 << 63;

/// The from-space a copied reference `w` lies in, its word index there, and whether that is space 3
/// (ADR-037 E.3 (a): every global stop takes the local spaces, its copy treating space 3, `local`,
/// as one more from-space; slice WS-Y3). `w` is a reference outside the frozen region. Without
/// `local` — a heap without `--low-latency` — the from-space alone, as before.
#[inline(always)]
pub(crate) fn source<'a>(
    from: View<'a>,
    local: Option<View<'a>>,
    w: Oop,
) -> (View<'a>, usize, bool) {
    match local {
        Some(local) if local.covers(w.raw()) => (local, local.index(w), true),
        _ => (from, from.index(w), false),
    }
}

/// The space and index of a deferred key's index `ki` ([`key_state`]'s, tagged or not).
#[inline]
pub(crate) fn source_of_key<'a>(
    from: View<'a>,
    local: Option<View<'a>>,
    ki: usize,
) -> (View<'a>, usize) {
    match local {
        Some(local) if ki & LOCAL_KEY != 0 => (local, ki & !LOCAL_KEY),
        _ => (from, ki),
    }
}

/// The symbol table's treatment (ADR-023 D.3; ADR-038 B, slice WS-S1), once the strong edges are
/// closed — after the weak policy's settlement and, with ephemerons, their fixpoint — and before
/// the weak pass: the whole array on the leader, by the serial copy always and by the parallel one
/// where its threads do not share the pass ([`SymbolPass`]). Each Symbol of the array, whose place
/// in `to` is at `at`, is kept, its slot its new reference, when something else copied it — a
/// method's literal or selector, a binding's key, a class's name, a field of any object, a traced
/// root such as the interpreter's `KnownSelectors` — and dropped otherwise, its slot the tombstone.
/// No entry moves and no hash is computed: the hash that places a Symbol is its own (its H1), so
/// every probe sequence stays whole. Every empty slot takes the new `nil`. The slots are read in
/// from-space and stored in `to`, every one of them: the parallel copy reserves the array's place
/// and copies none (slice WS-S3b). Then the table's `SIZE` and `TOMBSTONES` are stored. A Symbol is
/// a value with no lifetime of its own: interned again later, it is `==` to every Symbol of its
/// spelling (§1.1) and hashes alike.
///
/// A Symbol in the frozen region (ADR-033 stage C, G.3) is always kept, where it lies: the address
/// tells it, before any load of its header (ADR-038 H (a), (c)).
///
/// **In a re-form's copy** (ADR-033 G.7, H.9; slice WS-FC3) `reform` is the region's slide and the
/// region after it: a region Symbol is kept at its new address where the re-form's mark found it
/// live and dropped where only the table held it, as a semispace Symbol is; a folded Symbol,
/// forwarded into the region, is kept there (the test build's seeded defect `fold-symbols` drops
/// the first). Such a copy **rebuilds** the table (ADR-038 H (b)): the kept Symbols are placed
/// anew, in slot order, in the array of [`SymbolTable::shorten`]'s length, so that no tombstone is
/// left.
pub(crate) fn settle_symbols(
    from: View<'_>,
    to: View<'_>,
    nil: Oop,
    table: &SymbolTable,
    at: usize,
    reform: Option<(&crate::reform::RegionMap, View<'_>)>,
) -> SymbolsSettled {
    let shape = to.shape_at(at).expect("copied objects have valid headers");
    let body = at + shape.body_offset;
    let in_region = |w: u64| crate::space::in_region_range(from.base, w);
    let (mut kept, mut dropped) = (0usize, 0usize);
    let tombstones = if let Some((map, region)) = reform {
        let mask = shape.len - 1;
        debug_assert!(shape.len.is_power_of_two() && shape.len <= table.slots);
        for i in 0..shape.len {
            to.store(body + i, nil.raw());
        }
        let mut drop_folded = crate::frozen::region::seeded("fold-symbols");
        for i in 0..table.slots {
            let Some(w) = table.symbol(from.load(table.body + i)) else {
                continue;
            };
            let survivor = if in_region(w.raw()) {
                map.get(w).map(Oop::raw)
            } else {
                match Header0::from_raw(from.load(from.index(w))).forwarding_address() {
                    Some(addr) if drop_folded && in_region(addr) => {
                        drop_folded = false;
                        None
                    }
                    Some(addr) if addr != 0 => Some(addr),
                    _ => None,
                }
            };
            let Some(word) = survivor else {
                dropped += 1;
                continue;
            };
            let space = if in_region(word) { region } else { to };
            let h1 = Header1::from_raw(space.load(space.index(Oop::from_raw(word)) + 1));
            let mut slot = h1.ident_hash() as usize & mask;
            while to.load(body + slot) != nil.raw() {
                slot = (slot + 1) & mask;
            }
            to.store(body + slot, word);
            kept += 1;
        }
        0
    } else {
        debug_assert_eq!(shape.len, table.slots, "a re-form alone shortens the array");
        let settled = settle_slots(from, to, nil, table, body, body..body + shape.len);
        (kept, dropped) = (settled.kept, settled.dropped);
        table.tombstones + dropped
    };
    store_table_counts(from, to, table, kept, tombstones);
    SymbolsSettled {
        dropped: dropped as u64,
        slots: table.slots as u64,
    }
}

/// **The pass over a range of the array's slots**, `slots` their indices in `to`, where the array's
/// first is at `body` ([`settle_symbols`] outside a re-form): what each becomes and what they add
/// to the counts. A slot is decided from its own word in from-space and, for a Symbol of the
/// semispace, the header the copy left at that word's object: from nothing another slot's decision
/// reads or writes. So the ranges of a partition may be settled in any order and on any threads
/// ([`SymbolPass`]). Every slot is stored, a tombstone's too: `to` holds nothing of the array's
/// slots before (slice WS-S3b). The array in from-space is found by [`SymbolTable::body`], read
/// before its header became a forwarding one.
pub(crate) fn settle_slots(
    from: View<'_>,
    to: View<'_>,
    nil: Oop,
    table: &SymbolTable,
    body: usize,
    slots: std::ops::Range<usize>,
) -> SettledSlots {
    let tombstone = crate::symbols::TOMBSTONE.raw();
    let in_region = |w: u64| crate::space::in_region_range(from.base, w);
    let empty = table.nil.raw();
    let count = slots.len();
    let (mut kept, mut dropped) = (0usize, 0usize);
    for s in slots {
        let w = from.load(table.body + (s - body));
        // The test build's seeded defect drops a region Symbol (ADR-033 G.8).
        #[cfg(feature = "frozen-verify")]
        if in_region(w)
            && crate::frozen::region::defect() == Some(crate::frozen::region::Defect::Symbols)
        {
            to.store(s, tombstone);
            dropped += 1;
            continue;
        }
        // An empty slot and a region Symbol take one branch between them: they are nearly
        // every slot (ADR-038 H) and alternate as the hashes fall, so that a branch each would
        // be mispredicted at every fourth slot or so.
        let (hole, frozen) = (w == empty, in_region(w));
        if hole | frozen {
            to.store(s, if hole { nil.raw() } else { w });
            kept += usize::from(frozen & !hole);
            continue;
        }
        if w == tombstone {
            to.store(s, w);
            continue;
        }
        if !Oop::from_raw(w).is_reference() {
            to.store(s, nil.raw());
            continue;
        }
        // A Symbol something else reached is forwarded; one in a discarded chunk (forwarding
        // address 0) cannot be — the table's Symbols are allocated outside every attempt
        // (ADR-019 C.6) — and goes with the dead ones.
        let h0 = Header0::from_raw(from.load(from.index(Oop::from_raw(w))));
        match h0.forwarding_address() {
            Some(addr) if addr != 0 => {
                to.store(s, addr);
                kept += 1;
            }
            _ => {
                to.store(s, tombstone);
                dropped += 1;
            }
        }
    }
    SettledSlots {
        slots: count,
        kept,
        dropped,
    }
}

/// Stores the table's `SIZE` and `TOMBSTONES` in its copy, when something reached the table: on the
/// leader, once every slot is settled.
pub(crate) fn store_table_counts(
    from: View<'_>,
    to: View<'_>,
    table: &SymbolTable,
    kept: usize,
    tombstones: usize,
) {
    let h0 = Header0::from_raw(from.load(from.index(table.table)));
    if let Some(addr) = h0.forwarding_address().filter(|&addr| addr != 0) {
        let t = to.index(Oop::from_raw(addr));
        let t_shape = to.shape_at(t).expect("copied objects have valid headers");
        store_counts(to, t + t_shape.body_offset, kept, tombstones);
    }
}

/// Stores `SIZE` and `TOMBSTONES` of the symbol table whose first slot is at `body` in `space`.
pub(crate) fn store_counts(space: View<'_>, body: usize, size: usize, tombstones: usize) {
    use crate::symbols::count_oop;
    space.store(body + symbol_table::SIZE, count_oop(size).raw());
    space.store(body + symbol_table::TOMBSTONES, count_oop(tombstones).raw());
}

/// The weak pass (ADR-023 B.2) over the allocation-weak and application-weak objects copied to
/// `weak_pass`, on the leader by either copy: a forwarded referent is followed — something else
/// reached it, or it is a value an application-weak object kept —, anything else is cleared to
/// `nil`: dead, or in a discarded chunk (§28.4: a discarded allocation is never exposed). A strong
/// weak object's slots were forwarded when it was decided. Answers the slots cleared.
///
/// In a re-form's copy (ADR-033 G.7; slice WS-FC3) a referent in the region is mapped through the
/// region's slide (`map`): the re-form's mark traced every weak object strongly, so that it is
/// live.
pub(crate) fn process_weak(
    from: View<'_>,
    local: Option<View<'_>>,
    to: View<'_>,
    nil: Oop,
    weak_pass: &[usize],
    map: Option<&crate::reform::RegionMap>,
) -> u64 {
    let mut cleared = 0;
    for &at in weak_pass {
        let shape = to.shape_at(at).expect("copied objects have valid headers");
        for s in at + shape.body_offset..at + shape.total_words() {
            let w = Oop::from_raw(to.load(s));
            if !w.is_reference() {
                continue;
            }
            // ADR-033 stage C (G.3): a referent in the frozen region is always reached, at its
            // new address after a re-form's slide.
            if crate::space::in_region_range(from.base, w.raw()) {
                if let Some(m) = map {
                    to.store(s, m.map(w).raw());
                }
                continue;
            }
            // ADR-037 E.3 (a): a referent in space 3, copied or dead as any other.
            let (space, i, _) = source(from, local, w);
            let h0 = Header0::from_raw(space.load(i));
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
    /// The instances that got another shape (§28.3), by the plan's maps; empty where none did.
    pub(crate) reshaped: Vec<u64>,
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
    /// The collector's settings in force (ADR-032 B, D.4 and ADR-034 B.1 as amended by slice
    /// WS-E10.2): `HeapConfig::copy_threads`, `copy_break_even_words` and `compaction` as the
    /// session's start set them, changed at run time only inside a world stop
    /// ([`crate::WorldStop::set_copy_threads`], [`crate::WorldStop::set_compaction`]), so that a
    /// collection — itself a round of the same handshake — reads one value from its start to its
    /// end. Boxed here with the rule, so that [`SharedHeap`]'s fields keep their offsets.
    settings: Settings,
    /// The collections by trigger and by pause (slice WS-E11; [`TriggerCounts`]), boxed here with
    /// the rule so that [`SharedHeap`]'s fields keep their offsets.
    pub(crate) counts: TriggerCounts,
    /// The low-space levels (ADR-032 E.11; slice WS-LS1), boxed here with the rule so that
    /// [`SharedHeap`]'s fields keep their offsets.
    pub(crate) low: crate::low_space::LowSpace,
    /// ADR-034 C.6 (the administrator's decision D125, "Cap it"; slice WS-RC4): the words up to
    /// which the next copy commits its to-space ahead at most on Windows' reservation arm, the
    /// room the ceiling leaves, set at each collection's start
    /// ([`SharedHeap::fit_copy_commit`]); `usize::MAX` for none (an image's load).
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    copy_cap: AtomicUsize,
}

/// The collector's settings in force (slice WS-E10.2; [`RuleCell`]'s `settings`).
struct Settings {
    /// The most threads a collection copies with, the leader included (ADR-032 B, D.4).
    copy_threads: AtomicU32,
    /// V₀ in words (ADR-032 D.4): 0 copies every collection with `copy_threads`.
    break_even_words: AtomicUsize,
    /// Which full collections compact (ADR-034 B.1), as [`Compaction::code`] encodes it.
    compaction: AtomicU8,
}

/// The rule's state between collections, under [`RuleCell`]'s lock (the leader's alone).
pub(crate) struct RuleState {
    rule: Rule,
    /// The last collection's end, or the heap's creation or load (E.1's M under the wall clock).
    last_end: Instant,
    /// t: the last copy's top (or the load's), from which A is counted.
    last_top: usize,
    /// L of the last copy (or the load), for the next copy's expected extent after a full-space
    /// collection (F item 3 as amended by D138: a requested one expects no growth).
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
    /// ADR-034 B.2, C.5 (slices WS-RC2, WS-RC2d): whether `auto` has switched — its pages a
    /// compacting heap's (the idle semispace given back, the side tables kept) since a pause that
    /// placed E's threshold, or the live words and the leading request, past the copying bound,
    /// until a full collection copies with E's threshold within it (the return). The threshold's
    /// bound is C′ either way since D116.
    switched: bool,
    /// The heap words whose share of the side tables is touched (ADR-034 A.3, C.5): the highest
    /// carved range a compaction covered or the work between rounds touched ahead since the
    /// tables were made; 0 before and after they are given back.
    side_touched: usize,
    /// The pages given back inside this collection's pause (the switch's, a requested
    /// compaction's, a shrink's while the heap compacts; C.5), words and nanoseconds, for its
    /// `gc-log` record (E.2's `switch` row).
    given_now: (usize, u64),
    /// The words up to which the work between rounds was planned to touch each semispace ahead
    /// (`plan_pages`), lowered by every give-back: B.2's test reads them beside what was touched,
    /// so that its answer does not depend on how far a touch got before the next round cancelled
    /// it (the review's m4).
    touch_planned: [usize; 2],
    /// C.4 (the integrator's ruling on the review's m1): this round's compaction found its side
    /// tables refused and copied instead; its rule step keeps the copying bound and makes no
    /// switch.
    refused: bool,
    /// ADR-034 C.6 (the administrator's decision D124; slice WS-RC4): the give-backs this pause
    /// made for the commit charge on Windows' reservation arm, calls and words, for its rule
    /// step's [`Placed`].
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    charge_cuts: (u64, usize),
    /// The charge this pause's copy found at its commit ahead, before its cuts (C.6): the peak
    /// its rule step reports with its own reading.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    charge_seen: usize,
}

impl RuleCell {
    /// Sets the words the floor counts beyond the live ones (ADR-033 G.2, H.9): the frozen
    /// region's after a re-form (slice WS-FC3), as the load set them.
    pub(crate) fn set_floor_extra(&self, words: usize) {
        lock(&self.state).rule.floor_extra = words;
    }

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
                switched: false,
                side_touched: 0,
                given_now: (0, 0),
                touch_planned: [0; 2],
                refused: false,
                #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
                charge_cuts: (0, 0),
                #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
                charge_seen: 0,
            }),
            compactor: crate::compact::Compactor::default(),
            settings: Settings {
                copy_threads: AtomicU32::new(config.copy_threads),
                break_even_words: AtomicUsize::new(config.copy_break_even_words),
                compaction: AtomicU8::new(config.compaction.code()),
            },
            counts: TriggerCounts::default(),
            low: crate::low_space::LowSpace::default(),
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            copy_cap: AtomicUsize::new(usize::MAX),
        }
    }

    /// The words up to which a copy commits its to-space ahead at most (ADR-034 C.6; D125): the
    /// room its collection's start left under the ceiling, `usize::MAX` for none.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    #[inline]
    pub(crate) fn copy_cap(&self) -> usize {
        self.copy_cap.load(Ordering::Relaxed)
    }

    /// The rule after an image's load (E.5): the logical threshold `capacity` over `live` words,
    /// the copy's top `top` in the active semispace `active`, the clock started; `switched` when
    /// `auto` starts with the bound C′ (ADR-034 B.2, the review's m6).
    pub(crate) fn loaded(
        &self,
        config: &HeapConfig,
        capacity: usize,
        live: usize,
        top: usize,
        active: usize,
        switched: bool,
    ) {
        let mut state = lock(&self.state);
        state.switched = switched;
        state.rule = Rule::new(config.clock, config.initial_words, capacity, live);
        // ADR-033 stage C (G.2): the region's words in this heap's floor.
        {
            state.rule.floor_extra = crate::frozen::region::floor_extra(config.region_words);
        }
        state.last_end = Instant::now();
        state.last_top = top;
        state.last_live = live;
        state.touched[active] = state.touched[active].max(top);
        state.hwm = capacity.saturating_add(top.saturating_sub(live));
        self.steps.store(0, Ordering::Relaxed);
    }

    /// The side tables refused at this round's compaction (ADR-034 C.4; the integrator's ruling
    /// on the review's m1): the collection copies within its reservation, the heap leaves the
    /// switch, and its rule step keeps the copying bound for the round with no switch in its
    /// pause, so that a request that led it past the copying bound is out of memory; the next
    /// full collection asks for the tables again.
    pub(crate) fn refuse(&self) {
        let mut state = lock(&self.state);
        state.switched = false;
        state.refused = true;
    }

    /// Counts `words` given back in `ns` nanoseconds in this pause's note, outside the give-backs
    /// the rule step makes itself: on Windows' reservation arm the side tables' pages a round
    /// gives back when their commit ahead was refused (ADR-034 C.4; slice WS-RC3, its review's
    /// n2), which the copy's rule step then reports with the pause (`Placed::given_back`).
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn note_given_now(&self, words: usize, ns: u64) {
        let mut state = lock(&self.state);
        state.given_now.0 += words;
        state.given_now.1 += ns;
    }

    /// Whether `auto` has switched (the tests).
    #[cfg(test)]
    pub(crate) fn switched(&self) -> bool {
        lock(&self.state).switched
    }

    /// The words each semispace is planned to be touched up to ahead (the tests; the review of
    /// slice WS-E10.2).
    #[cfg(test)]
    pub(crate) fn planned(&self) -> [usize; 2] {
        lock(&self.state).touch_planned
    }

    /// Sets each semispace's touched and planned marks (the tests of the readers; slice WS-E10.2b).
    #[cfg(test)]
    pub(crate) fn set_marks(&self, touched: [usize; 2], planned: [usize; 2]) {
        let mut state = lock(&self.state);
        state.touched = touched;
        state.touch_planned = planned;
    }

    /// What each semispace has had touched, and the side tables' touched heap words (the tests).
    #[cfg(test)]
    pub(crate) fn touched(&self) -> ([usize; 2], usize) {
        let state = lock(&self.state);
        (state.touched, state.side_touched)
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

/// E.3's least lowering of the threshold's high-water mark for a give-back, 64 MiB
/// ([`MIN_GIVE_BACK_WORDS`]); while the heap compacts, a test's heap sets its own
/// ([`give_back_min_here`]), so that a heap of a few MiB shows C.5's give-back and B.2's return.
fn min_give_back_words() -> usize {
    #[cfg(test)]
    if let Some(words) = GIVE_BACK_MIN.with(std::cell::Cell::get) {
        return words;
    }
    MIN_GIVE_BACK_WORDS
}

#[cfg(test)]
thread_local! {
    /// The least lowering of the high-water mark the collections this thread leads give pages
    /// back at while the heap compacts (the tests).
    static GIVE_BACK_MIN: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
thread_local! {
    /// B.2's test fails once at the next collection this thread leads (the tests).
    static COPY_UNFIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
thread_local! {
    /// The idle semispace's touched or planned words as the last compaction this thread led began,
    /// after the give-backs before it (slice WS-E10.2b: the test of B.4's give-back first).
    static IDLE_AT_COMPACTION: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
thread_local! {
    /// The pause the last collection this thread led gave the heap rule (the batch review's m2:
    /// a re-form's phases are the stop's, not the rule's).
    static RULE_PAUSE: std::cell::Cell<Option<Duration>> = const { std::cell::Cell::new(None) };
}

/// The pause the last collection this thread led gave the heap rule (the tests; the re-form's,
/// which Windows does not build yet).
#[cfg(test)]
pub(crate) fn rule_pause_here() -> Option<Duration> {
    RULE_PAUSE.with(std::cell::Cell::take)
}

/// The idle semispace's touched or planned words as the last compaction this thread led began (the
/// tests), taken: `None` when none began since the last read.
#[cfg(test)]
pub(crate) fn idle_at_compaction_here() -> Option<usize> {
    IDLE_AT_COMPACTION.with(std::cell::Cell::take)
}

/// Has B.2's test fail once, at the next full or requested collection this thread leads (the test
/// of a compaction that leaves the heap copying, a state no other test reaches since the review of
/// WS-RC2d's M1: ADR-034's notes of the slice).
#[cfg(test)]
pub(crate) fn copy_unfit_once_here() {
    COPY_UNFIT.with(|f| f.set(true));
}

/// Sets the least lowering of the threshold's high-water mark at which the compacting
/// collections this thread leads give pages back (ADR-034 C.5; the tests), or E.3's 64 MiB.
#[cfg(test)]
pub(crate) fn give_back_min_here(words: Option<usize>) {
    GIVE_BACK_MIN.with(|m| m.set(words));
}

/// The words of the side tables' pages touched over `words` heap words (ADR-034 A.3: 352 bytes
/// per region of 16 KiB since slice WS-RC6), the shadow pool's `config` holds among them — the
/// pool counts against the ceiling as the tables do, held and given back with them (A.4 as
/// amended, C.1) —, 0 for none.
pub(crate) fn side_table_words(config: &crate::HeapConfig, words: usize) -> usize {
    if words == 0 {
        0
    } else {
        side_table_bytes(words) / 8 + config.shadow_pool_words()
    }
}

/// The most copy threads a run-time setting takes ([`SharedHeap::copy_threads_maximum`]; slice
/// WS-E10.2): the processors the process may use less one (`available_parallelism`, a cgroup's
/// quota honoured), at least one, at most [`MAX_COPY_THREADS`]; read once. Since slice WS-RC6 the
/// shadow pool is sized by it too (`HeapConfig::shadow_pool_words`), so that every count a
/// run-time setting can reach finds its buffers.
pub(crate) fn copy_threads_maximum() -> u32 {
    static MOST: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *MOST.get_or_init(|| {
        let processors = std::thread::available_parallelism().map_or(1, |n| n.get());
        u32::try_from(processors.saturating_sub(1).max(1))
            .unwrap_or(MAX_COPY_THREADS)
            .min(MAX_COPY_THREADS)
    })
}

/// One collection's readings for the rule step ([`SharedHeap::rule_after`]; ADR-032 E.1, ADR-034
/// B.2).
pub(crate) struct Readings<'a> {
    pub(crate) cause: Cause,
    /// How it ran.
    pub(crate) method: Method,
    /// The words of the request that led the round (ADR-034 B.2: carried into it by
    /// `reserve_after_collecting`), 0 for a requested collection.
    pub(crate) request: usize,
    /// The semispace it read: a copy's from-space, a compaction's active semispace.
    pub(crate) from_i: usize,
    /// That semispace's top at its start: the words carved.
    pub(crate) carved_to: usize,
    /// L, exactly.
    pub(crate) live: usize,
    /// The top after it: the copy's to-space top, a compaction's live words.
    pub(crate) top: usize,
    pub(crate) started: Instant,
    pub(crate) pause: Duration,
    /// U, the labelled words it placed (the nursery knob's; ADR-033 D.2).
    #[cfg(any(feature = "gc-log", feature = "gc-census"))]
    pub(crate) labelled: usize,
    /// A compaction's side tables, which the work between rounds touches ahead (ADR-034 C.5).
    pub(crate) side: Option<&'a SideTables>,
    /// The words the side tables hold committed on Windows' reservation arm (ADR-034 C.6; slice
    /// WS-RC4), read by the caller, which may hold the tables' lock where the rule step may not.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) side_committed: usize,
}

/// What the rule step placed ([`SharedHeap::rule_after`]).
pub(crate) struct Placed {
    /// The logical threshold L + B.
    pub(crate) capacity: usize,
    /// The threshold's bound in force after it (ADR-034 B.1).
    pub(crate) bound: usize,
    /// `auto` switched in this pause (B.2).
    pub(crate) switched: bool,
    /// `auto` returned in this pause (B.2): its threshold within the copying bound after a copy.
    pub(crate) returned: bool,
    /// The side tables are to be given back, once the caller holds no lock of theirs (C.5, B.4).
    pub(crate) drop_side: bool,
    /// The side tables' touched words after it (B.4's `sideTableWords`).
    pub(crate) side_words: usize,
    /// The pages given back inside the pause: words and nanoseconds (E.2's `switch` row; the
    /// measuring build `gc-log` records them), the nanoseconds part of the pause (B.4's readings).
    pub(crate) given_back: (usize, u64),
    /// The heap's commit charge in words at the pause's peak and after its rule step (ADR-034
    /// C.6; the administrator's decision D124, slice WS-RC4): on Windows' reservation arm under a
    /// ceiling, `None` elsewhere.
    pub(crate) charge: Option<(usize, usize)>,
    /// The give-backs the pause made for the charge (C.6), calls and words: none elsewhere.
    pub(crate) charge_cuts: (u64, usize),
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
    /// a collection's and the load's alike (D.3, D.6) —: its array gets its place first, its slots
    /// untraced, and is settled after the fixpoint and before the weak pass ([`settle_symbols`]).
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
        reshaping: Option<Reshaping<'_>>,
        #[cfg(feature = "gc-log")] started: Instant,
    ) -> Collected {
        // ADR-033 stage C (slice WS-FC4, H.3): the serial oracle knows the frozen region — the
        // address test and the outward list as roots, as the parallel copy (WS-Z5's departure 1
        // closed).
        // ADR-037 E.3 (a) (slice WS-Y3): a heap with space 3 copies with the parallel copy alone,
        // which takes the local spaces.
        #[cfg(any(test, feature = "copier-oracle"))]
        if self.config.copy_threads == 0 && !self.low_latency() {
            return self.copy_serial(
                from,
                to,
                from_chunks,
                old_ids,
                roots,
                lent,
                census,
                weak_policy,
                reshaping,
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
            reshaping,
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
    /// fixed heap `bound`, the threshold's bound in force (C/2, since ADR-034 B.1 the copying bound
    /// or C′, or the fixed heap), plus the tails (the bound less the live words above the copy's
    /// top, E.8: `--heap-fixed` counted from the copy's top, M3), otherwise the reservation.
    pub(crate) fn place_threshold(&self, capacity: usize, tails: usize, bound: usize) {
        let max = self.config.max_words;
        let threshold = capacity.saturating_add(tails).min(max);
        let bound = if self.config.held() {
            bound.saturating_add(tails).min(max)
        } else {
            max
        };
        self.capacity.store(capacity, Ordering::Release);
        self.threshold.store(threshold, Ordering::Release);
        self.rule.bound.store(bound, Ordering::Release);
    }

    /// Notes the bound in force for the low-space levels (ADR-032 E.11.1; slice WS-LS1): the
    /// threshold's bound under a ceiling or a fixed heap, none (0) without either.
    pub(crate) fn note_low_space_bound(&self, bound: usize) {
        self.rule
            .low
            .note_bound(if self.config.held() { bound } else { 0 });
    }

    /// The copying bound (ADR-034 B.1, B.2; slices WS-RC2, WS-RC2d), after a collection that left
    /// `tails` words of chunk tails above its live words: under a ceiling C and `auto` or `always`,
    /// C/2 less those tails, the workers' TLAB tails (a mutator chunk a worker) and half the next
    /// copy's tails ([`copy_tails`](Self::copy_tails)), so that a heap whose threshold stays within
    /// it passes B.2's test (the re-check's N4) — since D116 the line between `auto`'s pages, a
    /// copying heap's and a compacting heap's (B.2's switch and return), and the bound of a round
    /// whose side tables were refused (C.4); under `never` C/2, the threshold's bound, as before
    /// (ADR-032 E.8); the fixed heap, or the reservation without either.
    pub(crate) fn copying_bound(&self, tails: usize, live: usize) -> usize {
        self.held_config().copying_bound_words_under(
            self.compaction(),
            tails,
            self.worker_count() as usize,
            self.next_copy_tails(live),
        )
    }

    /// The next copy's tails as B.2's test counts them, for the copying bound (the review's M3):
    /// a lane chunk for each copying thread — the heap's most, the count in force
    /// ([`copy_threads`](Self::copy_threads); `HeapConfig::copy_threads` at the start), whose
    /// chunks over `live` words leave the most —, and a copy chunk for each attempt label open now,
    /// at least the work between rounds' estimate ([`copy_tails`](Self::copy_tails)), up to which
    /// the idle semispace is touched ahead. A label opened after the collection that placed the
    /// bound adds a chunk the bound did not reserve: B.2's test may then send that collection to
    /// the compaction.
    fn next_copy_tails(&self, live: usize) -> usize {
        let serial = crate::space::copy_chunk_words_for(self.config.max_words);
        let threads = if self.config.serial_copies {
            1
        } else {
            self.copy_threads().clamp(1, MAX_COPY_THREADS) as usize
        };
        let lane = crate::gc_par::lane_chunk_words(serial, threads, live);
        let labels = lock(&self.chunks).label_count();
        threads
            .saturating_mul(lane)
            .saturating_add(labels.saturating_mul(serial))
            .max(self.copy_tails())
    }

    /// C′ (ADR-034 B.1, C.1), the threshold's bound under `auto` (since D116) and `always`: the
    /// ceiling less its side tables ([`crate::compact::compacting_bound_words`]); the fixed heap,
    /// which a compaction holds as a copy does (C.3), or the reservation without either.
    pub(crate) fn compacting_bound(&self) -> usize {
        self.held_config().compacting_bound_words()
    }

    /// Whether B.2's test chooses the method of this heap's full collections: `auto` under a
    /// ceiling and not a fixed heap (B.2: under `--heap-fixed` `auto` copies, its out of
    /// memory at SIZE being the hold's meaning; without a ceiling the reservation bounds both
    /// methods alike, so `auto` never compacts).
    fn tests_the_copy(&self) -> bool {
        self.compaction().tests_the_copy()
            && self.config.ceiling_words.is_some()
            && self.config.fixed_words.is_none()
    }

    /// How the collection for `cause`, copied by `threads` threads if it copies, runs (ADR-034 B.1,
    /// B.2, B.4), decided by its leader at its start, the world stopped, before anything moves: an
    /// image's save and the count-up's scratch heap copy (A.8); a requested compaction compacts but
    /// under `never`; a full or requested collection compacts under `always`, copies under `never`,
    /// and under `auto` copies where B.2's test passes
    /// ([`copy_fits`](Self::copy_fits)).
    pub(crate) fn method_for(&self, cause: Cause, threads: usize) -> Method {
        // ADR-037 H (slice WS-Y4): under `--low-latency` too — a compaction marks space 3 and
        // evacuates it to the semispace's tail (`crate::compact`), as a copy takes it (E.3 (a)).
        match cause {
            Cause::Save | Cause::CountUp(_) | Cause::Reshape => Method::Copy,
            Cause::Compacting if self.compaction() == Compaction::Never => Method::Copy,
            Cause::Compacting => Method::Compact,
            Cause::Full | Cause::Requested | Cause::CodeGarbage => match self.compaction() {
                Compaction::Never => Method::Copy,
                Compaction::Always => Method::Compact,
                _ if !self.tests_the_copy() || self.copy_fits(threads) => Method::Copy,
                _ => Method::Compact,
            },
        }
    }

    /// **B.2's test** (ADR-034 B.2, the re-check's N3; slice WS-RC2), at a full collection's start
    /// in the ceiling's unit, touched pages (ADR-032 E.8; [`RuleState`]'s marks): the copy runs
    /// where the active semispace's touched pages, the larger of the idle semispace's touched pages
    /// and the active one's carved words with the copy's tails — a chunk for each of the `threads`
    /// copying threads and one for each label, ADR-032 A.4 —, and the side tables' touched pages
    /// fit under the ceiling: the worst case, every carved word surviving while the from-space's
    /// pages are held. A physical test from counts, not a threshold fixed before a reading. **On
    /// Windows' reservation arm the copy's commit ahead granted belongs to it too** (slice
    /// WS-RC3; F.1's "a refused copy commit compacting"): where the counts pass, the leader
    /// commits the to-space as the copy would before anything moves
    /// ([`copy_commit_granted`](Self::copy_commit_granted)), and a refusal — the system's commit
    /// limit reached, which the counts cannot see — sends the collection to the compaction, whose
    /// side tables ask about a fiftieth of it, instead of the process's out-of-memory report.
    /// There it is no query: it commits, and is asked at a collection's start inside its pause
    /// alone (`method_for`), the work between rounds cancelled and joined, the commit being what
    /// the copy that follows makes first (WS-RC3's review n3; a test's call outside a pause,
    /// `auto_tests`, commits what that copy would).
    pub(crate) fn copy_fits(&self, threads: usize) -> bool {
        let Some(ceiling) = self.config.ceiling_words else {
            return true;
        };
        #[cfg(test)]
        if COPY_UNFIT.with(|f| f.replace(false)) {
            return false;
        }
        let mut state = lock(&self.rule.state);
        self.fold_done(&mut state);
        let a = self.active.load(Ordering::Acquire);
        let carved = self.spaces[a].top();
        let fits = self.fits_under(&state, ceiling, a, carved, threads, self.region_words());
        // On the arm the commit ahead granted, asked with the rule's lock released.
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        let fits = fits && {
            drop(state);
            self.copy_commit_granted(threads)
        };
        fits
    }

    /// B.2's test over the marks of `state` (the caller holds the rule's lock): whether a copy of
    /// the active semispace `a` carved up to `carved`, by `threads` threads, fits under `ceiling`
    /// with the idle semispace's and the side tables' touched pages ([`copy_fits`](Self::copy_fits)
    /// at a collection's start; [`set_compaction_stopped`](Self::set_compaction_stopped)'s `never`
    /// at the threshold the next collection falls at, slice WS-E10.2).
    /// B.2's test as [`copy_fits`](Self::copy_fits) asks it, the frozen region counted at
    /// `region_words` (ADR-033 H.9; slice WS-FC3): its words as they stand, or as a re-form would
    /// leave them — the trigger under a ceiling and the re-form's own test, its garbage counted.
    /// True without a ceiling.
    pub(crate) fn copy_fits_with_region(&self, threads: usize, region_words: usize) -> bool {
        let Some(ceiling) = self.config.ceiling_words else {
            return true;
        };
        let mut state = lock(&self.rule.state);
        self.fold_done(&mut state);
        let a = self.active.load(Ordering::Acquire);
        let carved = self.spaces[a].top();
        self.fits_under(&state, ceiling, a, carved, threads, region_words)
    }

    fn fits_under(
        &self,
        state: &RuleState,
        ceiling: usize,
        a: usize,
        carved: usize,
        threads: usize,
        region_words: usize,
    ) -> bool {
        // What was touched, or planned to be touched ahead, whichever is more (the review's m4).
        let active = state.touched[a].max(state.touch_planned[a]).max(carved);
        let idle = state.touched[1 - a].max(state.touch_planned[1 - a]);
        let serial = crate::space::copy_chunk_words_for(self.config.max_words);
        let threads = threads.clamp(1, MAX_COPY_THREADS as usize);
        let lane =
            crate::gc_par::lane_chunk_words(serial, threads, self.live.load(Ordering::Acquire));
        let labels = lock(&self.chunks).label_count();
        // ADR-037 E.3 (a), H (slice WS-Y4): under `--low-latency` the copy takes space 3 too —
        // its carved words copied with the semispace's, its pages held through the copy.
        let local = if self.low_latency() {
            self.local_space().top()
        } else {
            0
        };
        let worst = carved
            .saturating_add(local)
            .saturating_add(threads.saturating_mul(lane))
            .saturating_add(labels.saturating_mul(serial));
        let side = side_table_words(&self.config, state.side_touched);
        // ADR-033 stage C (G.2): the frozen region's words count once against the ceiling —
        // since slice WS-FC3 the region as it stands, or as a re-form would leave it (H.9).
        let ceiling = ceiling.saturating_sub(region_words);
        active
            .saturating_add(local)
            .saturating_add(idle.max(worst))
            .saturating_add(side)
            <= ceiling
    }

    /// The words of the chunks that a copy has open at once: one for each thread and one for each
    /// attempt label (ADR-032 A.4), what a copy that reshapes needs beside its objects
    /// ([`crate::WorldStop::room_for`]).
    pub(crate) fn chunk_tails(&self) -> usize {
        let serial = crate::space::copy_chunk_words_for(self.config.max_words);
        let live = usize::try_from(lock(&self.stats).last_live_words).unwrap_or(usize::MAX);
        // At every count of threads up to the most: the copy may find fewer helpers, and fewer
        // threads have larger chunks.
        let lanes = (1..=self.collection_threads(Cause::Reshape))
            .map(|threads| threads * crate::gc_par::lane_chunk_words(serial, threads, live))
            .max()
            .unwrap_or(serial);
        let labels = lock(&self.chunks).label_count();
        lanes.saturating_add(labels.saturating_mul(serial))
    }

    /// The words that count against `ceiling` beside a to-space of `words` words while a copy runs
    /// (§28.3; slice WS-LY1), in B.2's unit, touched pages: the active semispace's, the side
    /// tables' and the frozen region's, and what the idle semispace has touched above `words`.
    /// Where they pass the ceiling together, the pages above the active semispace's top and above
    /// `words` are given back first, inside a stop whose leader joined the work between rounds.
    pub(crate) fn held_beside_a_copy(&self, words: usize, ceiling: usize) -> usize {
        let mut state = lock(&self.rule.state);
        self.fold_done(&mut state);
        let a = self.active.load(Ordering::Acquire);
        let carved = self.spaces[a].top();
        let beside = |state: &RuleState| {
            let active = state.touched[a].max(state.touch_planned[a]).max(carved);
            let idle = state.touched[1 - a].max(state.touch_planned[1 - a]);
            active
                .saturating_add(idle.saturating_sub(words))
                .saturating_add(side_table_words(&self.config, state.side_touched))
                .saturating_add(self.region_words())
        };
        if beside(&state).saturating_add(words) > ceiling {
            self.give_back_now(&mut state, a, carved);
            self.give_back_now(&mut state, 1 - a, words);
        }
        beside(&state)
    }

    /// Commits the idle semispace up to `words`, at least up to `needed`, for a copy that reshapes
    /// (§28.3; slice WS-LY1), on Windows' reservation arm, before anything changes, and answers how
    /// far: the copy carves nothing beyond. What the charge holds past the ceiling is given back
    /// first (ADR-034 C.6); `held` whether the ceiling is one that the user gave, which the charge
    /// then has to keep.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn commit_for_reshape(
        &self,
        needed: usize,
        words: usize,
        held: bool,
    ) -> Result<usize, crate::reshape::Short> {
        use crate::reshape::{Limit, Short};
        let cap = self.fit_copy_commit(words);
        let words = if held { words.min(cap) } else { words };
        if words < needed {
            return Err(Short {
                limit: Limit::Ceiling,
                needed_words: needed,
                limit_words: cap,
            });
        }
        let to = &self.spaces[1 - self.active.load(Ordering::Acquire)];
        let words = if to.try_commit_for_copy(words) {
            words
        } else {
            needed
        };
        if !to.try_commit_for_copy(words) {
            return Err(Short {
                limit: Limit::Commit,
                needed_words: words,
                limit_words: to.committed_words(),
            });
        }
        Ok(words)
    }

    /// Commits the idle semispace ahead of a copy by `threads` threads, up to the bound the copy
    /// itself commits before anything moves (`gc_par`'s `copy_bound`: the active semispace's
    /// carved words, a lane chunk's tail for each copying thread over the last collection's live
    /// words, a copy chunk's for each attempt label; ADR-024 B.6, ADR-032 F item 4), and answers
    /// whether the system granted it (ADR-034 B.2 on Windows' reservation arm; slice WS-RC3). The
    /// copy that follows finds its commit made; one refused leaves the to-space as it was. Under
    /// `serial_copies` a copy runs at one thread, as `collect_world` runs it.
    ///
    /// **Within the room under the ceiling** (ADR-034 C.6; the administrator's decision D125,
    /// "Cap it"; slice WS-RC4): what passes the ceiling is given back first, and the commit ahead
    /// stops at the room left ([`fit_copy_commit`](Self::fit_copy_commit)); where B.2's counts
    /// passed, the room holds the bound but for a few pages, so the answer is unchanged.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    fn copy_commit_granted(&self, threads: usize) -> bool {
        let a = self.active.load(Ordering::Acquire);
        let end = self.copy_commit_bound(threads);
        let end = end.min(self.fit_copy_commit(end));
        // The tests of a refused commit (ADR-034 B.2; `space::limit_commits_here`).
        self.spaces[1 - a].try_commit_for_copy(end)
    }

    /// The bound a copy of the active semispace by `threads` threads commits its to-space up to
    /// before anything moves (`gc_par`'s `copy_bound`: the active semispace's carved words, a lane
    /// chunk's tail for each copying thread over the last collection's live words, a copy chunk's
    /// for each attempt label; ADR-024 B.6, ADR-032 F item 4), at one thread under
    /// `serial_copies`, as `collect_world` copies; read before the chunks are taken.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    fn copy_commit_bound(&self, threads: usize) -> usize {
        let a = self.active.load(Ordering::Acquire);
        let threads = if self.config.serial_copies {
            1
        } else {
            threads.clamp(1, MAX_COPY_THREADS as usize)
        };
        let serial = crate::space::copy_chunk_words_for(self.config.max_words);
        let live = usize::try_from(lock(&self.stats).last_live_words).unwrap_or(usize::MAX);
        let lane = crate::gc_par::lane_chunk_words(serial, threads, live);
        let labels = lock(&self.chunks).label_count();
        crate::gc_par::copy_bound(self.spaces[a].top(), threads, lane, labels, serial)
    }

    /// The ceiling the heap's commit charge is held within on Windows' reservation arm (ADR-034
    /// C.6; the administrator's decision D124): `HeapConfig::ceiling_words` — `--heap-limit`, or
    /// the default a quarter of memory —; none for a heap without one, a fixed heap among them
    /// (`HeapConfig::fixed` sets none, and `SharedHeap::try_new` refuses both together), and none
    /// under `--zeroed-semispaces`, whose semispaces are allocations committed whole, half the
    /// ceiling each (D125), which no give-back can lower.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    fn charge_ceiling(&self) -> Option<usize> {
        self.config
            .ceiling_words
            .filter(|_| !self.config.zeroed_semispaces)
    }

    /// The frozen code region's committed words on Windows' reservation arm (ADR-034 C.6 as
    /// amended by slice WS-FC2; ADR-033 H.9, ADR-024 B.6): its part of the heap's commit charge,
    /// counted once beside the side tables' and, like them, never cut — its words are the image's
    /// code, committed as the load filled them and as each re-form's fold added to them, given
    /// back above the top a re-form's reclaim leaves —; 0 where the load formed no region.
    /// Changes only inside a re-form's stop.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn region_committed_words(&self) -> usize {
        self.region_space().committed_words()
    }

    /// The heap's commit charge in words on Windows' reservation arm (ADR-034 C.6): both
    /// semispaces' committed words, the side tables' and the frozen region's (the tests).
    #[cfg(all(test, windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn charge_words(&self) -> usize {
        self.spaces[0].committed_words()
            + self.spaces[1].committed_words()
            + self.side_committed_words()
            + self.region_committed_words()
    }

    /// **The check at a copy's commit ahead** (ADR-034 C.6; the administrator's decisions D124
    /// and D125, slice WS-RC4), by a collection's leader at its start inside the pause, before
    /// anything moves, for a copy whose bound is `end` (`copy_commit_bound`): where the from-space's
    /// commit, the to-space's commit or `end`, whichever is more, and the side tables' commit pass
    /// the ceiling, the excess is given back — the to-space above `end`, then the from-space above
    /// its bump pointer, which the copy does not read (`charge::copy_cuts`) —, and the commit ahead
    /// is capped at the room left: answered, and kept for the copy (`RuleCell::copy_cap`), whose
    /// carves commit past it on demand, a refusal there the process's out-of-memory report inside
    /// the copy (`Space::carve_for_copy`; ADR-024 B.6 as amended). Below the ceiling nothing is
    /// given back and the cap is `usize::MAX`. Idempotent: `copy_fits` and `collect_world` both
    /// ask.
    ///
    /// The give-backs are `give_back_now`'s argument: inside the pause, the work between rounds
    /// cancelled and joined before the round opened, no view of the words above a bump pointer,
    /// no other thread carving or committing (`cut_charge`).
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    pub(crate) fn fit_copy_commit(&self, end: usize) -> usize {
        let cap = self.charge_ceiling().map_or(usize::MAX, |ceiling| {
            let a = self.active.load(Ordering::Acquire);
            let (from, to) = (&self.spaces[a], &self.spaces[1 - a]);
            // The tables' lock first, never under the rule's (`side_committed_words`); the frozen
            // region's commit counted once beside them, never cut (slice WS-FC2).
            let side = self.side_committed_words() + self.region_committed_words();
            let cuts = crate::charge::copy_cuts(
                crate::charge::CopySpaces {
                    from_committed: from.committed_words(),
                    from_top: from.top(),
                    to_committed: to.committed_words(),
                    bound: end.min(to.max_words()),
                },
                side,
                ceiling,
            );
            let mut state = lock(&self.rule.state);
            state.charge_seen = state.charge_seen.max(cuts.seen);
            if cuts.from != [None, None] {
                self.fold_done(&mut state);
                if let Some(at) = cuts.from[0] {
                    self.cut_charge(&mut state, 1 - a, at);
                }
                if let Some(at) = cuts.from[1] {
                    self.cut_charge(&mut state, a, at);
                }
            }
            cuts.cap
        });
        self.rule.copy_cap.store(cap, Ordering::Relaxed);
        cap
    }

    /// Gives back, inside a collection's pause, every committed page of semispace `i` from word
    /// `from` on, for the commit charge (ADR-034 C.6; slice WS-RC4): as
    /// [`give_back_now`](Self::give_back_now), but by the committed prefix, not the touched mark —
    /// the pages above the marks were committed and never touched —; the marks lowered to `from`,
    /// the words and time in the pause's note, the call counted with the charge's give-backs.
    /// Answers the words given back.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    fn cut_charge(&self, state: &mut RuleState, i: usize, from: usize) -> usize {
        let started = Instant::now();
        let space = &self.spaces[i];
        debug_assert!(
            from >= space.top(),
            "a give-back above the bump pointer alone"
        );
        // SAFETY: `give_back_now`'s argument: the words `from..` of semispace `i` lie above its
        // bump pointer (asserted above in the debug builds; `charge::cuts` and
        // `charge::copy_cuts` never cut below a floor, the bump pointer or more); inside the pause
        // no mutator runs, the round's leader cancelled and joined the work between rounds before
        // it opened the round (`Heap::lead`), no view of these words outlives the collection's own
        // operations — at a copy's start none is made yet, at the rule step they have ended —,
        // and nothing stores into, carves or commits them until a carve or a copy takes them
        // again after this call, committing first. The heap's drop cannot run while its leader
        // holds a handle.
        let words = unsafe { space.give_back(from, usize::MAX) };
        let ns = started.elapsed().as_nanos() as u64;
        self.copiers.background().note_given_back(words);
        let touched = state.touched[i];
        if touched > from {
            state.given[i] = Some(match state.given[i] {
                Some((lo, hi)) => (lo.min(from), hi.max(touched)),
                None => (from, touched),
            });
        }
        state.touched[i] = touched.min(from);
        state.touch_planned[i] = state.touch_planned[i].min(from);
        state.given_now.0 += words;
        state.given_now.1 += ns;
        state.charge_cuts.0 += 1;
        state.charge_cuts.1 += words;
        words
    }

    /// **The check at the rule step** (ADR-034 C.6; the administrator's decision D124, slice
    /// WS-RC4), the last of `rule_after`'s pages, on Windows' reservation arm under a ceiling:
    /// the *planned* charge — the idle semispace's commit or its planned touch ahead, the active
    /// one's commit or its need (the threshold's index, and the round's request with the chunk and
    /// the commit step its carve may take, within the allocation's limit `limit`), and the side
    /// tables' commit, or their share of the index while the heap compacts (`tables`
    /// `Some(true)`), none where the pause gives them back (`None`) — brought within the ceiling
    /// by `charge::cuts`' ladder, the excess alone given back, the idle semispace's planned touch
    /// clipped where the ladder cut below it. Below the ceiling: no call. Answers the charge at the
    /// pause's peak — what the copy's commit ahead found, or what the pause holds now, whichever is
    /// more — and after the cuts, for the statistics and `gc-log`; `None` without a ceiling.
    #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
    fn fit_charge(
        &self,
        state: &mut RuleState,
        r: &Readings<'_>,
        [idle, active]: [usize; 2],
        [index, keep, limit]: [usize; 3],
        tables: Option<bool>,
    ) -> Option<(usize, usize)> {
        let seen = std::mem::take(&mut state.charge_seen);
        let ceiling = self.charge_ceiling()?;
        // The frozen region's commit, counted once and never cut (slice WS-FC2): with the side
        // tables' in the ladder's `side`, which it never cuts.
        let region = self.region_committed_words();
        let held = self.spaces[0].committed_words() + self.spaces[1].committed_words() + region;
        let peak = seen.max(held + r.side_committed);
        let side_now = tables.map_or(0, |_| r.side_committed);
        let side = match tables {
            Some(true) => side_now.max(side_table_words(&self.config, index)),
            _ => side_now,
        } + region;
        // The round's request is carved at the top after this step (the review's n8), in a chunk
        // of at least a mutator chunk's words, its commit a step beyond within the limit.
        let floor = r.top.saturating_add(r.request);
        let request_end = if r.request == 0 {
            floor
        } else {
            r.top
                .saturating_add(r.request.max(crate::space::CHUNK_WORDS))
                .saturating_add(crate::space::COMMIT_STEP_WORDS)
                .min(limit)
                .max(floor)
        };
        let marked = |i: usize| state.touched[i].max(state.touch_planned[i]);
        let spaces = [
            crate::charge::Semispace {
                committed: self.spaces[idle].committed_words(),
                marked: marked(idle),
                need: state.touch_planned[idle],
                floor: self.spaces[idle].top(),
                keep,
            },
            crate::charge::Semispace {
                committed: self.spaces[active].committed_words(),
                marked: marked(active),
                need: index.max(request_end),
                floor,
                keep,
            },
        ];
        let cuts = crate::charge::cuts(spaces, side, ceiling);
        for (k, i) in [idle, active].into_iter().enumerate() {
            if let Some(from) = cuts.from[k] {
                self.cut_charge(state, i, from);
            }
        }
        // The idle semispace's touch ahead clipped where the ladder cut below it.
        if let Some(to) = cuts.idle_touch {
            state.touch_planned[idle] = state.touch_planned[idle].min(to);
            if let Some(task) = state.pending.as_mut() {
                for step in task
                    .iter_mut()
                    .filter(|step| step.chore == Chore::Touch && step.index == idle)
                {
                    step.to = step.to.min(to);
                    step.from = step.from.min(step.to);
                }
            }
        }
        let after =
            self.spaces[0].committed_words() + self.spaces[1].committed_words() + side_now + region;
        debug_assert!(
            after <= cuts.planned,
            "the cuts' charge is the planned one's at most"
        );
        Some((peak, after))
    }

    /// The most threads a collection copies with now, the leader included (ADR-032 B, D.4; slice
    /// WS-E10.2): the start's count — the count-up's knee, `--gc-threads`' count, one under the
    /// reference executor with a Level 0 form ([`HeapConfig::copy_threads`]) — until
    /// [`crate::WorldStop::set_copy_threads`] sets another. 0 only in the oracle's builds, the
    /// serial copy.
    pub fn copy_threads(&self) -> u32 {
        self.rule.settings.copy_threads.load(Ordering::Acquire)
    }

    /// V₀ in force in words (ADR-032 D.4; [`HeapConfig::copy_break_even_words`]): the count-up's,
    /// 0 without one and once the copy threads were set at run time to another count than the
    /// start's — every collection then copies with [`copy_threads`](Self::copy_threads), as under
    /// `--gc-threads`.
    pub fn copy_break_even_words(&self) -> usize {
        self.rule.settings.break_even_words.load(Ordering::Acquire)
    }

    /// Which full collections compact now (ADR-034 B.1; slice WS-E10.2): the start's
    /// [`HeapConfig::compaction`] until [`crate::WorldStop::set_compaction`] sets another.
    pub fn compaction(&self) -> Compaction {
        Compaction::from_code(self.rule.settings.compaction.load(Ordering::Acquire))
    }

    /// Whether `auto` has switched (ADR-034 B.2): its pages a compacting heap's since a pause that
    /// placed the threshold, or the live words and a request, past the copying bound, until a
    /// return. A diagnostic (`RuntimeDiagnostics heap`; slice WS-E10.2).
    pub fn is_switched(&self) -> bool {
        lock(&self.rule.state).switched
    }

    /// The words both semispaces have had touched or are planned to be touched ahead, as the
    /// heap's marks hold them (ADR-032 E.8's unit, B.2's test's reading; slice WS-E10.2, the
    /// review's n5): what each copy, carve and touch ahead reached, lowered by every give-back,
    /// and the work between rounds' plans, which B.2's test counts as touched — the active
    /// semispace's at least its carved words. Without the side tables (`RuntimeDiagnostics
    /// compactions`' `sideTableWords`). A diagnostic (`RuntimeDiagnostics heap`), read under the
    /// rule's lock and never folding: the work between rounds may run meanwhile.
    pub fn touched_words(&self) -> usize {
        let state = lock(&self.rule.state);
        let a = self.active.load(Ordering::Acquire);
        state.touched[a]
            .max(state.touch_planned[a])
            .max(self.spaces[a].top())
            .saturating_add(state.touched[1 - a].max(state.touch_planned[1 - a]))
    }

    /// The idle semispace's touched or planned words, as the heap's marks hold them (E.3's marks;
    /// [`touched_words`](Self::touched_words)'s other half): what a requested compaction gives
    /// back first (ADR-034 B.4), the idle trigger's memory backstop's reading (ADR-032 E.10;
    /// slice WS-K92, `crate::idle`). Read under the rule's lock, never folding.
    pub(crate) fn idle_touched_words(&self) -> usize {
        let state = lock(&self.rule.state);
        let idle = 1 - self.active.load(Ordering::Acquire);
        state.touched[idle].max(state.touch_planned[idle])
    }

    /// The most copy threads a run-time setting takes (slice WS-E10.2, the review's m2): the
    /// processors the process may use less one (`available_parallelism`, a cgroup's quota
    /// honoured), at least one, at most [`MAX_COPY_THREADS`]. The start's count, `--gc-threads`'
    /// 1 to 4 096, keeps its range: setting it again is always taken.
    pub fn copy_threads_maximum(&self) -> u32 {
        copy_threads_maximum()
    }

    /// Sets the copy threads at run time (ADR-032 B, D.4 as amended by slice WS-E10.2), the world
    /// stopped by the caller ([`crate::WorldStop::set_copy_threads`]): `--gc-threads N`'s meaning
    /// — every collection copies with at most `threads`, V₀'s rule off — from the next collection
    /// on, never inside one, since a collection is a round of the same handshake; the start's
    /// count again brings the start's V₀ back, the count-up's result in force as at the start.
    /// The copying bound counts the next copy's tails, a lane chunk a thread, so `auto`'s switch
    /// is decided again ([`redecide_switch`](Self::redecide_switch); the review's n1). Answers
    /// the count it replaced. Refused, before any change: a count of 0 or above
    /// [`copy_threads_maximum`](Self::copy_threads_maximum) but the start's; the reference
    /// executor with a Level 0 form, where every copy stays at one thread so that a seed repeats
    /// (ADR-032 question 2's scope, `HeapConfig::serial_copies`); the oracle's serial copy (a
    /// start's count 0, the test builds alone).
    pub(crate) fn set_copy_threads_stopped(&self, threads: u32) -> Result<u32, SettingRefused> {
        let most = self.copy_threads_maximum();
        if threads == 0 || (threads > most && threads != self.config.copy_threads) {
            return Err(SettingRefused::CopyThreadsOutOfRange { threads, most });
        }
        if self.config.serial_copies {
            return Err(SettingRefused::SerialCopies);
        }
        if self.config.copy_threads == 0 {
            return Err(SettingRefused::SerialOracle);
        }
        let settings = &self.rule.settings;
        let previous = settings.copy_threads.swap(threads, Ordering::AcqRel);
        // The start's count again brings the start's V₀ back: the count-up's result in force.
        let break_even = if threads == self.config.copy_threads {
            self.config.copy_break_even_words
        } else {
            0
        };
        settings
            .break_even_words
            .store(break_even, Ordering::Release);
        let mut state = lock(&self.rule.state);
        let switched_now = self.redecide_switch(&mut state);
        drop(state);
        if switched_now {
            lock(&self.stats).compaction_switches += 1;
        }
        Ok(previous)
    }

    /// Sets the compaction setting at run time (ADR-034 B.1 as amended by slice WS-E10.2), the
    /// world stopped by the caller ([`crate::WorldStop::set_compaction`]): the next collection
    /// reads it from its start — its method (B.1, B.2's test under `auto`), its rule step's bound
    /// and pages —, never a pause that has begun. Answers the setting it replaced.
    ///
    /// **`auto` and `always`**, both ways, from any setting; `auto`'s switch is then decided
    /// again by the one rule both setters share ([`redecide_switch`](Self::redecide_switch)).
    ///
    /// **`never`** where the heap holds what `never` from the start would hold (the review's m3):
    /// refused while `auto` has switched, where the ceiling is below twice the live words (C.3's
    /// rule at the start, read at the live words of now), where the threshold lies past `never`'s
    /// bound, half the ceiling (a heap under `always` that grew past it), and where a semispace's
    /// touched or planned pages lie past what `never` holds, its bound and a copy's tails (pages a
    /// compaction touched). A fixed heap and a heap without a ceiling take `never` at once (their
    /// bound is the copy's).
    pub(crate) fn set_compaction_stopped(
        &self,
        setting: Compaction,
    ) -> Result<Compaction, SettingRefused> {
        let previous = self.compaction();
        if setting == previous {
            return Ok(previous);
        }
        let live = self.live.load(Ordering::Acquire);
        let capacity = self.capacity_words();
        let tails = self.threshold_words().saturating_sub(capacity);
        let mut state = lock(&self.rule.state);
        if setting == Compaction::Never {
            if state.switched {
                return Err(SettingRefused::Switched);
            }
            if let (None, Some(ceiling)) = (self.config.fixed_words, self.config.ceiling_words) {
                // ADR-033 stage C (G.2): the frozen region's words count once against it.
                let ceiling = ceiling.saturating_sub(self.region_words());
                if live.saturating_mul(2) > ceiling {
                    return Err(SettingRefused::CeilingBelowTwiceLive {
                        ceiling_words: ceiling,
                        live_words: live,
                    });
                }
                // `never`'s bound, C/2 (ADR-032 E.8), and what a semispace holds under it: the
                // bound, the last copy's tails and the next copy's.
                let bound = self.held_config().bound_words();
                if capacity > bound {
                    return Err(SettingRefused::PastNeverBound {
                        threshold_words: capacity,
                        bound_words: bound,
                    });
                }
                let holds = bound
                    .saturating_add(tails)
                    .saturating_add(self.next_copy_tails(live));
                let a = self.active.load(Ordering::Acquire);
                let touched = state.touched[a]
                    .max(state.touch_planned[a])
                    .max(self.spaces[a].top())
                    .max(state.touched[1 - a].max(state.touch_planned[1 - a]));
                if touched > holds {
                    return Err(SettingRefused::TouchedPages {
                        touched_words: touched,
                        holds_words: holds,
                    });
                }
            }
        }
        self.rule
            .settings
            .compaction
            .store(setting.code(), Ordering::Release);
        let switched_now = self.redecide_switch(&mut state);
        drop(state);
        if switched_now {
            lock(&self.stats).compaction_switches += 1;
        }
        Ok(previous)
    }

    /// `auto`'s switch decided again after a setting changed (slice WS-E10.2; the review's M1 and
    /// n1), by the one rule both setters share, the world stopped: under `auto` with a ceiling
    /// and no fixed heap the heap is switched where its logical threshold, its carved words, or
    /// its active semispace's touched or planned pages lie past the copying bound — pages a
    /// copying heap's could not hold, as a heap loaded so (B.2, the review's n1 of WS-RC2) —, and
    /// that switch is answered, to be counted in `switches`. A switched heap stays switched: it
    /// leaves the switch only by B.2's return, inside a pause, where its pages above the threshold
    /// are given back (C.5). Under `always` and `never` the heap is not switched: `always`
    /// compacts from the start, its pages a compacting heap's, so entering it ends a switch with
    /// no return counted; `never` takes no switched heap.
    fn redecide_switch(&self, state: &mut RuleState) -> bool {
        if self.compaction() != Compaction::Auto {
            state.switched = false;
            return false;
        }
        if !self.tests_the_copy() {
            return false;
        }
        let live = self.live.load(Ordering::Acquire);
        let capacity = self.capacity_words();
        let copying = self.copying_bound(self.threshold_words().saturating_sub(capacity), live);
        let a = self.active.load(Ordering::Acquire);
        let past = capacity > copying
            || self.spaces[a].top() >= copying
            || state.touched[a].max(state.touch_planned[a]) >= copying;
        let switched_now = past && !state.switched;
        state.switched |= past;
        switched_now
    }

    /// Gives back, inside a collection's pause, the touched pages of semispace `i` from word `from`
    /// on (ADR-034 B.2's switch, B.4's requested compaction, C.5's shrink while the heap compacts):
    /// its mark lowered to `from`, the words noted as given back (taken back before a carve or a
    /// copy uses them again, by the work between rounds) and in the pause's note for `gc-log`.
    /// `from` lies at or above the semispace's bump pointer — the idle semispace's is 0, reset
    /// after a copy or never carved; the active one's is the compaction's or the copy's top, which
    /// the threshold and its tails lie above —, and the round's leader cancelled and joined the
    /// work between rounds before the round opened.
    fn give_back_now(&self, state: &mut RuleState, i: usize, from: usize) {
        let touched = state.touched[i];
        if touched <= from {
            state.touch_planned[i] = state.touch_planned[i].min(from);
            return;
        }
        let started = Instant::now();
        let space = &self.spaces[i];
        debug_assert!(
            from >= space.top(),
            "a give-back above the bump pointer alone"
        );
        // SAFETY: the words `from..` of semispace `i` lie above its bump pointer (the caller's
        // contract, asserted above in the debug builds): inside the pause no mutator runs, the
        // round's leader cancelled and joined the work between rounds before it opened the round
        // (`Heap::lead`), no view of these words outlives the collection's own operations, which
        // have ended, and nothing stores into, carves or commits them until a carve or a copy
        // takes them again after the round (on the reservation's arm, which commits first). The
        // heap's drop cannot run while its leader holds a handle.
        let words = unsafe { space.give_back(from, touched) };
        self.copiers.background().note_given_back(words);
        state.touched[i] = from;
        state.touch_planned[i] = state.touch_planned[i].min(from);
        state.given[i] = Some(match state.given[i] {
            Some((lo, hi)) => (lo.min(from), hi.max(touched)),
            None => (from, touched),
        });
        state.given_now.0 += words;
        state.given_now.1 += started.elapsed().as_nanos() as u64;
    }

    /// B.4: a requested compaction gives the idle semispace's pages back in its pause before the
    /// side tables are touched, so that the heap stays within its ceiling.
    pub(crate) fn give_back_idle(&self) {
        let mut state = lock(&self.rule.state);
        self.fold_done(&mut state);
        let idle = 1 - self.active.load(Ordering::Acquire);
        self.give_back_now(&mut state, idle, 0);
    }

    /// Folds what the last task between rounds did into the marks (the review's m2 of slice
    /// WS-R1P.3): its steps' records, final since this round's leader cancelled and joined it.
    fn fold_done(&self, state: &mut RuleState) {
        for done in self.copiers.background().take_done() {
            let i = done.index;
            match done.chore {
                Chore::Touch => state.touched[i] = state.touched[i].max(done.reached),
                Chore::GiveBack if done.reached < done.to => {
                    state.touched[i] = state.touched[i].min(done.reached);
                    state.touch_planned[i] = state.touch_planned[i].min(done.reached);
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
                Chore::TouchSide => state.side_touched = state.side_touched.max(done.reached),
                _ => {}
            }
        }
    }

    /// The heap rule after a collection (ADR-032 E; `crate::rule`; ADR-034 B, C): its readings —
    /// the cause, the method, the live words, the words carved since the last collection (the
    /// from-space's top at the start less the last collection's top), the pause and the mutators'
    /// time since the last collection's end on the heap's clock — give the budget B, and the
    /// answer places the logical threshold L + B under the bound in force; under a fixed heap B is
    /// the fixed heap less L (E.8). With [`HeapConfig::pages`](crate::HeapConfig::pages) it also
    /// leaves the round's work between rounds for the leader to post
    /// ([`SharedHeap::post_pages`]).
    ///
    /// **The bound** (ADR-034 B.1, B.3; the administrator's decision D116, slice WS-RC2d): `never`
    /// C/2; `auto` and `always` C′ from the start, so that E's rule places the threshold of a heap
    /// whose live words lie between C/4 and C/2 at its floor of twice them, past C/2, where the
    /// copying bound squeezed its budget before D116. After a refusal of the side tables the round
    /// keeps the copying bound ([`copying_bound`](Self::copying_bound)) and makes no switch (C.4,
    /// the integrator's ruling on the review's m1).
    ///
    /// **The method the heap is in, `auto`'s switch and return** (B.2, C.2, C.5): the copying bound
    /// bounds no threshold of `auto`'s any more, it divides its pages. **The switch**: the pause
    /// that places E's threshold past the copying bound, or whose live words and `request`, the
    /// words of the request that led the round (0 for a requested collection), pass it and fit
    /// under C′; from it the heap compacts, its pages a compacting heap's. **The return**: a
    /// collection that copied, B.2's test passed, with E's threshold and the round's request within
    /// the copying bound (the review's M2), after which the idle semispace is touched ahead again.
    /// A request past C′ is out of memory, the heap staying as it is. ĉ is the compaction's while
    /// the heap compacts — under `always`, and under `auto` from the pause after a switch by the
    /// threshold, from the pause itself after one by the request — and the copy's otherwise (C.2).
    ///
    /// **Pages** (C.5): while the heap copies, ADR-032's work between rounds
    /// ([`plan_pages`](Self::plan_pages)); while it compacts, its idle semispace given back in
    /// every pause (the switch's, a copy's while it compacts; the review's M1), no touch ahead of
    /// it, E.3's give-back after a shrink — and since D113, while `auto` has switched the heap, in
    /// every pause whose threshold lies within the copying bound — applied inside the pause to
    /// both semispaces above the new threshold and its tails, and the side tables touched ahead
    /// between rounds as the threshold grows; the side tables held while the heap compacts alone,
    /// given back by the caller (`drop_side`) after any collection that leaves it copying (the
    /// review's M4); after a requested compaction the active semispace's pages above the
    /// threshold and its tails given back in the pause and the side tables after it (B.4),
    /// nothing planned.
    ///
    /// **The nursery knob** (measuring builds `gc-log` and `gc-census`; ADR-033 D.2, A.8; slice
    /// WS-Z1; `crate::nursery`): with `MANYTALK_GC_NURSERY` set, B is B_Y = max(N_Y, U) whatever
    /// the rule or a fixed heap says, `labelled` being U, the words of labelled objects this
    /// collection copied; the bound still last.
    pub(crate) fn rule_after(&self, r: Readings<'_>) -> Placed {
        let mut state = lock(&self.rule.state);
        self.fold_done(&mut state);
        // C.6 (WS-RC4's review, m1): the charge as the rule step finds it, before the give-backs
        // below — the switch's, a compacting heap's idle semispace, the return's, a requested
        // compaction's —, for the pause's peak: a copy's from-space is in it here.
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        if self.charge_ceiling().is_some() {
            let held = self.spaces[0].committed_words()
                + self.spaces[1].committed_words()
                + r.side_committed
                + self.region_committed_words();
            state.charge_seen = state.charge_seen.max(held);
        }
        let carved = r.carved_to.saturating_sub(state.last_top);
        let mutator = match self.config.clock {
            RuleClock::Off => 0.0,
            RuleClock::Wall => r
                .started
                .saturating_duration_since(state.last_end)
                .as_secs_f64(),
            // E.7: the steps the executor added at its quanta's ends since the last collection.
            RuleClock::Steps => self.rule.steps.swap(0, Ordering::Relaxed) as f64,
        };
        let reading = Reading {
            kind: r.cause.kind(),
            method: r.method,
            live: r.live,
            carved,
            pause: r.pause.as_secs_f64(),
            mutator,
        };
        // The semispaces after it: a copy flips, a compaction does not.
        let (active, idle) = match r.method {
            Method::Copy => (1 - r.from_i, r.from_i),
            Method::Compact => (r.from_i, 1 - r.from_i),
        };
        // What each semispace has had touched (ADR-032 E.8's unit; B.2's test reads it): the
        // collection's top and the words carved in the semispace it read.
        state.touched[active] = state.touched[active].max(r.top);
        state.touched[r.from_i] = state.touched[r.from_i].max(r.carved_to);
        if r.side.is_some() {
            state.side_touched = state.side_touched.max(r.carved_to);
        }
        let setting = self.compaction();
        let tails = r.top.saturating_sub(r.live);
        let copying = self.copying_bound(tails, r.live);
        let compacting = self.compacting_bound();
        // C.4 (the integrator's ruling on the review's m1): after a refusal of the side tables the
        // round keeps the copying bound and makes no switch.
        let refused = std::mem::take(&mut state.refused);
        // B.1, B.3 (D116): C′ from the start under `auto` and `always`, `never`'s C/2.
        let bound = if refused || !setting.bound_is_compacting() {
            copying
        } else {
            compacting
        };
        // B.2's switch by the request, in this pause: the live words and the request that led the
        // round past the copying bound, within C′ (`auto` alone: `always` compacts from the start).
        let auto = !refused && self.tests_the_copy();
        let needed = r.live.saturating_add(r.request);
        let by_request = auto && !state.switched && needed > copying && needed <= compacting;
        // C.2: ĉ the compaction's while the heap compacts.
        let mode = if !refused && (setting == Compaction::Always || state.switched || by_request) {
            Method::Compact
        } else {
            Method::Copy
        };
        // ADR-033 stage C (G.2): a fixed heap less the frozen region's words.
        let fixed_words = self
            .config
            .fixed_words
            .map(|f| f.saturating_sub(self.region_words()));
        let decision = match fixed_words {
            Some(fixed) => Decision {
                budget: fixed.saturating_sub(r.live),
                grew: false,
                shrank: false,
            },
            // `gc-log` traces the program's collections' steps, not the count-up's (slice WS-K41).
            None => {
                state
                    .rule
                    .after_in(reading, bound, mode, !matches!(r.cause, Cause::CountUp(_)))
            }
        };
        // ADR-033 D.2 (measuring builds): the nursery knob's spacing replaces the budget.
        #[cfg(any(feature = "gc-log", feature = "gc-census"))]
        let decision = match crate::nursery::budget(r.labelled).filter(|_| r.method == Method::Copy)
        {
            Some(budget) => Decision {
                budget: budget.min(bound.saturating_sub(r.live)),
                grew: false,
                shrank: false,
            },
            None => decision,
        };
        let capacity = r.live.saturating_add(decision.budget);
        // B.2's switch (D116): the pause that places E's threshold past the copying bound, or the
        // request's.
        let switched_now = auto && !state.switched && (by_request || capacity > copying);
        if switched_now {
            state.switched = true;
        }
        // B.2's return: a collection that copied, its test passed, with E's threshold within the
        // copying bound (E's shrink brings it there, D94, or the live words' fall alone) — and the
        // round's request with the live words, so that the round ends with room for it (the
        // review's M2) —; the rule's ĉ is the copy's from here.
        let returned = state.switched
            && !switched_now
            && r.method == Method::Copy
            && capacity <= copying
            && needed <= copying;
        if returned {
            state.switched = false;
        }
        let compacting_mode = !refused && (setting == Compaction::Always || state.switched);
        let max = self.config.max_words;
        let index = capacity.saturating_add(tails).min(max);
        let keep = index.saturating_add(self.copy_tails()).min(max);
        // C.5 (the review's M1): while the heap compacts, its idle semispace holds no touched page
        // — given back inside the pause of the switch and of every copy while it compacts (its
        // from-space: B.2's test passed while switched, a save's under `always`), so that a
        // threshold up to C′ and its side tables stay within the ceiling.
        // And in a round whose side tables were refused (C.4; the re-check's m5): its copy's
        // from-space, the old active semispace, touched up to C′ when the heap was switched, is
        // given back in the same pause, the copy past the ceiling for that pause alone.
        if compacting_mode || refused {
            self.give_back_now(&mut state, idle, 0);
        }
        // B.2's return, C.5 (the review of WS-RC2d's M1): the pause that returns gives both
        // semispaces' pages above the threshold and its tails back, as D113's give-back does while
        // the heap compacts. A return by an early copy — a requested collection, or the first
        // full one after the live words dropped, its test passing on a small carved range — leaves
        // the old active semispace, carved up to a threshold past the copying bound, as the idle
        // one; ADR-032's pages would keep it touched above the new threshold (E.3 gives back only
        // after a shrink), the heap over its ceiling and every later full collection failing
        // B.2's test. Above the threshold and its tails both semispaces lie above their bump
        // pointers: the idle one's is 0, the active one's the copy's top, within the threshold's
        // index; the round's leading request keeps its words (the review's n8).
        if returned {
            self.give_back_now(
                &mut state,
                active,
                keep.max(r.top.saturating_add(r.request)),
            );
            self.give_back_now(&mut state, idle, keep);
            state.hwm = index;
        }
        // The side tables are held while the heap compacts alone (C.5; the review's M4): given
        // back on the return, after a requested compaction, and after any collection that leaves
        // the heap copying — a compaction B.2's test chose with no switch, a round whose tables
        // were refused.
        let mut drop_side = !compacting_mode && (r.side.is_some() || state.side_touched > 0);
        if r.cause == Cause::Compacting && r.method == Method::Compact {
            // B.4: the active semispace's pages above the threshold and its tails given back in
            // the pause, the side tables' after it; no touch ahead until the next collection.
            self.give_back_now(&mut state, active, keep);
            state.hwm = index;
            drop_side = true;
        } else if refused {
            state.hwm = state.hwm.max(index);
        } else if compacting_mode {
            // D113: `auto`'s switched heap alone, the one that returns; `always` compacts from
            // the start and never returns.
            let within = state.switched && capacity <= copying;
            self.plan_compacting_pages(
                &mut state,
                &r,
                active,
                idle,
                index,
                keep,
                decision.shrank,
                within,
            );
        } else if self.config.pages {
            // ADR-032 F item 3 as amended (the administrator's decision D138; slice WS-FC6): the
            // live words' growth since the last collection is expected again after a full-space
            // collection alone. A requested one — a program's `collectGarbage`, a save's, the
            // count-up's, a requested compaction's copy under `never`, a re-form's
            // (`collectCodeGarbage`) — falls where the program
            // asked, not where its growth led, so its touch-ahead reaches the live words and the
            // tails (ADR-033 H.5's second effect, read by slice WS-FC5).
            let growth = match r.cause.kind() {
                Kind::Full => r.live.saturating_sub(state.last_live),
                Kind::Requested => 0,
            };
            self.plan_pages(
                &mut state,
                active,
                idle,
                r.live,
                growth,
                index,
                keep,
                decision.shrank,
            );
        } else {
            state.hwm = state.hwm.max(index);
        }
        if drop_side {
            state.side_touched = 0;
        }
        // C.6 (the administrator's decision D124; slice WS-RC4): on Windows' reservation arm the
        // planned charge within the ceiling, its excess alone given back in this pause, after the
        // pages above are planned; the side tables counted as given back where the caller gives
        // them back next.
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        let (charge, charge_cuts) = {
            let limit = bound.saturating_add(tails).min(max);
            let tables = (!drop_side).then_some(compacting_mode);
            let charge =
                self.fit_charge(&mut state, &r, [idle, active], [index, keep, limit], tables);
            (charge, std::mem::take(&mut state.charge_cuts))
        };
        #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
        let (charge, charge_cuts) = (None, (0, 0));
        state.last_top = r.top;
        state.last_live = r.live;
        state.last_end = Instant::now();
        let given_back = std::mem::take(&mut state.given_now);
        Placed {
            capacity,
            bound,
            switched: switched_now,
            returned,
            drop_side,
            side_words: side_table_words(&self.config, state.side_touched),
            given_back,
            charge,
            charge_cuts,
        }
    }

    /// The copy's chunk tails a collection may leave, as the work between rounds estimates them: a
    /// copy chunk for each copying thread and one more for the labels (ADR-032 A.4).
    fn copy_tails(&self) -> usize {
        (self.collection_threads(Cause::Full) + 1)
            .saturating_mul(crate::space::copy_chunk_words_for(self.config.max_words))
    }

    /// Plans the collection's work between rounds while the heap copies (ADR-032 E.3, F item 3;
    /// `crate::background`), the semispace `idle` — reset, the idle one until the next collection —
    /// its object, `live` the live words this collection read, `growth` the growth of them the
    /// next copy is expected to add, `index` the threshold's index and `keep` it with the copy's
    /// tails:
    ///
    /// - after a shrink (`shrank`) that lowers the threshold's high-water mark by a quarter and
    ///   64 MiB, its pages above the threshold and the copy's tails are given back, and the other
    ///   semispace's after the next flip;
    /// - otherwise, when the next copy is expected to reach 1 MiB or more past what the semispace
    ///   has had touched — the live words, their `growth` and the tails, at most the threshold —,
    ///   it is touched up to there, its given-back pages there taken back first. The growth is
    ///   the live words' since the last collection after a full-space collection, none after a
    ///   requested one (F item 3 as amended by the administrator's decision D138; slice WS-FC6;
    ///   [`rule_after`](Self::rule_after)).
    ///
    /// The active semispace's given-back pages below the threshold and its tails — which this copy
    /// may have written, and its mutators will carve — are taken back first.
    ///
    /// What a semispace has had touched, and what of it is given back, are marks per semispace,
    /// kept by what was done, not by what was planned (the review's m2): the highest top a copy or
    /// the mutators reached and how far a touch got, lowered by how far a give-back got; a
    /// take-back clears what it reached. The steps' records are read at the next collection, after
    /// its leader cancelled and joined the task ([`fold_done`](Self::fold_done)).
    #[allow(clippy::too_many_arguments)]
    fn plan_pages(
        &self,
        state: &mut RuleState,
        active: usize,
        idle: usize,
        live: usize,
        growth: usize,
        index: usize,
        keep: usize,
        shrank: bool,
    ) {
        let tails = keep.saturating_sub(index);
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
            let grown = live.saturating_add(growth).saturating_add(tails);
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
                state.touch_planned[idle] = state.touch_planned[idle].max(expected);
            }
        }
        state.pending = (!task.is_empty()).then_some(task);
    }

    /// The pages of a collection while the heap compacts (ADR-034 C.5; slice WS-RC2): no touch
    /// ahead of the idle semispace; after a shrink that lowers the threshold's high-water mark by
    /// a quarter and 64 MiB (E.3's trigger) both semispaces' pages above the new threshold and its
    /// tails given back inside the pause — mutators carve the active semispace between rounds, so
    /// E.3's background give-back, whose argument needs a semispace no view lends, does not apply
    /// to it —; the active semispace's given-back pages below them taken back between rounds; and
    /// after a compaction the side tables touched ahead between rounds up to the threshold's
    /// index, their first touch paid in the first compaction.
    ///
    /// **And, while `auto` has switched the heap, in every pause whose E threshold lies within the
    /// copying bound** (`within`; the owner's decision D113, slice WS-RC2b): the same give-back,
    /// with no number of its own, so that B.2's test, which reads the active semispace's touched
    /// pages, can pass and the heap return without waiting for E's budget to shrink — a budget held
    /// at C′ less the held live words, already E's target once they drop, never shrinks (WS-P10.1's
    /// smoke at `--heap-limit 768M`), nor can a threshold under a ceiling below about 256 MiB fall
    /// by E.3's 64 MiB. Above the threshold and its tails the active semispace is above its bump
    /// pointer (the compaction's top is its live words, a copy's its live words and tails, both
    /// within the threshold's index). Either give-back keeps the words of the request that led the
    /// round, which its leader carves from the bump pointer in the same round, before the workers'
    /// release, up to C′ and its tails (the review's n8): from the larger of the threshold's index
    /// with its tails and the top with that request. Once given back, the mutators carve below the
    /// index, so a later pause finds nothing more to give back until the threshold rises.
    #[allow(clippy::too_many_arguments)]
    fn plan_compacting_pages(
        &self,
        state: &mut RuleState,
        r: &Readings<'_>,
        active: usize,
        idle: usize,
        index: usize,
        keep: usize,
        shrank: bool,
        within: bool,
    ) {
        let lowered = state.hwm.saturating_sub(index);
        let shrunk = shrank && lowered >= (state.hwm / GIVE_BACK_SHARE).max(min_give_back_words());
        if shrunk || within {
            // The review's n8: never the words the round's leading request is carved onto next, in
            // this same round, from the bump pointer (`reserve_after_collecting`).
            self.give_back_now(state, active, keep.max(r.top.saturating_add(r.request)));
            self.give_back_now(state, idle, keep);
            state.hwm = index;
        } else {
            state.hwm = state.hwm.max(index);
        }
        let mut task = Task::new();
        if self.config.pages {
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
            if let Some(side) = r.side {
                let expected = index.min(side.words());
                let from = state.side_touched;
                if expected >= from.saturating_add(MIN_TOUCH_WORDS) {
                    task.push(Step::side(side, from, expected));
                }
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
    /// below, ADR-034 question 7); otherwise the count in force k
    /// ([`copy_threads`](Self::copy_threads): `HeapConfig::copy_threads` until a run-time setting,
    /// slice WS-E10.2), at least one and at most [`MAX_COPY_THREADS`], and with a break-even volume
    /// V₀ in force ([`copy_break_even_words`](Self::copy_break_even_words); slice WS-R1P.4) one
    /// thread while the last copy's live words L lie below V₀ and min(k, ⌊L ÷ V₀⌋) above it — L the
    /// image's at the first collection, an exact count (C.3), so the count follows the program and
    /// not the layout; without the symbol table's array ([`note_live`](Self::note_live)).
    pub(crate) fn collection_threads(&self, cause: Cause) -> usize {
        match cause {
            Cause::Save => 1,
            Cause::CountUp(threads) => threads.clamp(1, MAX_COPY_THREADS as usize),
            Cause::Full
            | Cause::Requested
            | Cause::Compacting
            | Cause::CodeGarbage
            | Cause::Reshape => {
                // ADR-034 A.8, question 7 (slice WS-RC1): where every copy runs at one thread (the
                // reference executor with a Level 0 form), a compaction still takes the
                // collection's threads, its layout the same at any count.
                if self.config.serial_copies && !self.compacts(cause) {
                    return 1;
                }
                let k = self.copy_threads().clamp(1, MAX_COPY_THREADS) as usize;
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
                            self.copy_break_even_words(),
                            self.counted.load(Ordering::Acquire),
                            labelled,
                        )
                        .clamp(1, MAX_COPY_THREADS as usize)
                };
                crate::count_up::per_collection_threads(
                    k,
                    self.copy_break_even_words(),
                    self.counted.load(Ordering::Acquire),
                )
            }
        }
    }

    /// The live words a collection or the load read, noted inside the stop once its space is the
    /// heap's: `live`, which the heap rule, the copy chunks and the statistics read, and the words
    /// the next collection's threads are counted from (ADR-032 D.4 as amended by slice WS-S3c),
    /// `live` without the symbol table's array. V₀ is the least copy two threads did faster than
    /// one, and no thread copies that array (ADR-038 H (d)): the pass settles its slots, shared by
    /// a rule of its own ([`SymbolPass::ranges`]). At four to eight slots a Symbol it would ask for
    /// threads that find nothing to copy.
    pub(crate) fn note_live(&self, live: usize) {
        let space = self.active_space().view();
        let array = SymbolTable::find(space, self.image_root(), self.nil())
            .map_or(0, |table| table.words(space));
        self.counted
            .store(live.saturating_sub(array), Ordering::Release);
        self.live.store(live, Ordering::Release);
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
        let knee = self.copy_threads().clamp(1, MAX_COPY_THREADS) as usize;
        let mut probe = lock(&self.probe);
        if !probe.is_on() {
            return (None, false);
        }
        let passed = probe.passed();
        let reading = probe.after(knee, self.copy_break_even_words(), seen);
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
        let knee = self.copy_threads().clamp(1, MAX_COPY_THREADS) as usize;
        let wanted = lock(&self.probe).wanted(
            knee,
            self.copy_break_even_words(),
            self.counted.load(Ordering::Acquire),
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
    ///
    /// **Copy or compaction** (ADR-034 B.1, B.2; slices WS-RC1, WS-RC2): the leader decides at the
    /// start, before anything moves ([`method_for`](Self::method_for)) — under `auto`, the default,
    /// B.2's test in touched pages —, and a compaction runs in the copy's place
    /// (`crate::compact`), the copy only where its side tables are refused (C.4). `request` is the
    /// words of the allocation that led the round (B.2's switch; 0 for a requested collection).
    pub(crate) fn collect_world(
        &self,
        roots: &mut [&mut dyn Roots],
        lent: &[&WorkerSlot],
        cause: Cause,
        threads: usize,
        request: usize,
        reshaping: Option<Reshaping<'_>>,
    ) -> Vec<u64> {
        debug_assert_eq!(reshaping.is_some(), cause == Cause::Reshape);
        // ADR-034 E.4 (the test builds): the layout oracle's compaction in place of the copy, when
        // asked for (`crate::slide_oracle::compacts`: oracle mode copies under `never`, the setting
        // in force since slice WS-E10.2), the heap verifier after it.
        #[cfg(any(test, feature = "heap-verify"))]
        if crate::slide_oracle::compacts(cause, self.compaction()) && !self.low_latency() {
            // ADR-033 B.8 (with the test build `barrier-verify`, both verifiers in one build): the
            // interval that ends here compared before anything moves, the next one's snapshot
            // taken over the compacted space.
            #[cfg(feature = "barrier-verify")]
            self.barrier_verify_check(&self.spaces[self.active.load(Ordering::Acquire)]);
            // ADR-034 B.4 (the review's n6): a requested compaction gives the idle semispace's
            // pages back first under the oracle too, and so does every compaction under `always`.
            if cause == Cause::Compacting || self.compaction() == Compaction::Always {
                self.give_back_idle();
            }
            self.collect_world_by_slide_oracle(roots, lent, cause, request);
            #[cfg(feature = "barrier-verify")]
            self.barrier_verify_snapshot(self.active_space().top(), self.collections());
            self.verify_after_collection("the layout oracle's compaction");
            return Vec::new();
        }
        // ADR-033 G.7, H.9 (slice WS-FC3): a re-form's mark where a trigger asks — a request, a
        // ceiling's pressure, the test builds' knob —, before the method is decided: a re-form
        // copies after its slide and fold, B.2's test under a ceiling counting the region's
        // garbage first; a declined re-form leaves the collection as it would have run.
        let marked = self.reform_marked(roots, lent, cause, threads);
        let method = if marked.is_some() {
            Method::Copy
        } else {
            self.method_for(cause, threads)
        };
        // ADR-034 B.1, B.2 (slices WS-RC1, WS-RC2): the method, decided before anything moves;
        // a compaction in place (`crate::compact`), the copy only where its side tables are
        // refused (C.4); the heap verifier after it in the test builds.
        if method == Method::Compact {
            // ADR-033 stage C (measuring build `frozen-census`): no forwarding header follows the
            // selection through a slide.
            #[cfg(feature = "frozen-census")]
            crate::frozen::census::compacted();
            // B.4: a requested compaction gives the idle semispace's pages back before the side
            // tables are touched; since slice WS-E10.2 (the review's n2) every compaction under
            // `always` too — a no-op from the start, where every pause gave them back already, and
            // the first compaction's after `always` was set on a copying heap, whose idle
            // semispace was touched ahead.
            if cause == Cause::Compacting || self.compaction() == Compaction::Always {
                self.give_back_idle();
            }
            #[cfg(test)]
            {
                let state = lock(&self.rule.state);
                let idle = 1 - self.active.load(Ordering::Acquire);
                let words = state.touched[idle].max(state.touch_planned[idle]);
                IDLE_AT_COMPACTION.with(|c| c.set(Some(words)));
            }
            // ADR-029 A.3 (measuring build `level0-bound`; the review's n3): a compaction's time is
            // the collections', as a copy's is.
            #[cfg(feature = "level0-bound")]
            LEVEL0_BOUND_IN_GC.store(true, Ordering::Relaxed);
            // ADR-033 B.8 (with the test build `barrier-verify`): the interval that ends here
            // compared before anything moves, the next one's snapshot taken over the compacted
            // space.
            #[cfg(feature = "barrier-verify")]
            self.barrier_verify_check(&self.spaces[self.active.load(Ordering::Acquire)]);
            if self.collect_world_by_compaction(roots, lent, cause, threads, request) {
                #[cfg(feature = "barrier-verify")]
                self.barrier_verify_snapshot(self.active_space().top(), self.collections());
                #[cfg(any(test, feature = "heap-verify"))]
                if !crate::compact::checks_quiet() {
                    self.verify_after_collection("a compaction");
                }
                #[cfg(feature = "level0-bound")]
                LEVEL0_BOUND_IN_GC.store(false, Ordering::Relaxed);
                // ADR-033 stage C: the region's report line after the compaction.
                crate::frozen::region::note(self.region_space(), self.region_state());
                return Vec::new();
            }
            // C.4: the side tables refused. Under `always` the copy where it fits; under `auto`
            // the copy within its reservation, the round's bound the copying bound (out of memory
            // past it, as before the compaction).
            self.side_tables_refused();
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
        // D108 (measuring build): L as this collection's count was chosen from it, the probe's too.
        #[cfg(feature = "count-up-knobs")]
        let prev_live = self.counted.load(Ordering::Acquire);
        let from_i = self.active.load(Ordering::Acquire);
        let (from, to) = (&self.spaces[from_i], &self.spaces[1 - from_i]);
        // ADR-034 C.6 (the administrator's decisions D124 and D125; slice WS-RC4): on Windows'
        // reservation arm the copy commits ahead within the room under the ceiling, what passes
        // it given back first; the copy reads the cap (`RuleCell::copy_cap`). Before the chunks
        // are taken, whose labels the bound counts.
        // A copy that reshapes has its words committed since its room was tested (slice WS-LY1).
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        if reshaping.is_none() {
            self.fit_copy_commit(self.copy_commit_bound(threads));
        }
        // ADR-032 E.1 (and ADR-031 I.1's `gc-log`): the words carved when the collection starts.
        let used_words_before = from.top();
        let from_chunks = lock(&self.chunks).take_chunks();
        // ADR-033 D.2 (measuring build `gc-census`; slice WS-Z1): the interval ends, and the old
        // weak objects and the second trace are read from the intact from-space.
        #[cfg(feature = "gc-census")]
        crate::gc_census::zones::collection_starts(from, &from_chunks, cause.census_kind());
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
        // ADR-033 stage C (test build `frozen-verify`, G.6, G.8): the region's garbage counted
        // before a requested collection when the report asks; the seeded store into the region.
        #[cfg(feature = "frozen-verify")]
        {
            // `MANYTALK_FROZEN_MARK=every`: at every collection (a workload without requests).
            let every = std::env::var_os("MANYTALK_FROZEN_MARK").is_some_and(|v| v == "every");
            if (cause == Cause::Requested || every) && crate::frozen::region::report_wanted() {
                self.count_region_garbage(roots, lent);
            }
            if crate::frozen::region::defect() == Some(crate::frozen::region::Defect::Store)
                && let Some(k) = lock(&self.region_state().starts).first().copied()
            {
                let o = self.region_space().address(k as usize);
                self.set_slot(o, 0, self.nil());
            }
        }
        // ADR-033 G.7, H.9 (slice WS-FC3): the re-form's selection, slide and fold before the
        // copy, which maps the region's references through the slide and follows the folded
        // objects' forwarding headers; its mark, before the copy's branch, counted in the stop.
        let reform_marking = marked.as_ref().map_or(Duration::ZERO, |m| {
            started.saturating_duration_since(m.started)
        });
        let reform_started = Instant::now();
        let reform = marked.map(|marked| self.reform_before_copy(marked, &from_chunks));
        let copy_started = Instant::now();
        // The batch review's m2: what the re-form adds inside the copy's branch — the selection,
        // the slide, the fold and the bookkeeping after the copy — is the stop's, never the
        // rule's, which reads the copy's own pause, so that a re-form moves no budget.
        let mut reform_extra = if reform.is_some() {
            copy_started.saturating_duration_since(reform_started)
        } else {
            Duration::ZERO
        };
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
            reshaping,
            #[cfg(feature = "gc-log")]
            started,
        );
        // ADR-033 D.2 (measuring build `gc-census`): the second trace's objects left uncopied,
        // read before from-space is reset.
        #[cfg(feature = "gc-census")]
        crate::gc_census::zones::copied(from);
        // ADR-033 stage C (measuring build `frozen-census`; slice WS-Z5): the selected objects
        // followed by their forwarding headers, read before from-space is reset.
        #[cfg(feature = "frozen-census")]
        crate::frozen::census::copied(from, &format!("{cause:?}"));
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
        // ADR-033 stage C (G.3): the frozen region's objects keep their IDs where they lie.
        let collected = {
            let mut collected = collected;
            // The test build's seeded defect: the region's entries dropped (G.8).
            #[cfg(feature = "frozen-verify")]
            let keep = crate::frozen::region::defect() != Some(crate::frozen::region::Defect::Ids);
            #[cfg(not(feature = "frozen-verify"))]
            let keep = true;
            // Where the load formed no region (`--gc-frozen-code off`) there is nothing to carry;
            // after a re-form's copy its entries at their new keys (G.7, H.9; slice WS-FC3).
            #[cfg(feature = "gc-log")]
            let reformed = reform.is_some();
            if let Some(reform) = reform {
                let after = Instant::now();
                self.reform_after_copy(reform, &old_ids, &mut collected.ids, copy_started);
                reform_extra += after.elapsed();
            } else if keep && self.region_space().top() > 0 {
                for (o, id) in old_ids.iter() {
                    if self.in_region(o) {
                        collected.ids.insert(o, id);
                    }
                }
            }
            crate::frozen::region::note(self.region_space(), self.region_state());
            #[cfg(feature = "gc-log")]
            let collected = (collected, reformed);
            collected
        };
        #[cfg(feature = "gc-log")]
        let (collected, reformed) = collected;
        lock(&self.chunks).replace(collected.chunks);
        *lock(&self.ids) = collected.ids;
        *lock(&self.spare_ids) = old_ids;
        self.active.store(1 - from_i, Ordering::Release);
        from.reset();
        // ADR-037 E.3 (a) (slice WS-Y3): the copy took the local spaces; space 3 is emptied.
        self.local_after_stop();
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
        let whole = started.elapsed();
        // The copy's own pause, which the rule, the observer and the probe read (m2 above).
        let pause = whole.saturating_sub(reform_extra);
        #[cfg(test)]
        RULE_PAUSE.with(|p| p.set(Some(pause)));
        #[cfg(feature = "gc-log")]
        let workers = self.worker_count() as usize;
        // ADR-032 E: the rule's logical threshold, L + B, and the work between rounds; ADR-034
        // B.2: the bound in force, `auto`'s switch and return.
        let placed = self.rule_after(Readings {
            cause,
            method: Method::Copy,
            request,
            from_i,
            carved_to: used_words_before,
            live,
            top,
            started,
            pause,
            #[cfg(any(feature = "gc-log", feature = "gc-census"))]
            labelled: labelled_words,
            side: None,
            // C.6 (slice WS-RC4): the tables' lock taken here, never under the rule's.
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            side_committed: self.side_committed_words(),
        });
        let target = placed.capacity;
        self.place_threshold(target, top.saturating_sub(live), placed.bound);
        self.note_low_space_bound(placed.bound);
        self.note_live(live);
        // C.5: on the return the side tables' pages are given back, in the pause's note (slice
        // WS-RC2c: on macOS and Linux the tables kept; slice WS-RC3: on Windows' reservation arm
        // decommitted, the reservations kept; elsewhere freed).
        let mut placed = placed;
        if placed.drop_side {
            let (words, ns) = self.give_back_side_tables();
            placed.given_back.0 += words;
            placed.given_back.1 += ns;
        }
        // The stop's pause: the copy's and the pages given back in it (ADR-034 B.2's switch, the
        // side tables' share on the return); the rule and the observer read the copy's alone. A
        // re-form's mark before the copy's branch is the stop's too (ADR-033 H.9; slice WS-FC3):
        // the rule reads the copy alone, so that a re-form moves no budget.
        let stop = whole + Duration::from_nanos(placed.given_back.1);
        let stop = stop + reform_marking;
        let mut stats = lock(&self.stats);
        stats.compaction_switches += u64::from(placed.switched);
        stats.compaction_returns += u64::from(placed.returned);
        stats.side_table_words = placed.side_words as u64;
        stats.note_charge(&placed);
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
        stats.last_pause = stop;
        stats.total_pause += stop;
        stats.max_pause = stats.max_pause.max(stop);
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
                cause: cause.logged(),
                method: Method::Copy.name(),
                compact: None,
                switched: placed.switched,
                returned: placed.returned,
                given_back_words: placed.given_back.0 as u64,
                give_back_ns: placed.given_back.1,
                charge_words: placed.charge.map(|(p, a)| (p as u64, a as u64)),
                reform: reformed.then(|| self.reform_log()),
                // Slice WS-PF7: the leader amends them after its round's close.
                stop_ns: 0,
                timeout_wakes: 0,
                pause: stop,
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
                idle: None,
                low_space: None,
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
        {
            self.verify_after_collection("a copy");
            if let Some(reshaping) = &reshaping {
                self.verify_reshaped(reshaping, &collected.reshaped);
            }
        }
        // ADR-031 I.2 (measuring build `gc-census`): the census's records follow the copy.
        #[cfg(feature = "gc-census")]
        crate::gc_census::collection_ends(&collected.census_moves, to.base, &labelled_ranges);
        #[cfg(feature = "level0-bound")]
        LEVEL0_BOUND_IN_GC.store(false, Ordering::Relaxed);
        collected.reshaped
    }
}

/// ADR-032 F item 3 as amended (the administrator's decision D138; slice WS-FC6; ADR-033 H.5's
/// second effect): the rule step's touch-ahead of the idle semispace expects the live words to
/// grow again as they grew since the last collection after a full-space collection alone, and no
/// growth after a requested one. Read over the rule step's own plans, from readings made for the
/// test.
#[cfg(test)]
mod touch_ahead_tests {
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    use super::{Cause, Readings};
    use crate::background::MIN_TOUCH_WORDS;
    use crate::rule::Method;
    use crate::{Heap, HeapConfig};

    /// L of the collection before, and of the one whose plan is read: 2 M words of growth.
    const BEFORE: usize = 2 << 20;
    const LIVE: usize = 4 << 20;

    /// A copy's readings for `cause`: `live` words copied out of the semispace `from_i`, carved up
    /// to them, the to-space's top at them.
    fn copy(cause: Cause, from_i: usize, live: usize) -> Readings<'static> {
        Readings {
            cause,
            method: Method::Copy,
            request: 0,
            from_i,
            carved_to: live,
            live,
            top: live,
            started: Instant::now(),
            pause: Duration::from_micros(100),
            #[cfg(any(feature = "gc-log", feature = "gc-census"))]
            labelled: 0,
            side: None,
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            side_committed: 0,
        }
    }

    /// After a full collection that read `BEFORE` words, one for `cause` that reads `LIVE`: the
    /// words the idle semispace is then planned to be touched up to, and the copy's tails.
    fn planned_after(cause: Cause) -> (usize, usize) {
        let heap = Heap::new(HeapConfig {
            pages: true,
            ..HeapConfig::default()
        });
        let shared = &heap.shared;
        let a = shared.active.load(Ordering::Acquire);
        let _ = shared.rule_after(copy(Cause::Full, a, BEFORE));
        // The copy flipped: the next one reads `1 - a`, which is idle after it.
        let _ = shared.rule_after(copy(cause, 1 - a, LIVE));
        (shared.rule.planned()[1 - a], shared.copy_tails())
    }

    #[test]
    fn a_requested_collection_expects_no_growth_and_a_full_one_does() {
        let (full, tails) = planned_after(Cause::Full);
        assert_eq!(
            full,
            LIVE + (LIVE - BEFORE) + tails,
            "a full collection: the live words, their growth and the tails"
        );
        // The idle semispace was carved up to `LIVE`, so a plan of no growth touches the tails
        // alone, where they reach 1 MiB.
        let flat = if tails >= MIN_TOUCH_WORDS {
            LIVE + tails
        } else {
            0
        };
        for cause in [
            Cause::Requested,
            Cause::Save,
            Cause::Compacting,
            Cause::CodeGarbage,
        ] {
            assert_eq!(
                planned_after(cause).0,
                flat,
                "{cause:?}: the live words and the tails, no growth"
            );
        }
    }
}
