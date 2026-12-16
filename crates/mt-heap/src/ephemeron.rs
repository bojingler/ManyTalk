//! **Ephemerons** (ADR-023 D.1, D.4; slice WS-W2.2; spec §28.4, §29, §29.1): the heap's format
//! kind 5 ([`mt_core::Format::Ephemeron`]), the collector's **indexed fixpoint** over it, and the
//! **ephemeron roots' interface** through which a root holder of the runtime names pairs that a
//! collection treats as ephemerons.
//!
//! **An ephemeron** is an identity object whose first body word is its *key* and whose other body
//! words are its *value part* (Hayes, OOPSLA 1997). It keeps its value part only while its key is
//! reached from somewhere other than ephemerons' value parts; once nothing else reaches the key,
//! the collection that finds so clears the ephemeron — key and value part to `nil` together,
//! counted in [`GcStats::ephemerons_cleared`](crate::GcStats::ephemerons_cleared) — so a value that
//! reaches its own key does not keep it, and nothing is finalized (C.7: no mourning queue, no
//! message, no process). The ephemeron itself is an ordinary object of its region, kept or not as
//! any other.
//!
//! **The fixpoint** (`gc`'s copier). The copy records every ephemeron it moves, as it records the
//! weak objects, without scanning its slots; once the roots are traced and the scan has drained,
//! the weak policy ([`crate::weak`]) decides each by its H1 tag, as it decides a weak object:
//!
//! - **strong** (tag 1, region 0, a shared region, lent storage, an owner inside a transaction
//!   attempt; every ephemeron of an image being loaded, D.6): its slots are scanned at once, as a
//!   pointer object's;
//! - **application- or allocation-weak**: its key decides. An immediate key, `nil`, a value or a
//!   key already copied — reached — scans it at once (a value key, which no store places since
//!   D47, is the collector's defence: never cleared); a key in a discarded chunk (§28.4: a
//!   discarded allocation is never exposed) clears it at once; an identity key not yet copied
//!   **defers** it, its slots unscanned, **indexed by the key's from-space word**: the key's
//!   waiters form a list whose head the key's own from-space H1 holds while it waits — its true
//!   H1 (identity hash and tag) saved aside —, and the first deferral on a key sets the GC mark
//!   bit of the key's from-space H0 (bit 0, which nothing else uses). So `fwd`, copying an object
//!   whose H0 it has loaded anyway, tests that bit and, set, takes the saved H1 for the copy and
//!   hands the ephemerons waiting on the object to the scan — no hashing, no lookup. A heap without
//!   deferred ephemerons pays that one bit test per copied object.
//!
//! The scan drains the released ephemerons beside the copied objects; a decision may copy weak
//! objects and ephemerons of its own, decided in turn, until none is left. Each ephemeron is
//! deferred at most once and released at most once, so the fixpoint is linear in the ephemerons —
//! a chain in which each value part reaches the next key costs what independent keys cost — and the
//! alternative of rescanning the deferred ones after each drained scan, quadratic for a chain, is
//! not taken (ADR-023's Alternatives). When the scan drains with every weak object decided, the
//! ephemerons still deferred are cleared and counted; then the weak pass runs, so that a weak slot
//! keeps what a surviving ephemeron's value part keeps.
//!
//! **The ephemeron roots' interface** (D.4's last bullet; for slice WS-W2.3's idle actors). A root
//! holder may name **ephemeron roots** while a collection traces it: per pair a *key* the holder
//! does not trace and a *value part* traced only once the key is reached from elsewhere. Inside its
//! [`Roots::trace`](crate::Roots::trace) the holder opens [`EphemeronRoots::open`] with its
//! [`EphemeronRootHolder`] — `Some` only while a collection's leader traces its roots on this
//! thread, `None` at any other time (an image save's enumeration of its persisted roots, a test's
//! trace), when the holder traces the pair strongly through the visitor as before — and names each
//! pair with [`EphemeronRoots::name`]: a tag of its own, the key and the value part, copied by
//! value; it visits none of those locations with the visitor. The pairs join the fixpoint's index
//! as the runtime's (no tag decides them: they are deferred whenever their key is an identity
//! object not yet copied). After the fixpoint and the weak pass, the world still stopped and the
//! new space installed (before the tag census's hooks), the collection hands each holder the pairs
//! it named, in naming order ([`EphemeronRootHolder::settle`]): a reached pair with its key and
//! value part relocated, which the holder writes back; a pair whose key nothing else reached with
//! neither, its oops untraced and never to be read again. Every root holder is traced on the
//! leader's thread (`gc`'s `copy`, the lent roots included), so the naming rides on the tracing
//! itself, as the weak policy's reports of the owners inside attempts do ([`crate::weak`]), and a
//! wrapper that presents several holders as one (`Both`, `Several`) needs no change.

