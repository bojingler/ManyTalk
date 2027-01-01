//! **A changed class layout reaches the instances that exist** (§28.3; slice WS-LY1; ADR-011,
//! ADR-032 and ADR-033 as amended): what the heap does when the instance variables of a class are
//! added, removed, moved or renamed, by a [`ReshapePlan`] (`mt_core::reshape`). Objects don't grow
//! in place — their size is in the header, and they lie back to back —, but a collection's copy
//! gives each of them another place anyway: here it gives the instances their new shape on the way.
//!
//! The asker's steps, all inside one stop of the world:
//!
//! 1. [`Heap::stop_world_clean`](crate::Heap::stop_world_clean): every other worker stands
//!    between two instructions or in a managed wait, so that no local of Rust's holds a length or a slot number of an object.
//! 2. [`WorldStop::walk`]: the instances by class, and whatever else of the semispace the asker
//!    looks for; [`WorldStop::walk_region`] the same in the frozen region.
//! 3. [`WorldStop::room_for`]: whether the copy and what stays after it fit. The last point at
//!    which a change can be refused; until here nothing has changed.
//! 4. The asker's own stores: the class records ([`ClassTable::set`](crate::ClassTable::set)),
//!    names, code.
//! 5. [`WorldStop::visit_with`]: every root once with the plan open ([`open_plan`]), for holders
//!    that keep a slot number beside an object.
//! 6. [`WorldStop::collect_with`]: the collection whose copy reshapes, `Cause::Reshape`.
//!
//! # What an instance becomes
//!
//! Its named slots follow the map, an added one holds `nil`; its indexed slots follow behind them;
//! its identity, hash, tag, ID, attempt label and every reference to it stay. A **resized** object
//! (`basicResize:`, D205) keeps its dropped tail, so that it can grow back: its physical and its
//! logical length both change by the difference of the named parts. A **stand-in** of a remote
//! object carries its class's index and none of its slots, and stays as it is.
//!
//! # The room
//!
//! An ordinary copy never needs more words than were carved. This one may, and a copy can't stop
//! half way, so [`WorldStop::room_for`] tests before anything changes: the reservation; the heap's
//! bound, which what stays has to keep with the words beside it that the asker needs for what it does next; a ceiling that the user gave, over both semispaces — a
//! ceiling that is only the default may be passed for the length of the stop
//! ([`HeapConfig::ceiling_is_default`](crate::HeapConfig::ceiling_is_default)) —; and on Windows
//! the commit, which is made here. The copy pays its chunks' tails from what that leaves
//! ([`Room`]), so it carves nothing beyond it.
//!
//! The walk counts dead instances as well: where it finds no room, the asker drops the stop,
//! collects, and asks once more.

use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use mt_core::reshape::{ReshapePlan, SlotMap};
use mt_core::{Branch, ClassIndex, Format, Header0, Oop};

use crate::clean_stop::stopped;
use crate::gc::{Cause, Trigger};
use crate::gc_par::{Helpable, JobSlot};
use crate::handshake::{self, RoundKind};
use crate::space::{Chunk, HEADER_WORDS, View, header_words};
use crate::{Roots, SharedHeap, Visit, WorldStop, lock, open_plan, resized_len};

/// What a copy that reshapes is given: the plan, and the words of chunk tails that it may spend
/// beside the objects ([`Room`]).
#[derive(Clone, Copy)]
pub(crate) struct Reshaping<'a> {
    plan: &'a ReshapePlan,
    pub(crate) tails: usize,
}

