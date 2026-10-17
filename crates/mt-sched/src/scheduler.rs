//! The shared scheduling state of ADR-011 A.1: slots, bands, park and wake, seeded decisions,
//! checkpoints, services, timers, the deadlock report.

use std::cell::Cell;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::{Duration, Instant};

thread_local! {
    /// The worker the current thread runs the executor loop of (`Scheduler::enter_worker`);
    /// its requeues and wakes go to its own deque, a non-worker thread's to the injector.
    static CURRENT_WORKER: Cell<Option<u32>> = const { Cell::new(None) };
}

use mt_authority::{Domain, Quiescer};
use mt_core::{CheckpointId, ChildIdx, Deadline, Oop, Pid, PoolId, ServiceId, WorkerId};
use mt_ledger::WaitList;
use mt_process::{Process, WaitReason};

use crate::Xorshift64Star;
use crate::schedule::{Arrival, ScheduleProgress, ValidatedScript};

/// The band a process runs in unless a facility says otherwise (1 = normal; 0 low, 2 high).
pub const DEFAULT_BAND: u8 = 1;

/// Weighted round-robin weights of the three bands (ADR-011 A.1, ADR-003 amendment).
pub const DEFAULT_WEIGHTS: [u32; 3] = [1, 4, 16];

/// The largest quantum reference mode draws, and the quantum used when no other process is
/// runnable (the preemption point is then irrelevant to the interleaving).
pub const DEFAULT_QUANTUM: u32 = 1024;

/// Checkpoint pass events kept for `scheduleStatus` and the `checkpoints` results entry.
const TRACE_LIMIT: usize = 4096;

/// The payload of `WaitReason::Checkpoint` while a process waits for an undeclared name
/// through `Checkpoint await:` (no declaration position exists for it).
const AWAIT_UNDECLARED: CheckpointId = CheckpointId(u16::MAX);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The execution model (ADR-011 A).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Slice 1: one worker, every scheduling decision drawn from the seed; the clock is
    /// virtual.
    Reference {
        /// The seed of every decision (`--seed N`, default 1).
        seed: u64,
    },
    /// Slice 2 (ADR-011 A.2): N worker threads over a shared heap, each with a work deque (the
    /// mutex-protected deque of the record, Chase–Lev deferred) and a global injection queue,
    /// the real clock, no seeded decision (an unscripted checkpoint is a no-op), a wall-clock
    /// timeout per test instead of structural deadlock detection alone.
    Parallel {
        /// Number of worker threads (`--workers N`).
        workers: u32,
    },
}

/// Lifecycle state of a [`ProcessSlot`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SlotState {
    /// In a run queue, waiting to be picked.
    Runnable = 0,
    /// A worker holds the process.
    Running = 1,
    /// Parked on `wait_edge`.
    Waiting = 2,
    /// Settled; the process stays in the slot for the host that created it.
    Terminal = 3,
}

impl SlotState {
    fn from_u8(v: u8) -> SlotState {
        match v {
            0 => SlotState::Runnable,
            1 => SlotState::Running,
            2 => SlotState::Waiting,
            _ => SlotState::Terminal,
        }
    }

    /// The Symbol `processesSnapshot` reports.
    pub const fn name(self) -> &'static str {
        match self {
            SlotState::Runnable => "runnable",
            SlotState::Running => "running",
            SlotState::Waiting => "waiting",
            SlotState::Terminal => "terminal",
        }
    }
}

/// One process of the scheduler (ADR-011 A.1 `ProcessSlot`), indexed by its `Pid`.
#[derive(Debug)]
pub struct ProcessSlot {
    /// The process while no worker runs it (`None` while `Running`).
    process: Mutex<Option<Box<Process>>>,
    state: AtomicU8,
    /// A wake that arrived while the process was `Running`, consumed by the next `park`.
    wake_pending: AtomicBool,
    band: AtomicU8,
    pool: PoolId,
}

impl ProcessSlot {
    fn new(band: u8, pool: PoolId) -> ProcessSlot {
        let slot = ProcessSlot {
            process: Mutex::new(None),
            state: AtomicU8::new(SlotState::Running as u8),
            wake_pending: AtomicBool::new(false),
            band: AtomicU8::new(band),
            pool,
        };
        // A std mutex initialises its lock lazily on first use (a boxed pthread mutex on
        // macOS); the first lock of this one must not be the wake inside a settlement.
        drop(lock(&slot.process));
        slot
    }

    /// The lifecycle state.
    pub fn state(&self) -> SlotState {
        SlotState::from_u8(self.state.load(Ordering::Acquire))
    }

    /// The priority band.
    pub fn band(&self) -> u8 {
        self.band.load(Ordering::Relaxed)
    }

    /// The pool the process is eligible for.
    pub fn pool(&self) -> PoolId {
        self.pool
    }

    fn set_state(&self, state: SlotState) {
        self.state.store(state as u8, Ordering::Release);
    }

    fn transition(&self, from: SlotState, to: SlotState) -> bool {
        self.state
            .compare_exchange(from as u8, to as u8, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
}

/// What `park` answers (ADR-011 A.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parked {
    /// The process waits; a `wake` will requeue it.
    Waiting,
    /// A wake arrived before the park was recorded: the process is runnable again.
    WokenMeanwhile,
}

/// The frame context a runtime-internal checkpoint is reached in (ADR-003: "park inside
/// primitive X" is ambiguous once cleanups run; a script pins it with `checkpoint:in:`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameContext {
    /// `"Method"`, `"Block"` or `"none"` (no Smalltalk frame).
    pub kind: &'static str,
    /// The selector of the top non-native frame's method (`"[]"` for a block), or empty.
    pub selector: String,
}

impl FrameContext {
    /// No frame.
    pub fn none() -> FrameContext {
        FrameContext {
            kind: "none",
            selector: String::new(),
        }
    }

    /// Whether a pinned context string denotes this frame: the selector alone, the kind
    /// alone, or `"<kind> <selector>"`.
    pub fn matches(&self, pin: &str) -> bool {
        pin == self.selector
            || pin == self.kind
            || pin == format!("{} {}", self.kind, self.selector)
    }
}

/// The answer to an arrival at a checkpoint (ADR-011 A.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Continue.
    Proceed,
    /// Continue, but yield first: an unscripted checkpoint decided by the seed.
    Yield,
    /// Hold: park with `WaitReason::Checkpoint(id)`; re-arrive when woken.
    Hold(CheckpointId),
    /// A script error (a second process at a consumed name, a frame-context mismatch): the
    /// run fails with this message.
    Error(String),
}

/// What `scheduleStatus` answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptStatus {
    /// Whether a script is installed.
    pub installed: bool,
    /// Whether every declared checkpoint has been arrived at (`true` without a script).
    pub complete: bool,
    /// Declared checkpoints not arrived at yet, in topological order.
    pub remaining: Vec<String>,
    /// Names passed since the trace was last cleared, in pass order.
    pub trace: Vec<String>,
}

/// One row of `processesSnapshot` (§31: no worker ids, no record indices).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProcessInfo {
    /// The pid.
    pub pid: Pid,
    /// The `Process` object (its `NAME` slot is the diagnostic name), or `Oop::NULL`.
    pub object: Oop,
    /// The band.
    pub band: u8,
    /// The lifecycle state.
    pub state: SlotState,
    /// The logical kind of the wait while `Waiting`.
    pub wait_kind: Option<&'static str>,
    /// Interpreter steps executed so far.
    pub steps: u64,
}

struct Queues {
    bands: [VecDeque<Pid>; 3],
}

impl Queues {
    fn len(&self) -> usize {
        self.bands.iter().map(VecDeque::len).sum()
    }

    fn empty() -> Queues {
        Queues {
            bands: [VecDeque::new(), VecDeque::new(), VecDeque::new()],
        }
    }

    /// Removes `pid` wherever it sits; `true` when found.
    fn remove(&mut self, pid: Pid) -> bool {
        for band in self.bands.iter_mut() {
            if let Some(i) = band.iter().position(|&p| p == pid) {
                band.remove(i);
                return true;
            }
        }
        false
    }
}

/// The work deque of one worker (ADR-011 A.2: `Mutex<VecDeque<Pid>>` behind `push/pop/steal`,
/// one per band): the owner pushes at the back and pops at the front — a process that yields
/// goes behind the others of its band, which is the service guarantee of §27.2 on one worker —,
/// a thief takes from the back. The record names Chase–Lev as the lock-free successor; it needs
/// `unsafe` outside `mt-heap` (ADR-007) and is deferred until the soak shows this lock.
struct WorkDeque {
    bands: Mutex<Queues>,
    /// Weighted round-robin position of the owner's band choice (no randomness in parallel
    /// mode).
    turn: AtomicU32,
}