use std::cell::RefCell;
use std::sync::Arc;

use mt_core::{Header0, Oop};

use crate::space::View;

/// A holder of ephemeron roots (ADR-023 D.4; slice WS-W2.2): told, after the fixpoint of each
/// collection that took pairs it named ([`EphemeronRoots::name`]), which of their keys were
/// reached. Shared, since the collection's leader may be any worker, and kept by the holder's root
/// set, which hands it to [`EphemeronRoots::open`] at every trace.
pub trait EphemeronRootHolder: Send + Sync {
    /// After the fixpoint and the weak pass of the collection that traced the holder, the world
    /// still stopped and the new space installed: `pairs` are the pairs the holder named in that
    /// collection, in naming order, each with its key and value part relocated when its key was
    /// reached ([`SettledEphemeronRoot::key`] `Some`), which the holder writes back where it keeps
    /// them, or without them when nothing but ephemerons' value parts reached the key — those oops
    /// were not traced and must never be read again (the holder drops them unread). Called once
    /// per group of pairs ([`EphemeronRoots`]), on the leader's thread, before the tag census's
    /// hooks. It may read the relocated objects — nothing moves until the round ends — but must
    /// not allocate in the heap (the leader cannot collect inside its own round); the tracing is
    /// over, so the locks a holder takes in [`Roots::trace`](crate::Roots::trace) are free.
    fn settle(&self, pairs: &[SettledEphemeronRoot<'_>]);
}

/// One ephemeron root after a collection's fixpoint, as its holder named it
/// ([`EphemeronRootHolder::settle`]; ADR-023 D.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettledEphemeronRoot<'a> {
    /// The tag the holder named the pair with ([`EphemeronRoots::name`]).
    pub tag: u64,
    /// The key, relocated, when something other than ephemerons' value parts reached it — an
    /// immediate key, `nil` and a value always count as reached —; `None` when nothing did, or
    /// when the key lay in a discarded chunk (§28.4).
    pub key: Option<Oop>,
    /// The value part, relocated, in naming order, when the key was reached; empty when it was not.
    pub value_part: &'a [Oop],
}

impl SettledEphemeronRoot<'_> {
    /// Whether the pair's key was reached ([`SettledEphemeronRoot::key`] is `Some`).
    pub fn reached(&self) -> bool {
        self.key.is_some()
    }
}

/// The pairs one holder names in one collection (ADR-023 D.4): opened inside the holder's
/// [`Roots::trace`](crate::Roots::trace) by [`EphemeronRoots::open`], filled by
/// [`EphemeronRoots::name`], and handed to the collection when dropped — before the trace
/// returns. The guard holds no borrow, so the holder traces its other roots through the visitor
/// while it is open.
pub struct EphemeronRoots {
    group: NamedGroup,
}

impl EphemeronRoots {
    /// The naming of `holder`'s ephemeron roots in the collection whose leader traces the roots on
    /// this thread, or `None` outside a collection's root tracing — an image save's enumeration of
    /// its persisted roots, a test's trace —, when the holder traces each pair strongly through the
    /// visitor, key and value part alike. Never allocates in the heap.
    pub fn open(holder: &Arc<dyn EphemeronRootHolder>) -> Option<EphemeronRoots> {
        NAMING
            .with(|naming| naming.borrow().is_some())
            .then(|| EphemeronRoots {
                group: NamedGroup {
                    holder: Some(Arc::clone(holder)),
                    ..NamedGroup::default()
                },
            })
    }