impl<'a> Reshaping<'a> {
    /// One without a word for tails.
    #[cfg(test)]
    pub(crate) fn of_plan(plan: &'a ReshapePlan) -> Reshaping<'a> {
        Reshaping { plan, tails: 0 }
    }

    /// The map of the object with the header `h0`, where the copy gives it another shape, and the
    /// map's place among the plan's.
    #[inline]
    pub(crate) fn map(&self, h0: Header0) -> Option<(usize, &'a SlotMap)> {
        let at = self.plan.position(h0.class_index())?;
        let map = &self.plan.maps()[at];
        (map.reshapes() && !h0.remote()).then_some((at, map))
    }

    /// One more instance of the class at `at` in `counts`.
    #[inline]
    pub(crate) fn count(&self, counts: &mut Vec<u64>, at: usize) {
        if counts.is_empty() {
            counts.resize(self.plan.maps().len(), 0);
        }
        counts[at] += 1;
    }
}

/// The shape of a reshaped instance.
pub(crate) struct NewShape {
    /// H0 without the collector's bits.
    pub(crate) header: Header0,
    /// Its slots.
    pub(crate) len: usize,
    /// The words before the body: one more with an overflow length.
    pub(crate) body_offset: usize,
}

impl NewShape {
    /// The shape that `map` gives an instance with the header `h0` and `len` slots.
    pub(crate) fn of(h0: Header0, len: usize, map: &SlotMap) -> NewShape {
        let len = map.len(len);
        let body_offset = header_words(len);
        let bare = h0
            .without_gc_bits()
            .with_flag(Header0::OVERFLOW_LENGTH, false);
        NewShape {
            header: if body_offset > HEADER_WORDS {
                bare.with_overflow_length()
            } else {
                bare.with_size(len as u32)
            },
            len,
            body_offset,
        }
    }

    pub(crate) fn total_words(&self) -> usize {
        self.body_offset + self.len
    }
}

/// Writes the slots of a reshaped instance: `load(k)` is the old slot `k` of `len`, `store(k, w)`
/// the new one; `nil` what an added slot holds, as the from-space names it.
pub(crate) fn fill(
    map: &SlotMap,
    len: usize,
    resized: bool,
    nil: u64,
    load: impl Fn(usize) -> u64,
    mut store: impl FnMut(usize, u64),
) {
    let named = map.old_named() as usize;
    for (k, old) in map.from().iter().enumerate() {
        store(k, old.map_or(nil, |old| load(old as usize)));
    }
    let shifted = map.new_named() as usize;
    for k in named..len {
        store(shifted + (k - named), load(k));
    }
    if resized {
        // D205: the dropped tail's last slot holds the logical length, which counts the named
        // slots too. Dropped slots are indexed ones, so that slot is no named one.
        debug_assert!(len > named, "a resized instance dropped an indexed slot");
        let logical = resized_len(&load, Format::Pointers, len)
            .expect("heap invariant: a resized object's tail holds its length");
        let logical = Oop::small_integer(map.len(logical) as i64).expect("a length is small");
        store(map.len(len) - 1, logical.raw());
    }
}

/// What a walk found ([`WorldStop::walk`]).
#[derive(Debug)]
pub struct Walked {
    /// The instances of each class of the plan that has any, dead ones included, by class.
    pub instances: Vec<(ClassIndex, u64)>,
    /// The objects that the caller wanted, by address. Nothing keeps them alive or follows them:
    /// they are good until the next GC point or the stop's collection.
    pub wanted: Vec<Oop>,
    /// The words that the walked objects take once the plan is carried out, all of them alive.
    words: usize,
    /// The stop's round, so that no other stop takes them.
    epoch: u64,
}

/// The room that a stop's copy has ([`WorldStop::room_for`]): good for this stop alone.
#[derive(Debug)]
pub struct Room {
    /// The words that the copy may carve.
    words: usize,
    /// Those of them that it may leave at the ends of its chunks, beside the objects.
    tails: usize,
    epoch: u64,
}

/// Which limit a change of layout would pass ([`Short`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// The address space reserved for a semispace.
    Reservation,
    /// What the heap may hold (`--heap-fixed`, or the heap's bound under its ceiling): the objects
    /// would not fit even after the stop.
    Heap,
    /// The ceiling that the user gave (`--heap-limit`), over both semispaces during the stop.
    Ceiling,
    /// The system's commit limit: Windows refused the memory.
    Commit,
}

