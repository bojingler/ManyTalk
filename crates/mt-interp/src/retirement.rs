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
//! - **A reclaimed actor** (`Ledger::release_actor`, `Ledger::close_idle_actors_since`): every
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
//! of the live ones. The live regions include those G.3 never retires — units in escrow, shared
//! regions — so a long run that keeps many of them has larger batches. The executor asks at every
//! scheduling decision (a few relaxed loads while nothing is due; the asking worker publishes its
//! own forgotten pids first, `Scheduler::forgotten_count`) and forces a batch whenever a host
//! forgets a process, so `manytalk test` retires at every test's end.
//!
//! **Unobservable.** A retired tag keeps its region's kind — a process's, an actor's, a
//! discard's — and whether it was sealed, and a retired region id whether it was sealed, so the
//! boundary engine, the barrier, `is_sealed` and a `RegionDescriptor`'s `isSealed` answer as
//! they did; freed footprint ids keep their validity. `ledgerCounts`' `regions` counts the live
//! regions.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use mt_core::ActorId;

use crate::Interpreter;

/// The fewest forgotten pids that start a batch of their own.
pub const PROCESS_BATCH: usize = 256;

/// The fewest actor reclaims that start a batch of their own.
pub const ACTOR_BATCH: u64 = 16;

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
    /// Whether a worker runs a batch now: one batch at a time (ADR-018 G.4, WS-A7 slice A7.3 —
    /// with fifteen workers settling a million invocations a second, workers that all found a
    /// batch due took the slot table's shard locks in turn, each batch finding little left).
    running: AtomicBool,
}

impl Default for RetirementState {
    fn default() -> RetirementState {
        RetirementState {
            process_threshold: AtomicUsize::new(PROCESS_BATCH),
            actor_threshold: AtomicU64::new(ACTOR_BATCH),
            scanned_reclaims: AtomicU64::new(0),
            retired: AtomicU64::new(0),
            batches: AtomicU64::new(0),
            running: AtomicBool::new(false),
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
}

impl Interpreter {
    /// Runs one retirement batch when one is due — always when `force`d and anything is pending
    /// (a host forgets a process) — and answers the number of regions it retired (see the module
    /// documentation). Never call it inside a settlement: it takes the authority tables' locks
    /// and allocates.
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
        // One batch at a time: a batch due meanwhile is another worker's — or this one's next
        // look —, except a forced one (a host forgetting a process), which waits for the running
        // batch and then runs its own.
        while state.running.swap(true, Ordering::Acquire) {
            if !force {
                return 0;
            }
            std::thread::yield_now();
        }
        let retired = self.retirement_batch(pending, reclaimed, reclaims);
        state.running.store(false, Ordering::Release);
        retired
    }

    /// One retirement batch (the caller holds the batch flag).
    fn retirement_batch(&self, pending: usize, reclaimed: u64, reclaims: u64) -> usize {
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
}