impl WorkDeque {
    fn new() -> WorkDeque {
        let deque = WorkDeque {
            bands: Mutex::new(Queues::empty()),
            turn: AtomicU32::new(0),
        };
        drop(lock(&deque.bands));
        deque
    }

    fn len(&self) -> usize {
        lock(&self.bands).len()
    }
}

struct Installed {
    name: String,
    progress: ScheduleProgress<'static>,
}

/// Submitted service operations (B.3): the pid waiting for each, and the completions that
/// arrived before their pid was registered (the pool thread can be faster than the primitive).
#[derive(Default)]
struct ServiceTable {
    waiting: HashMap<ServiceId, Pid>,
    early: HashSet<ServiceId>,
}

#[derive(Default)]
struct CheckpointState {
    script: Option<Installed>,
    /// Declared names consumed by an arrival, and the process that arrived.
    holders: HashMap<String, Pid>,
    /// Processes holding at a declared name (not yet released).
    held: Vec<(Pid, String)>,
    /// Processes parked by `Checkpoint await:` on a name.
    awaiters: Vec<(Pid, String)>,
    /// Every name arrived at since the last clear (declared or not), for `await`.
    arrived: HashSet<String>,
    /// Pass events since the last clear.
    trace: VecDeque<String>,
    /// Names of scripts that were complete when uninstalled, for the host's `orders`.
    completed: Vec<String>,
}

/// Shared scheduling state (ADR-011 A.1); every method takes `&self`.
pub struct Scheduler {
    mode: Mode,
    seed: AtomicU64,
    weights: [u32; 3],
    quantum_max: u32,
    rng: Mutex<Xorshift64Star>,
    slots: RwLock<Vec<Option<Arc<ProcessSlot>>>>,
    /// The injection queue: every runnable process in reference mode; in parallel mode the
    /// spawns and wakes of non-worker threads (the host, the service pool).
    queues: Mutex<Queues>,
    /// One deque per worker in parallel mode; empty in reference mode.
    deques: Vec<WorkDeque>,
    runnable: Condvar,
    /// Workers waiting in `wait_for_runnable` (a push notifies only when someone waits).
    idle_workers: AtomicUsize,
    checkpoints: Mutex<CheckpointState>,
    services: Mutex<ServiceTable>,
    timers: Mutex<BinaryHeap<Reverse<(Deadline, Pid)>>>,
    clock: AtomicU64,
    origin: Instant,
    next_pid: AtomicU32,
    live: AtomicUsize,
    picks: AtomicU64,
    picks_turn: AtomicU32,
    steals: AtomicU64,
}

impl std::fmt::Debug for Scheduler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scheduler")
            .field("mode", &self.mode)
            .field("live", &self.live_count())
            .field("runnable", &self.runnable_count())
            .finish()
    }
}

impl Scheduler {
    /// A scheduler in `mode` with the default weights and quantum.
    pub fn new(mode: Mode) -> Scheduler {
        let seed = match mode {
            Mode::Reference { seed } => seed,
            Mode::Parallel { .. } => 1,
        };
        let sched = Scheduler {
            mode,
            seed: AtomicU64::new(seed),
            weights: DEFAULT_WEIGHTS,
            quantum_max: DEFAULT_QUANTUM,
            rng: Mutex::new(Xorshift64Star::new(seed)),
            slots: RwLock::new(Vec::new()),
            queues: Mutex::new(Queues::empty()),
            deques: match mode {
                Mode::Reference { .. } => Vec::new(),
                Mode::Parallel { workers } => {
                    (0..workers.max(1)).map(|_| WorkDeque::new()).collect()
                }
            },
            runnable: Condvar::new(),
            idle_workers: AtomicUsize::new(0),
            checkpoints: Mutex::new(CheckpointState::default()),
            services: Mutex::new(ServiceTable::default()),
            timers: Mutex::new(BinaryHeap::new()),
            clock: AtomicU64::new(0),
            origin: Instant::now(),
            next_pid: AtomicU32::new(1),
            live: AtomicUsize::new(0),
            picks: AtomicU64::new(0),
            picks_turn: AtomicU32::new(0),
            steals: AtomicU64::new(0),
        };
        sched.warm_locks();
        sched
    }

    /// Touches every lock once so that its lazy initialisation (a boxed pthread primitive on
    /// macOS) happens here and never inside a settlement, which allocates nothing (§27.6.8).
    fn warm_locks(&self) {
        drop(lock(&self.rng));
        drop(lock(&self.queues));
        drop(self.slots.read().unwrap_or_else(PoisonError::into_inner));
        drop(lock(&self.checkpoints));
        drop(lock(&self.services));
        drop(lock(&self.timers));
        self.runnable.notify_all();
    }

    /// The same scheduler with other band weights (`--band-weights a,b,c`); a zero weight
    /// never starves a band because a band is skipped only while empty.
    pub fn with_weights(mut self, weights: [u32; 3]) -> Scheduler {
        self.weights = weights.map(|w| w.max(1));
        self
    }

    /// The same scheduler with another largest quantum.
    pub fn with_quantum(mut self, quantum: u32) -> Scheduler {
        self.quantum_max = quantum.max(1);
        self
    }

    /// The mode.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The current seed.
    pub fn seed(&self) -> u64 {
        self.seed.load(Ordering::Relaxed)
    }

    /// The band weights.
    pub fn weights(&self) -> [u32; 3] {
        self.weights
    }

    /// Restarts the decision stream from `seed` (`--seeds A..B` runs a test per seed).
    pub fn reseed(&self, seed: u64) {
        self.seed.store(seed, Ordering::Relaxed);
        *lock(&self.rng) = Xorshift64Star::new(seed);
    }

    fn is_reference(&self) -> bool {
        matches!(self.mode, Mode::Reference { .. })
    }

    /// Number of workers the scheduler was configured for (1 in reference mode).
    pub fn workers(&self) -> u32 {
        match self.mode {
            Mode::Reference { .. } => 1,
            Mode::Parallel { workers } => workers.max(1),
        }
    }

    /// Declares the current thread the executor loop of `worker` (parallel mode): its requeues
    /// and wakes go to its own deque. A thread that never calls this (the service pool, a host
    /// outside the loop) pushes to the injection queue. No API answers a worker identity to
    /// Smalltalk code (ADR-006 hook 10); this is the executor's own bookkeeping.
    pub fn enter_worker(&self, worker: WorkerId) {
        CURRENT_WORKER.with(|w| w.set(Some(worker.0)));
    }

    /// The deque of the current thread's worker, if it has one.
    fn own_deque(&self) -> Option<&WorkDeque> {
        let index = CURRENT_WORKER.with(Cell::get)?;
        self.deques.get(index as usize)
    }

    /// A fresh pid: the index of the slot the process will occupy.
    pub fn next_pid(&self) -> u32 {
        self.next_pid.fetch_add(1, Ordering::Relaxed)
    }

    /// The slot of `pid`, if the process exists.
    pub fn slot(&self, pid: Pid) -> Option<Arc<ProcessSlot>> {
        self.slots
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(pid.0 as usize)
            .cloned()
            .flatten()
    }

    /// Every pid that has a slot, ascending.
    pub fn pids(&self) -> Vec<Pid> {
        self.slots
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .enumerate()
            .filter(|(_, s)| s.is_some())
            .map(|(i, _)| Pid(i as u32))
            .collect()
    }

    fn push_runnable(&self, pid: Pid, band: u8) {
        self.push(pid, band, true);
    }

    /// Pushes `pid` onto the current worker's deque (or the injection queue) and, with
    /// `wake_idle`, wakes one idle worker for it.
    fn push(&self, pid: Pid, band: u8, wake_idle: bool) {
        // A push from inside settlement (a `NoAllocZone`, §27.6.8) goes to the injection queue,
        // whose bands `spawn` keeps large enough for every live process; a worker's own deque is
        // not reserved, and growing it there would allocate.
        let own = if mt_core::no_alloc::is_active() {
            None
        } else {
            self.own_deque()
        };
        match own {
            Some(deque) => {
                lock(&deque.bands).bands[band.min(2) as usize].push_back(pid);
            }
            None => {
                lock(&self.queues).bands[band.min(2) as usize].push_back(pid);
            }
        }
        if wake_idle && (self.idle_workers.load(Ordering::Acquire) > 0 || self.is_reference()) {
            // Under the injector's lock, which a waiter holds from its emptiness check into
            // its wait: the notification is never lost between the two. One new runnable
            // process needs one worker: waking every idle worker for it made them all contend
            // for the queue locks (the soak's profile, ADR-011 A.2). The reference worker is the
            // only waiter of its mode, so it is woken either way.
            let _serialised = lock(&self.queues);
            self.runnable.notify_one();
        }
    }