/// No room for a change of layout ([`WorldStop::room_for`]): nothing changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Short {
    /// The limit.
    pub limit: Limit,
    /// The words needed under it.
    pub needed_words: usize,
    /// The words it leaves; for [`Limit::Commit`] those committed already.
    pub limit_words: usize,
}

impl Short {
    /// The words that are missing.
    pub fn missing_words(&self) -> usize {
        self.needed_words.saturating_sub(self.limit_words)
    }
}

impl std::fmt::Display for Short {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // What is missing is rounded up, so never 0, and the three numbers agree.
        let missing = self.missing_words().saturating_mul(8).div_ceil(1 << 20);
        let there = self.limit_words.saturating_mul(8) >> 20;
        let (what, advice) = match self.limit {
            Limit::Reservation => (
                "the address space of the heap",
                "start the program with a larger --heap-limit",
            ),
            Limit::Heap => (
                "what the heap may hold",
                "start the program with a larger --heap-limit, or --heap-fixed where that is set",
            ),
            Limit::Ceiling => (
                "the heap limit",
                "start the program with a larger --heap-limit, or with none",
            ),
            Limit::Commit => (
                "what the system grants",
                "end other programs, or give the system a larger paging file",
            ),
        };
        write!(
            f,
            "{missing} MiB more than {what}, {} MiB needed and {there} MiB there: {advice}",
            there + missing
        )
    }
}

impl std::error::Error for Short {}

