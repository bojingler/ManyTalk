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
//! before it, is `crate::copier::Copier`: the tests' oracle, and the shipped copy on Windows'
//! reservation arm until slice WS-R1P.2 (A.2).

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use mt_core::layout::{special_objects, symbol_table};
use mt_core::{Branch, Format, Header0, Oop};

use crate::census::{CollectionHooks, TagCensus};
use crate::ephemeron::EphemeronRootTable;
use crate::gc_par::MAX_COPY_THREADS;
use crate::handshake::WorkerSlot;
use crate::ids::IdTable;
use crate::space::{Chunk, Space, View};
use crate::{SharedHeap, lock};

/// Something outside the heap that holds references: process stacks, ledgers, caches, and later
/// transaction logs, witnesses and checkpoints (ADR-006 hook 11). The collector calls
/// [`Roots::trace`] and rewrites every visited oop in place.
pub trait Roots {
    /// Visits every oop the holder owns; the visitor may replace it.
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop));
}

impl Roots for Oop {
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        visitor(self);
    }
}

impl Roots for Vec<Oop> {
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.iter_mut().for_each(visitor);
    }
}

impl<T: Roots + ?Sized> Roots for &mut T {
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        (**self).trace(visitor);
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
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.oops.trace(visitor);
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
    /// The threads that copied in the last collection, the leader included (ADR-032 B, D.5; slice
    /// WS-R1P.1): the stopped workers and copy threads that took a seat and copied an object (a
    /// seat taken too late copies nothing), 1 for a serial copy.
    pub last_copy_threads: u32,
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
    /// Every copied object's old and new address (measuring build `gc-census`, ADR-031 I.2).
    #[cfg(feature = "gc-census")]
    pub(crate) census_moves: Vec<(u64, u64)>,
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
    /// **Which copy** (ADR-032 A.2): the parallel copy, its one-thread setting when `threads` is 1;
    /// on Windows' reservation arm the serial `Copier` until slice WS-R1P.2; and where the oracle
    /// is compiled (the tests, the measuring feature `copier-oracle`), the serial `Copier` for a
    /// heap whose `HeapConfig::copy_threads` is 0.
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
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        {
            let _ = threads;
            #[cfg(feature = "gc-log")]
            let _ = started;
            self.copy_serial(
                from,
                to,
                from_chunks,
                old_ids,
                roots,
                lent,
                census,
                weak_policy,
            )
        }
        #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
        {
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
    }

    /// The GC threshold after a collection that left `used` words in a space whose threshold was
    /// `capacity`, `busy` when a full space forced it and the mutators ran for less than eight
    /// pauses since the previous one ([`collect_world`](Self::collect_world)'s rule). Capped by
    /// [`allocation_bound`](Self::allocation_bound): the reservation, or under a heap limit the
    /// limit, which is then also `capacity`, so every branch answers it (ADR-031 J.2). Since slice
    /// WS-R1P.1 both are exact counts (ADR-032 C.3): `capacity` the logical threshold — the live
    /// words and the budget above them —, `used` the live words the copy copied, never the
    /// to-space's top with its chunks' tails.
    pub(crate) fn threshold_after(
        &self,
        capacity: usize,
        used: usize,
        busy: bool,
        workers: usize,
    ) -> usize {
        let target = if used > capacity / 2 {
            (capacity * 2).max(used * 2)
        } else if busy {
            (capacity * 2).min(self.config.initial_words.saturating_mul(workers))
        } else {
            capacity
        };
        target.min(self.allocation_bound()).max(capacity)
    }

    /// Places the next collection (ADR-032 C.3): `capacity` is the logical threshold, the words
    /// the threshold rule counts — the live words and the budget above them —, which the TLAB
    /// size and the diagnostics read; the threshold allocation compares with is the copy's top
    /// plus that budget, `capacity` plus the chunks' `tails`, so the tails neither add nor take
    /// allocation and a collection falls at the same word whatever the copy's interleaving. The
    /// reservation bounds it. Under a heap limit (ADR-031 J.2) the threshold stays the limit, an
    /// absolute index, as before (slice WS-R1P.3 counts the hold from the copy's top, E.8).
    pub(crate) fn place_threshold(&self, capacity: usize, tails: usize) {
        let threshold = match self.config.limit_words {
            Some(limit) => limit,
            None => capacity.saturating_add(tails).min(self.config.max_words),
        };
        self.capacity.store(capacity, Ordering::Release);
        self.threshold.store(threshold, Ordering::Release);
    }