    /// Weighted round-robin over the non-empty bands of `queues` without randomness: the
    /// position `turn` walks the weights, so the high band is served `weights[2]` times per
    /// cycle, the low band `weights[0]` times, and a band is never skipped while it has work.
    fn pop_weighted(&self, queues: &mut Queues, turn: &AtomicU32) -> Option<Pid> {
        let total: u32 = self.weights.iter().sum();
        let start = turn.fetch_add(1, Ordering::Relaxed) % total.max(1);
        let mut at = start;
        for _ in 0..3 {
            let band = if at < self.weights[0] {
                0
            } else if at < self.weights[0] + self.weights[1] {
                1
            } else {
                2
            };
            if let Some(pid) = queues.bands[band].pop_front() {
                return Some(pid);
            }
            // That band is empty: move on to the next band's first position.
            at = match band {
                0 => self.weights[0],
                1 => self.weights[0] + self.weights[1],
                _ => 0,
            };
        }
        queues.bands.iter_mut().find_map(VecDeque::pop_front)
    }

    /// Parallel mode: own deque, then the injection queue, then a steal from another worker's
    /// deque (the back, where the owner pushes), pool eligibility checked on the stolen pid.
    fn pick_parallel(&self, worker: WorkerId) -> Option<Pid> {
        let n = self.deques.len();
        let me = worker.0 as usize;
        if let Some(deque) = self.deques.get(me) {
            let mut queues = lock(&deque.bands);
            if let Some(pid) = self.pop_weighted(&mut queues, &deque.turn) {
                return Some(pid);
            }
        }
        {
            let mut queues = lock(&self.queues);
            if let Some(pid) = self.pop_weighted(&mut queues, &self.picks_turn) {
                return Some(pid);
            }
        }
        let my_pool = self.worker_pool(worker);
        for k in 1..n.max(1) {
            let victim = (me + k) % n;
            let deque = &self.deques[victim];
            let mut queues = lock(&deque.bands);
            for band in (0..3).rev() {
                let Some(pid) = queues.bands[band].pop_back() else {
                    continue;
                };
                if self.slot(pid).is_none_or(|s| s.pool() == my_pool) {
                    self.steals.fetch_add(1, Ordering::Relaxed);
                    return Some(pid);
                }
                // Not eligible for this pool: put it back where it was.
                queues.bands[band].push_back(pid);
            }
        }
        None
    }

    /// The pool `worker` serves: one default pool in M2 (§6.6; ADR-011 A.2 "one default pool").
    fn worker_pool(&self, _worker: WorkerId) -> PoolId {
        PoolId::DEFAULT
    }

    /// Steals so far (diagnostics of the soak).
    pub fn steals(&self) -> u64 {
        self.steals.load(Ordering::Relaxed)
    }

    /// Admits `process` (whose `pid` names its slot) as runnable in `band` and `pool`. A slot
    /// left `Terminal` by an earlier life of the same pid is reused (hosts re-arm their
    /// processes, `Interpreter::start_send`).
    pub fn spawn(&self, process: Box<Process>, band: u8, pool: PoolId) -> Pid {
        let pid = Pid(process.pid);
        let band = band.min(2);
        let slot = {
            let mut slots = self.slots.write().unwrap_or_else(PoisonError::into_inner);
            let index = pid.0 as usize;
            if slots.len() <= index {
                slots.resize_with(index + 1, || None);
            }
            match &slots[index] {
                Some(existing) if existing.state() == SlotState::Terminal => {
                    existing.band.store(band, Ordering::Relaxed);
                    Arc::clone(existing)
                }
                Some(_) => panic!("spawn: pid {} is still alive", pid.0),
                None => {
                    let slot = Arc::new(ProcessSlot::new(band, pool));
                    slots[index] = Some(Arc::clone(&slot));
                    slot
                }
            }
        };
        *lock(&slot.process) = Some(process);
        slot.wake_pending.store(false, Ordering::Release);
        slot.set_state(SlotState::Runnable);
        let live = self.live.fetch_add(1, Ordering::AcqRel) + 1;
        {
            // Every live process fits every band without growing a queue later: wakes happen
            // inside settlement, which must not allocate (§27.6.8).
            let mut queues = lock(&self.queues);
            for queue in queues.bands.iter_mut() {
                queue.reserve(live.saturating_sub(queue.len()));
            }
        }
        self.push_runnable(pid, band);
        pid
    }

    /// Picks the next runnable process for `worker` (weighted round-robin over the bands; the
    /// band is drawn from the seed when several have work) and marks it `Running`.
    pub fn pick(&self, worker: WorkerId) -> Option<Pid> {
        if !self.is_reference() {
            let pid = self.pick_parallel(worker)?;
            self.picks.fetch_add(1, Ordering::Relaxed);
            if let Some(slot) = self.slot(pid) {
                slot.wake_pending.store(false, Ordering::Release);
                slot.set_state(SlotState::Running);
            }
            return Some(pid);
        }
        let mut queues = lock(&self.queues);
        let non_empty = [0usize, 1, 2].map(|b| !queues.bands[b].is_empty());
        let count = non_empty.iter().filter(|&&b| b).count();
        if count == 0 {
            return None;
        }
        let band = if count == 1 {
            non_empty.iter().position(|&b| b).expect("one band")
        } else {
            let total: u64 = (0..3)
                .filter(|&b| non_empty[b])
                .map(|b| u64::from(self.weights[b]))
                .sum();
            let mut draw = lock(&self.rng).next_below(total);
            let mut chosen = 2;
            for (b, (occupied, weight)) in non_empty.iter().zip(self.weights).enumerate() {
                if !occupied {
                    continue;
                }
                let w = u64::from(weight);
                if draw < w {
                    chosen = b;
                    break;
                }
                draw -= w;
            }
            chosen
        };
        let pid = queues.bands[band].pop_front().expect("non-empty band");
        drop(queues);
        self.picks.fetch_add(1, Ordering::Relaxed);
        if let Some(slot) = self.slot(pid) {
            slot.wake_pending.store(false, Ordering::Release);
            slot.set_state(SlotState::Running);
        }
        Some(pid)
    }

    /// Number of picks so far (diagnostics and determinism tests).
    pub fn picks(&self) -> u64 {
        self.picks.load(Ordering::Relaxed)
    }

    /// The step budget of the next run: drawn from the seed in reference mode when another
    /// process is runnable (a real choice), the maximum otherwise.
    pub fn next_quantum(&self) -> u32 {
        if self.is_reference() && self.runnable_count() > 0 {
            1 + lock(&self.rng).next_below(u64::from(self.quantum_max)) as u32
        } else {
            self.quantum_max
        }
    }

    /// Takes the process out of its slot (the worker about to run it).
    pub fn take(&self, pid: Pid) -> Option<Box<Process>> {
        self.slot(pid).and_then(|slot| lock(&slot.process).take())
    }

    /// Puts the process back after a `Step::Yield` and makes it runnable again.
    pub fn requeue(&self, pid: Pid, process: Box<Process>) {
        let Some(slot) = self.slot(pid) else {
            return;
        };
        *lock(&slot.process) = Some(process);
        slot.wake_pending.store(false, Ordering::Release);
        slot.set_state(SlotState::Runnable);
        // The worker that requeues picks next. An idle worker is woken only when this worker's
        // deque holds other work too: woken for a process that yields alone, it would steal it
        // and the process would bounce between workers at every quantum (ADR-011 A.2; the
        // futures demo measured a fifth more time for a loop that only yields).
        let surplus = self.own_deque().is_none_or(|deque| deque.len() > 0);
        self.push(pid, slot.band(), surplus);
    }