impl WorldStop<'_> {
    /// For a change that found no instance and so copies nothing (test builds).
    ///
    /// # Panics
    ///
    /// When an object of the semispace, dead ones and those of discarded attempts included, has
    /// fewer slots than its class's record names: [`walk`](Self::walk) missed it.
    #[cfg(any(test, feature = "heap-verify"))]
    pub fn verify_slots(&self) {
        if let Err(fault) = self.heap.shared.verify_slots() {
            panic!("heap-verify after a change without an instance: {fault}");
        }
    }

    /// Every object of the semispace: counts the instances of the plan's classes and collects the
    /// objects that `wanted` takes, which it asks for each one, by several threads at once and
    /// reading only. Dead objects and those of discarded attempts are among them.
    ///
    /// Not the process-local young space (`--low-latency`): only its domains can walk it. So under
    /// that switch a plan that reshapes needs the collection even where no instance is found.
    pub fn walk(
        &mut self,
        plan: &ReshapePlan,
        wanted: &(dyn Fn(&SharedHeap, Oop) -> bool + Sync),
    ) -> Walked {
        let shared = &*self.heap.shared;
        let chunks = lock(&shared.chunks).chunks.clone();
        let space = shared.active_space();
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        let space = space.view();
        let job = WalkJob {
            shared,
            space,
            plan,
            wanted,
            parts: parts(&chunks),
            chunks: &chunks,
            next: AtomicUsize::new(0),
            tallies: Mutex::new(Vec::new()),
        };
        let helpers = job
            .parts
            .len()
            .min(shared.collection_threads(Cause::Reshape))
            .saturating_sub(1);
        if helpers == 0 {
            job.participate();
        } else {
            // ADR-032 B.1, B.4: the stopped workers and the copy threads help, as with a copy.
            let round = shared
                .copiers
                .wake(helpers.saturating_sub(self.others.len()));
            let slot = shared.copiers.slot();
            // SAFETY: the job, once published to the heap's job slot, is withdrawn by `Retract`'s
            // drop, which waits until no helper is inside it, before `job` goes out of scope; a
            // slot that another heap's job holds leaves the walk to this thread.
            let published = unsafe { slot.publish(&job, helpers) };
            let retract = published.then(|| Retract(slot));
            if published {
                for other in stopped(&self.slots, &self.others) {
                    other.wake_for_seats();
                }
            }
            job.participate();
            drop(retract);
            drop(round);
        }
        let tallies = job
            .tallies
            .into_inner()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut counts = vec![0u64; plan.maps().len()];
        let (mut found, mut words) = (Vec::new(), 0);
        for mut tally in tallies {
            for (sum, count) in counts.iter_mut().zip(&tally.counts) {
                *sum += count;
            }
            found.append(&mut tally.wanted);
            words += tally.words;
        }
        found.sort_unstable_by_key(|oop| oop.raw());
        let classes = plan.maps().iter().map(SlotMap::class);
        Walked {
            instances: classes.zip(counts).filter(|&(_, n)| n > 0).collect(),
            wanted: found,
            words,
            epoch: self.epoch,
        }
    }

    /// The objects of the frozen region that `wanted` takes, by address; empty without a region.
    /// Worth its time only where a method of the region was replaced
    /// ([`SharedHeap::region_code_was_replaced`]): every other one is found from its class.
    pub fn walk_region(&mut self, wanted: &(dyn Fn(&SharedHeap, Oop) -> bool + Sync)) -> Vec<Oop> {
        let shared = &*self.heap.shared;
        let region = shared.region_space();
        let starts = lock(&shared.region_state().starts);
        starts
            .iter()
            .map(|&at| region.address(at as usize))
            .filter(|&oop| wanted(shared, oop))
            .collect()
    }

    /// Whether the change that `walked` was walked for has room (see the module): the last
    /// question before anything changes, and a refusal changes nothing. On Windows the copy's
    /// memory is committed here.
    ///
    /// `beside` are words that are free beside everything that stays when the change is made: what its
    /// asker needs to tell others of it. Without them the change could be made and its announcement fail.
    pub fn room_for(
        &mut self,
        plan: &ReshapePlan,
        walked: &Walked,
        beside: usize,
    ) -> Result<Room, Short> {
        assert_eq!(walked.epoch, self.epoch, "a walk of another stop");
        self.assert_clean();
        let shared = &*self.heap.shared;
        let config = shared.held_config();
        let local = if shared.low_latency() {
            shared.local_space().top()
        } else {
            0
        };
        let objects = walked.words.saturating_add(worst(plan, local));
        let stays = objects.saturating_add(beside);
        // Beside the objects a chunk a thread and one a label, as the copy has them open at once,
        // and the ends of full ones, each too short for the object that came next.
        let needed = stays
            .saturating_add(objects / 64)
            .saturating_add(shared.chunk_tails());
        if needed > config.max_words {
            return Err(Short {
                limit: Limit::Reservation,
                needed_words: needed,
                limit_words: config.max_words,
            });
        }
        self.fits_beside(stays)?;
        let given = config.ceiling_words.filter(|_| !config.ceiling_is_default);
        let mut most = config.max_words;
        if let Some(ceiling) = given {
            let beside = shared
                .held_beside_a_copy(needed, ceiling.saturating_sub(local))
                .saturating_add(local);
            most = most.min(ceiling.saturating_sub(beside));
            if needed > most {
                return Err(Short {
                    limit: Limit::Ceiling,
                    needed_words: beside.saturating_add(needed),
                    limit_words: ceiling,
                });
            }
        }
        // Large objects leave longer ends: the copy may use whatever there is, and touches what it
        // carves. Windows has to commit that first, so as much as the ends can come to: each is shorter
        // than the object that found no room there, all of them together than the objects.
        #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
        let words = most;
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        let words = {
            let wanted = needed.saturating_add(objects).min(most);
            shared.commit_for_reshape(needed, wanted, given.is_some())?
        };
        Ok(Room {
            words,
            tails: words - objects,
            epoch: self.epoch,
        })
    }

    /// Whether a change that copies nothing leaves `beside` words free, as [`room_for`](Self::room_for)
    /// asks of one that does.
    pub fn room_beside(&self, walked: &Walked, beside: usize) -> Result<(), Short> {
        assert_eq!(walked.epoch, self.epoch, "a walk of another stop");
        self.fits_beside(walked.words.saturating_add(beside))
    }

    /// Whether `words` stay below the bound of the heap.
    fn fits_beside(&self, words: usize) -> Result<(), Short> {
        let shared = &*self.heap.shared;
        let config = shared.held_config();
        let bound = if shared.compaction().bound_is_compacting() {
            config.compacting_bound_words()
        } else {
            config.bound_words()
        };
        if words > bound {
            return Err(Short {
                limit: Limit::Heap,
                needed_words: words,
                limit_words: bound,
            });
        }
        Ok(())
    }

    /// Visits every root once, this worker's `roots` and those the others lent, with `plan` open
    /// on this thread ([`open_plan`]): a holder that keeps a slot number beside an object
    /// translates it, no oop is replaced and nothing moves.
    pub fn visit_with(&mut self, roots: &mut [&mut dyn Roots], plan: &ReshapePlan) {
        self.assert_clean();
        let _open = open_plan::open(&self.heap.shared, plan);
        for holder in roots {
            holder.trace(Visit::Read, &mut |_| {});
        }
        for slot in stopped(&self.slots, &self.others) {
            slot.trace_lent(Visit::Read, &mut |_| {});
        }
    }

    /// The collection inside this stop whose copy gives the instances their new shape, `room` what
    /// [`room_for`](Self::room_for) answered in it. Once a stop; every address read before it is
    /// out of date after it. The class records say already how many named slots an instance has.
    /// Answers how many instances of each class got another shape, by class: all that are alive,
    /// those of the young space too.
    pub fn collect_with(
        &mut self,
        roots: &mut [&mut dyn Roots],
        plan: &ReshapePlan,
        room: Room,
    ) -> Vec<(ClassIndex, u64)> {
        self.assert_clean();
        assert_eq!(room.epoch, self.epoch, "the room of another stop");
        assert!(self.collected.is_none(), "one collection in a stop");
        self.assert_records(plan);
        let others = stopped(&self.slots, &self.others);
        let heap = &mut *self.heap;
        let me = heap.worker.0;
        let (posted, reshaped) =
            handshake::or_abort_in_stop(me, RoundKind::Collect, others.len(), || {
                let shared = Arc::clone(&heap.shared);
                let wanted = shared.copy_threads_wanted(Cause::Reshape, others.len());
                let round = shared.copiers.wake(wanted);
                let reshaped = heap.collect_in_round(
                    roots,
                    &others,
                    Cause::Reshape,
                    Trigger::Reshape,
                    0,
                    round.woken,
                    Some(Reshaping {
                        plan,
                        tails: room.tails,
                    }),
                );
                drop(round);
                debug_assert!(
                    shared.active_space().top() <= room.words,
                    "the copy carved {} words, {} were tested",
                    shared.active_space().top(),
                    room.words
                );
                heap.refresh();
                (shared.post_pages(), reshaped)
            });
        self.collected = Some(posted);
        let classes = plan.maps().iter().map(SlotMap::class);
        classes.zip(reshaped).filter(|&(_, n)| n > 0).collect()
    }

    fn assert_clean(&self) {
        assert!(
            self.clean > 0,
            "objects change their shape in a clean stop alone (Heap::stop_world_clean)"
        );
    }

    /// The plan fits the class table: identity classes of oop slots, whose records name the new
    /// layout. Nothing could tell later what the copy made by a plan that doesn't.
    fn assert_records(&self, plan: &ReshapePlan) {
        for map in plan.maps() {
            let class = map.class();
            let record = self.heap.classes().get(class);
            let record = record.unwrap_or_else(|| panic!("class {} has no record", class.get()));
            assert!(
                record.branch == Branch::Identity
                    && matches!(
                        record.format,
                        Format::Pointers | Format::Weak | Format::Ephemeron
                    ),
                "class {} has no instances that a plan could reshape",
                class.get()
            );
            assert_eq!(
                record.instance_size,
                map.new_named(),
                "class {}'s record names another layout than the plan",
                class.get()
            );
        }
    }
}