    /// Names one pair: `key`, which the holder does not trace, and `value_part`, traced only once
    /// the key is reached from elsewhere — both copied by value; `tag` is the holder's, handed back
    /// with the pair's fate ([`SettledEphemeronRoot::tag`]). The holder visits none of the pair's
    /// locations with the visitor, and writes back what [`EphemeronRootHolder::settle`] hands it.
    pub fn name(&mut self, tag: u64, key: Oop, value_part: &[Oop]) {
        let group = &mut self.group;
        group.tags.push(tag);
        group.keys.push(key);
        group.values.extend_from_slice(value_part);
        group.ends.push(
            u32::try_from(group.values.len()).expect("fewer than 2^32 value-part oops per holder"),
        );
    }

    /// How many pairs this naming holds so far.
    pub fn len(&self) -> usize {
        self.group.tags.len()
    }

    /// Whether this naming holds no pair yet.
    pub fn is_empty(&self) -> bool {
        self.group.tags.is_empty()
    }
}

impl Drop for EphemeronRoots {
    fn drop(&mut self) {
        let group = std::mem::take(&mut self.group);
        let taken = NAMING.with(|naming| match naming.borrow_mut().as_mut() {
            Some(groups) => {
                groups.push(group);
                true
            }
            None => false,
        });
        // A naming kept past the trace that opened it would leave its pairs untraced, their oops
        // stale: a holder's bug, never silent.
        assert!(
            taken || std::thread::panicking(),
            "ephemeron roots named outside the collection's root tracing (ADR-023 D.4): drop the \
             naming before Roots::trace returns"
        );
    }
}

/// The pairs one holder named in one collection, as the naming collects them.
#[derive(Default)]
pub(crate) struct NamedGroup {
    pub(crate) holder: Option<Arc<dyn EphemeronRootHolder>>,
    pub(crate) tags: Vec<u64>,
    pub(crate) keys: Vec<Oop>,
    /// The value parts, flattened in naming order.
    pub(crate) values: Vec<Oop>,
    /// The end of each pair's value part in `values`.
    pub(crate) ends: Vec<u32>,
}

thread_local! {
    /// The groups named on this thread while a collection's leader traces its roots: `Some` only
    /// between [`begin_naming`] and [`end_naming`].
    static NAMING: RefCell<Option<Vec<NamedGroup>>> = const { RefCell::new(None) };
}

/// Opens this thread's naming for a collection's root tracing (the leader, `gc`'s `copy`).
pub(crate) fn begin_naming() {
    NAMING.with(|naming| *naming.borrow_mut() = Some(Vec::new()));
}

/// Closes this thread's naming and answers the groups, in naming order.
pub(crate) fn end_naming() -> Vec<NamedGroup> {
    NAMING.with(|naming| naming.borrow_mut().take().unwrap_or_default())
}

/// The runtime's ephemeron roots of one collection, flattened from the named groups (ADR-023
/// D.4): the copier relocates their keys and value parts in place as it reaches them, and after the
/// copy each group is settled with its holder ([`EphemeronRootTable::settle`]).
#[derive(Default)]
pub(crate) struct EphemeronRootTable {
    /// Per group its holder and its pairs `first..end`.
    groups: Vec<(Arc<dyn EphemeronRootHolder>, u32, u32)>,
    tags: Vec<u64>,
    pub(crate) keys: Vec<Oop>,
    pub(crate) reached: Vec<bool>,
    pub(crate) values: Vec<Oop>,
    /// The end of each pair's value part in `values`.
    ends: Vec<u32>,
}