    /// Parks `process` on `reason` (B.2): records the wait edge, flushes the authority caches
    /// (quiescence needs nothing from a parked process), registers a `Sleep` deadline, and
    /// answers `WokenMeanwhile` when a wake arrived while the process ran.
    pub fn park(&self, pid: Pid, mut process: Box<Process>, reason: WaitReason) -> Parked {
        process.authority.flush();
        process.wait_edge = Some(reason);
        if let WaitReason::Sleep(deadline) = reason {
            lock(&self.timers).push(Reverse((deadline, pid)));
        }
        let Some(slot) = self.slot(pid) else {
            return Parked::Waiting;
        };
        *lock(&slot.process) = Some(process);
        slot.set_state(SlotState::Waiting);
        if slot.wake_pending.swap(false, Ordering::AcqRel)
            && slot.transition(SlotState::Waiting, SlotState::Runnable)
        {
            if let Some(p) = lock(&slot.process).as_mut() {
                p.last_wait = p.wait_edge.take();
            }
            self.push_runnable(pid, slot.band());
            return Parked::WokenMeanwhile;
        }
        Parked::Waiting
    }

    /// Wakes a `Waiting` process (idempotent): `true` iff it was waiting. A wake of a
    /// `Running` process is remembered for its next `park`; a wake of a `Runnable` or
    /// `Terminal` process is a no-op.
    pub fn wake(&self, pid: Pid) -> bool {
        let Some(slot) = self.slot(pid) else {
            return false;
        };
        slot.wake_pending.store(true, Ordering::Release);
        if slot.transition(SlotState::Waiting, SlotState::Runnable) {
            slot.wake_pending.store(false, Ordering::Release);
            if let Some(p) = lock(&slot.process).as_mut() {
                p.last_wait = p.wait_edge.take();
            }
            self.push_runnable(pid, slot.band());
            return true;
        }
        // A wake of a process that is neither waiting nor running is moot. Reference mode clears
        // the flag; under several workers the check and the clear are not one step, and a clear
        // that lands after the target was picked would erase the wake of its next park (a lost
        // wake), so parallel mode leaves the flag for the next park to consume — at worst a
        // spurious wake, which the re-executed primitive tolerates (ADR-011 B.2, A.2).
        if self.is_reference() && slot.state() != SlotState::Running {
            slot.wake_pending.store(false, Ordering::Release);
        }
        false
    }

    /// Drains `waiters` and wakes every one (B.3). Allocates nothing: the order of
    /// simultaneous wakes is drawn from the seed by an in-place shuffle.
    pub fn wake_all(&self, waiters: &mut WaitList) {
        if self.is_reference() && waiters.len() > 1 {
            lock(&self.rng).shuffle(waiters.as_mut_slice());
        }
        for pid in waiters.drain() {
            self.wake(pid);
        }
    }

    /// Moves a runnable `pid` to the front of its band (helping, §27.3: "run the awaited
    /// process now"); `false` when it is not runnable.
    pub fn prefer(&self, pid: Pid) -> bool {
        if self.is_reference() {
            let mut queues = lock(&self.queues);
            for band in queues.bands.iter_mut() {
                if let Some(i) = band.iter().position(|&p| p == pid) {
                    band.remove(i);
                    band.push_front(pid);
                    return true;
                }
            }
            return false;
        }
        // Parallel mode: take the producer from wherever it waits — the injector or any
        // worker's deque — and run it next on this worker ("run the awaited process now").
        let Some(band) = self.slot(pid).map(|s| s.band().min(2) as usize) else {
            return false;
        };
        let found = lock(&self.queues).remove(pid)
            || self.deques.iter().any(|d| lock(&d.bands).remove(pid));
        if !found {
            return false;
        }
        match self.own_deque() {
            Some(deque) => lock(&deque.bands).bands[band].push_front(pid),
            None => lock(&self.queues).bands[band].push_front(pid),
        }
        true
    }

    /// The process a parking process should help (B.5): for a `Future` wait, the producer
    /// when it is runnable (`producer_of` maps the child record to its pid).
    pub fn helper_hint(
        &self,
        reason: &WaitReason,
        producer_of: impl Fn(ChildIdx) -> Option<Pid>,
    ) -> Option<Pid> {
        match reason {
            WaitReason::Future(child) => producer_of(*child).filter(|pid| {
                self.slot(*pid)
                    .is_some_and(|s| s.state() == SlotState::Runnable)
            }),
            _ => None,
        }
    }

    /// Settles the slot: the process (if given back) stays for the host, the state is
    /// `Terminal`, the live count drops.
    pub fn terminal(&self, pid: Pid, process: Option<Box<Process>>) {
        let Some(slot) = self.slot(pid) else {
            return;
        };
        let was_live = slot.state() != SlotState::Terminal;
        *lock(&slot.process) = process;
        slot.wake_pending.store(false, Ordering::Release);
        // The state goes terminal before the live count drops: a host that sees the count at
        // zero then finds every slot terminal (its target's outcome included).
        slot.set_state(SlotState::Terminal);
        if was_live {
            self.live.fetch_sub(1, Ordering::AcqRel);
        }
        let _serialised = lock(&self.queues);
        self.runnable.notify_all();
    }

    /// Settles a process nobody takes back — a child, whose handle carries its outcome — and
    /// forgets its slot: the `Box<Process>` is dropped, the pid no longer has a slot, and the
    /// Process object is garbage unless the program holds it (ADR-011 A.2; a long run, a soak
    /// or a server, no longer keeps every finished process). A wake or a lookup of the pid
    /// afterwards finds nothing, as for a pid that never existed.
    pub fn forget_settled(&self, pid: Pid) {
        self.terminal(pid, None);
        let mut slots = self.slots.write().unwrap_or_else(PoisonError::into_inner);
        if let Some(entry) = slots.get_mut(pid.0 as usize) {
            *entry = None;
        }
    }

    /// Takes a settled process out of its slot (a host re-arming it with a new entry send).
    pub fn take_terminal(&self, pid: Pid) -> Option<Box<Process>> {
        let slot = self.slot(pid)?;
        if slot.state() != SlotState::Terminal {
            return None;
        }
        lock(&slot.process).take()
    }

    /// Runs `f` on the process in slot `pid` (not while it is running).
    pub fn with_process<R>(&self, pid: Pid, f: impl FnOnce(&mut Process) -> R) -> Option<R> {
        let slot = self.slot(pid)?;
        lock(&slot.process).as_deref_mut().map(f)
    }

    /// Processes that are not terminal.
    pub fn live_count(&self) -> usize {
        self.live.load(Ordering::Acquire)
    }

    /// Processes in the run queues (the injector and every worker's deque).
    pub fn runnable_count(&self) -> usize {
        lock(&self.queues).len() + self.deques.iter().map(WorkDeque::len).sum::<usize>()
    }

    /// Processes a worker is stepping right now.
    pub fn running_count(&self) -> usize {
        self.pids()
            .into_iter()
            .filter(|p| {
                self.slot(*p)
                    .is_some_and(|s| s.state() == SlotState::Running)
            })
            .count()
    }

    /// Processes parked on a wait edge.
    pub fn waiting_count(&self) -> usize {
        self.pids()
            .into_iter()
            .filter(|p| {
                self.slot(*p)
                    .is_some_and(|s| s.state() == SlotState::Waiting)
            })
            .count()
    }

    /// Blocks the calling worker until a process is runnable or `timeout` passes; `true` iff
    /// one is runnable. Wakes and spawns notify, so no runnable process is missed.
    pub fn wait_for_runnable(&self, timeout: Duration) -> bool {
        self.idle_workers.fetch_add(1, Ordering::AcqRel);
        let queues = lock(&self.queues);
        if queues.len() > 0 || self.deques.iter().any(|d| d.len() > 0) {
            drop(queues);
            self.idle_workers.fetch_sub(1, Ordering::AcqRel);
            return true;
        }
        let (queues, _) = self
            .runnable
            .wait_timeout(queues, timeout)
            .unwrap_or_else(PoisonError::into_inner);
        let runnable = queues.len() > 0 || self.deques.iter().any(|d| d.len() > 0);
        drop(queues);
        self.idle_workers.fetch_sub(1, Ordering::AcqRel);
        runnable
    }

    /// Wakes every worker waiting in [`wait_for_runnable`](Self::wait_for_runnable) (the
    /// executor's shutdown, after setting the workers' stop bits).
    pub fn wake_workers(&self) {
        self.runnable.notify_all();
    }

    // --- services and timers (B.3) ---

    /// Records that `pid` waits for the completion of service operation `id`. A completion
    /// that arrived before the registration wakes `pid` at once (its park then answers
    /// `WokenMeanwhile`), so no completion is lost between `submit` and the park.
    pub fn register_service(&self, id: ServiceId, pid: Pid) {
        let arrived = {
            let mut services = lock(&self.services);
            if services.early.remove(&id) {
                true
            } else {
                services.waiting.insert(id, pid);
                false
            }
        };
        if arrived {
            self.wake(pid);
        }
    }