/// The most words that the objects of `words` words can take once `plan` is carried out: as if all
/// grew by the proportion of the class whose smallest instance grows most for its size.
pub(crate) fn worst(plan: &ReshapePlan, words: usize) -> usize {
    let grown = plan
        .maps()
        .iter()
        .filter(|map| map.new_named() > map.old_named())
        .map(|map| {
            // No object of the young space is long enough for an overflow length.
            let old = HEADER_WORDS + map.old_named() as usize;
            let more = (map.new_named() - map.old_named()) as usize;
            words.saturating_mul(more) / old
        })
        .max()
        .unwrap_or(0);
    words.saturating_add(grown)
}

/// The words of chunks that one thread walks at a time: a tenth of a millisecond or so.
const PART_WORDS: usize = 1 << 15;

/// The chunks in parts of about [`PART_WORDS`], a larger chunk alone.
fn parts(chunks: &[Chunk]) -> Vec<Range<usize>> {
    let mut parts = Vec::new();
    let (mut from, mut words) = (0, 0);
    for (k, chunk) in chunks.iter().enumerate() {
        words += chunk.top - chunk.start;
        if words >= PART_WORDS {
            parts.push(from..k + 1);
            (from, words) = (k + 1, 0);
        }
    }
    if from < chunks.len() {
        parts.push(from..chunks.len());
    }
    parts
}