impl EphemeronRootTable {
    /// The table of the groups named during one collection's root tracing.
    pub(crate) fn from_groups(groups: Vec<NamedGroup>) -> EphemeronRootTable {
        let mut table = EphemeronRootTable::default();
        for group in groups {
            let first = table.tags.len() as u32;
            let base = table.values.len() as u32;
            table.tags.extend_from_slice(&group.tags);
            table.keys.extend_from_slice(&group.keys);
            table.values.extend_from_slice(&group.values);
            table.ends.extend(group.ends.iter().map(|end| base + end));
            let end = table.tags.len() as u32;
            if let Some(holder) = group.holder
                && end > first
            {
                table.groups.push((holder, first, end));
            }
        }
        table.reached = vec![false; table.tags.len()];
        table
    }

    /// How many pairs the table holds.
    pub(crate) fn len(&self) -> usize {
        self.tags.len()
    }

    /// The value part of pair `k`, as indices into `values`.
    pub(crate) fn value_range(&self, k: usize) -> std::ops::Range<usize> {
        let start = if k == 0 { 0 } else { self.ends[k - 1] as usize };
        start..self.ends[k] as usize
    }

    /// Hands each holder its pairs' fates, in naming order (after the copy, the world stopped and
    /// the new space installed).
    pub(crate) fn settle(&self) {
        for (holder, first, end) in &self.groups {
            let pairs: Vec<SettledEphemeronRoot<'_>> = (*first as usize..*end as usize)
                .map(|k| {
                    let reached = self.reached[k];
                    SettledEphemeronRoot {
                        tag: self.tags[k],
                        key: reached.then_some(self.keys[k]),
                        value_part: if reached {
                            &self.values[self.value_range(k)]
                        } else {
                            &[]
                        },
                    }
                })
                .collect();
            holder.settle(&pairs);
        }
    }
}

/// What waits on a key in the fixpoint's index: an ephemeron of the heap, by its to-space word
/// index, or one of the runtime's ephemeron roots, by its pair index in the collection's
/// [`EphemeronRootTable`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Waiter {
    /// A deferred ephemeron object, unscanned in to-space.
    Heap(usize),
    /// A deferred ephemeron root pair.
    Root(u32),
}

/// No next waiter.
const NONE: u32 = u32::MAX;

/// The deferred ephemerons of one collection, indexed by their key's from-space word (ADR-023
/// D.1). While a key has waiters, its from-space H0 carries the GC mark bit and its from-space H1
/// holds `key << 32 | head`: the key's number in [`EphemeronIndex::keys`], whose entry keeps the
/// key's true H1, and the head of its waiters' list, threaded through one vector — so a key many
/// ephemerons wait on costs one entry, each waiter is pushed once and released once, and neither
/// deferral nor release hashes. Only the copier's `fwd` reads a from-space H1 — to copy it — and it
/// reads a marked key's through [`EphemeronIndex::release`]; the from-space is discarded after the
/// collection, the marks and the threaded words with it.
#[derive(Default)]
pub(crate) struct EphemeronIndex {
    /// Each waiter with the index of the next one on its key's list (`NONE` at the tail).
    waiters: Vec<(Waiter, u32)>,
    /// Each key that has had waiters, in the order of its first deferral: its from-space word
    /// index and its true H1.
    keys: Vec<(usize, u64)>,
    /// How many of `keys` still wait: deferred and not yet released.
    pending: usize,
}

impl EphemeronIndex {
    /// Defers `waiter` on the key whose H0 lies at word `key` of `from`, an identity object not yet
    /// copied: the key's first waiter marks its H0 and saves its H1, every waiter becomes the head
    /// of the key's list.
    ///
    /// `key` may be space 3's, tagged with [`crate::gc::LOCAL_KEY`] and read in `local` (ADR-037
    /// E.3 (a); slice WS-Y3).
    pub(crate) fn defer(
        &mut self,
        from: View<'_>,
        local: Option<View<'_>>,
        tagged: usize,
        waiter: Waiter,
    ) {
        let (from, key) = crate::gc::source_of_key(from, local, tagged);
        let h0 = Header0::from_raw(from.load(key));
        debug_assert!(
            h0.forwarding_address().is_none(),
            "only a key not yet copied waits"
        );
        let w = u32::try_from(self.waiters.len()).expect("fewer than 2^32 waiters");
        if h0.gc_mark() {
            let threaded = from.load(key + 1);
            self.waiters.push((waiter, threaded as u32));
            from.store(key + 1, (threaded & !0xFFFF_FFFF) | u64::from(w));
        } else {
            let number = u64::try_from(self.keys.len()).expect("fewer than 2^32 keys");
            self.keys.push((tagged, from.load(key + 1)));
            self.waiters.push((waiter, NONE));
            from.store(key + 1, (number << 32) | u64::from(w));
            from.store(key, h0.with_gc_mark(true).raw());
            self.pending += 1;
        }
    }