    /// A completion arrived (the `CompletionQueue` waker): wakes the registered process, or
    /// remembers the completion for a registration still to come.
    pub fn service_completed(&self, id: ServiceId) -> Option<Pid> {
        let pid = {
            let mut services = lock(&self.services);
            match services.waiting.remove(&id) {
                Some(pid) => pid,
                None => {
                    services.early.insert(id);
                    return None;
                }
            }
        };
        self.wake(pid);
        Some(pid)
    }

    /// Service operations submitted, registered and not yet completed.
    pub fn pending_services(&self) -> usize {
        lock(&self.services).waiting.len()
    }

    /// The clock sleeps are measured on, in milliseconds: virtual in reference mode (advanced
    /// only by [`advance_to_next_timer`](Self::advance_to_next_timer)), monotonic otherwise.
    pub fn now(&self) -> u64 {
        if self.is_reference() {
            self.clock.load(Ordering::Acquire)
        } else {
            self.origin.elapsed().as_millis() as u64
        }
    }

    /// The deadline `millis` from now.
    pub fn deadline_in(&self, millis: u64) -> Deadline {
        Deadline(self.now().saturating_add(millis))
    }

    /// Wakes every process whose deadline has passed; answers how many.
    pub fn fire_timers(&self) -> usize {
        let now = self.now();
        let mut fired = 0;
        loop {
            let next = {
                let mut timers = lock(&self.timers);
                match timers.peek() {
                    Some(Reverse((deadline, _))) if deadline.0 <= now => timers.pop(),
                    _ => None,
                }
            };
            match next {
                Some(Reverse((_, pid))) => {
                    self.wake(pid);
                    fired += 1;
                }
                None => return fired,
            }
        }
    }

    /// Reference mode, nothing runnable, no service pending: jumps the virtual clock to the
    /// earliest deadline so the sleep ends now; `false` when no timer is pending (or the clock
    /// is real).
    pub fn advance_to_next_timer(&self) -> bool {
        if !self.is_reference() {
            return false;
        }
        let earliest = lock(&self.timers).peek().map(|Reverse((d, _))| d.0);
        match earliest {
            Some(deadline) => {
                self.clock.fetch_max(deadline, Ordering::AcqRel);
                true
            }
            None => false,
        }
    }

    /// Timers not yet fired.
    pub fn pending_timers(&self) -> usize {
        lock(&self.timers).len()
    }

    // --- checkpoints (A.1) ---

    fn record_pass(state: &mut CheckpointState, name: &str) {
        if state.trace.len() >= TRACE_LIMIT {
            state.trace.pop_front();
        }
        state.trace.push_back(name.to_owned());
    }

    /// Wakes the processes awaiting `name` and the held processes whose predecessors are now
    /// complete; the lists shrink, nothing is allocated.
    fn release(&self, state: &mut CheckpointState, name: &str) {
        state.arrived.insert(name.to_owned());
        let mut i = 0;
        while i < state.awaiters.len() {
            if state.awaiters[i].1 == name {
                let (pid, _) = state.awaiters.swap_remove(i);
                self.wake(pid);
            } else {
                i += 1;
            }
        }
        if let Some(installed) = &state.script {
            let mut i = 0;
            while i < state.held.len() {
                if installed.progress.is_released(&state.held[i].1) {
                    let (pid, _) = state.held.swap_remove(i);
                    self.wake(pid);
                } else {
                    i += 1;
                }
            }
        }
    }

    /// `Checkpoint reach:` and the runtime-internal checkpoints (ADR-011 A.1): `pid` arrives
    /// at `name` from a process named `process_name` in frame `context`.
    pub fn reach(
        &self,
        pid: Pid,
        name: &str,
        process_name: Option<&str>,
        context: &FrameContext,
    ) -> Reach {
        let mut state = lock(&self.checkpoints);
        let declared = state.script.as_ref().and_then(|installed| {
            let checkpoint = installed.progress.validated().checkpoint(name)?;
            let role_matches = checkpoint
                .role()
                .is_none_or(|role| process_name == Some(role));
            role_matches.then(|| {
                (
                    checkpoint.context().map(str::to_owned),
                    installed.progress.validated().index_of(name).unwrap_or(0),
                )
            })
        });
        let Some((pin, index)) = declared else {
            // Unconstrained (rule 3): a seeded decision point in reference mode when another
            // process could run instead (rule 4).
            Self::record_pass(&mut state, name);
            self.release(&mut state, name);
            drop(state);
            if self.is_reference() && self.runnable_count() > 0 && lock(&self.rng).next_bool() {
                return Reach::Yield;
            }
            return Reach::Proceed;
        };
        if let Some(pin) = pin
            && !context.matches(&pin)
        {
            return Reach::Error(format!(
                "checkpoint #{name} reached in {} {} instead of {pin}",
                context.kind, context.selector
            ));
        }
        let id = CheckpointId(index.min(usize::from(u16::MAX - 1)) as u16);
        match state.holders.get(name).copied() {
            Some(holder) if holder == pid => {
                // A re-arrival of the holding process itself (a re-executed primitive, B.2).
                let released = state
                    .script
                    .as_ref()
                    .is_none_or(|s| s.progress.is_released(name));
                if released {
                    state.held.retain(|(p, n)| !(*p == pid && n == name));
                    Self::record_pass(&mut state, name);
                    Reach::Proceed
                } else {
                    Reach::Hold(id)
                }
            }
            Some(_) => Reach::Error(format!(
                "checkpoint #{name} was already reached by another process"
            )),
            None => {
                let arrival = state
                    .script
                    .as_mut()
                    .map(|s| s.progress.arrive(name))
                    .unwrap_or(Ok(Arrival { proceed: true }));
                match arrival {
                    Ok(Arrival { proceed: true }) => {
                        state.holders.insert(name.to_owned(), pid);
                        Self::record_pass(&mut state, name);
                        self.release(&mut state, name);
                        Reach::Proceed
                    }
                    Ok(Arrival { proceed: false }) => {
                        state.holders.insert(name.to_owned(), pid);
                        state.held.push((pid, name.to_owned()));
                        self.release(&mut state, name);
                        Reach::Hold(id)
                    }
                    Err(error) => Reach::Error(error.to_string()),
                }
            }
        }
    }

    /// `Checkpoint await:`: proceeds once `name` has been arrived at by anyone since the last
    /// clear, holds otherwise; records nothing.
    pub fn await_checkpoint(&self, pid: Pid, name: &str) -> Reach {
        let mut state = lock(&self.checkpoints);
        if state.arrived.contains(name) {
            return Reach::Proceed;
        }
        let id = state
            .script
            .as_ref()
            .and_then(|s| s.progress.validated().index_of(name))
            .map_or(AWAIT_UNDECLARED, |i| CheckpointId(i as u16));
        if !state.awaiters.iter().any(|(p, n)| *p == pid && n == name) {
            state.awaiters.push((pid, name.to_owned()));
        }
        Reach::Hold(id)
    }

    /// Installs `script` runtime-wide (`scheduleInstall`); fails while another is installed.
    /// Clears the trace and the arrivals, so `await` sees this run only.
    pub fn install_script(&self, name: &str, script: ValidatedScript) -> Result<(), String> {
        let mut state = lock(&self.checkpoints);
        if let Some(installed) = &state.script {
            return Err(format!(
                "schedule script #{} is already installed",
                installed.name
            ));
        }
        state.holders.clear();
        state.held.clear();
        state.arrived.clear();
        state.trace.clear();
        state.script = Some(Installed {
            name: name.to_owned(),
            progress: script.into_progress(),
        });
        Ok(())
    }

    /// Removes the installed script (`scheduleUninstall`), waking every holder; answers
    /// whether the script was complete, or `None` without a script. A complete script is
    /// remembered for [`take_completed_scripts`](Self::take_completed_scripts).
    pub fn uninstall_script(&self) -> Option<bool> {
        let mut state = lock(&self.checkpoints);
        let installed = state.script.take()?;
        let complete = installed.progress.is_complete();
        if complete {
            state.completed.push(installed.name);
        }
        state.holders.clear();
        let held = std::mem::take(&mut state.held);
        let awaiters = std::mem::take(&mut state.awaiters);
        drop(state);
        for (pid, _) in held.into_iter().chain(awaiters) {
            self.wake(pid);
        }
        Some(complete)
    }

    /// `scheduleStatus`.
    pub fn script_status(&self) -> ScriptStatus {
        let state = lock(&self.checkpoints);
        let (installed, complete, remaining) = match &state.script {
            Some(s) => (
                true,
                s.progress.is_complete(),
                s.progress
                    .remaining()
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
            ),
            None => (false, true, Vec::new()),
        };
        ScriptStatus {
            installed,
            complete,
            remaining,
            trace: state.trace.iter().cloned().collect(),
        }
    }

