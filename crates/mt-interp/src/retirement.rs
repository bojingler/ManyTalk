//! Region retirement (ADR-018 G.3; WS-A7): the regions of a domain that nobody can ever hold
//! authority over again leave the authority tables, and so does every managed discard, so a long
//! run — a soak, a server — keeps only its live regions instead of one region per process or
//! actor it ever ran (WS-A5's finding) and per unit it left behind (WS-F3's).
//!
//! Three kinds retire, all after settlement proper and never inside a `NoAllocZone`:
//!
//! - **A forgotten process** (`Scheduler::forget_settled`): a child once it has settled, a host's
//!   process once its host forgets it. The scheduler records the pid when it forgets the slot;
//!   every region of `Domain::Process(pid)` outside escrow retires — its home region, the
//!   regions it created, the units claimed into it, and the units it left sealed, which only it
//!   could unseal (§4.17.3; slice A7.4). A host's process that its host re-arms under the same pid
//!   (`Executor::readmit`) is not forgotten and keeps its regions.
//! - **A reclaimed actor** (`Ledger::release_actor`; since slice WS-W2.3 also a collection's,
//!   `Ledger::settle_actor_ephemerons`, ADR-023 D.4): every
//!   region of `Domain::Actor(id)` outside escrow whose actor record is gone — ids carry their
//!   slot's generation and are never reused, so a gone record never comes back. The ledger counts
//!   its reclaims; a batch scans the actor regions only when the count moved.
//! - **A managed discard** (§4.20.1; slice A7.4): nobody can ever hold it again, so every batch
//!   takes the discards there are.
//!
//! **Batched.** [`Interpreter::retire_settled`] runs a batch when enough is pending — the forgotten
//! pids reach a threshold of at least [`PROCESS_BATCH`] and an eighth of the live regions, or the
//! reclaims since the last scan of actor regions reach at least [`ACTOR_BATCH`] and a sixteenth —
//! so a batch's one pass over the live regions costs at most eight region visits per forgotten
//! process (sixteen per reclaimed actor), and the regions waiting for a batch stay a bounded share
//! of the live ones. One batch runs at a time while the backlog is under two thresholds, and one
//! more per further threshold: a worker the system deschedules in the middle of a batch (a machine
//! with more runnable threads than cores) holds the next batch back only until the backlog has
//! doubled, not for as long as it is away. Batches running side by side take disjoint pids, and a
//! region two of them list retires once (`AuthorityTables::retire` re-reads it under the write
//! lock). The live regions include those G.3 never retires — units in escrow, shared regions — so
//! a long run that keeps many of them has larger batches. The executor asks at every
//! scheduling decision (a few relaxed loads while nothing is due; the asking worker publishes its
//! own forgotten pids first, `Scheduler::forgotten_count`) and forces a batch whenever a host
//! forgets a process, so `manytalk test` retires at every test's end.
//!
//! **What the registrations held.** The descriptor of a footprint holds what it covers for as long as it
//! is registered (`footprint_descriptor_object::COVERED`). The batch takes it from the descriptors of the
//! regions it retires and of the storages whose managers have ended, so that a descriptor somebody has kept
//! holds nothing of an ended owner's (§4.12.4). Whoever asks for a collection of the whole heap therefore
//! runs a batch first ([`Interpreter::retire_before_collection`]), as the idle collection does: a small
//! number of owners alone would never reach a threshold. A collection that an allocation begins makes none
//! due, so that `ledgerCounts`' `regions` changes where somebody asks for it or a threshold is reached, and
//! not wherever the heap is full.
//!
//! **Unobservable.** A retired tag keeps its region's kind — a process's, an actor's, a
//! discard's — and whether it was sealed, and a retired region id whether it was sealed, so the
//! boundary engine, the barrier, `is_sealed` and a `RegionDescriptor`'s `isSealed` answer as
//! they did; freed footprint ids keep their validity. `ledgerCounts`' `regions` counts the live
//! regions.
//!
//! **The reissue** (ADR-022 J row 5; slice WS-A12.3). Every retired tag awaits a full
//! collection's census: [`Interpreter::install_tag_census`] registers the authority tables'
//! hooks with the heap (`mt_authority::TagReissue`) — since slice WS-W2.1 eagerly, as the session
//! is wired, the hooks carrying the collector's weak policy too (ADR-023 B.2), and at the latest
//! before the session's first retirement batch —, and from then on every collection while a tag
//! awaits notes the tags its survivors carry and
//! frees the retired ones none carries, inside its round, every authority cache flushed — the
//! scheduler's processes through its `Quiescer`, the shared epoch advanced, as
//! `flush_every_cache_in_round` does. A free tag is issued again before the high-water mark
//! grows, so the tag budget bounds the tags held at once.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use mt_core::ActorId;