    /// Releases every waiter of the key whose from-space H1 word is `threaded` into `released`
    /// (the copy is moving the key, whose H0 carried the mark) and answers the key's true H1, for
    /// the copy.
    pub(crate) fn release(&mut self, threaded: u64, released: &mut Vec<Waiter>) -> u64 {
        let (_, h1) = self.keys[(threaded >> 32) as usize];
        let mut k = threaded as u32;
        while k != NONE {
            let (waiter, next) = self.waiters[k as usize];
            released.push(waiter);
            k = next;
        }
        self.pending -= 1;
        h1
    }

    /// Whether no waiter is deferred.
    pub(crate) fn is_empty(&self) -> bool {
        self.pending == 0
    }

    /// Takes every waiter still deferred whose key `marked` says is unmarked — a compaction's
    /// leftovers, taken by the bitmap and never by the H0 mark (ADR-034 A.2; slice WS-RC1): a key
    /// the marking reached was released at its claim, its H1 written back —, keys in the order of
    /// their first deferral, each unmarked key's list read from its H1 in `from`, still threaded;
    /// empties the index.
    pub(crate) fn drain_unmarked(
        &mut self,
        from: View<'_>,
        marked: impl Fn(usize) -> bool,
    ) -> Vec<Waiter> {
        let mut left = Vec::new();
        for &(key, _) in &self.keys {
            if marked(key) {
                continue;
            }
            let mut k = from.load(key + 1) as u32;
            while k != NONE {
                let (waiter, next) = self.waiters[k as usize];
                left.push(waiter);
                k = next;
            }
        }
        self.keys.clear();
        self.waiters.clear();
        self.pending = 0;
        left
    }