    /// Forgets the pass trace and the arrivals (the host does this before every test).
    pub fn clear_trace(&self) {
        let mut state = lock(&self.checkpoints);
        state.trace.clear();
        state.arrived.clear();
    }

    /// The names of the scripts completed and uninstalled since the last call (the host's
    /// `orders` entry).
    pub fn take_completed_scripts(&self) -> Vec<String> {
        std::mem::take(&mut lock(&self.checkpoints).completed)
    }

    /// Whether a script is installed.
    pub fn has_script(&self) -> bool {
        lock(&self.checkpoints).script.is_some()
    }

    // --- diagnostics ---

    /// One row per process that has a slot (`processesSnapshot`).
    pub fn snapshot(&self) -> Vec<ProcessInfo> {
        self.pids()
            .into_iter()
            .filter_map(|pid| {
                let slot = self.slot(pid)?;
                let process = lock(&slot.process);
                let (object, steps, wait_kind) = match process.as_deref() {
                    Some(p) => (p.object, p.steps, p.wait_edge.map(WaitReason::kind)),
                    None => (Oop::NULL, 0, None),
                };
                Some(ProcessInfo {
                    pid,
                    object,
                    band: slot.band(),
                    state: slot.state(),
                    wait_kind,
                    steps,
                })
            })
            .collect()
    }

    /// The `deadlock: parked at #x waiting for #y` report (ADR-011 A.1) when nothing is
    /// runnable, no service or timer wait is pending and a process is parked; `None`
    /// otherwise.
    pub fn deadlock_report(&self) -> Option<String> {
        if self.runnable_count() > 0 || self.pending_services() > 0 || self.pending_timers() > 0 {
            return None;
        }
        let state = lock(&self.checkpoints);
        let mut parts = Vec::new();
        for pid in self.pids() {
            let Some(slot) = self.slot(pid) else {
                continue;
            };
            match slot.state() {
                SlotState::Waiting => {}
                // Parallel mode (ADR-011 A.2): another worker is stepping it, or it sits in a
                // queue, so progress is possible. The reference worker asks between steps only,
                // and its report lists the parked processes whatever the others do.
                SlotState::Running | SlotState::Runnable if !self.is_reference() => return None,
                _ => continue,
            }
            let reason = lock(&slot.process).as_deref().and_then(|p| p.wait_edge);
            let part = match reason {
                Some(WaitReason::Service(_)) | Some(WaitReason::Sleep(_)) => return None,
                Some(WaitReason::Checkpoint(_)) => {
                    let held = state
                        .held
                        .iter()
                        .find(|(p, _)| *p == pid)
                        .map(|(_, name)| name.clone());
                    match held {
                        Some(name) => {
                            let pending = state
                                .script
                                .as_ref()
                                .map(|s| s.progress.pending_predecessors(&name))
                                .unwrap_or_default();
                            if pending.is_empty() {
                                format!("process {} parked at #{name}", pid.0)
                            } else {
                                format!(
                                    "process {} parked at #{name} waiting for #{}",
                                    pid.0,
                                    pending.join(", #")
                                )
                            }
                        }
                        None => {
                            let awaited = state
                                .awaiters
                                .iter()
                                .find(|(p, _)| *p == pid)
                                .map_or("?", |(_, n)| n.as_str());
                            format!("process {} awaiting #{awaited}", pid.0)
                        }
                    }
                }
                Some(other) => format!("process {} waiting on a {}", pid.0, other.kind()),
                None => format!("process {} parked", pid.0),
            };
            parts.push(part);
        }
        if parts.is_empty() {
            return None;
        }
        let mut report = format!("deadlock: {}", parts.join("; "));
        if let Some(installed) = &state.script
            && !installed.progress.is_complete()
        {
            report.push_str(&format!(
                "; script #{} remaining #{}",
                installed.name,
                installed.progress.remaining().join(", #")
            ));
        }
        Some(report)
    }

    /// Visits every oop of every process the scheduler holds (the running one is the
    /// worker's root).
    pub fn trace_roots(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        for pid in self.pids() {
            if let Some(slot) = self.slot(pid)
                && let Some(process) = lock(&slot.process).as_deref_mut()
            {
                mt_heap::Roots::trace(process, visitor);
            }
        }
    }

    /// Flushes the authority caches of every parked process; the running process is the
    /// caller's and is flushed at the call site.
    pub fn flush_parked_caches(&self) {
        for pid in self.pids() {
            if let Some(slot) = self.slot(pid)
                && let Some(process) = lock(&slot.process).as_deref_mut()
            {
                process.authority.flush();
            }
        }
    }
}