use crate::Interpreter;
use crate::primitives::{release_all_covered, release_covered};

/// The fewest forgotten pids that start a batch of their own.
pub const PROCESS_BATCH: usize = 256;

/// The fewest actor reclaims that start a batch of their own.
pub const ACTOR_BATCH: u64 = 16;

/// [`RetirementState`]'s running count while a forced batch runs alone.
const EXCLUSIVE: usize = usize::MAX;

/// The session's retirement bookkeeping, in the shared `World`.
#[derive(Debug)]
pub struct RetirementState {
    /// Forgotten pids that start a batch: [`PROCESS_BATCH`] or an eighth of the live regions at
    /// the last batch, whichever is larger.
    process_threshold: AtomicUsize,
    /// Reclaims that start a batch: [`ACTOR_BATCH`] or a sixteenth of the live regions.
    actor_threshold: AtomicU64,
    /// The ledger's reclaim count when actor regions were last scanned.
    scanned_reclaims: AtomicU64,
    /// Regions retired in this session.
    retired: AtomicU64,
    /// Batches run in this session.
    batches: AtomicU64,
    /// Descriptors of shared storages' footprints that the batches looked at.
    descriptors: AtomicU64,
    /// The batches running now — one at a time while the backlog is under two thresholds (ADR-018
    /// G.4, WS-A7 slice A7.3: with fifteen workers settling a million invocations a second,
    /// workers that all found a batch due took the slot table's shard locks in turn, each batch
    /// finding little left), one more per further threshold — or [`EXCLUSIVE`] while a forced
    /// batch runs.
    running: AtomicUsize,
}

impl Default for RetirementState {
    fn default() -> RetirementState {
        RetirementState {
            process_threshold: AtomicUsize::new(PROCESS_BATCH),
            actor_threshold: AtomicU64::new(ACTOR_BATCH),
            scanned_reclaims: AtomicU64::new(0),
            retired: AtomicU64::new(0),
            batches: AtomicU64::new(0),
            descriptors: AtomicU64::new(0),
            running: AtomicUsize::new(0),
        }
    }
}

impl RetirementState {
    /// Regions retired so far in this session.
    pub fn retired(&self) -> u64 {
        self.retired.load(Ordering::Relaxed)
    }

    /// Retirement batches run so far in this session.
    pub fn batches(&self) -> u64 {
        self.batches.load(Ordering::Relaxed)
    }

    /// Descriptors of shared storages' footprints that the batches have looked at so far in this session,
    /// to take from those of ended managers what they covered. It is to grow with these alone, and not
    /// with what others keep.
    pub fn descriptors(&self) -> u64 {
        self.descriptors.load(Ordering::Relaxed)
    }
}

impl Interpreter {
    /// The session's retirement bookkeeping.
    pub fn retirement(&self) -> &RetirementState {
        &self.world.retirement
    }