/// What one thread found.
struct Tally {
    /// By the plan's maps.
    counts: Vec<u64>,
    wanted: Vec<Oop>,
    words: usize,
}

/// The walk, shared by the stop's threads.
struct WalkJob<'a> {
    shared: &'a SharedHeap,
    space: View<'a>,
    plan: &'a ReshapePlan,
    wanted: &'a (dyn Fn(&SharedHeap, Oop) -> bool + Sync),
    chunks: &'a [Chunk],
    parts: Vec<Range<usize>>,
    next: AtomicUsize,
    tallies: Mutex<Vec<Tally>>,
}

impl WalkJob<'_> {
    fn chunk(&self, chunk: &Chunk, tally: &mut Tally) {
        let mut at = chunk.start;
        while at < chunk.top {
            let shape = self
                .space
                .shape_at(at)
                .expect("heap invariant: objects lie back to back in a chunk");
            let words = shape.total_words();
            let mut after = words;
            if !shape.header.remote()
                && let Some(k) = self.plan.position(shape.header.class_index())
            {
                tally.counts[k] += 1;
                let map = &self.plan.maps()[k];
                if map.reshapes() {
                    after = NewShape::of(shape.header, shape.len, map).total_words();
                }
            }
            tally.words += after;
            let oop = self.space.address(at);
            if (self.wanted)(self.shared, oop) {
                tally.wanted.push(oop);
            }
            at += words;
        }
    }
}

impl Helpable for WalkJob<'_> {
    fn participate(&self) -> bool {
        let mut mine: Option<Tally> = None;
        while let Some(part) = self.parts.get(self.next.fetch_add(1, Ordering::Relaxed)) {
            let tally = mine.get_or_insert_with(|| Tally {
                counts: vec![0; self.plan.maps().len()],
                wanted: Vec::new(),
                words: 0,
            });
            for chunk in &self.chunks[part.clone()] {
                self.chunk(chunk, tally);
            }
        }
        let took = mine.is_some();
        if let Some(tally) = mine {
            lock(&self.tallies).push(tally);
        }
        took
    }

    fn what(&self) -> &'static str {
        "a walk of the instances"
    }
}

/// Withdraws the walk from the job slot and waits for its helpers, also on a panic's unwinding.
struct Retract<'a>(&'a JobSlot);

impl Drop for Retract<'_> {
    fn drop(&mut self) {
        self.0.retract();
    }
}