    /// Takes every waiter still deferred — those whose key nothing else reached, its H0 in `from`
    /// still marked rather than forwarded —, keys in the order of their first deferral; empties the
    /// index.
    pub(crate) fn drain(&mut self, from: View<'_>, local: Option<View<'_>>) -> Vec<Waiter> {
        let mut left = Vec::new();
        for &(tagged, _) in &self.keys {
            let (from, key) = crate::gc::source_of_key(from, local, tagged);
            if !Header0::from_raw(from.load(key)).gc_mark() {
                continue;
            }
            let mut k = from.load(key + 1) as u32;
            while k != NONE {
                let (waiter, next) = self.waiters[k as usize];
                left.push(waiter);
                k = next;
            }
        }
        self.keys.clear();
        self.waiters.clear();
        self.pending = 0;
        left
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::Space;
    use std::sync::Mutex;

    #[test]
    fn the_index_threads_each_keys_waiters_through_its_h1_and_releases_each_once() {
        // ADR-023 D.1: three objects of two words in a from-space; a key's first deferral marks
        // its H0 and saves its H1, its waiters are released together — the true H1 answered for
        // the copy — and only once; what stays deferred is drained, keys in the order of their
        // first deferral.
        let header = |size| {
            mt_core::Header0::new(
                mt_core::ClassIndex::new(3).unwrap(),
                mt_core::Format::Pointers,
                mt_core::Branch::Identity,
                size,
            )
            .raw()
        };
        let h1 = |hash| mt_core::Header1::new(hash, mt_core::Tag(5)).raw();
        let from = Space::over(
            0x1000,
            vec![header(0), h1(0xA), header(0), h1(0xB), header(0), h1(0xC)],
        );
        let mut index = EphemeronIndex::default();
        assert!(index.is_empty());
        // The copier's view of its from-space (ADR-027 B.1 (ii)): the space itself off the
        // reservation's arm.
        #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
        let view = &from;
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        let view = from.view();
        index.defer(view, None, 0, Waiter::Heap(7));
        index.defer(view, None, 0, Waiter::Root(0));
        index.defer(view, None, 4, Waiter::Heap(11));
        index.defer(view, None, 2, Waiter::Heap(3));
        assert!(!index.is_empty());
        assert!(
            Header0::from_raw(from.load(0)).gc_mark(),
            "a key with waiters is marked"
        );
        assert!(!Header0::from_raw(from.load(0)).forwarded());
        assert_ne!(from.load(1), h1(0xA), "its H1 threads the waiters");
        let mut released = Vec::new();
        assert_eq!(index.release(from.load(1), &mut released), h1(0xA));
        assert_eq!(
            released,
            vec![Waiter::Root(0), Waiter::Heap(7)],
            "the latest first"
        );
        // The copy overwrites the key's H0 with its forwarding word, unmarking it.
        from.store(0, Header0::forwarding(0x8_0000).raw());
        assert!(!index.is_empty());
        assert_eq!(
            index.drain(view, None),
            vec![Waiter::Heap(11), Waiter::Heap(3)]
        );
        assert!(index.is_empty());
    }

    /// What a settled pair told the recorder: its tag, its key and its value part.
    type Told = (u64, Option<Oop>, Vec<Oop>);

    struct Recorder(Mutex<Vec<Told>>);

    impl EphemeronRootHolder for Recorder {
        fn settle(&self, pairs: &[SettledEphemeronRoot<'_>]) {
            let mut seen = self.0.lock().unwrap();
            for pair in pairs {
                assert_eq!(pair.reached(), pair.key.is_some());
                seen.push((pair.tag, pair.key, pair.value_part.to_vec()));
            }
        }
    }

    #[test]
    fn a_naming_is_open_only_during_a_collections_root_tracing() {
        // ADR-023 D.4: outside a collection's root tracing `open` answers None and the holder
        // traces its pairs strongly; inside, the pairs reach the collection in naming order, each
        // group settled with its own holder.
        let recorder = Arc::new(Recorder(Mutex::new(Vec::new())));
        let holder: Arc<dyn EphemeronRootHolder> = recorder.clone();
        assert!(EphemeronRoots::open(&holder).is_none(), "not tracing");
        begin_naming();
        {
            let mut roots = EphemeronRoots::open(&holder).expect("tracing");
            assert!(roots.is_empty());
            roots.name(
                1,
                Oop::small_integer(10).unwrap(),
                &[Oop::small_integer(11).unwrap()],
            );
            roots.name(2, Oop::small_integer(20).unwrap(), &[]);
            assert_eq!(roots.len(), 2);
        }
        {
            // A naming without a pair settles nothing.
            let _empty = EphemeronRoots::open(&holder).expect("tracing");
        }
        let groups = end_naming();
        assert!(EphemeronRoots::open(&holder).is_none(), "closed again");
        assert_eq!(groups.len(), 2);
        let mut table = EphemeronRootTable::from_groups(groups);
        assert_eq!(table.len(), 2);
        assert_eq!(table.value_range(0), 0..1);
        assert_eq!(table.value_range(1), 1..1);
        table.reached[0] = true;
        table.settle();
        assert_eq!(
            *recorder.0.lock().unwrap(),
            vec![
                (
                    1,
                    Some(Oop::small_integer(10).unwrap()),
                    vec![Oop::small_integer(11).unwrap()]
                ),
                (2, None, vec![]),
            ]
        );
    }

    #[test]
    #[should_panic(expected = "outside the collection's root tracing")]
    fn a_naming_kept_past_the_tracing_is_a_holders_bug() {
        let holder: Arc<dyn EphemeronRootHolder> = Arc::new(Recorder(Mutex::new(Vec::new())));
        begin_naming();
        let mut roots = EphemeronRoots::open(&holder).expect("tracing");
        roots.name(1, Oop::small_integer(1).unwrap(), &[]);
        let _ = end_naming();
        drop(roots);
    }
}