    /// Registers the authority tables' part in every later full collection with the session's
    /// heap (ADR-022 J row 5; [`mt_heap::SharedHeap::set_collection_hooks`]): the tag census and
    /// the reissue of the retired tags it proves absent, every authority cache flushed inside the
    /// collection's round (`mt_authority::TagReissue`, its flush the scheduler's), and since slice
    /// WS-W2.1 the collection's **weak policy** (ADR-023 B.2, C.2, C.3:
    /// `mt_authority::SessionWeakPolicy`), so that a weak object of region 0, a shared region, a
    /// lent region or an owner inside a transaction attempt holds strongly for the collection.
    /// The session calls it **eagerly**, once its scheduler is final and before anything runs
    /// (`manytalk`'s `Session::over_with`) — a session that never retires still needs its weak
    /// policy —, and every retirement batch calls it too, for an embedder that did not; before
    /// it, no tag awaits a proof but a restored image's, which the first collection after it
    /// censuses, and the heap applies B.2's table without the tables
    /// (`mt_heap::DefaultWeakPolicy`). Idempotent, and the heap keeps the first registration, so
    /// it is called after `set_scheduler`.
    pub fn install_tag_census(&self) {
        if self.shared_heap.has_collection_hooks() {
            return;
        }
        let flush: Arc<dyn mt_authority::Quiescer + Send + Sync> = self.sched.clone();
        let hooks = mt_authority::TagReissue::new(Arc::clone(&self.authority), flush);
        self.shared_heap.set_collection_hooks(Arc::new(hooks));
    }

    /// Runs one retirement batch when one is due — always when `force`d and anything is pending
    /// (a host forgets a process) — and answers the number of regions it retired (see the module
    /// documentation). Never call it inside a settlement: it takes the authority tables' locks
    /// and allocates. The first batch registers the tag census
    /// ([`install_tag_census`](Self::install_tag_census)).
    pub fn retire_settled(&self, force: bool) -> usize {
        let state = &self.world.retirement;
        let pending = self.sched.forgotten_count();
        let reclaimed = self.ledger.reclaimed_actors();
        let reclaims = reclaimed.saturating_sub(state.scanned_reclaims.load(Ordering::Relaxed));
        // A forced batch runs whatever the count says: workers publish their forgotten pids to
        // it in steps (`Scheduler::forget_settled`), so it may lag behind the pids pending.
        let due = if force {
            true
        } else {
            pending >= state.process_threshold.load(Ordering::Relaxed)
                || reclaims >= state.actor_threshold.load(Ordering::Relaxed)
        };
        if !due {
            return 0;
        }
        if force {
            // A host forgetting a process: the batches running finish first, then this one runs
            // alone, so every region pending when it began has retired when it returns.
            while state
                .running
                .compare_exchange(0, EXCLUSIVE, Ordering::Acquire, Ordering::Relaxed)
                .is_err()
            {
                std::thread::yield_now();
            }
            let retired = self.retirement_batch(pending, reclaimed, reclaims);
            state.running.store(0, Ordering::Release);
            return retired;
        }
        // One batch at a time while the backlog is under two thresholds — a batch due meanwhile is
        // the running one's, or this worker's next look —, one more per further threshold, so
        // the backlog a descheduled batch leaves behind starts a batch of its own (see the module
        // documentation). Never beside a forced batch: `running` is then `EXCLUSIVE`, never below
        // `allowed`, and the count is raised only once it is (`then`, not the eager `then_some`,
        // whose `n + 1` overflowed beside a forced batch; slice WS-K79).
        let allowed = (pending / state.process_threshold.load(Ordering::Relaxed).max(1)).max(1);
        if state
            .running
            .try_update(Ordering::Acquire, Ordering::Relaxed, |n| {
                (n < allowed).then(|| n + 1)
            })
            .is_err()
        {
            return 0;
        }
        let retired = self.retirement_batch(pending, reclaimed, reclaims);
        state.running.fetch_sub(1, Ordering::Release);
        retired
    }