    /// The copying threads of a collection for `cause` (ADR-032 A.2, D.6): one for an image's
    /// save, whose layout the loader's relocation reproduces; otherwise the heap's
    /// `HeapConfig::copy_threads`, at least one and at most [`MAX_COPY_THREADS`].
    pub(crate) fn collection_threads(&self, cause: Cause) -> usize {
        match cause {
            Cause::Save => 1,
            Cause::Full | Cause::Requested => {
                self.config.copy_threads.clamp(1, MAX_COPY_THREADS) as usize
            }
        }
    }

    /// One stop-the-world collection of the active space into the other one, copied by `threads`
    /// threads, the leader included ([`SharedHeap::copy`]; ADR-032 B). The leader has stopped the
    /// world (every other worker is parked or held with its roots lent in `lent`); `roots` are the
    /// leader's own holders. Rebuilds the chunk table and the `IdTable`, flips the active space,
    /// and grows the GC threshold when the survivors fill more than half of it. With several
    /// workers attached, a collection that a full space forced (`cause` [`Cause::Full`]) also
    /// doubles the threshold when the mutators ran for less than eight pauses since the previous
    /// collection — but never beyond the initial threshold times the number of workers, one
    /// worker's budget each: under N allocating workers a fixed threshold makes collection N times
    /// as frequent for the same pause (ADR-011 A.2, the M2 exit measurements). A requested
    /// collection never grows it by time (`RuntimeDiagnostics collectGarbage` in a loop would
    /// otherwise read as pressure), and one worker keeps the space-based rule alone, so reference
    /// mode collects where it always did. ADR-032 E replaces this rule in slice WS-R1P.3.
    ///
    /// **Exact counts** (ADR-032 C.3; slice WS-R1P.1): the rule reads the live words the copy
    /// counted, not the to-space's top, and the next collection is placed as a budget above the
    /// copy's top ([`place_threshold`](Self::place_threshold)), so the chunks' tails, which vary
    /// with the threads' interleaving, move no collection; `GcStats`' `words_copied` and
    /// `last_live_words` (`RuntimeDiagnostics collections`' `lastLiveWords`) report the live words.
    ///
    /// **Under a heap limit** (ADR-031 J.2) the rule is inert ([`Self::threshold_after`]): the
    /// threshold starts at the limit and every branch leaves it there.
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
        #[cfg(feature = "level0-bound")]
        LEVEL0_BOUND_IN_GC.store(true, Ordering::Relaxed);
        // ADR-031 I.2 (measuring build `gc-census`): the collector's own work counts nothing.
        #[cfg(feature = "gc-census")]
        crate::gc_census::collection_begins();
        let started = Instant::now();
        let from_i = self.active.load(Ordering::Acquire);
        let (from, to) = (&self.spaces[from_i], &self.spaces[1 - from_i]);
        // ADR-031 I.1 (measuring build `gc-log`): the words carved when the collection starts.
        #[cfg(feature = "gc-log")]
        let used_words_before = from.top();
        let from_chunks = lock(&self.chunks).take_chunks();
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
        let capacity = self.capacity_words();
        let pause = started.elapsed();
        let workers = self.worker_count() as usize;
        let busy = {
            let mut last_end = lock(&self.last_collection_end);
            let mutators = last_end.map(|end| started.saturating_duration_since(end));
            *last_end = Some(Instant::now());
            cause == Cause::Full && workers > 1 && mutators.is_some_and(|ran| ran < pause * 8)
        };
        let target = self.threshold_after(capacity, live, busy, workers);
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
        stats.censuses += u64::from(censused);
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
        crate::gc_log::record(crate::gc_log::GcRecord {
            // Slice WS-P8.0d: a requested collection under a `gc_log::Label` takes its cause; an
            // image's save is a requested one.
            cause: crate::gc_log::cause(match cause {
                Cause::Full => "full",
                Cause::Requested | Cause::Save => "requested",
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
        });
        self.collections.fetch_add(1, Ordering::Release);
        // ADR-031 I.2 (measuring build `gc-census`): the census's records follow the copy.
        #[cfg(feature = "gc-census")]
        crate::gc_census::collection_ends(&collected.census_moves);
        #[cfg(feature = "level0-bound")]
        LEVEL0_BOUND_IN_GC.store(false, Ordering::Relaxed);
    }
}