impl Quiescer for Scheduler {
    /// Flushes the authority caches of every parked process (again), so a retained alias
    /// reaches the slow path when its process runs next. In reference mode the one worker is the
    /// caller, already at a safepoint; under the parallel executor the caller has stopped the
    /// world first (`mt_interp::Interpreter::quiesce` runs `mt_heap::Heap::quiesce`, where every
    /// other worker flushes the caches of the process it runs before it parks, ADR-011 A.2), and
    /// this flush covers the processes no worker was running.
    fn quiesce(&self, _affected: &[Domain]) {
        self.flush_parked_caches();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedule::ScheduleScript;
    use mt_authority::{AuthorityContext, RegionId, SubdivisionId};

    fn process(pid: u32) -> Box<Process> {
        Box::new(Process::new(
            pid,
            Oop::NULL,
            AuthorityContext::new(pid, RegionId(1), SubdivisionId(3)),
        ))
    }

    fn reference(seed: u64) -> Scheduler {
        Scheduler::new(Mode::Reference { seed })
    }

    fn spawn_n(sched: &Scheduler, n: u32, band: u8) -> Vec<Pid> {
        (0..n)
            .map(|_| {
                let pid = sched.next_pid();
                sched.spawn(process(pid), band, PoolId::DEFAULT)
            })
            .collect()
    }

    /// Picks, "runs" and requeues `rounds` times; answers the pick sequence and the quanta.
    fn run_rounds(sched: &Scheduler, rounds: usize) -> (Vec<u32>, Vec<u32>) {
        let mut picks = Vec::new();
        let mut quanta = Vec::new();
        for _ in 0..rounds {
            let pid = sched.pick(WorkerId(0)).expect("something runnable");
            quanta.push(sched.next_quantum());
            let p = sched.take(pid).expect("the process is in its slot");
            picks.push(pid.0);
            sched.requeue(pid, p);
        }
        (picks, quanta)
    }

    #[test]
    fn same_seed_same_decisions_different_seeds_differ() {
        let a = reference(7);
        spawn_n(&a, 2, 1);
        spawn_n(&a, 1, 2);
        let b = reference(7);
        spawn_n(&b, 2, 1);
        spawn_n(&b, 1, 2);
        let c = reference(8);
        spawn_n(&c, 2, 1);
        spawn_n(&c, 1, 2);
        let ra = run_rounds(&a, 64);
        let rb = run_rounds(&b, 64);
        let rc = run_rounds(&c, 64);
        assert_eq!(ra, rb, "the seed decides the picks and the quanta");
        assert_ne!(ra, rc, "another seed decides differently");
        assert!(ra.1.iter().all(|&q| (1..=DEFAULT_QUANTUM).contains(&q)));
        assert_eq!(a.picks(), 64);
        assert_eq!(a.seed(), 7);
        a.reseed(8);
        let ra2 = run_rounds(&a, 64);
        assert_ne!(ra2, ra);
    }

    #[test]
    fn a_single_runnable_process_consumes_no_randomness_and_the_largest_quantum() {
        let sched = reference(3);
        let pids = spawn_n(&sched, 1, 1);
        let before = lock(&sched.rng).clone();
        let (picks, quanta) = run_rounds(&sched, 10);
        assert_eq!(picks, vec![pids[0].0; 10]);
        assert_eq!(quanta, vec![DEFAULT_QUANTUM; 10]);
        assert_eq!(
            *lock(&sched.rng),
            before,
            "no real choice, no draw (rule 4)"
        );
        // Two processes in one band: the quantum is a choice, the band is not.
        spawn_n(&sched, 1, 1);
        let (_, quanta) = run_rounds(&sched, 20);
        assert!(quanta.iter().any(|&q| q != DEFAULT_QUANTUM));
        assert_eq!(sched.runnable_count(), 2);
        assert_eq!(sched.live_count(), 2);
    }

    #[test]
    fn bands_are_weighted_and_never_starve() {
        let sched = reference(11).with_weights([1, 4, 16]);
        let low = spawn_n(&sched, 1, 0)[0];
        let normal = spawn_n(&sched, 1, 1)[0];
        let high = spawn_n(&sched, 1, 2)[0];
        let (picks, _) = run_rounds(&sched, 4200);
        let count = |pid: Pid| picks.iter().filter(|&&p| p == pid.0).count();
        let (l, n, h) = (count(low), count(normal), count(high));
        assert_eq!(l + n + h, 4200);
        assert!(l > 100 && n > 500 && h > 2500, "{l} {n} {h}");
        assert!(h > n && n > l, "{l} {n} {h}");
        // Weights are clamped to at least one, so a zero never freezes the draw.
        assert_eq!(reference(1).with_weights([0, 0, 0]).weights(), [1, 1, 1]);
        assert_eq!(Scheduler::new(Mode::Parallel { workers: 4 }).seed(), 1);
    }

    #[test]
    fn park_wake_and_the_wake_pending_race() {
        let sched = reference(1);
        let pid = spawn_n(&sched, 1, 1)[0];
        assert_eq!(sched.pick(WorkerId(0)), Some(pid));
        let p = sched.take(pid).unwrap();
        assert_eq!(sched.slot(pid).unwrap().state(), SlotState::Running);
        // A wake while running is remembered.
        assert!(!sched.wake(pid));
        let reason = WaitReason::Future(ChildIdx::new(1, 1));
        assert_eq!(sched.park(pid, p, reason), Parked::WokenMeanwhile);
        assert_eq!(sched.slot(pid).unwrap().state(), SlotState::Runnable);
        assert_eq!(
            sched.with_process(pid, |p| (p.wait_edge, p.last_wait)),
            Some((None, Some(reason)))
        );
        // A park without a pending wake waits; a wake requeues it and moves the edge.
        assert_eq!(sched.pick(WorkerId(0)), Some(pid));
        let mut p = sched.take(pid).unwrap();
        assert_eq!(p.take_last_wait(), Some(reason));
        assert_eq!(sched.park(pid, p, reason), Parked::Waiting);
        assert_eq!(sched.slot(pid).unwrap().state(), SlotState::Waiting);
        assert_eq!(sched.runnable_count(), 0);
        assert_eq!(sched.waiting_count(), 1);
        assert!(!sched.wait_for_runnable(Duration::from_millis(1)));
        assert!(sched.wake(pid));
        assert!(!sched.wake(pid), "idempotent");
        assert!(sched.wait_for_runnable(Duration::from_millis(1)));
        assert_eq!(sched.with_process(pid, |p| p.last_wait), Some(Some(reason)));
        // wake_all drains a wait list without allocating, stale pids included.
        let mut waiters = WaitList::new();
        waiters.push(pid);
        waiters.push(Pid(999));
        waiters.push(pid);
        sched.wake_all(&mut waiters);
        assert!(waiters.is_empty());
        // Terminal slots keep the process for the host and are reused by a new life.
        let pid2 = sched.pick(WorkerId(0)).unwrap();
        let p = sched.take(pid2).unwrap();
        sched.terminal(pid2, Some(p));
        assert_eq!(sched.live_count(), 0);
        assert!(!sched.wake(pid2));
        let p = sched.take_terminal(pid2).expect("kept for the host");
        assert_eq!(sched.spawn(p, 2, PoolId::DEFAULT), pid2);
        assert_eq!(sched.slot(pid2).unwrap().band(), 2);
        assert_eq!(sched.live_count(), 1);
        assert!(sched.prefer(pid2));
        assert!(!sched.prefer(Pid(77)));
        assert!(sched.take(Pid(77)).is_none());
        assert!(sched.take_terminal(pid2).is_none());
    }

    #[test]
    fn checkpoints_arrive_and_hold_release_and_rearrive() {
        // §20.11's C1-before-C0 as a script, two processes.
        let sched = reference(5);
        let pids = spawn_n(&sched, 2, 1);
        let (c0, c1) = (pids[0], pids[1]);
        let script = ScheduleScript::new()
            .sequence(&["c1BeforeCommit", "c0Commit"])
            .validate()
            .unwrap();
        sched.install_script("c1First", script).unwrap();
        assert!(sched.has_script());
        assert!(
            sched
                .install_script("again", ScheduleScript::new().validate().unwrap())
                .is_err()
        );
        let ctx = FrameContext::none();
        // c0 arrives first and must hold; the arrival is recorded.
        assert_eq!(
            sched.reach(c0, "c0Commit", None, &ctx),
            Reach::Hold(CheckpointId(1))
        );
        let status = sched.script_status();
        assert_eq!(status.remaining, vec!["c1BeforeCommit"]);
        assert!(!status.complete && status.installed);
        // Park c0 on it, as the executor would.
        sched.pick(WorkerId(0));
        sched.pick(WorkerId(0));
        let p0 = sched.take(c0).unwrap();
        assert_eq!(
            sched.park(c0, p0, WaitReason::Checkpoint(CheckpointId(1))),
            Parked::Waiting
        );
        // A re-arrival by the holder before release holds again (a spurious wake).
        assert_eq!(
            sched.reach(c0, "c0Commit", None, &ctx),
            Reach::Hold(CheckpointId(1))
        );
        // A second process at the consumed name is the script error.
        assert!(matches!(
            sched.reach(c1, "c0Commit", None, &ctx),
            Reach::Error(e) if e.contains("already reached")
        ));
        // An undeclared name is unconstrained and never an error (rule 3).
        assert_eq!(sched.reach(c1, "somethingElse", None, &ctx), Reach::Proceed);
        // c1 arrives at the predecessor: proceeds and releases c0.
        assert_eq!(
            sched.reach(c1, "c1BeforeCommit", None, &ctx),
            Reach::Proceed
        );
        assert_eq!(sched.slot(c0).unwrap().state(), SlotState::Runnable);
        assert_eq!(sched.reach(c0, "c0Commit", None, &ctx), Reach::Proceed);
        let status = sched.script_status();
        assert!(status.complete && status.remaining.is_empty());
        assert_eq!(
            status.trace,
            vec!["somethingElse", "c1BeforeCommit", "c0Commit"],
            "the trace records passes in pass order"
        );
        assert_eq!(sched.uninstall_script(), Some(true));
        assert_eq!(sched.uninstall_script(), None);
        assert_eq!(sched.take_completed_scripts(), vec!["c1First"]);
        assert!(sched.take_completed_scripts().is_empty());
        assert!(!sched.has_script());
        assert!(sched.script_status().complete);
    }

    #[test]
    fn roles_filter_arrivals_and_contexts_are_checked() {
        let sched = reference(2);
        let pids = spawn_n(&sched, 2, 1);
        let (recipient, other) = (pids[0], pids[1]);
        let script = ScheduleScript::new()
            .thread("recipient", &["beforeClaim", "afterClaim"])
            .checkpoint_in("inBody", "Method claim")
            .validate()
            .unwrap();
        sched.install_script("roles", script).unwrap();
        let ctx = FrameContext::none();
        // Both run (nothing else is runnable), so unconstrained passes never yield here.
        sched.pick(WorkerId(0));
        sched.pick(WorkerId(0));
        // Another process passes a role-bound name unconstrained and does not consume it.
        assert_eq!(
            sched.reach(other, "beforeClaim", Some("producer"), &ctx),
            Reach::Proceed
        );
        assert_eq!(
            sched.reach(other, "beforeClaim", None, &ctx),
            Reach::Proceed
        );
        assert_eq!(sched.script_status().remaining.len(), 3);
        // The recipient consumes it.
        assert_eq!(
            sched.reach(recipient, "beforeClaim", Some("recipient"), &ctx),
            Reach::Proceed
        );
        assert_eq!(
            sched.script_status().remaining,
            vec!["afterClaim", "inBody"]
        );
        // The context pin: a mismatch is an error, a match proceeds.
        let wrong = FrameContext {
            kind: "Unwind",
            selector: "ensure:".into(),
        };
        assert!(matches!(
            sched.reach(other, "inBody", None, &wrong),
            Reach::Error(e) if e.contains("instead of Method claim")
        ));
        let right = FrameContext {
            kind: "Method",
            selector: "claim".into(),
        };
        assert!(right.matches("claim") && right.matches("Method") && right.matches("Method claim"));
        assert!(!right.matches("Block"));
        assert_eq!(sched.reach(other, "inBody", None, &right), Reach::Proceed);
        assert_eq!(
            sched.reach(recipient, "afterClaim", Some("recipient"), &ctx),
            Reach::Proceed
        );
        assert!(sched.script_status().complete);
    }

    #[test]
    fn await_holds_until_an_arrival_and_uninstall_wakes_everyone() {
        let sched = reference(1);
        let pids = spawn_n(&sched, 3, 1);
        let (waiter, arriver, holder) = (pids[0], pids[1], pids[2]);
        let ctx = FrameContext::none();
        // Without a script `await` holds on an undeclared name until anyone arrives.
        assert_eq!(
            sched.await_checkpoint(waiter, "ready"),
            Reach::Hold(AWAIT_UNDECLARED)
        );
        for p in [waiter, arriver, holder] {
            sched.pick(WorkerId(0));
            let _ = p;
        }
        let pw = sched.take(waiter).unwrap();
        sched.park(waiter, pw, WaitReason::Checkpoint(AWAIT_UNDECLARED));
        // The others are running (not queued): were they to park too, this is the report.
        assert!(
            sched
                .deadlock_report()
                .is_some_and(|r| r.contains("awaiting #ready"))
        );
        assert_eq!(sched.reach(arriver, "ready", None, &ctx), Reach::Proceed);
        assert_eq!(sched.slot(waiter).unwrap().state(), SlotState::Runnable);
        assert_eq!(sched.await_checkpoint(waiter, "ready"), Reach::Proceed);
        sched.clear_trace();
        assert_eq!(
            sched.await_checkpoint(waiter, "ready"),
            Reach::Hold(AWAIT_UNDECLARED),
            "clearing forgets the arrivals"
        );
        // Uninstalling a script wakes its holders.
        let script = ScheduleScript::new()
            .sequence(&["first", "second"])
            .validate()
            .unwrap();
        sched.install_script("s", script).unwrap();
        assert_eq!(
            sched.reach(holder, "second", None, &ctx),
            Reach::Hold(CheckpointId(1))
        );
        let ph = sched.take(holder).unwrap();
        sched.park(holder, ph, WaitReason::Checkpoint(CheckpointId(1)));
        assert_eq!(sched.uninstall_script(), Some(false));
        assert_eq!(sched.slot(holder).unwrap().state(), SlotState::Runnable);
        assert!(sched.take_completed_scripts().is_empty());
    }

    #[test]
    fn unscripted_checkpoints_are_seeded_decision_points() {
        let sched = reference(9);
        let pids = spawn_n(&sched, 2, 1);
        sched.pick(WorkerId(0));
        let ctx = FrameContext::none();
        let decisions: Vec<Reach> = (0..32)
            .map(|_| sched.reach(pids[0], "unscripted", None, &ctx))
            .collect();
        assert!(decisions.contains(&Reach::Yield) && decisions.contains(&Reach::Proceed));
        // With nothing else runnable there is no choice and no draw.
        let solo = reference(9);
        let p = spawn_n(&solo, 1, 1);
        solo.pick(WorkerId(0));
        let before = lock(&solo.rng).clone();
        assert_eq!(solo.reach(p[0], "unscripted", None, &ctx), Reach::Proceed);
        assert_eq!(*lock(&solo.rng), before);
        assert_eq!(solo.script_status().trace, vec!["unscripted"]);
    }

    #[test]
    fn deadlock_is_structural_and_names_the_holds() {
        let sched = reference(4);
        let pids = spawn_n(&sched, 2, 1);
        let (a, b) = (pids[0], pids[1]);
        let script = ScheduleScript::new()
            .sequence(&["x", "y"])
            .validate()
            .unwrap();
        sched.install_script("xy", script).unwrap();
        let ctx = FrameContext::none();
        assert_eq!(
            sched.reach(a, "y", None, &ctx),
            Reach::Hold(CheckpointId(1))
        );
        sched.pick(WorkerId(0));
        sched.pick(WorkerId(0));
        let pa = sched.take(a).unwrap();
        sched.park(a, pa, WaitReason::Checkpoint(CheckpointId(1)));
        let pb = sched.take(b).unwrap();
        sched.park(b, pb, WaitReason::Future(ChildIdx::new(3, 1)));
        let report = sched.deadlock_report().expect("nothing can run");
        assert_eq!(
            report,
            format!(
                "deadlock: process {} parked at #y waiting for #x; process {} waiting on a future; script #xy remaining #x",
                a.0, b.0
            )
        );
        // A pending service or timer means progress is still possible.
        sched.register_service(ServiceId(1), b);
        assert!(sched.deadlock_report().is_none());
        assert_eq!(sched.service_completed(ServiceId(1)), Some(b));
        assert_eq!(
            sched.service_completed(ServiceId(1)),
            None,
            "unknown: kept as early"
        );
        assert_eq!(sched.slot(b).unwrap().state(), SlotState::Runnable);
        // A completion that arrives before its registration is not lost (B.3): the later
        // registration wakes the process at once (here: a pending wake for a running process).
        assert_eq!(sched.pending_services(), 0);
        sched.pick(WorkerId(0));
        let pb = sched.take(b).unwrap();
        assert_eq!(sched.service_completed(ServiceId(2)), None);
        sched.register_service(ServiceId(2), b);
        assert_eq!(sched.pending_services(), 0, "already complete, not waiting");
        assert_eq!(
            sched.park(b, pb, WaitReason::Service(ServiceId(2))),
            Parked::WokenMeanwhile
        );
        let snapshot = sched.snapshot();
        assert_eq!(snapshot.len(), 2);
        assert_eq!(snapshot[0].state, SlotState::Waiting);
        assert_eq!(snapshot[0].wait_kind, Some("checkpoint"));
        assert_eq!(snapshot[1].state, SlotState::Runnable);
        assert_eq!(snapshot[1].wait_kind, None);
        assert_eq!(SlotState::Terminal.name(), "terminal");
    }

    #[test]
    fn sleeps_run_on_the_virtual_clock() {
        let sched = reference(1);
        let pids = spawn_n(&sched, 2, 1);
        let (a, b) = (pids[0], pids[1]);
        assert_eq!(sched.now(), 0);
        sched.pick(WorkerId(0));
        sched.pick(WorkerId(0));
        let pa = sched.take(a).unwrap();
        let pb = sched.take(b).unwrap();
        sched.park(a, pa, WaitReason::Sleep(sched.deadline_in(50)));
        sched.park(b, pb, WaitReason::Sleep(sched.deadline_in(20)));
        assert_eq!(sched.pending_timers(), 2);
        assert_eq!(sched.fire_timers(), 0, "the clock has not moved");
        assert!(sched.deadlock_report().is_none(), "a timer is pending");
        assert!(sched.advance_to_next_timer());
        assert_eq!(sched.now(), 20);
        assert_eq!(sched.fire_timers(), 1);
        assert_eq!(sched.slot(b).unwrap().state(), SlotState::Runnable);
        assert_eq!(sched.slot(a).unwrap().state(), SlotState::Waiting);
        assert!(sched.advance_to_next_timer());
        assert_eq!(sched.now(), 50);
        assert_eq!(sched.fire_timers(), 1);
        assert!(!sched.advance_to_next_timer());
        assert!(!Scheduler::new(Mode::Parallel { workers: 1 }).advance_to_next_timer());
    }

    #[test]
    fn helper_hint_names_a_runnable_producer_and_quiesce_flushes_parked_caches() {
        let sched = reference(1);
        let pids = spawn_n(&sched, 2, 1);
        let producer = pids[1];
        let hint = sched.helper_hint(&WaitReason::Future(ChildIdx::new(0, 1)), |_| Some(producer));
        assert_eq!(hint, Some(producer));
        assert_eq!(
            sched.helper_hint(&WaitReason::Future(ChildIdx::new(0, 1)), |_| None),
            None
        );
        assert_eq!(
            sched.helper_hint(&WaitReason::Sleep(Deadline(1)), |_| Some(producer)),
            None
        );
        sched.with_process(producer, |p| {
            p.authority
                .admit(mt_core::Tag(3), mt_authority::Access::Read)
        });
        sched.quiesce(&[Domain::Process(producer.0)]);
        assert_eq!(
            sched.with_process(producer, |p| p
                .authority
                .permits(mt_core::Tag(3), mt_authority::Access::Read)),
            Some(false)
        );
        let mut visited = 0;
        sched.trace_roots(&mut |_| visited += 1);
        assert_eq!(visited, 2, "the Process object of each parked process");
        assert!(format!("{sched:?}").contains("Reference"));
    }
}