    /// A batch before a collection of the whole heap that somebody asked for, so that it finds what
    /// only the registrations of ended owners held. It takes the tables' locks, as every batch does,
    /// and it adds its time to what the caller waits.
    pub fn retire_before_collection(&self) {
        self.retire_settled(true);
    }

    /// One retirement batch (the caller counted itself in `running`).
    fn retirement_batch(&self, pending: usize, reclaimed: u64, reclaims: u64) -> usize {
        // The tags this batch retires await a census (ADR-022 J row 5).
        self.install_tag_census();
        let state = &self.world.retirement;
        let mut pids = Vec::with_capacity(pending);
        self.sched.take_forgotten(&mut pids);
        pids.sort_unstable();
        let scan_actors = reclaims > 0;
        let ledger = &self.ledger;
        let gone = |actor: ActorId| ledger.with_actor(actor, |_| ()).is_none();
        let retired = self.authority.retire_owners(
            &pids,
            scan_actors.then_some(&gone as &dyn Fn(ActorId) -> bool),
        );
        self.release_ended_registrations(&retired);
        let retired = retired.regions;
        if scan_actors {
            // Reclaims that happened during the scan are caught by the next one.
            state
                .scanned_reclaims
                .fetch_max(reclaimed, Ordering::Relaxed);
        }
        let live = self.authority.region_count();
        state
            .process_threshold
            .store(PROCESS_BATCH.max(live / 8), Ordering::Relaxed);
        state
            .actor_threshold
            .store(ACTOR_BATCH.max(live as u64 / 16), Ordering::Relaxed);
        state.retired.fetch_add(retired as u64, Ordering::Relaxed);
        state.batches.fetch_add(1, Ordering::Relaxed);
        retired
    }

    /// Takes from the descriptors of the registrations that have ended with their owners what they
    /// covered, so that whoever keeps one, a lapsed offer's summary for example, holds nothing of the
    /// owner's by it (§4.12.4, §19.12.3): those in the lists of the regions retired, and those of the
    /// shared storages whose managers have ended, which the session records weakly, by manager
    /// (`World::storage_descriptors`). There is no safepoint between the retirement, which leaves the
    /// controls without a root, and this, so the work grows with what has ended and not with what others
    /// keep.
    fn release_ended_registrations(&self, retired: &mt_authority::Retired) {
        for &control in &retired.controls {
            release_all_covered(&self.shared_heap, control);
        }
        for &manager in &retired.managers {
            let looked_at =
                (self.world.storage_descriptors).take(&self.shared_heap, manager, |descriptor| {
                    release_covered(&self.shared_heap, descriptor)
                });
            (self.world.retirement.descriptors).fetch_add(looked_at as u64, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_heap::{Heap, HeapConfig};

    #[test]
    fn a_batch_beside_a_forced_one_is_refused_without_overflow() {
        // Slice WS-K79: while a forced batch runs alone, `running` holds `EXCLUSIVE`
        // (`usize::MAX`), and a batch due at a worker's scheduling decision is refused. Its
        // count was raised eagerly (`then_some(n + 1)`), which overflowed there: a panic in a
        // debug build, a wrapped value thrown away in a release build. A threshold of 0 makes the
        // batch due with nothing pending.
        let heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let interp = Interpreter::new(&heap);
        let state = &interp.world.retirement;
        state.process_threshold.store(0, Ordering::Relaxed);
        state.running.store(EXCLUSIVE, Ordering::Relaxed);
        assert_eq!(
            interp.retire_settled(false),
            0,
            "refused beside the forced batch"
        );
        assert_eq!(state.running.load(Ordering::Relaxed), EXCLUSIVE);
        assert_eq!(state.batches(), 0, "no batch ran");
        // Once the forced batch has ended, the same batch runs.
        state.running.store(0, Ordering::Relaxed);
        assert_eq!(interp.retire_settled(false), 0, "nothing to retire");
        assert_eq!(
            (state.batches(), state.running.load(Ordering::Relaxed)),
            (1, 0)
        );
    }
}
