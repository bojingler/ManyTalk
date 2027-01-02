//! The shared scheduling state of ADR-011 A.1: slots, bands, park and wake, seeded decisions,
//! checkpoints, services, timers, the deadlock report.

use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};
use std::hash::{BuildHasherDefault, Hasher};
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, RwLock};
use std::thread::Thread;
use std::time::{Duration, Instant};

thread_local! {
    /// The worker the current thread runs the executor loop of (`Scheduler::enter_worker`);
    /// its requeues and wakes go to its own deque, a non-worker thread's to the injector.
    static CURRENT_WORKER: Cell<Option<u32>> = const { Cell::new(None) };
    /// A thief's buffer for the half of a victim's deque it takes (parallel mode), reused so
    /// that a steal allocates only while the buffer grows.
    static STEAL_BUFFER: RefCell<Vec<Pid>> = const { RefCell::new(Vec::new()) };
    /// Slots of forgotten processes this thread keeps for the next spawns (ADR-018 G.4; WS-A7):
    /// a slot nobody else refers to any more is re-initialised instead of freed, so a short-lived
    /// process — an invocation of a parallel collection — costs no slot allocation and no lazy
    /// mutex initialisation.
    static SPARE_SLOTS: RefCell<Vec<Arc<ProcessSlot>>> = const { RefCell::new(Vec::new()) };
}

/// The forgotten slots a thread keeps for re-use.
const SPARE_SLOTS_KEPT: usize = 64;

/// The forgotten pids a worker counts before it raises the scheduler's count by them.
const FORGOTTEN_PUBLISHED: usize = 32;

/// A value alone on its cache line — 128 bytes, Apple silicon's line, which covers the 64-byte
/// lines elsewhere twice (ADR-018 G.4; WS-A7, slice A7.3). The scheduler's counters that every
/// spawn, pick and settlement writes — and each worker's deque, which its owner writes at every
/// push and pick — would otherwise share lines with the fields every worker reads at every
/// decision (the mode, the queues, the checkpoint flags), and each write would cost every other
/// worker a miss on its next read.
#[derive(Debug, Default)]
#[repr(align(128))]
struct Padded<T>(T);

impl<T> std::ops::Deref for Padded<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

use mt_authority::{Domain, Quiescer};
use mt_core::{CheckpointId, ChildIdx, Deadline, Oop, Pid, PoolId, ScopeIdx, ServiceId, WorkerId};
use mt_ledger::WaitList;
use mt_process::{Level0Ref, Level0State, Level0Table, Process, WaitReason};

use crate::Xorshift64Star;
use crate::schedule::{Arrival, ScheduleProgress, ValidatedScript};

// ADR-026 B.4 (the owner's decision D62): Windows' timer thread for the monotonic clock's sleeps.
#[cfg(windows)]
mod timer_thread;

/// The band a process runs in unless a facility says otherwise (1 = normal; 0 low, 2 high).
pub const DEFAULT_BAND: u8 = 1;

/// The bands a process may run in: base priorities `0` (low), `1` (normal) and `2` (high)
/// (ADR-003; §8.11.6's accepted range of `Task >> priority:` is a sub-range of this one).
pub const BANDS: std::ops::RangeInclusive<u8> = 0..=2;

/// Weighted round-robin weights of the three bands (ADR-011 A.1, ADR-003 amendment).
pub const DEFAULT_WEIGHTS: [u32; 3] = [1, 4, 16];

/// The largest quantum reference mode draws, and the quantum used when no other process is
/// runnable (the preemption point is then irrelevant to the interleaving).
pub const DEFAULT_QUANTUM: u32 = 1024;

/// Checkpoint pass events kept for `scheduleStatus` and the `checkpoints` results entry, per
/// budget: the trace keeps the newest `TRACE_LIMIT` passes of Level 0's runtime-internal
/// checkpoints and, apart from them, the newest `TRACE_LIMIT` of every other name
/// ([`TraceRings`]; ADR-011 A.1 as amended by ADR-028, slice WS-D9.2).
const TRACE_LIMIT: usize = 4096;

/// The prefix of Level 0's runtime-internal checkpoints (`#level0Issued` … `#level0Recovered`,
/// ADR-022 N.2, ADR-028 R.2), whose passes the trace keeps in a budget of their own.
const LEVEL0_PREFIX: &str = "level0";

/// The payload of `WaitReason::Checkpoint` while a process waits for an undeclared name
/// through `Checkpoint await:` (no declaration position exists for it).
const AWAIT_UNDECLARED: CheckpointId = CheckpointId(u16::MAX);

/// Parallel mode: a worker's every `INJECTOR_EVERY`-th pick looks at its pool's injection queue
/// before its own deque, so a worker whose own deque never runs empty still serves the injector
/// (the service guarantee of §27.2 across queues) — and, for the same reason, the deques of the
/// pool's stalled workers ([`Scheduler::mark_stalled`]). The two take turns at being looked at
/// first, so that neither can keep the other waiting.
const INJECTOR_EVERY: u32 = 8;

/// Parallel mode: polls an idle worker makes for work before it sleeps. Waking a sleeping
/// thread costs several microseconds, the length of a short future (ADR-011 Evidence), so a
/// worker that ran out of work looks again for a few tens of microseconds first.
const IDLE_SPINS: u32 = 512;

/// Parallel mode: most workers of one pool polling for work at once. One pushed process can
/// use one of them; more would only contend for the same queue's lock (the herd the M2 exit
/// measurements showed).
const SPINNERS_MAX: usize = 4;

/// Parallel mode: how long a worker that ran out of work waits between two looks while it still
/// looks ([`IDLE_LOOKS`]), and the least wait for the idle trigger's decision.
const IDLE_SLICE: Duration = Duration::from_millis(2);

/// Parallel mode: the looks a worker makes, one each [`IDLE_SLICE`], before it sleeps until it is
/// woken (ADR-011, "An idle worker sleeps until it is woken"): some 32 ms, so that a busy system,
/// whose workers are idle for moments, meets nothing but these. None in the test build
/// `idle-events-only`, where every wait is the long one from the first on.
const IDLE_LOOKS: u32 = if cfg!(feature = "idle-events-only") {
    0
} else {
    16
};

/// [`IDLE_LOOKS`] for a host's worker, which looks for a deadlock after a wait that brought nothing:
/// one in the test build, since the others may have gone to sleep before it.
const HOST_LOOKS: u32 = if cfg!(feature = "idle-events-only") {
    1
} else {
    IDLE_LOOKS
};

/// Parallel mode: the longest sleep of a worker that nobody wakes. A backstop alone: whatever gives
/// a worker something to do wakes one. Minutes in the test build `idle-events-only`, so that a
/// wake that is lost shows as a hang and not as a second lost.
const IDLE_BACKSTOP: Duration = if cfg!(feature = "idle-events-only") {
    Duration::from_secs(600)
} else {
    Duration::from_secs(1)
};

/// [`IdleWorkers::attended`]: nobody has a deadline to wake for.
const UNATTENDED: u64 = u64::MAX;

/// [`ProcessSlot::queue_at`]: the process sits in its pool's injection queue.
const AT_INJECTOR: u32 = u32::MAX;
/// [`ProcessSlot::queue_at`]: the process is in no queue the scheduler recorded.
const AT_NONE: u32 = u32::MAX - 1;

/// Shards of the slot table: a lookup takes one shard's read lock, so workers looking up
/// different processes do not contend on one lock word.
const SLOT_SHARDS: usize = 64;

/// The first id of a helper entry (ADR-022 C.3; slice M8.0): helper entries are counted beside
/// the drivers, beyond the pid space as theirs are, from 2⁶² up — far beyond every driver id
/// (counted from [`Pid::LIMIT`], 2⁴⁸), so that [`Scheduler::is_helper`] is one comparison with a
/// constant and the flag-off path of every pick loads nothing for it.
pub const HELPER_IDS: u64 = 1 << 62;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The execution model (ADR-011 A).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Slice 1: one worker, every scheduling decision drawn from the seed; sleeps run on the
    /// virtual clock unless the host chooses the monotonic one ([`Clock`]).
    Reference {
        /// The seed of every decision (`--seed N`, default 1).
        seed: u64,
    },
    /// Slice 2 (ADR-011 A.2): N worker threads over a shared heap, each with a work deque (the
    /// mutex-protected deque of the record, Chase–Lev deferred) and a global injection queue,
    /// the real clock, no seeded decision (an unscripted checkpoint is a no-op), a wall-clock
    /// timeout per test instead of structural deadlock detection alone.
    Parallel {
        /// Number of worker threads of the default pool (`--workers N`).
        workers: u32,
    },
}

/// The clock sleeps are measured on (`WaitReason::Sleep`, `SystemClock sleepMillis:`; ADR-011
/// A.1, B.3 and its notes "WS-K3"). Reading a clock is an external input (§30.1) and replay need
/// not reproduce timing (§32), so the virtual clock is a test device of the reference executor:
/// the rule is the command's, not the program's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// Starts at 0 and advances only when nothing is runnable and no service operation is
    /// pending, straight to the earliest deadline ([`Scheduler::advance_to_next_timer`]): a sleep
    /// ends as soon as nothing else can run, so its interleaving is drawn from the seed like
    /// every other decision — and it waits for every pending service operation, a served
    /// image's accept included. Reference mode's default: `manytalk test` and the boot phase of
    /// `manytalk build`.
    Virtual,
    /// The monotonic clock: a sleep lasts its duration in real time, whatever else is runnable
    /// or pending. `manytalk run` and `manytalk serve` under the reference executor, and the
    /// parallel executor always (its workers cannot know that nothing anywhere can run without
    /// stopping the world).
    Monotonic,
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

/// What a scheduler entry is (ADR-018 G.1): a logical process, or a driver of a structured
/// operation — an entry in the bands that is not a process, which starts the operation's ready
/// invocations when it is picked ([`Scheduler::request_drivers`]). A driver's id lies beyond the
/// 48-bit pid space ([`Scheduler::is_driver`]), so it takes no pid and is never reflected:
/// [`Scheduler::pids`], [`Scheduler::snapshot`] and the wait chains list processes only. Since
/// slice M8.0 (ADR-022 C.3) a third kind, the **helper entry** of restricted Level 0: a token for
/// a speculative attempt, whose id lies beyond the drivers' ([`Scheduler::is_helper`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SlotKind {
    /// A logical process.
    Process,
    /// A driver of the structured operation `ScopeIdx` (a collection or a reduction).
    Driver(ScopeIdx),
    /// A helper entry (ADR-022 C.3, H10 step 1): the token for the speculative attempt the
    /// [`Level0Ref`] names — a slot of its owner's attempt table and the generation the slot had
    /// at the issue —, offered in the owner's band and pool ([`Scheduler::offer_level0`]); the
    /// worker that picks it claims the attempt's shell under the slot's compare-and-swap
    /// ([`Scheduler::claim_level0`]) and runs it, or drops a stale token on the floor. No pid,
    /// never reflected as a process (`RuntimeDiagnostics attempts` lists Level 0 attempts, N.3).
    /// Declared by slice M8.0; offered at every issue since WS-L1.1.
    Helper(Level0Ref),
}

/// One process of the scheduler (ADR-011 A.1 `ProcessSlot`), indexed by its `Pid`, or one driver
/// of a structured operation (ADR-018 G.1, [`SlotKind::Driver`]), indexed by its id.
#[derive(Debug)]
pub struct ProcessSlot {
    /// The process while no worker runs it (`None` while `Running`, and always for a driver).
    process: Mutex<Option<Box<Process>>>,
    /// A process, or a driver of a structured operation.
    kind: SlotKind,
    state: AtomicU8,
    /// A wake that arrived while the process was `Running`, taken by the next `park`, which clears
    /// it only once its own transition ended that park ([`ProcessSlot::take_remembered_wake`]).
    wake_pending: AtomicBool,
    /// The process's events (slice WS-K89): how many signals it was sent
    /// ([`Scheduler::signal_event`]) — a watched cell's publication, a host's input —, which
    /// `processAwaitEvent` compares with the count its caller read before it looked at its inputs,
    /// so that no signal is lost to a park that consumed `wake_pending`. Starts at zero.
    events: AtomicU64,
    /// Whether the process registered a watch (`mt_authority::watch`; [`Scheduler::note_watching`]):
    /// its settlement then withdraws its registrations, so that the pid's next life inherits none.
    watching: AtomicBool,
    /// The band: the process's base priority (§6.6, §8.11.6). Changed by
    /// [`Scheduler::set_band`]; read by every push, so a process is queued in the band it has
    /// when it becomes runnable.
    band: AtomicU8,
    pool: PoolId,
    /// Parallel mode: the queue the process was last pushed onto (a worker's deque by index,
    /// `AT_INJECTOR` or `AT_NONE`), a hint for helping and band changes that is re-checked under
    /// that queue's lock.
    queue_at: AtomicU32,
    /// Whether the slot is one of the `live` count. A process a driver runs inline (ADR-018
    /// G.4, [`Scheduler::install_running`]) is not while it runs — its driver, live and running,
    /// stands for it —, so that a million settlements a second do not take turns owning the
    /// count's cache line; it is counted the moment it yields or parks
    /// ([`Scheduler::count_escaped`]), before anything can queue it.
    counted: AtomicBool,
    /// A helper entry's owner table (ADR-022 C.3; [`SlotKind::Helper`]): what the taker claims
    /// the attempt's shell from, reached through the token without the owner's process, which
    /// may be running on another worker. Set when the entry is offered and never changed; `None`
    /// for a process and a driver.
    level0: Option<Arc<Level0Table>>,
    /// Whether the entry is a **hold's** (ADR-022 F.4, H10 step 2; slice WS-L1.2): the entry a
    /// held helper checkpoint lists in the hold list ([`Scheduler::reach_level0`]), parked there
    /// until the hold's release wakes it — its token, the one that claims `Held → Running`
    /// ([`Scheduler::claim_level0`]). Set when the entry is made and never changed; `false` for
    /// every other slot.
    level0_hold: bool,
}

impl ProcessSlot {
    fn new(band: u8, pool: PoolId) -> ProcessSlot {
        ProcessSlot::of_kind(SlotKind::Process, band, pool)
    }

    /// A process slot for `band` and `pool`: one this thread kept from a forgotten process,
    /// re-initialised, or a new one.
    fn fresh(band: u8, pool: PoolId) -> Arc<ProcessSlot> {
        let spare = SPARE_SLOTS.with(|spares| spares.borrow_mut().pop());
        if let Some(mut slot) = spare
            && let Some(s) = Arc::get_mut(&mut slot)
        {
            s.kind = SlotKind::Process;
            s.pool = pool;
            *s.process.get_mut().unwrap_or_else(PoisonError::into_inner) = None;
            s.state.store(SlotState::Running as u8, Ordering::Relaxed);
            s.wake_pending.store(false, Ordering::Relaxed);
            s.events.store(0, Ordering::Relaxed);
            s.watching.store(false, Ordering::Relaxed);
            s.band.store(band, Ordering::Relaxed);
            s.queue_at.store(AT_NONE, Ordering::Relaxed);
            s.counted.store(true, Ordering::Relaxed);
            s.level0 = None;
            s.level0_hold = false;
            return slot;
        }
        Arc::new(ProcessSlot::new(band, pool))
    }

    /// Keeps the slot of a forgotten process for this thread's next spawn when nobody else
    /// refers to it (a lookup in flight elsewhere holds a reference; then it is freed as before).
    fn recycle(mut slot: Arc<ProcessSlot>) {
        if Arc::get_mut(&mut slot).is_none() || slot.kind != SlotKind::Process {
            return;
        }
        SPARE_SLOTS.with(|spares| {
            let mut spares = spares.borrow_mut();
            if spares.len() < SPARE_SLOTS_KEPT {
                if spares.capacity() == 0 {
                    spares.reserve_exact(SPARE_SLOTS_KEPT);
                }
                spares.push(slot);
            }
        });
    }

    fn of_kind(kind: SlotKind, band: u8, pool: PoolId) -> ProcessSlot {
        let slot = ProcessSlot {
            process: Mutex::new(None),
            kind,
            state: AtomicU8::new(SlotState::Running as u8),
            wake_pending: AtomicBool::new(false),
            events: AtomicU64::new(0),
            watching: AtomicBool::new(false),
            band: AtomicU8::new(band),
            pool,
            queue_at: AtomicU32::new(AT_NONE),
            counted: AtomicBool::new(true),
            level0: None,
            level0_hold: false,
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

    /// A process, or a driver of a structured operation (ADR-018 G.1).
    pub fn kind(&self) -> SlotKind {
        self.kind
    }

    /// The priority band.
    pub fn band(&self) -> u8 {
        self.band.load(Ordering::SeqCst)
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
            .compare_exchange(from as u8, to as u8, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    /// A park's publication: the slot is `Waiting`, its process in place, and any wake may take
    /// it from here on. Sequentially consistent, as the look at the flag that follows it
    /// ([`take_remembered_wake`](Self::take_remembered_wake)) and a wake's pair, the flag stored
    /// and then the transition tried, are: either the wake finds `Waiting`, or the look finds the
    /// flag.
    fn publish_waiting(&self) {
        self.state.store(SlotState::Waiting as u8, Ordering::SeqCst);
    }

    /// A park's look, after its publication, at a wake remembered while the process ran: `true`
    /// when this call ended the park — the slot is `Runnable`, the flag taken — and the caller
    /// queues it.
    ///
    /// The flag is cleared only after the transition succeeded, never before it is tried (slice
    /// WS-MW; ADR-011 B.2, fix notes "WS-MW"). Once `Waiting` is published, another wake may end
    /// this park, another worker run the process, and a second wake find it `Running` and leave
    /// the flag for its *next* park, all before this look. A look that took the flag first — a
    /// swap, as it was — then failed its transition had taken that second wake with it: the next
    /// park found nothing remembered, and the process waited for ever on a wait that was over.
    /// Whoever makes the slot `Runnable` clears the flag while nobody else can pick it, and so
    /// does a pick, so the process runs after every clear and its re-executed primitive sees what
    /// the wake announced.
    fn take_remembered_wake(&self) -> bool {
        if self.wake_pending.load(Ordering::SeqCst)
            && self.transition(SlotState::Waiting, SlotState::Runnable)
        {
            self.wake_pending.swap(false, Ordering::AcqRel);
            return true;
        }
        false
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

/// Whose wake the scheduler performs (ADR-011 B.2–B.3; WS-K5): it decides what a moot wake — its
/// target neither waiting nor running — does with the target's `wake_pending`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WokenBy {
    /// The executor's own thread ([`Scheduler::wake`]): in reference mode a moot wake clears the
    /// flag, as it always has; in parallel mode it leaves it.
    Executor,
    /// A thread of the blocking-service pool handing over a completion (§27.1;
    /// [`Scheduler::service_completed`]): a moot wake leaves the flag for the next park under
    /// either executor.
    ServicePool,
    /// Windows' timer thread firing a sleep's deadline (ADR-026 B.4): a moot wake leaves the
    /// flag, as a completion's does — the thread too can meet a process between its park's
    /// publication of `Waiting` and the park's look at the flag.
    #[cfg(windows)]
    TimerThread,
    /// A signal of the process's events (slice WS-K89; [`Scheduler::signal_event`]), from any
    /// thread — a worker that published a watched cell, a host's input thread —: a moot wake
    /// leaves the flag, as a completion's does, since the signal may come from a thread that is
    /// not the executor's.
    Signal,
}

/// A point inside [`Scheduler::park`], a wake or a look where a test holds its thread ([`pause`]),
/// so that another thread's step falls into a window a few instructions wide (WS-K5). It exists
/// only in this crate's test build: no other build has the points, the hook or its look-up.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pause {
    /// In `park` and in a hold's park (`park_level0_hold`), after the slot is published `Waiting`
    /// and before the remembered wake is looked at.
    ParkPublished,
    /// In a wake, after its transition from `Waiting` failed and before a moot wake's clear.
    WakeMissed,
    /// In `nothing_can_run`, before its first reading of the workers' words.
    QueuesRead,
    /// In `nothing_can_run`, after it.
    TurnsRead,
    /// In `spawn_parallel`, after a polling worker is claimed and before its deque is filled.
    Claimed,
}

/// What a thread does at a [`Pause`].
#[cfg(test)]
type PauseHook = Box<dyn Fn(Pause)>;

#[cfg(test)]
thread_local! {
    /// This thread's [`PauseHook`]: a test installs it on the thread it holds.
    static PAUSE: RefCell<Option<PauseHook>> = const { RefCell::new(None) };
}

/// Runs this thread's [`PAUSE`] hook at `at`, if a test installed one.
#[cfg(test)]
fn pause(at: Pause) {
    PAUSE.with(|hook| {
        if let Some(hook) = hook.borrow().as_ref() {
            hook(at);
        }
    });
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
    /// The pool the process is eligible for (§6.6; a logical association, not a worker).
    pub pool: PoolId,
}

/// The bit of a worker's published word that marks a speculative attempt's shell (ADR-022 L.5 as
/// amended by D43, C.2; slice WS-E9.2): the word holds the shell's pid, which is its owner's, and
/// this bit, beyond the 48-bit pid space.
const RUN_SHELL: u64 = 1 << 63;

/// The word `turn` of a worker that runs a process, a driver or an attempt ([`WorkerRun`]).
const RUNS: u64 = 1;

/// The word `turn` of a worker whose process is in a call that may wait in the operating system: it
/// counts as at rest ([`Scheduler::go_away`]).
const AWAY: u64 = 2;

/// What of the word `turn` says what the worker does; the rest counts how often it began to run or
/// came back.
const TURN: u64 = 3;

/// The word `turn` of a worker that begins to run after `word`, in a new run or back from a call.
const fn runs_after(word: u64) -> u64 {
    (word & !TURN).wrapping_add(TURN + 1) | RUNS
}

/// What one worker publishes about the process it runs (ADR-022 L.5 as amended by D43; slice
/// WS-E9.2), alone on its cache line and written by its worker only: read by the diagnostics only
/// (§31), never by a scheduling decision. `word` is 0 while the worker runs nothing, else the pid
/// of the process it runs with [`RUN_SHELL`] set for a speculative attempt's shell (its owner's
/// pid, L1.1); stored relaxed at a run's start and end ([`Scheduler::publish_run`],
/// [`Scheduler::clear_run`]), two stores per run of a process. `object` and `steps` are the
/// running process's `Process` object and steps, stored only when the worker parks at a
/// safepoint with it ([`Scheduler::publish_parked`]) and cleared when it resumes, so that a
/// world stop's leader — the one reader, whose acquire of the parked state orders the worker's
/// stores before its own reads — names a running process without touching it. `object` is a root of
/// every collection meanwhile.
#[derive(Debug, Default)]
#[repr(align(128))]
struct WorkerRun {
    /// Whether the worker runs anything ([`RUNS`], [`AWAY`], 0), and in the bits above [`TURN`] how
    /// often it began to: for a transaction that is to run alone (§16.8.2;
    /// [`Scheduler::others_rest`], [`Scheduler::nothing_can_run`]). No diagnostic: written and read
    /// in the one order with the token's state.
    turn: AtomicU64,
    word: AtomicU64,
    object: AtomicU64,
    steps: AtomicU64,
    /// Whether `object` and `steps` describe a shell (its owner's object, the shell's steps).
    parked_shell: AtomicBool,
}

/// One worker's published run as [`Scheduler::worker_runs`] reads it (ADR-022 L.5 as amended by
/// D43; slice WS-E9.2): a diagnostic, read relaxed — a worker may have moved on since. The
/// executor's own bookkeeping, never answered to Smalltalk as a worker identity: the primitives
/// that read it answer counts (`RuntimeDiagnostics workers`) and per-process counts
/// (`RuntimeDiagnostics processes`), §31's physical workers by number only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkerRunInfo {
    /// The pool the worker serves.
    pub pool: PoolId,
    /// The process it runs — a shell's owner for a speculative attempt — or `None`.
    pub pid: Option<Pid>,
    /// Whether that is a speculative attempt's shell (ADR-022 C.2).
    pub shell: bool,
    /// The `Process` object it published at its last safepoint, `Oop::NULL` unless it is parked
    /// at one with the process: valid only inside a world stop (no collection moves it there).
    pub object: Oop,
    /// The steps it published with `object`.
    pub steps: u64,
    /// Whether `object` and `steps` are a shell's (its owner's object, the shell's own steps).
    pub parked_shell: bool,
}

/// One pool's workers as [`Scheduler::worker_counts`] counts them (ADR-021 D.7, ADR-022 J row 9;
/// slice WS-E9.2): counts only, never which process runs where.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolWorkers {
    /// The pool.
    pub pool: PoolId,
    /// Its worker threads (the reference executor's one worker counts in the default pool and
    /// serves the secondary one, which then has none of its own).
    pub workers: u32,
    /// Workers running a process or a speculative attempt now (their published word).
    pub busy: u32,
    /// Of those, the workers running a speculative attempt's shell.
    pub attempts: u32,
    /// Idle workers polling for work (parallel mode).
    pub spinning: u32,
    /// Idle workers asleep on their thread (parallel mode).
    pub sleeping: u32,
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

    /// Moves `pid` into `band` (at the back) when it sits in another band; `true` when it was
    /// found in a band (moved or already there).
    fn rebind(&mut self, pid: Pid, band: usize) -> bool {
        for b in 0..3 {
            if let Some(i) = self.bands[b].iter().position(|&p| p == pid) {
                if b != band {
                    self.bands[b].remove(i);
                    self.bands[band].push_back(pid);
                }
                return true;
            }
        }
        false
    }
}

/// Three band queues behind one lock (ADR-011 A.2: the mutex deque behind `push/pop/steal`),
/// with their total length mirrored in an atomic that the guard rewrites when it is dropped:
/// idle workers, thieves and the deadlock check read emptiness without taking the lock.
struct RunQueue {
    bands: Mutex<Queues>,
    len: AtomicUsize,
    /// Weighted round-robin position of the owner's band choice (no randomness in parallel
    /// mode).
    turn: AtomicU32,
}

/// The locked [`RunQueue`]; dropping it publishes the length (sequentially consistent, the
/// half of the lost-wake protocol a pusher contributes: see [`Scheduler::wait_for_work`]).
struct RunQueueGuard<'a> {
    guard: MutexGuard<'a, Queues>,
    len: &'a AtomicUsize,
}

impl Deref for RunQueueGuard<'_> {
    type Target = Queues;

    fn deref(&self) -> &Queues {
        &self.guard
    }
}

impl DerefMut for RunQueueGuard<'_> {
    fn deref_mut(&mut self) -> &mut Queues {
        &mut self.guard
    }
}

impl Drop for RunQueueGuard<'_> {
    fn drop(&mut self) {
        self.len.store(self.guard.len(), Ordering::SeqCst);
    }
}

impl RunQueue {
    fn new() -> RunQueue {
        let queue = RunQueue {
            bands: Mutex::new(Queues::empty()),
            len: AtomicUsize::new(0),
            turn: AtomicU32::new(0),
        };
        drop(lock(&queue.bands));
        queue
    }

    fn lock(&self) -> RunQueueGuard<'_> {
        RunQueueGuard {
            guard: lock(&self.bands),
            len: &self.len,
        }
    }

    /// The lock if nobody holds it (a thief passes a contended victim by).
    fn try_lock(&self) -> Option<RunQueueGuard<'_>> {
        let guard = match self.bands.try_lock() {
            Ok(guard) => guard,
            Err(std::sync::TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => return None,
        };
        Some(RunQueueGuard {
            guard,
            len: &self.len,
        })
    }

    /// The length without the lock (exact once every guard is dropped).
    fn len(&self) -> usize {
        self.len.load(Ordering::SeqCst)
    }
}

/// The work deque of one worker (ADR-011 A.2: `Mutex<VecDeque<Pid>>` behind `push/pop/steal`,
/// one per band): the owner pushes at the back and pops at the front — a process that yields
/// goes behind the others of its band, which is the service guarantee of §27.2 on one worker —,
/// a thief takes the front half (the oldest work, batch stealing). The record names Chase–Lev as
/// the lock-free successor; it needs `unsafe` outside `mt-heap` (ADR-007) and stays deferred
/// while the lock is not the limit (ADR-011 Evidence, M2 exit measurements). On its own cache
/// line, so that the length one worker publishes does not share a line with another's.
#[repr(align(128))]
struct WorkDeque {
    queue: RunQueue,
    /// The pool this worker serves (§6.6); a deque holds processes of that pool only.
    pool: PoolId,
    /// Picks so far ([`INJECTOR_EVERY`]).
    ticks: AtomicU32,
    /// Pids this worker forgot that the scheduler's `forgotten` count does not show yet: it is
    /// raised by [`FORGOTTEN_PUBLISHED`] at a time (ADR-018 G.4), so that the settlements of
    /// many workers do not take turns owning the count's cache line. Only the worker writes it.
    forgotten: AtomicUsize,
}

impl WorkDeque {
    fn new(pool: PoolId) -> WorkDeque {
        WorkDeque {
            queue: RunQueue::new(),
            pool,
            ticks: AtomicU32::new(0),
            forgotten: AtomicUsize::new(0),
        }
    }
}

/// What a wait of a worker was: a sleep, with what there was when it ended, or none, and why.
#[cfg(test)]
#[derive(Debug)]
#[expect(
    dead_code,
    reason = "what there was is read by a failing test's message"
)]
enum AWait {
    Slept {
        asked: Duration,
        took: Duration,
        claimed: bool,
        stirred: bool,
    },
    None {
        claimed: bool,
        work: bool,
        stirred: bool,
    },
}

/// Parallel mode's idle workers (ADR-011 A.2 "a push wakes one idle worker"): one bit per
/// worker, set while the worker waits for work and not yet claimed by a pusher; whether it
/// sleeps (parked on its thread) or still spins; its thread, to unpark. A pusher claims a bit
/// by clearing it, so each push wakes at most one worker and no two pushers wake the same one.
///
/// Waking a sleeping thread is a system call of several microseconds — as long as a short
/// future (ADR-011 Evidence) —, so a push wakes a sleeper only while no worker of the pool
/// spins: a spinning worker finds the pushed process itself. The last spinner that finds work
/// wakes one sleeper to spin in its place, so the wake is paid off the pusher's path (the
/// spinning-thread chain of work-stealing runtimes).
///
/// **How long a worker sleeps** ([`Scheduler::wait_for_work`]). Its first [`IDLE_LOOKS`] waits in a
/// row that bring nothing are slices of 2 ms. After them it sleeps until it is woken, and only the
/// one that keeps the earliest deadline ([`attended`](Self::attended)) sets itself a time. So an
/// image that rests costs next to nothing, with any number of workers.
struct IdleWorkers {
    bits: Box<[AtomicU64]>,
    sleeping: Box<[AtomicBool]>,
    /// The worker's idle waits in a row that slept to their end without being claimed or finding
    /// work. From the first on it sleeps at once instead of polling, so a worker idle for long
    /// costs no spinning; from [`IDLE_LOOKS`] on it sleeps until it is woken. Whatever the worker
    /// finds takes the count back, in the wait or at a pick after it
    /// ([`Scheduler::back_to_work`]): the hosts are told of a possible deadlock by a worker that
    /// comes to the end of its looks, so every worker that ran something has to come there again.
    fruitless: Box<[AtomicU32]>,
    /// Workers of each pool (by `PoolId`) in their long sleep, or about to begin it.
    asleep: Padded<[AtomicUsize; 2]>,
    /// Workers that wait for a slice and look again after it (none while a worker polls: a busy
    /// system pays nothing for the count).
    looking: Padded<AtomicUsize>,
    /// The earliest deadline a waiting worker will wake for, in nanoseconds after the scheduler's
    /// origin; [`UNATTENDED`] for none. A worker that goes to sleep and finds an earlier one keeps
    /// that; one that wakes takes its own away ([`Scheduler::hand_deadlines_on`]).
    attended: AtomicU64,
    /// Raised before workers are woken for something that no queue shows: a stop, a host's process
    /// settled, the last process gone, a deadlock to look for. A worker's executor reads it, looks
    /// at those then, and doesn't sleep when it has changed meanwhile.
    stirs: AtomicU64,
    /// The same for the hosts' workers alone, which look for a deadlock.
    host_stirs: AtomicU64,
    /// The workers whose loop is a host's, which looks for a deadlock when a wait brought nothing.
    hosts: Box<[AtomicBool]>,
    threads: Box<[OnceLock<Thread>]>,
    /// The worker has made its last look before it sleeps, and sleeps or is about to.
    #[cfg(test)]
    has_looked: Box<[AtomicBool]>,
    /// Each wait of the worker that was no poll, for the test that counts them.
    #[cfg(test)]
    waited: Box<[Mutex<Vec<AWait>>]>,
    rotor: Padded<AtomicUsize>,
    /// Workers of each pool (by `PoolId`) polling for work right now.
    spinning: Padded<[AtomicUsize; 2]>,
}

impl IdleWorkers {
    fn new(workers: usize) -> IdleWorkers {
        IdleWorkers {
            bits: (0..workers.div_ceil(64).max(1))
                .map(|_| AtomicU64::new(0))
                .collect(),
            sleeping: (0..workers).map(|_| AtomicBool::new(false)).collect(),
            fruitless: (0..workers).map(|_| AtomicU32::new(0)).collect(),
            asleep: Padded([AtomicUsize::new(0), AtomicUsize::new(0)]),
            looking: Padded(AtomicUsize::new(0)),
            attended: AtomicU64::new(UNATTENDED),
            stirs: AtomicU64::new(0),
            host_stirs: AtomicU64::new(0),
            hosts: (0..workers).map(|_| AtomicBool::new(false)).collect(),
            threads: (0..workers).map(|_| OnceLock::new()).collect(),
            #[cfg(test)]
            has_looked: (0..workers).map(|_| AtomicBool::new(false)).collect(),
            #[cfg(test)]
            waited: (0..workers).map(|_| Mutex::default()).collect(),
            rotor: Padded(AtomicUsize::new(0)),
            spinning: Padded([AtomicUsize::new(0), AtomicUsize::new(0)]),
        }
    }

    fn spinners(&self, pool: PoolId) -> &AtomicUsize {
        &self.spinning[usize::from(pool.0.min(1))]
    }

    /// The pool's workers in their long sleep.
    fn asleep(&self, pool: PoolId) -> &AtomicUsize {
        &self.asleep[usize::from(pool.0.min(1))]
    }

    /// Whether any worker is in its long sleep, or about to begin it.
    fn any_asleep(&self) -> bool {
        self.asleep.iter().any(|n| n.load(Ordering::SeqCst) > 0)
    }

    fn bit(w: usize) -> (usize, u64) {
        (w / 64, 1u64 << (w % 64))
    }

    /// Announces worker `w` idle.
    fn announce(&self, w: usize) {
        let (word, bit) = Self::bit(w);
        self.bits[word].fetch_or(bit, Ordering::SeqCst);
    }

    /// Whether `w` is announced and unclaimed.
    fn is_announced(&self, w: usize) -> bool {
        let (word, bit) = Self::bit(w);
        self.bits[word].load(Ordering::SeqCst) & bit != 0
    }

    /// Withdraws `w`'s announcement (a no-op when a pusher claimed it meanwhile).
    fn retract(&self, w: usize) {
        let (word, bit) = Self::bit(w);
        self.bits[word].fetch_and(!bit, Ordering::SeqCst);
    }

    /// Whether any worker in `range` is announced (one load per 64 workers).
    fn any_in(&self, range: std::ops::Range<usize>) -> bool {
        any_bit_in(range, |word| self.bits[word].load(Ordering::SeqCst))
    }

    /// Claims one announced worker of `range` other than `except`, starting at a rotating
    /// position: its bit is cleared, so it is this caller's to wake. With `awake_only` a
    /// sleeping worker is passed over (handing it work would cost the caller the wake).
    fn claim(
        &self,
        range: std::ops::Range<usize>,
        except: Option<usize>,
        awake_only: bool,
    ) -> Option<usize> {
        let n = range.len();
        if n == 0 || !self.any_in(range.clone()) {
            return None;
        }
        let start = self.rotor.fetch_add(1, Ordering::Relaxed);
        for k in 0..n {
            let w = range.start + (start + k) % n;
            if Some(w) == except || (awake_only && self.sleeping[w].load(Ordering::SeqCst)) {
                continue;
            }
            let (word, bit) = Self::bit(w);
            if self.bits[word].load(Ordering::SeqCst) & bit != 0
                && self.bits[word].fetch_and(!bit, Ordering::SeqCst) & bit != 0
            {
                return Some(w);
            }
        }
        None
    }

    /// Unparks `w` if it sleeps (its park returns at once if the unpark comes first).
    fn rouse(&self, w: usize) {
        if self.sleeping[w].load(Ordering::SeqCst)
            && let Some(thread) = self.threads[w].get()
        {
            thread.unpark();
        }
    }

    /// Unparks the hosts' workers that sleep (a deadlock is theirs to report).
    fn rouse_hosts(&self, except: Option<usize>) {
        self.host_stirs.fetch_add(1, Ordering::SeqCst);
        for (w, host) in self.hosts.iter().enumerate() {
            if Some(w) != except && host.load(Ordering::SeqCst) {
                self.rouse(w);
            }
        }
    }

    /// Unparks every registered worker (shutdown, quiescence, a host's process settled).
    fn rouse_all(&self) {
        self.stirs.fetch_add(1, Ordering::SeqCst);
        for (w, thread) in self.threads.iter().enumerate() {
            if self.sleeping[w].load(Ordering::SeqCst)
                && let Some(thread) = thread.get()
            {
                thread.unpark();
            }
        }
    }
}

/// Whether the bit of any worker in `range` is set, `load` answering a word of 64 workers' bits
/// (called once per word the range touches).
fn any_bit_in(range: std::ops::Range<usize>, load: impl Fn(usize) -> u64) -> bool {
    if range.is_empty() {
        return false;
    }
    (range.start / 64..=(range.end - 1) / 64).any(|word| {
        let low = (word * 64).max(range.start);
        let high = ((word + 1) * 64).min(range.end);
        let mask = (low..high).fold(0u64, |m, w| m | IdleWorkers::bit(w).1);
        load(word) & mask != 0
    })
}

/// Parallel mode's stalled workers (§27.2; ADR-011, "A host call and the queue behind its caller"):
/// each waits inside a step with a process in hand, in a host call for example. One bit per worker,
/// set while its [`Stalled`] lives. Nobody but thieves serves such a worker's deque, and a thief
/// comes only from an empty deque of its own; so every worker of the pool looks at the marked ones'
/// deques on each [`INJECTOR_EVERY`]-th pick, whatever they wait for.
///
/// Set, cleared and read by a pusher ([`Scheduler::wake_beside`]) in the one order of the
/// sequentially consistent operations, as the queue lengths are. The look on the pick path is
/// relaxed: it decides nothing but whether to try a steal, which takes the deque's lock.
struct StalledWorkers {
    bits: Box<[Padded<AtomicU64>]>,
}

impl StalledWorkers {
    fn new(workers: usize) -> StalledWorkers {
        StalledWorkers {
            bits: (0..workers.div_ceil(64).max(1))
                .map(|_| Padded(AtomicU64::new(0)))
                .collect(),
        }
    }

    /// Marks `w`; `true` when it was not marked before.
    fn mark(&self, w: usize) -> bool {
        let (word, bit) = IdleWorkers::bit(w);
        self.bits[word].fetch_or(bit, Ordering::SeqCst) & bit == 0
    }

    fn clear(&self, w: usize) {
        let (word, bit) = IdleWorkers::bit(w);
        self.bits[word].fetch_and(!bit, Ordering::SeqCst);
    }

    /// Whether `w` is marked, for a pusher into its deque.
    fn is_marked(&self, w: usize) -> bool {
        let (word, bit) = IdleWorkers::bit(w);
        self.bits[word].load(Ordering::SeqCst) & bit != 0
    }

    /// Whether any worker in `range` is marked: the look (one relaxed load per 64 workers).
    fn any_in(&self, range: std::ops::Range<usize>) -> bool {
        any_bit_in(range, |word| self.bits[word].load(Ordering::Relaxed))
    }
}

/// How a worker's idle wait ended ([`Scheduler::wait_for_work`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waited {
    /// It polled and found work, or was handed some.
    Polled,
    /// It slept, or was about to, and there is work now.
    Woken,
    /// It slept, or was about to, and there is no work.
    Nothing,
}

impl Waited {
    fn slept(work: bool) -> Waited {
        if work { Waited::Woken } else { Waited::Nothing }
    }
}

/// The current worker counts as stalled while this lives ([`Scheduler::mark_stalled`]). Dropping
/// it — at the wait's end, on an early return, while a panic unwinds — clears the worker's mark; one
/// made inside another leaves the mark to the outer.
#[must_use = "the worker counts as stalled only while this lives"]
pub struct Stalled<'a> {
    workers: &'a StalledWorkers,
    /// The worker this one marked, `None` when it was marked already, or is no worker.
    marked: Option<usize>,
}

impl Drop for Stalled<'_> {
    fn drop(&mut self) {
        if let Some(w) = self.marked {
            self.workers.clear(w);
        }
    }
}

/// A hasher for pid keys (the multiplicative hash of a dense counter; std only, ADR-007).
#[derive(Default)]
struct PidHasher(u64);

impl Hasher for PidHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0.rotate_left(8) ^ u64::from(b)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        }
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (n ^ self.0).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

/// Process slots by pid (48 bits since M4.0, ADR-018 A.1).
type PidMap<V> = HashMap<u64, V, BuildHasherDefault<PidHasher>>;

/// One shard of the [`SlotTable`]: the slots of its pids, and the pids it forgot since the last
/// retirement batch took them (ADR-018 G.3), recorded under the write lock the forgetting takes
/// anyway.
#[derive(Default)]
struct Shard {
    slots: PidMap<Arc<ProcessSlot>>,
    forgotten: Vec<u64>,
}

/// The process slots by pid, sharded: a lookup read-locks one of [`SLOT_SHARDS`] shards, so
/// the workers of slice 2 do not all touch one lock word, and a forgotten slot leaves no entry
/// behind (a long run keeps only its live processes) — only its pid, until a retirement batch
/// takes it ([`Scheduler::take_forgotten`]).
struct SlotTable {
    shards: Box<[RwLock<Shard>]>,
}

impl SlotTable {
    fn new() -> SlotTable {
        let table = SlotTable {
            shards: (0..SLOT_SHARDS)
                .map(|_| RwLock::new(Shard::default()))
                .collect(),
        };
        for shard in table.shards.iter() {
            drop(shard.read().unwrap_or_else(PoisonError::into_inner));
        }
        table
    }

    fn shard(&self, pid: u64) -> &RwLock<Shard> {
        &self.shards[pid as usize % SLOT_SHARDS]
    }

    fn get(&self, pid: u64) -> Option<Arc<ProcessSlot>> {
        self.shard(pid)
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .slots
            .get(&pid)
            .cloned()
    }

    fn pids(&self) -> Vec<Pid> {
        let mut pids: Vec<Pid> = self
            .shards
            .iter()
            .flat_map(|shard| {
                shard
                    .read()
                    .unwrap_or_else(PoisonError::into_inner)
                    .slots
                    .keys()
                    .filter(|&&p| p < Pid::LIMIT)
                    .map(|&p| Pid(p))
                    .collect::<Vec<Pid>>()
            })
            .collect();
        pids.sort_unstable();
        pids
    }
}

struct Installed {
    name: String,
    progress: ScheduleProgress<'static>,
    /// The install's serial number (slice WS-MC2; ADR-035 E.3): which script is installed, so
    /// that the image's test runner uninstalls a script a test installed and never another.
    serial: u64,
}

/// A checkpoint name as parallel mode's lock-free passes record it, shared by every worker: the
/// clear epoch in which it was last arrived at (`Checkpoint await:` asks for "since the last
/// clear"). Each worker's [`PassLog`] keeps its own copy of the spelling.
#[derive(Debug)]
struct NameRecord {
    arrived: AtomicU64,
}

/// The pass trace's two budgets (ADR-011 A.1 as amended by ADR-028, slice WS-D9.2; slice
/// WS-L2.1's finding 7): the passes of Level 0's runtime-internal checkpoints — names beginning
/// with `level0` — in one ring and every other name's in the other, each capped at
/// [`TRACE_LIMIT`], the oldest of its own class dropped first; every pass carries its key — the
/// session's pass sequence number in reference mode, the time it happened in parallel mode —, by
/// which [`TraceRings::merged`] interleaves the two again. Under broader Level 0 an issue arrives
/// at about nine checkpoints, so one shared ring let a test's own Level 0 work evict the
/// program's passes (its notes, `#atomicRetrying`): with two budgets no amount of Level 0 work
/// evicts a program pass, and a trace of fewer than `TRACE_LIMIT` passes of each class — every
/// trace with the flag off — is the one ring's, pass for pass.
#[derive(Default)]
struct TraceRings {
    program: VecDeque<(u64, Arc<str>)>,
    level0: VecDeque<(u64, Arc<str>)>,
}

impl TraceRings {
    /// Records the pass of `name` under `key`, dropping the oldest pass of its class at the cap.
    fn push(&mut self, key: u64, name: Arc<str>) {
        let ring = if name.starts_with(LEVEL0_PREFIX) {
            &mut self.level0
        } else {
            &mut self.program
        };
        if ring.len() >= TRACE_LIMIT {
            ring.pop_front();
        }
        ring.push_back((key, name));
    }

    fn clear(&mut self) {
        self.program.clear();
        self.level0.clear();
    }

    /// The passes of both rings in key order (each ring is in key order already).
    fn merged(&self) -> Vec<String> {
        merge_by_key(
            self.program.iter().cloned().collect(),
            self.level0.iter().cloned().collect(),
        )
    }
}

/// Two key-ordered pass lists interleaved by their keys, a program pass first at an equal key.
fn merge_by_key(program: Vec<(u64, Arc<str>)>, level0: Vec<(u64, Arc<str>)>) -> Vec<String> {
    let mut merged = Vec::with_capacity(program.len() + level0.len());
    let (mut a, mut b) = (
        program.into_iter().peekable(),
        level0.into_iter().peekable(),
    );
    loop {
        let next = match (a.peek(), b.peek()) {
            (Some((x, _)), Some((y, _))) if y < x => b.next(),
            (Some(_), _) => a.next(),
            (None, Some(_)) => b.next(),
            (None, None) => break,
        };
        if let Some((_, name)) = next {
            merged.push(name.to_string());
        }
    }
    merged
}

/// The newest [`TRACE_LIMIT`] passes of `passes`, sorted by their keys.
fn newest_by_key(mut passes: Vec<(u64, Arc<str>)>) -> Vec<(u64, Arc<str>)> {
    passes.sort_by_key(|(at, _)| *at);
    let skip = passes.len().saturating_sub(TRACE_LIMIT);
    passes.drain(..skip);
    passes
}

/// One worker's share of parallel mode's checkpoint bookkeeping: the passes it recorded, each
/// with the time it happened (the merged trace orders by it) in the class's ring of
/// [`TraceRings`], and the names it has met — each with the shared record and this worker's own
/// copy of its spelling, which its passes hold, so that recording a pass touches no reference
/// count another worker shares (ADR-018 G.4) —, the last one met first.
#[derive(Default)]
struct PassLog {
    passes: TraceRings,
    names: HashMap<String, (Arc<NameRecord>, Arc<str>)>,
    last: Option<(Arc<NameRecord>, Arc<str>)>,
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
    arrived: HashSet<Arc<str>>,
    /// Pass events since the last clear, in their two budgets (reference mode).
    trace: TraceRings,
    /// The sequence number of the next pass, by which the two budgets are merged.
    trace_seq: u64,
    /// The names met so far, each allocated once: a pass records a shared name, so the hot
    /// checkpoints (`#childAccepted` at every creation) allocate nothing under the lock.
    names: HashMap<String, Arc<str>>,
    /// Names of scripts that were complete when uninstalled, for the host's `orders`.
    completed: Vec<String>,
    /// The serial number of the last install, counted from 1 (slice WS-MC2).
    installs: u64,
}

/// Shared scheduling state (ADR-011 A.1); every method takes `&self`.
pub struct Scheduler {
    mode: Mode,
    seed: AtomicU64,
    weights: [u32; 3],
    quantum_max: u32,
    rng: Mutex<Xorshift64Star>,
    slots: SlotTable,
    /// The injection queue: every runnable process in reference mode; in parallel mode the
    /// default pool's spawns and wakes from threads that are not its workers (the host, the
    /// service pool, a settlement) and from another pool's workers.
    queues: RunQueue,
    /// Parallel mode: the injection queue of the secondary pool (unused without one, and in
    /// reference mode, whose one worker serves every pool from `queues`).
    secondary_queue: RunQueue,
    /// Whether a secondary pool is configured (`--secondary-pool`, ADR-011 H.1).
    secondary: bool,
    /// Parallel mode: the workers of the secondary pool, after the default pool's (indices
    /// `default_workers..default_workers + secondary_workers`).
    secondary_workers: u32,
    /// One deque per worker in parallel mode (the default pool's, then the secondary pool's);
    /// empty in reference mode.
    deques: Vec<WorkDeque>,
    /// Parallel mode's idle workers.
    idle: IdleWorkers,
    /// Parallel mode's workers that wait inside a step.
    stalled: StalledWorkers,
    /// The heap's low-space signals as the executor acts on them (ADR-032 E.11.4 part 2, E.11.10;
    /// slice WS-LS2).
    low_space: LowSpaceWaits,
    runnable: Condvar,
    /// Workers waiting on `runnable` (reference mode, and a thread that is not a worker).
    idle_workers: AtomicUsize,
    /// Capacity every band of each injection queue has reserved (a settlement's wake goes to
    /// an injection queue and must not grow it, §27.6.8).
    reserved: AtomicUsize,
    checkpoints: Mutex<CheckpointState>,
    /// Parallel mode: whether a script is installed. Without one, a checkpoint pass records
    /// its arrival and its trace entry in the passing worker's own [`PassLog`] and takes no
    /// shared lock: every creation passes `#childAccepted` (ADR-011 A.1; the M2 exit
    /// measurements showed this lock at 8 % of 15 workers).
    script_installed: AtomicBool,
    /// Processes registered in `CheckpointState::awaiters`: while any waits, a pass takes the
    /// lock to wake them.
    awaiting: AtomicUsize,
    /// Parallel mode: the clear epoch (advanced by `clear_trace` and `install_script`).
    trace_epoch: AtomicU64,
    /// Parallel mode: whether a pass trace is being recorded — since a host or a script asked
    /// for one, at its first [`clear_trace`](Scheduler::clear_trace) or
    /// [`install_script`](Scheduler::install_script) (ADR-021 E.4 d, slice WS-A11.2). Until then
    /// a pass records its arrival only, and reads no clock: the merged trace orders passes by the
    /// time each was recorded at, a clock read of about 17 ns at every unscripted checkpoint
    /// (`#callbackStarted`, `#childCompleted`, `#childEstablished` per family member).
    /// `manytalk test` clears the trace before every test, so every test's trace is recorded;
    /// a session that never asks for one records none, as the trace it would answer is "the
    /// names passed since the last script install (or clear)". Reference mode records its trace
    /// always (it reads no clock).
    trace_recording: AtomicBool,
    /// Parallel mode: one pass log per worker, and one more for threads that are not workers.
    pass_logs: Box<[Mutex<PassLog>]>,
    /// Parallel mode: every name met so far.
    name_records: Mutex<HashMap<String, Arc<NameRecord>>>,
    services: Mutex<ServiceTable>,
    timers: Mutex<BinaryHeap<Reverse<(Deadline, Pid)>>>,
    /// Timers not yet fired (read without the lock by the executor's every step).
    timer_count: AtomicUsize,
    /// The clock sleeps are measured on ([`Scheduler::with_clock`]).
    clock: Clock,
    /// The virtual clock's reading in milliseconds ([`Clock::Virtual`]).
    virtual_millis: AtomicU64,
    /// The zero of the monotonic clock ([`Clock::Monotonic`]).
    pub(crate) origin: Instant,
    next_pid: Padded<AtomicU64>,
    live: Padded<AtomicUsize>,
    /// Pids forgotten and not yet taken by a retirement batch (ADR-018 G.3).
    forgotten: Padded<AtomicUsize>,
    /// The live drivers of each structured operation (ADR-018 G.1), by scope.
    drivers: Mutex<HashMap<ScopeIdx, Vec<Pid>>>,
    /// The next driver id, counted from [`Pid::LIMIT`] up, beyond every pid.
    next_driver: Padded<AtomicU64>,
    /// The next helper entry's id, counted from [`HELPER_IDS`] up, beyond every driver id
    /// (ADR-022 C.3).
    next_helper: Padded<AtomicU64>,
    /// The live helper entries — queued, picked or running a shell, or a hold's entry (ADR-022
    /// C.3, F.4): while one lives that no hold parks, progress is possible and the deadlock report
    /// says nothing. 0 without `--level0`.
    helpers: AtomicUsize,
    /// Of [`helpers`](Self::helpers), the holds' entries parked in the hold list (ADR-022 F.4;
    /// slice WS-L1.2), which only a release moves: they are no progress, as a process held at a
    /// checkpoint is none. Raised before the entry's park publishes `Waiting`, lowered by
    /// whichever of the park and the release's wake moves it back to `Runnable`.
    held_helpers: AtomicUsize,
    picks: Padded<AtomicU64>,
    steals: Padded<AtomicU64>,
    /// The picked entries that wait until a transaction no longer runs alone (§16.8.2;
    /// [`Scheduler::put_aside`]).
    aside: Mutex<Vec<Pid>>,
    /// What each worker publishes about the process it runs (ADR-022 L.5 as amended by D43;
    /// slice WS-E9.2): one record per worker thread — the default pool's, then the secondary
    /// pool's; one in reference mode —, read by the diagnostics only.
    runs: Box<[WorkerRun]>,
    /// The pid of the process whose steps a host's budget counts on every worker
    /// ([`Scheduler::meter`]); 0, no pid, while none does. Read once a run of a process, written
    /// as a host begins and ends such a wait.
    metered: Padded<AtomicU64>,
    /// The steps the metered process has run since.
    metered_steps: Padded<AtomicU64>,
    /// The count at which the host that waits for the metered process is woken.
    metered_budget: AtomicU64,
    /// Windows' timer thread (ADR-026 B.4; the owner's decision D62): started at the first
    /// deadline a park registers on the monotonic clock of a scheduler shared through
    /// [`Scheduler::shared`], ended and joined when the scheduler is dropped (`timer_thread`).
    #[cfg(windows)]
    timer_thread: timer_thread::TimerThread,
    /// The idle trigger's quiet (ADR-032 E.10; slice WS-K92; `crate::quiet`), boxed, `None` while
    /// the trigger is off ([`Scheduler::with_idle`]).
    pub(crate) quiet: Option<Box<crate::quiet::Quiet>>,
}

/// What a successful claim through a helper entry hands its taker (ADR-022 C.3 H10 step 2;
/// [`Scheduler::claim_level0`]): the owner's table, the attempt's reference and its shell, moved
/// out of the slot under the slot's compare-and-swap. The taker runs the shell in the
/// `Speculative` mode and gives it back through the table — [`Level0Table::hand_back`] and
/// [`Scheduler::requeue_level0`] at a quantum's end, [`Level0Table::complete`] or
/// [`Level0Table::drop_attempt`] and [`Scheduler::retire_level0`] at the attempt's end, then
/// [`Scheduler::wake_level0`].
#[derive(Debug)]
pub struct Level0Claim {
    /// The owner's attempt table.
    pub table: Arc<Level0Table>,
    /// The attempt: its slot and generation, with the owner's pid.
    pub reference: Level0Ref,
    /// The attempt's shell, out of its slot while the taker runs it (D.7: the taker's root).
    pub shell: Box<Process>,
}

/// What a helper checkpoint's arrival makes its hold's entry of, should it hold (ADR-022 F.4;
/// [`Scheduler::reach_level0`]): the owner's table and the attempt's reference — the entry's
/// token —, the owner's band, whether the runner arrives again after its hold's release, and
/// the entry made, if any.
struct HoldEntry<'a> {
    table: &'a Arc<Level0Table>,
    reference: Level0Ref,
    band: u8,
    rearrival: bool,
    made: std::cell::Cell<Option<Pid>>,
}

/// What a helper checkpoint's arrival answers its runner (ADR-022 F.4, N.2;
/// [`Scheduler::reach_level0`]; slice WS-L1.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level0Reach {
    /// The attempt goes on. A helper never yields at its checkpoints, and a script error there
    /// is dropped, as a settlement checkpoint drops one (the attempt is no process to signal in).
    Proceed,
    /// The checkpoint is held: the hold's entry `Pid` is listed in the hold list, `Running`. The
    /// runner hands the shell back `Held` and parks the entry
    /// ([`Scheduler::park_level0_hold`]); the release wakes it.
    Hold(Pid),
}

/// The heap's low-space signals as the executor acts on them (ADR-032 E.11.4 part 2, E.11.10;
/// slice WS-LS2): the signal and change counts it last acted on, the processes parked in
/// `RuntimeDiagnostics awaitLowSpaceAfter:` (`WaitReason::LowSpace`) and those registered by
/// `RuntimeDiagnostics watchLowSpace`. The executor compares the heap's counts with the acted ones
/// at its scheduling points ([`Scheduler::low_space_poll`]): a moved signal count wakes every
/// waiter, a moved change count signals every watcher's events.
#[derive(Default)]
struct LowSpaceWaits {
    signals: AtomicU64,
    changes: AtomicU64,
    /// How many waiters and watchers there are, read without the locks (a settlement's look).
    listed: AtomicUsize,
    waiters: Mutex<Vec<Pid>>,
    watchers: Mutex<Vec<Pid>>,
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
        let deques: Vec<WorkDeque> = match mode {
            Mode::Reference { .. } => Vec::new(),
            Mode::Parallel { workers } => (0..workers.max(1))
                .map(|_| WorkDeque::new(PoolId::DEFAULT))
                .collect(),
        };
        let sched = Scheduler {
            mode,
            seed: AtomicU64::new(seed),
            weights: DEFAULT_WEIGHTS,
            quantum_max: DEFAULT_QUANTUM,
            rng: Mutex::new(Xorshift64Star::new(seed)),
            slots: SlotTable::new(),
            queues: RunQueue::new(),
            secondary_queue: RunQueue::new(),
            secondary: false,
            secondary_workers: 0,
            idle: IdleWorkers::new(deques.len()),
            stalled: StalledWorkers::new(deques.len()),
            low_space: LowSpaceWaits::default(),
            deques,
            runnable: Condvar::new(),
            idle_workers: AtomicUsize::new(0),
            reserved: AtomicUsize::new(0),
            checkpoints: Mutex::new(CheckpointState::default()),
            script_installed: AtomicBool::new(false),
            awaiting: AtomicUsize::new(0),
            trace_epoch: AtomicU64::new(1),
            trace_recording: AtomicBool::new(false),
            pass_logs: Self::pass_logs_for(match mode {
                Mode::Reference { .. } => 0,
                Mode::Parallel { workers } => workers.max(1) as usize,
            }),
            name_records: Mutex::new(HashMap::new()),
            services: Mutex::new(ServiceTable::default()),
            timers: Mutex::new(BinaryHeap::new()),
            timer_count: AtomicUsize::new(0),
            clock: match mode {
                Mode::Reference { .. } => Clock::Virtual,
                Mode::Parallel { .. } => Clock::Monotonic,
            },
            virtual_millis: AtomicU64::new(0),
            origin: Instant::now(),
            next_pid: Padded(AtomicU64::new(1)),
            live: Padded(AtomicUsize::new(0)),
            forgotten: Padded(AtomicUsize::new(0)),
            drivers: Mutex::new(HashMap::new()),
            next_driver: Padded(AtomicU64::new(Pid::LIMIT)),
            next_helper: Padded(AtomicU64::new(HELPER_IDS)),
            helpers: AtomicUsize::new(0),
            held_helpers: AtomicUsize::new(0),
            picks: Padded(AtomicU64::new(0)),
            steals: Padded(AtomicU64::new(0)),
            aside: Mutex::default(),
            runs: Self::runs_for(match mode {
                Mode::Reference { .. } => 1,
                Mode::Parallel { workers } => workers.max(1) as usize,
            }),
            metered: Padded(AtomicU64::new(0)),
            metered_steps: Padded(AtomicU64::new(0)),
            metered_budget: AtomicU64::new(u64::MAX),
            #[cfg(windows)]
            timer_thread: timer_thread::TimerThread::new(),
            quiet: None,
        };
        sched.warm_locks();
        sched
    }

    /// The scheduler behind an `Arc`, as a session shares it with its workers, hosts and
    /// executors. On Windows it then knows itself — weakly, its timer thread's way back to the
    /// timers (ADR-026 B.4) —, so that its sleeps on the monotonic clock end on time: a scheduler
    /// shared another way starts no timer thread and ends them on the system's tick, as before.
    /// Elsewhere this is `Arc::new`.
    pub fn shared(self) -> Arc<Scheduler> {
        #[cfg(windows)]
        {
            let mut scheduler = self;
            Arc::new_cyclic(move |me| {
                scheduler.timer_thread.me = me.clone();
                scheduler
            })
        }
        #[cfg(not(windows))]
        Arc::new(self)
    }

    /// Touches every lock once so that its lazy initialisation (a boxed pthread primitive on
    /// macOS) happens here and never inside a settlement, which allocates nothing (§27.6.8).
    fn warm_locks(&self) {
        drop(lock(&self.aside));
        drop(lock(&self.rng));
        drop(self.queues.lock());
        drop(self.secondary_queue.lock());
        drop(lock(&self.checkpoints));
        drop(lock(&self.services));
        drop(lock(&self.timers));
        drop(lock(&self.drivers));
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

    /// The same scheduler measuring sleeps on `clock` (ADR-011 notes "WS-K3"): reference mode
    /// starts on [`Clock::Virtual`], and a command whose user waits in real time — `manytalk run`,
    /// `manytalk serve` — chooses [`Clock::Monotonic`]. Parallel mode stays on the monotonic
    /// clock whatever is asked: it has no virtual one. The seed still draws every decision; what
    /// changes is when a sleep ends, and so, in a program that sleeps, the decisions after it.
    pub fn with_clock(mut self, clock: Clock) -> Scheduler {
        if self.is_reference() {
            self.clock = clock;
        }
        self
    }

    /// The clock sleeps are measured on.
    pub fn clock(&self) -> Clock {
        self.clock
    }

    /// The same scheduler with a secondary pool (`--secondary-pool N`; ADR-011 H.1, §6.6):
    /// `Task execute:on: #secondary` then admits children that only the secondary pool's
    /// workers run. In parallel mode the pool gets `workers` worker threads of its own, after
    /// the default pool's (worker indices `N..N + workers`); the default pool keeps its N. In
    /// reference mode the one worker serves every pool (`workers` is ignored): a single physical
    /// worker is eligible for both, which keeps the pool's service promise (§27.4).
    pub fn with_secondary_pool(mut self, workers: u32) -> Scheduler {
        self.secondary = true;
        if let Mode::Parallel { .. } = self.mode {
            let workers = workers.max(1);
            self.secondary_workers = workers;
            self.deques
                .extend((0..workers).map(|_| WorkDeque::new(PoolId::SECONDARY)));
            self.idle = IdleWorkers::new(self.deques.len());
            self.stalled = StalledWorkers::new(self.deques.len());
            self.pass_logs = Self::pass_logs_for(self.deques.len());
            self.runs = Self::runs_for(self.deques.len());
            // ADR-032 E.10: the idle trigger's quiet counts the secondary pool's workers too.
            if let Some(setting) = self.idle_setting() {
                self = self.with_idle(Some(setting));
            }
        }
        self
    }

    fn pass_logs_for(workers: usize) -> Box<[Mutex<PassLog>]> {
        (0..=workers)
            .map(|_| {
                let log = Mutex::new(PassLog::default());
                drop(lock(&log));
                log
            })
            .collect()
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

    /// Number of workers of the default pool (1 in reference mode).
    pub fn workers(&self) -> u32 {
        match self.mode {
            Mode::Reference { .. } => 1,
            Mode::Parallel { workers } => workers.max(1),
        }
    }

    /// Number of worker threads every pool together needs: the default pool's and the
    /// secondary pool's (1 in reference mode).
    pub fn worker_threads(&self) -> u32 {
        match self.mode {
            Mode::Reference { .. } => 1,
            Mode::Parallel { .. } => self.deques.len() as u32,
        }
    }

    /// Whether `pool` exists: the default pool always, the secondary one when configured
    /// (§27.4: a child of a pool without workers would never run, so creation rejects it).
    pub fn has_pool(&self, pool: PoolId) -> bool {
        pool == PoolId::DEFAULT || (pool == PoolId::SECONDARY && self.secondary)
    }

    /// The pool worker `worker` serves (the default pool in reference mode, whose one worker
    /// serves every pool).
    pub fn pool_of_worker(&self, worker: WorkerId) -> PoolId {
        self.deques
            .get(worker.0 as usize)
            .map_or(PoolId::DEFAULT, |d| d.pool)
    }

    /// The worker indices of `pool` in parallel mode.
    fn pool_range(&self, pool: PoolId) -> std::ops::Range<usize> {
        let total = self.deques.len();
        let secondary = self.secondary_workers as usize;
        if pool == PoolId::SECONDARY {
            total - secondary..total
        } else {
            0..total - secondary
        }
    }

    /// The injection queue of `pool` (in reference mode the one queue).
    fn injector(&self, pool: PoolId) -> &RunQueue {
        if pool == PoolId::SECONDARY && !self.is_reference() {
            &self.secondary_queue
        } else {
            &self.queues
        }
    }

    /// Declares the current thread the executor loop of `worker` (parallel mode): its requeues
    /// and wakes go to its own deque, and an idle wait parks the thread, which a push unparks.
    /// A thread that never calls this (the service pool, a host outside the loop) pushes to the
    /// injection queue. No API answers a worker identity to Smalltalk code (ADR-006 hook 10);
    /// this is the executor's own bookkeeping.
    pub fn enter_worker(&self, worker: WorkerId) {
        CURRENT_WORKER.with(|w| w.set(Some(worker.0)));
        if let Some(thread) = self.idle.threads.get(worker.0 as usize) {
            let _ = thread.set(std::thread::current());
        }
    }

    /// The current worker is about to wait inside a step, with the process it runs in hand: in a
    /// host call that the operating system or the service pool may keep — output nobody reads, a
    /// disk, a pool whose threads are all taken. Until the answer is dropped the pool's other
    /// workers look at this worker's deque on every eighth pick (`INJECTOR_EVERY`), also those whose own
    /// deque never runs empty, so that what is queued behind the process runs meanwhile (§27.2). The
    /// deque stays the worker's: what nobody took when the wait ends runs here. A sleeping worker is
    /// woken when something waits in the deque already; while all are awake that is two loads.
    ///
    /// The mark is set before the length is read, both sequentially consistent: this side's half of
    /// the pair in `wake_beside`. Neither may be weakened or moved.
    ///
    /// Reference mode and a thread that is not a worker mark nothing. Nor does this help a pool
    /// with one worker, or one whose workers are all stalled.
    pub fn mark_stalled(&self) -> Stalled<'_> {
        let marked = self.current_worker().filter(|&w| self.stalled.mark(w));
        if let Some(w) = marked
            && self.deques[w].queue.len() > 0
        {
            self.wake_one(self.deques[w].pool, Some(w));
        }
        Stalled {
            workers: &self.stalled,
            marked,
        }
    }

    /// After a push into the deque of worker `target`, which its pusher had claimed as it polled:
    /// `target` may have found other work since and be stalled with it. Then another worker of the
    /// pool has to take the process, and a sleeping one is woken for it. The pusher published the
    /// deque's length (the lock guard's drop) before it reads the mark here, both sequentially
    /// consistent; [`mark_stalled`](Self::mark_stalled) sets the mark and then reads the length. So at least one of the two sees what the other wrote, and wakes.
    ///
    /// The same where `target` has begun to run something else by now and a worker is in its long
    /// sleep: the length and the word of its run are the pair here, which
    /// [`begin_run`](Self::begin_run) writes and reads in the other order.
    fn wake_beside(&self, target: usize, pool: PoolId) {
        if self.stalled.is_marked(target)
            || self.idle.asleep(pool).load(Ordering::SeqCst) > 0 && self.runs_something(target)
        {
            self.wake_one(pool, Some(target));
        }
    }

    /// Whether worker `w` is in a run.
    fn runs_something(&self, w: usize) -> bool {
        self.runs
            .get(w)
            .is_some_and(|run| run.turn.load(Ordering::SeqCst) & TURN == RUNS)
    }

    /// The index of the current thread's worker in parallel mode, if it has a deque.
    fn current_worker(&self) -> Option<usize> {
        let index = CURRENT_WORKER.with(Cell::get)? as usize;
        (index < self.deques.len()).then_some(index)
    }

    /// The deque of the current thread's worker, if it has one.
    fn own_deque(&self) -> Option<&WorkDeque> {
        self.current_worker().map(|w| &self.deques[w])
    }

    /// A fresh pid: the key of the slot the process will occupy, never reused; `None` once the
    /// 48-bit space is spent (ADR-018 A.1: exhausting it is a resource failure at admission,
    /// never a wrap — about nine years at 10⁶ pids per second).
    pub fn next_pid(&self) -> Option<u64> {
        let pid = self.next_pid.fetch_add(1, Ordering::Relaxed);
        (pid < Pid::LIMIT).then_some(pid)
    }

    /// A block of `count` fresh pids, `base .. base + count`, drawn with one `fetch_add` (ADR-018
    /// F.2: position `i` of a parallel collection or reduction is pid `base + i` from its
    /// admission on, never reused); `None` when the block would pass the 48-bit limit — a
    /// resource failure at admission, never a wrap.
    pub fn next_pids(&self, count: u64) -> Option<u64> {
        // A block wider than the space is refused before the draw, so the counter never wraps.
        if count >= Pid::LIMIT {
            return None;
        }
        let base = self.next_pid.fetch_add(count, Ordering::Relaxed);
        (base.checked_add(count)? <= Pid::LIMIT).then_some(base)
    }

    /// The slot of `pid`, if the process exists.
    pub fn slot(&self, pid: Pid) -> Option<Arc<ProcessSlot>> {
        self.slots.get(pid.0)
    }

    /// Every pid that has a slot, ascending: the processes; drivers are not listed (ADR-018
    /// G.1).
    pub fn pids(&self) -> Vec<Pid> {
        self.slots.pids()
    }

    /// The band of a live process (its base priority as the scheduler holds it), if it has a
    /// slot.
    pub fn band_of(&self, pid: Pid) -> Option<u8> {
        self.slot(pid).map(|slot| slot.band())
    }

    fn push_runnable(&self, pid: Pid, band: u8) {
        self.push(pid, band, true);
    }

    /// Pushes `pid` onto the current worker's deque (or the injection queue) and, with
    /// `wake_idle`, wakes one idle worker for it.
    fn push(&self, pid: Pid, band: u8, wake_idle: bool) {
        if !self.is_reference() {
            if let Some(slot) = self.slot(pid) {
                self.push_parallel(pid, &slot, wake_idle);
            }
            return;
        }
        // Reference mode (ADR-011 A.1): the one queue, and the one worker woken.
        self.queues.lock().bands[band.min(2) as usize].push_back(pid);
        if wake_idle {
            let _serialised = lock(&self.queues.bands);
            self.runnable.notify_one();
        }
    }

    /// Parallel mode's push (ADR-011 A.2): onto the current worker's own deque when it serves
    /// the process's pool, otherwise — another pool's worker, a thread that is not a worker, or
    /// a push from inside a settlement (a `NoAllocZone`, §27.6.8: only the injection queues'
    /// bands are reserved for every live process) — onto the pool's injection queue; then, with
    /// `wake_idle`, one idle worker of the pool is woken (one wake per push).
    fn push_parallel(&self, pid: Pid, slot: &ProcessSlot, wake_idle: bool) {
        let pool = slot.pool();
        let own = if mt_core::no_alloc::is_active() {
            None
        } else {
            self.current_worker()
                .filter(|&w| self.deques[w].pool == pool)
        };
        let band = slot.band();
        match own {
            Some(w) => {
                let mut queue = self.deques[w].queue.lock();
                queue.bands[band.min(2) as usize].push_back(pid);
                slot.queue_at.store(w as u32, Ordering::SeqCst);
            }
            None => {
                let mut queue = self.injector(pool).lock();
                queue.bands[band.min(2) as usize].push_back(pid);
                slot.queue_at.store(AT_INJECTOR, Ordering::SeqCst);
            }
        }
        self.settle_band(pid, slot, band);
        if wake_idle {
            self.wake_one(pool, own);
        }
    }

    /// Parallel mode's spawn of a child (bulk spawn, ADR-011 Evidence): straight into the deque
    /// of a spinning idle worker of the child's pool — no thief has to take it from the
    /// creator's deque, and nobody has to be woken —, or onto the creator's own deque, from
    /// which a spinning worker steals a batch (a sleeping one is woken only while none spins,
    /// [`wake_one`](Self::wake_one)). A creator outside the pool, or a thread that is not a
    /// worker, pushes onto the pool's injection queue as [`push_parallel`](Self::push_parallel)
    /// does.
    fn spawn_parallel(&self, pid: Pid, slot: &ProcessSlot) {
        let pool = slot.pool();
        let me = self
            .current_worker()
            .filter(|&w| self.deques[w].pool == pool && !mt_core::no_alloc::is_active());
        let Some(me) = me else {
            self.push_parallel(pid, slot, true);
            return;
        };
        let Some(target) = self.idle.claim(self.pool_range(pool), Some(me), true) else {
            // No worker spins: the child goes to the pool's injection queue rather than the
            // creator's own deque, so that the creator's quantum can run on instead of queueing
            // behind its children and being stolen with them — unless other creators hold the
            // injection queue, in which case the creator's own deque takes it (classic work
            // stealing: thieves take batches from there).
            let band = slot.band();
            match self.injector(pool).try_lock() {
                Some(mut queue) => {
                    queue.bands[band.min(2) as usize].push_back(pid);
                    slot.queue_at.store(AT_INJECTOR, Ordering::SeqCst);
                }
                None => {
                    let mut queue = self.deques[me].queue.lock();
                    queue.bands[band.min(2) as usize].push_back(pid);
                    slot.queue_at.store(me as u32, Ordering::SeqCst);
                }
            }
            self.settle_band(pid, slot, band);
            self.wake_one(pool, Some(me));
            return;
        };
        #[cfg(test)]
        pause(Pause::Claimed);
        let band = slot.band();
        {
            let mut queue = self.deques[target].queue.lock();
            queue.bands[band.min(2) as usize].push_back(pid);
            slot.queue_at.store(target as u32, Ordering::SeqCst);
        }
        self.settle_band(pid, slot, band);
        self.idle.rouse(target);
        self.wake_beside(target, pool);
    }

    /// The pusher's half of the band-change protocol ([`Scheduler::set_band`]): a push that
    /// read the band before a concurrent change moves the process into the new band itself, so
    /// whichever of the two comes second places it.
    fn settle_band(&self, pid: Pid, slot: &ProcessSlot, pushed: u8) {
        if slot.band() != pushed {
            self.relocate(pid, slot);
        }
    }

    /// Moves a queued `pid` into its slot's current band, in the queue `queue_at` names
    /// (parallel mode); a process no longer there is left alone (its next push uses the band).
    fn relocate(&self, pid: Pid, slot: &ProcessSlot) {
        let queue = match slot.queue_at.load(Ordering::SeqCst) {
            AT_NONE => return,
            AT_INJECTOR => self.injector(slot.pool()),
            // Inside a settlement only the reserved injection queues may be touched (§27.6.8);
            // the process's next push places it.
            _ if mt_core::no_alloc::is_active() => return,
            w => match self.deques.get(w as usize) {
                Some(deque) => &deque.queue,
                None => return,
            },
        };
        let mut queue = queue.lock();
        let band = slot.band().min(2) as usize;
        queue.rebind(pid, band);
    }

    /// Wakes one idle worker of `pool` other than `except` for a pushed process (parallel mode;
    /// one wake per push): none while a worker of the pool spins, because a spinning worker
    /// finds the process itself; otherwise a sleeping one is claimed and unparked. The push's
    /// queue length and the spinner count are both sequentially consistent: either this call
    /// sees the spinner, or the spinner's last look after it stopped spinning sees the process.
    fn wake_one(&self, pool: PoolId, except: Option<usize>) {
        if self.idle.spinners(pool).load(Ordering::SeqCst) > 0 {
            return;
        }
        if let Some(w) = self.idle.claim(self.pool_range(pool), except, false) {
            self.idle.rouse(w);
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

    /// Parallel mode: the worker's own deque, its pool's injection queue, then a batch steal: the
    /// front half of another deque of the pool (deques hold one pool's processes, so no pid needs
    /// an eligibility check). On every [`INJECTOR_EVERY`]-th pick the injection queue and the
    /// deques of the stalled workers come before the own deque, each of the two first every other
    /// time.
    fn pick_parallel(&self, worker: WorkerId) -> Option<Pid> {
        let me = worker.0 as usize;
        let Some(deque) = self.deques.get(me) else {
            // A thread that is not a worker serves the default pool's injection queue only.
            let mut queue = self.queues.lock();
            return self.pop_weighted(&mut queue, &self.queues.turn);
        };
        let pool = deque.pool;
        let injector = self.injector(pool);
        let tick = deque.ticks.fetch_add(1, Ordering::Relaxed);
        if tick % INJECTOR_EVERY == 0 {
            let stalled_first = tick / INJECTOR_EVERY % 2 == 1;
            if stalled_first && let Some(pid) = self.steal_stalled(me, pool, tick) {
                return Some(pid);
            }
            if injector.len() > 0
                && let Some(pid) = self.take_injected(injector, me)
            {
                return Some(pid);
            }
            if !stalled_first && let Some(pid) = self.steal_stalled(me, pool, tick) {
                return Some(pid);
            }
        }
        if deque.queue.len() > 0 {
            let mut queue = deque.queue.lock();
            if let Some(pid) = self.pop_weighted(&mut queue, &deque.queue.turn) {
                return Some(pid);
            }
        }
        if injector.len() > 0
            && let Some(pid) = self.take_injected(injector, me)
        {
            return Some(pid);
        }
        self.steal(me, pool)
    }

    /// Takes one process from `injector` to run and, when more wait there, a share of them
    /// (one per worker of the pool) into worker `me`'s deque.
    fn take_injected(&self, injector: &RunQueue, me: usize) -> Option<Pid> {
        let pool = self.deques[me].pool;
        let share = {
            let mut queue = injector.lock();
            let pid = self.pop_weighted(&mut queue, &injector.turn)?;
            let extra = queue.len() / self.pool_range(pool).len().max(1);
            STEAL_BUFFER.with(|buffer| {
                let mut buffer = buffer.borrow_mut();
                buffer.clear();
                for band in (0..3).rev() {
                    while buffer.len() < extra {
                        match queue.bands[band].pop_front() {
                            Some(p) => buffer.push(p),
                            None => break,
                        }
                    }
                }
            });
            pid
        };
        self.adopt_buffer(me);
        Some(share)
    }

    /// The front process of a stalled worker of the pool, if there is one: one relaxed load per 64
    /// workers otherwise. It runs now, and nothing else moves. An ordinary steal takes half, for a
    /// worker whose own deque is empty. This one's is not: the rest of a batch would go behind the
    /// processes in it, and with a batch at every look some would never come to the front (§27.2).
    ///
    /// The mark may be out of date either way. The deque of a worker that is back at work gives up a
    /// process as well; a mark not yet seen, or a deque whose lock is taken, is met again on a later
    /// pick, since the mark stays for as long as the wait lasts.
    ///
    /// The round over the pool starts one worker further each time this look comes first, and as
    /// often when it comes second: a worker that is found in one short wait after the other, its
    /// deque never empty, does not hide one that stands in a long one.
    fn steal_stalled(&self, me: usize, pool: PoolId, tick: u32) -> Option<Pid> {
        if !self.stalled.any_in(self.pool_range(pool)) {
            return None;
        }
        let start = (tick / (2 * INJECTOR_EVERY)) as usize;
        let stalled = |victim| self.stalled.is_marked(victim);
        self.steal_from(me, pool, start, |_| 1, stalled)
    }

    /// Batch stealing (ADR-011 Evidence: "half the victim's queue") from any worker of the pool, for
    /// a worker that has nothing else to run.
    fn steal(&self, me: usize, pool: PoolId) -> Option<Pid> {
        let start = self.deques[me].ticks.load(Ordering::Relaxed) as usize;
        self.steal_from(me, pool, start, |len| len.div_ceil(2), |_| true)
    }

    /// As many processes as `quota` says of the length, from the front of the first non-empty deque
    /// of the pool's workers that `is_victim` admits, from the `start`-th on round the pool, highest
    /// band first; one stolen process runs now, the others join this worker's deque in their order.
    fn steal_from(
        &self,
        me: usize,
        pool: PoolId,
        start: usize,
        quota: impl Fn(usize) -> usize,
        is_victim: impl Fn(usize) -> bool,
    ) -> Option<Pid> {
        let range = self.pool_range(pool);
        let n = range.len();
        for k in 0..n {
            let victim = range.start + (start + k) % n;
            if victim == me || self.deques[victim].queue.len() == 0 || !is_victim(victim) {
                continue;
            }
            let first = {
                let Some(mut queue) = self.deques[victim].queue.try_lock() else {
                    continue;
                };
                let quota = quota(queue.len());
                STEAL_BUFFER.with(|buffer| {
                    let mut buffer = buffer.borrow_mut();
                    buffer.clear();
                    for band in (0..3).rev() {
                        while buffer.len() < quota {
                            match queue.bands[band].pop_front() {
                                Some(p) => buffer.push(p),
                                None => break,
                            }
                        }
                    }
                    if buffer.is_empty() {
                        None
                    } else {
                        Some(buffer.remove(0))
                    }
                })
            };
            let Some(first) = first else {
                continue;
            };
            let moved = STEAL_BUFFER.with(|buffer| buffer.borrow().len());
            self.steals.fetch_add(1 + moved as u64, Ordering::Relaxed);
            if let Some(slot) = self.slot(first) {
                slot.queue_at.store(AT_NONE, Ordering::SeqCst);
            }
            self.adopt_buffer(me);
            return Some(first);
        }
        None
    }

    /// Moves the processes in this thread's steal buffer into worker `me`'s deque, each in its
    /// slot's current band (a band change made while it was in transit is honoured), and
    /// records where they are.
    fn adopt_buffer(&self, me: usize) {
        STEAL_BUFFER.with(|buffer| {
            let buffer = buffer.borrow();
            if buffer.is_empty() {
                return;
            }
            // Slot lookups under this worker's own lock: the slot table's shard locks are
            // never held while a queue lock is taken, so the order cannot invert.
            let mut queue = self.deques[me].queue.lock();
            for &pid in buffer.iter() {
                let slot = self.slot(pid);
                // The new queue is recorded before the band is read (both sequentially
                // consistent): a concurrent `set_band` either stored its band before this read,
                // or reads this queue afterwards and relocates the process once this lock is
                // released.
                if let Some(slot) = &slot {
                    slot.queue_at.store(me as u32, Ordering::SeqCst);
                }
                let band = slot.as_ref().map_or(DEFAULT_BAND, |s| s.band());
                queue.bands[band.min(2) as usize].push_back(pid);
            }
        });
        STEAL_BUFFER.with(|buffer| buffer.borrow_mut().clear());
    }

    /// Every other worker has ended its loop, and the caller, the host's, goes on alone (`manytalk
    /// run` drains the Transcript then): what waits in their deques goes to the pools' injection
    /// queues. A worker takes from another's deque only while its own is empty, so beside processes
    /// that never end the host's would never come there; at the injection queue it looks on every
    /// eighth pick (`INJECTOR_EVERY`).
    ///
    /// Asked once all of them have ended, not by each as it ends: until then another may fill the
    /// deque of one that has, since a spawn claims a polling worker first and fills its deque then
    /// (`spawn_parallel`). A worker that ended by a panic is covered as well.
    pub fn gather_deques(&self) {
        if self.is_reference() {
            return;
        }
        let host = self.current_worker();
        for w in (0..self.deques.len()).filter(|&w| Some(w) != host) {
            // Nobody waits there any more: a worker that panicked may have left its announcement.
            self.idle.retract(w);
            let deque = &self.deques[w];
            let bands = std::mem::replace(&mut *deque.queue.lock(), Queues::empty()).bands;
            if bands.iter().all(VecDeque::is_empty) {
                continue;
            }
            // As in `adopt_buffer`: the queue is recorded before the band is read.
            let mut queue = self.injector(deque.pool).lock();
            for pid in bands.into_iter().rev().flatten() {
                let slot = self.slot(pid);
                if let Some(slot) = &slot {
                    slot.queue_at.store(AT_INJECTOR, Ordering::SeqCst);
                }
                let band = slot.as_ref().map_or(DEFAULT_BAND, |s| s.band());
                queue.bands[band.min(2) as usize].push_back(pid);
            }
        }
    }

    /// Steals so far (diagnostics of the soak): processes taken from another queue.
    pub fn steals(&self) -> u64 {
        self.steals.load(Ordering::Relaxed)
    }

    /// Parallel mode: whether the process worker `worker` just ran for a quantum may simply
    /// run on (ADR-011 A.2): nothing else waits in the worker's own deque, and whatever waits
    /// in its pool's injection queue has an idle worker to take it, so requeueing the process
    /// would only expose it to a thief and bounce it between workers. Always `false` in
    /// reference mode, whose every decision is the seed's.
    pub fn may_run_on(&self, worker: WorkerId) -> bool {
        if self.is_reference() {
            return false;
        }
        let Some(deque) = self.deques.get(worker.0 as usize) else {
            return false;
        };
        deque.queue.len() == 0
            && (self.injector(deque.pool).len() == 0
                || self.idle.any_in(self.pool_range(deque.pool)))
    }

    /// Admits `process` (whose `pid` names its slot) as runnable in `band` and `pool`. A slot
    /// left `Terminal` by an earlier life of the same pid is reused (hosts re-arm their
    /// processes, `Interpreter::start_send`).
    pub fn spawn(&self, process: Box<Process>, band: u8, pool: PoolId) -> Pid {
        let (pid, band, slot) = self.install(process, band, pool);
        if self.is_reference() {
            self.push_runnable(pid, band);
        } else {
            self.spawn_parallel(pid, &slot);
        }
        pid
    }

    /// [`spawn`](Self::spawn) of an invocation a structured operation's driver materialised
    /// (ADR-018 G.1, G.4): in parallel mode onto the current worker's own deque, where thieves
    /// take batches — not into the pool's injection queue, which every worker of the pool would
    /// then contend for at every invocation —, waking a sleeping worker while none spins; the
    /// driver goes back into its band behind them. Reference mode spawns as `spawn` does.
    pub fn spawn_local(&self, process: Box<Process>, band: u8, pool: PoolId) -> Pid {
        let (pid, band, slot) = self.install(process, band, pool);
        if self.is_reference() {
            self.push_runnable(pid, band);
        } else {
            self.push_parallel(pid, &slot, true);
        }
        pid
    }

    /// Admits the process `pid`, which the calling worker runs at once instead of queueing it —
    /// an invocation a structured operation's driver runs on its own worker (ADR-018 G.4,
    /// parallel mode) —, as if it had been spawned and picked: its slot is `Running` with the
    /// process out of it, live, in `band` and `pool`, so a wake is remembered for its next park
    /// and diagnostics list it as any running process. The caller ends the run as `run_one`
    /// does: [`requeue`](Self::requeue), [`park`](Self::park), or a settlement.
    pub fn install_running(&self, pid: Pid, band: u8, pool: PoolId) {
        let band = band.min(2);
        {
            let mut shard = self
                .slots
                .shard(pid.0)
                .write()
                .unwrap_or_else(PoisonError::into_inner);
            match shard.slots.get(&pid.0) {
                Some(existing) if existing.state() == SlotState::Terminal => {
                    existing.band.store(band, Ordering::SeqCst);
                    existing.queue_at.store(AT_NONE, Ordering::SeqCst);
                    existing.wake_pending.store(false, Ordering::Release);
                    existing.counted.store(false, Ordering::Release);
                    existing.set_state(SlotState::Running);
                }
                Some(_) => panic!("install_running: pid {} is still alive", pid.0),
                None => {
                    // `fresh` answers a slot `Running`, its process out of it.
                    let slot = ProcessSlot::fresh(band, pool);
                    slot.counted.store(false, Ordering::Release);
                    shard.slots.insert(pid.0, slot);
                }
            }
        }
        self.picks.fetch_add(1, Ordering::Relaxed);
    }

    /// Counts a process a driver ran inline ([`install_running`](Self::install_running)) that
    /// outlives the driver's step — it yields, or parks (its body waits, its settlement holds at
    /// a checkpoint) —: it joins the `live` count, and the injection queues are reserved for it,
    /// before anything can queue it. Idempotent; one load for a counted slot.
    fn count_escaped(&self, slot: &ProcessSlot) {
        if !slot.counted.load(Ordering::Acquire) && !slot.counted.swap(true, Ordering::AcqRel) {
            let live = self.live.fetch_add(1, Ordering::AcqRel) + 1;
            self.reserve_injection(live);
        }
    }

    /// Gives `process` its slot — a terminal one of an earlier life of the same pid, or a fresh
    /// one ([`ProcessSlot::fresh`]) — and makes it runnable and live; the caller queues it.
    fn install(
        &self,
        process: Box<Process>,
        band: u8,
        pool: PoolId,
    ) -> (Pid, u8, Arc<ProcessSlot>) {
        let pid = Pid(process.pid);
        let band = band.min(2);
        let slot = {
            let mut shard = self
                .slots
                .shard(pid.0)
                .write()
                .unwrap_or_else(PoisonError::into_inner);
            match shard.slots.get(&pid.0) {
                Some(existing) if existing.state() == SlotState::Terminal => {
                    existing.band.store(band, Ordering::SeqCst);
                    Arc::clone(existing)
                }
                Some(_) => panic!("spawn: pid {} is still alive", pid.0),
                None => {
                    let slot = ProcessSlot::fresh(band, pool);
                    shard.slots.insert(pid.0, Arc::clone(&slot));
                    slot
                }
            }
        };
        *lock(&slot.process) = Some(process);
        slot.wake_pending.store(false, Ordering::Release);
        slot.set_state(SlotState::Runnable);
        let live = self.live.fetch_add(1, Ordering::AcqRel) + 1;
        self.reserve_injection(live);
        (pid, band, slot)
    }

    /// Every live process fits every band of each injection queue without growing it later:
    /// wakes happen inside settlement, which must not allocate (§27.6.8). Reserved by doubling,
    /// so a spawn takes the injection queues' locks only when the reservation grows.
    fn reserve_injection(&self, live: usize) {
        if live <= self.reserved.load(Ordering::Acquire) {
            return;
        }
        let target = live.max(16) * 2;
        for queue in [&self.queues, &self.secondary_queue] {
            let mut queue = queue.lock();
            for band in queue.bands.iter_mut() {
                band.reserve(target.saturating_sub(band.len()));
            }
        }
        self.reserved.fetch_max(target, Ordering::AcqRel);
    }

    /// Picks the next runnable process for `worker` (weighted round-robin over the bands; the
    /// band is drawn from the seed when several have work) and marks it `Running`.
    ///
    /// The `Helper` arm (ADR-022 C.3, H10 step 2; slice M8.0, offered by nothing yet): a helper
    /// entry whose token went stale while it was queued — the owner claimed its attempt first
    /// (helping, C.5), abandoned it or freed its slot — is dropped on the floor here, its entry
    /// retired, and the pick goes on, so the executor is handed live tokens only; anything else
    /// costs one comparison with a constant ([`is_helper`](Self::is_helper)). Both executors'
    /// picks pass here — `pick_parallel`'s own deque, injection queue and steals included.
    pub fn pick(&self, worker: WorkerId) -> Option<Pid> {
        loop {
            let id = self.pick_entry(worker)?;
            if Self::is_helper(id) && self.drop_stale_token(id) {
                continue;
            }
            return Some(id);
        }
    }

    /// [`pick`](Self::pick) of one entry, a process, a driver or a helper entry.
    #[inline]
    fn pick_entry(&self, worker: WorkerId) -> Option<Pid> {
        if !self.is_reference() {
            let pid = self.pick_parallel(worker)?;
            self.picks.fetch_add(1, Ordering::Relaxed);
            if let Some(slot) = self.slot(pid) {
                slot.queue_at.store(AT_NONE, Ordering::SeqCst);
                slot.wake_pending.store(false, Ordering::Release);
                slot.set_state(SlotState::Running);
            }
            return Some(pid);
        }
        let mut queues = self.queues.lock();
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

    /// Counts the steps of `pid` from now on, whichever worker runs it
    /// ([`count_steps`](Self::count_steps)), from 0; `None` counts no process's. One process at a
    /// time: the one a host waits for with a `budget` of its own steps (`Executor::run_until_own`).
    /// The worker that counts the last of them wakes the host.
    pub fn meter(&self, pid: Option<Pid>, budget: Option<u64>) {
        self.metered.store(0, Ordering::Relaxed);
        self.metered_steps.store(0, Ordering::Relaxed);
        self.metered_budget
            .store(budget.unwrap_or(u64::MAX), Ordering::Relaxed);
        self.metered
            .store(pid.map_or(0, |pid| pid.0), Ordering::Relaxed);
    }

    /// `pid` has run `steps`: counted where it is the metered process ([`meter`](Self::meter)). One
    /// relaxed load a run of any other. A worker counts before it publishes where the run left the
    /// process, so whoever sees it settled sees all its steps.
    pub fn count_steps(&self, pid: Pid, steps: u64) {
        if self.metered.load(Ordering::Relaxed) == pid.0 {
            let before = self.metered_steps.fetch_add(steps, Ordering::Relaxed);
            let budget = self.metered_budget.load(Ordering::Relaxed);
            if before < budget && before.saturating_add(steps) >= budget {
                self.idle.rouse_hosts(self.current_worker());
            }
        }
    }

    /// The steps counted since [`meter`](Self::meter).
    pub fn metered_steps(&self) -> u64 {
        self.metered_steps.load(Ordering::Relaxed)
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
        self.count_escaped(&slot);
        *lock(&slot.process) = Some(process);
        slot.wake_pending.store(false, Ordering::Release);
        slot.set_state(SlotState::Runnable);
        // The worker that requeues picks next. An idle worker is woken only when this worker's
        // deque holds other work too: woken for a process that yields alone, an idle worker
        // would steal it and the process would bounce between workers at every quantum
        // (ADR-011 A.2; the futures demo measured a fifth more time for a loop that only
        // yields).
        if self.is_reference() {
            let surplus = self.own_deque().is_none_or(|deque| deque.queue.len() > 0);
            self.push(pid, slot.band(), surplus);
        } else {
            let surplus = self.own_deque().is_none_or(|deque| deque.queue.len() > 0);
            self.push_parallel(pid, &slot, surplus);
        }
    }

    /// Parks `process` on `reason` (B.2): records the wait edge, flushes the authority caches
    /// (quiescence needs nothing from a parked process), registers a `Sleep` deadline, and
    /// answers `WokenMeanwhile` when a wake arrived while the process ran. From the publication of
    /// `Waiting` on, the process may be another worker's, already in a later wait: what follows
    /// touches the slot only through `ProcessSlot::take_remembered_wake`.
    ///
    /// On Windows a deadline on the monotonic clock goes to the timer thread too (ADR-026 B.4):
    /// the first starts it, and one before every deadline pending until then signals it — after
    /// the deadline is counted, so that the thread's next look sees it.
    pub fn park(&self, pid: Pid, mut process: Box<Process>, reason: WaitReason) -> Parked {
        process.authority.flush();
        process.wait_edge = Some(reason);
        if let WaitReason::Sleep(deadline) = reason {
            #[cfg(not(windows))]
            lock(&self.timers).push(Reverse((deadline, pid)));
            #[cfg(windows)]
            let earliest = {
                let mut timers = lock(&self.timers);
                let earliest = timers
                    .peek()
                    .is_none_or(|Reverse((first, _))| deadline < *first);
                timers.push(Reverse((deadline, pid)));
                earliest
            };
            // Before the look at who sleeps (`hand_deadlines_on`), in the one order.
            self.timer_count.fetch_add(1, Ordering::SeqCst);
            #[cfg(windows)]
            if self.clock == Clock::Monotonic {
                self.timer_thread.registered(earliest);
            }
        }
        let Some(slot) = self.slot(pid) else {
            return Parked::Waiting;
        };
        self.count_escaped(&slot);
        *lock(&slot.process) = Some(process);
        slot.publish_waiting();
        #[cfg(test)]
        pause(Pause::ParkPublished);
        if slot.take_remembered_wake() {
            if let Some(p) = lock(&slot.process).as_mut() {
                p.last_wait = p.wait_edge.take();
            }
            self.push_slot(pid, &slot, true);
            return Parked::WokenMeanwhile;
        }
        Parked::Waiting
    }

    /// [`push`](Self::push) with the slot in hand.
    fn push_slot(&self, pid: Pid, slot: &ProcessSlot, wake_idle: bool) {
        if self.is_reference() {
            self.push(pid, slot.band(), wake_idle);
        } else {
            self.push_parallel(pid, slot, wake_idle);
        }
    }

    /// Wakes a `Waiting` process (idempotent): `true` iff it was waiting. A wake of a
    /// `Running` process is remembered for its next `park`; a wake of a `Runnable` or
    /// `Terminal` process is moot and queues nothing (ADR-011 B.2).
    ///
    /// The executor's own wakes: settlements, cancellations, checkpoint releases, timers, a host
    /// between its runs. In reference mode a moot one clears the flag again, which is safe only on
    /// the one worker's thread, where no park can come between the check and the clear. A
    /// completion handed over on a thread of the blocking-service pool wakes through
    /// [`service_completed`](Self::service_completed) instead, whose wake leaves the flag (§27.1;
    /// ADR-011 notes "WS-K5").
    pub fn wake(&self, pid: Pid) -> bool {
        self.wake_by(pid, WokenBy::Executor, false)
    }

    /// [`wake`](Self::wake) on `by`'s behalf: a moot wake clears `wake_pending` only when it is
    /// the reference executor's own ([`WokenBy`]).
    /// With `event` the process's event count rises first (slice WS-K89): a wait list's wake
    /// ([`wake_all`](Self::wake_all)) and a signal ([`signal_event`](Self::signal_event)), on the
    /// one look-up of the slot.
    fn wake_by(&self, pid: Pid, by: WokenBy, event: bool) -> bool {
        let Some(slot) = self.slot(pid) else {
            return false;
        };
        if event {
            slot.events.fetch_add(1, Ordering::SeqCst);
        }
        slot.wake_pending.store(true, Ordering::SeqCst);
        if slot.transition(SlotState::Waiting, SlotState::Runnable) {
            slot.wake_pending.store(false, Ordering::Release);
            if let Some(p) = lock(&slot.process).as_mut() {
                p.last_wait = p.wait_edge.take();
            }
            // ADR-022 F.4 (slice WS-L1.2): a hold's entry, parked in the hold list, is released —
            // the hold's token re-offered — and is progress again.
            if Self::is_helper(pid) {
                self.held_helpers.fetch_sub(1, Ordering::AcqRel);
            }
            self.push_slot(pid, &slot, true);
            return true;
        }
        #[cfg(test)]
        pause(Pause::WakeMissed);
        // A wake of a process that is neither waiting nor running is moot. Under several workers
        // the check and the clear are not one step, and a clear that lands after the target was
        // picked would erase the wake of its next park (a lost wake), so parallel mode leaves the
        // flag for the next park to consume — at worst a spurious wake, which the re-executed
        // primitive tolerates (ADR-011 B.2, A.2). Reference mode clears the flag of its worker's
        // own wakes, as it always has: that worker alone parks there, so no park comes between
        // its check and its clear. A completion's wake from the blocking-service pool leaves the
        // flag in either mode (WS-K5; decision D34): it can read the slot `Waiting` between a
        // park's publication and the park's look at the flag, and its clear would then take the
        // wake it had just remembered — the process waiting for ever on a completed operation.
        if by == WokenBy::Executor && self.is_reference() && slot.state() != SlotState::Running {
            slot.wake_pending.store(false, Ordering::Release);
        }
        false
    }

    /// Drains `waiters` and wakes every one (B.3). Allocates nothing: the order of
    /// simultaneous wakes is drawn from the seed by an in-place shuffle. Since slice WS-K89 each
    /// waiter's event count rises first: a settlement a process watched (`futureWatch`) ends its
    /// `processAwaitEvent`, whatever park the wake meets — the wake itself is unchanged.
    pub fn wake_all(&self, waiters: &mut WaitList) {
        if self.is_reference() && waiters.len() > 1 {
            lock(&self.rng).shuffle(waiters.as_mut_slice());
        }
        for pid in waiters.drain() {
            self.wake_by(pid, WokenBy::Executor, true);
        }
    }

    /// Wakes the process that `pid` finds for each of `waiting`: the accesses whose turn one return
    /// of a grant gives, and the transactions that waited for it at their retry point (ADR-019 I.2,
    /// I.3). Allocates nothing: the order is drawn from the seed in place, as
    /// [`wake_all`](Self::wake_all) draws it. No event of the processes, as [`wake`](Self::wake) is
    /// none.
    pub fn wake_each<T>(&self, waiting: &mut [T], pid: impl Fn(&T) -> Pid) {
        if self.is_reference() && waiting.len() > 1 {
            lock(&self.rng).shuffle(waiting);
        }
        for each in waiting.iter() {
            self.wake(pid(each));
        }
    }

    /// Moves a runnable `pid` to the front of its band (helping, §27.3: "run the awaited
    /// process now"); `false` when it is not runnable.
    pub fn prefer(&self, pid: Pid) -> bool {
        if self.is_reference() {
            let mut queues = self.queues.lock();
            for band in queues.bands.iter_mut() {
                if let Some(i) = band.iter().position(|&p| p == pid) {
                    band.remove(i);
                    band.push_front(pid);
                    return true;
                }
            }
            return false;
        }
        // Parallel mode: take the producer from the queue it was pushed onto and run it next on
        // this worker ("run the awaited process now"), only when this worker serves its pool
        // (§6.6, §27.3: helping is permitted only on an eligible worker).
        let Some(slot) = self.slot(pid) else {
            return false;
        };
        let Some(me) = self.current_worker() else {
            return false;
        };
        if self.deques[me].pool != slot.pool() || slot.state() != SlotState::Runnable {
            return false;
        }
        let queue = match slot.queue_at.load(Ordering::SeqCst) {
            AT_NONE => return false,
            AT_INJECTOR => self.injector(slot.pool()),
            w => match self.deques.get(w as usize) {
                Some(deque) => &deque.queue,
                None => return false,
            },
        };
        if !queue.lock().remove(pid) {
            return false;
        }
        // As in `adopt_buffer`: the queue is recorded before the band is read, under this
        // worker's lock, so a concurrent band change is never left behind in transit.
        let mut own = self.deques[me].queue.lock();
        slot.queue_at.store(me as u32, Ordering::SeqCst);
        let band = slot.band().min(2) as usize;
        own.bands[band].push_front(pid);
        true
    }

    /// Changes the band (base priority) of a live process (`Task >> priority:`, ADR-011 C.4,
    /// §8.11.6) wherever it is: a process in a run queue moves into the new band of that queue
    /// at once (at the back: it joins the band's FIFO); a waiting process is queued in the new
    /// band when it is woken; a running one when it next yields or parks. In parallel mode a
    /// push that read the old band meanwhile relocates the process itself (`settle_band`), so
    /// the change is never lost. Base priority affects latency only (§27.2): every band keeps
    /// the weighted round-robin's service. `false` when the process has no slot or is
    /// terminal.
    pub fn set_band(&self, pid: Pid, band: u8) -> bool {
        let Some(slot) = self.slot(pid) else {
            return false;
        };
        if slot.state() == SlotState::Terminal {
            return false;
        }
        let band = band.min(2);
        slot.band.store(band, Ordering::SeqCst);
        if self.is_reference() {
            self.queues.lock().rebind(pid, band as usize);
        } else {
            self.relocate(pid, &slot);
        }
        true
    }

    /// The entry a parking process should help (B.5): for a `Future` wait, the producer when it
    /// is runnable (`producer_of` maps the child record to its pid); for a `Scope` wait — an
    /// owner joining its collection or reduction — a runnable driver of that operation, so the
    /// owner's worker starts its invocations first (ADR-018 G.1).
    pub fn helper_hint(
        &self,
        reason: &WaitReason,
        producer_of: impl Fn(ChildIdx) -> Option<Pid>,
    ) -> Option<Pid> {
        let runnable = |pid: &Pid| {
            self.slot(*pid)
                .is_some_and(|s| s.state() == SlotState::Runnable)
        };
        match reason {
            WaitReason::Future(child) => producer_of(*child).filter(runnable),
            WaitReason::Scope(scope) => {
                let drivers = lock(&self.drivers).get(scope).cloned()?;
                drivers.into_iter().find(runnable)
            }
            _ => None,
        }
    }

    // --- drivers (ADR-018 G.1) ---

    /// Whether `id` names a driver: driver ids lie beyond the 48-bit pid space. So do the ids of
    /// helper entries (ADR-022 C.3; slice M8.0), from [`HELPER_IDS`] up: a caller that dispatches
    /// on an id tests [`is_helper`](Self::is_helper) first (WS-L1.1's executor arm).
    pub const fn is_driver(id: Pid) -> bool {
        id.0 >= Pid::LIMIT
    }

    /// The workers that serve `pool`: the drivers a structured operation of that pool starts
    /// with (one in reference mode, whose one worker serves every pool).
    pub fn pool_workers(&self, pool: PoolId) -> u32 {
        if self.is_reference() {
            return 1;
        }
        self.pool_range(pool).len().max(1) as u32
    }

    /// Ensures that structured operation `scope` has `want` live drivers (ADR-018 G.1): adds the
    /// missing ones as runnable entries in `band` and `pool` — ordinary entries of the bands,
    /// served as processes are, which start the operation's ready invocations when they are
    /// picked — and answers how many it has now. Each driver's id lies beyond the pid space.
    pub fn request_drivers(&self, scope: ScopeIdx, want: u32, band: u8, pool: PoolId) -> u32 {
        let band = band.min(2);
        let mut added = Vec::new();
        let live = {
            let mut drivers = lock(&self.drivers);
            let entry = drivers.entry(scope).or_default();
            while (entry.len() as u32) < want {
                let id = Pid(self.next_driver.fetch_add(1, Ordering::Relaxed));
                let slot = Arc::new(ProcessSlot::of_kind(SlotKind::Driver(scope), band, pool));
                self.slots
                    .shard(id.0)
                    .write()
                    .unwrap_or_else(PoisonError::into_inner)
                    .slots
                    .insert(id.0, Arc::clone(&slot));
                entry.push(id);
                added.push((id, slot));
            }
            entry.len() as u32
        };
        for (id, slot) in added {
            slot.set_state(SlotState::Runnable);
            let live = self.live.fetch_add(1, Ordering::AcqRel) + 1;
            self.reserve_injection(live);
            if self.is_reference() {
                self.push_runnable(id, band);
            } else {
                self.spawn_parallel(id, &slot);
            }
        }
        live
    }

    /// The structured operation driver `id` serves, `None` for a process, a helper entry or an id
    /// without a slot.
    pub fn driver_scope(&self, id: Pid) -> Option<ScopeIdx> {
        match self.slot(id)?.kind() {
            SlotKind::Driver(scope) => Some(scope),
            SlotKind::Process | SlotKind::Helper(_) => None,
        }
    }

    /// The live drivers of `scope` (diagnostics and tests).
    pub fn drivers_of(&self, scope: ScopeIdx) -> Vec<Pid> {
        lock(&self.drivers).get(&scope).cloned().unwrap_or_default()
    }

    /// Every live driver (diagnostics and tests).
    pub fn driver_count(&self) -> usize {
        lock(&self.drivers).values().map(Vec::len).sum()
    }

    /// Puts driver `id` back into its band after a step that started invocations (the picked
    /// driver is `Running`).
    pub fn requeue_driver(&self, id: Pid) {
        let Some(slot) = self.slot(id) else {
            return;
        };
        slot.set_state(SlotState::Runnable);
        if self.is_reference() {
            self.push(id, slot.band(), true);
        } else {
            let surplus = self.own_deque().is_none_or(|deque| deque.queue.len() > 0);
            self.push_parallel(id, &slot, surplus);
        }
    }

    /// Retires driver `id` of `scope` after a step that found nothing ready (ADR-018 G.1), unless
    /// `claim` — asked under the driver table's lock, which [`request_drivers`](Self::request_drivers)
    /// takes too — claims a position that became ready meanwhile: then the driver stays (`false`)
    /// and starts it. Otherwise its slot goes (`true`), and a settlement that makes a position
    /// ready afterwards finds no driver and requests one, so no ready position is left without
    /// one. `claim` takes the operation's lock in the ledger (the driver table's lock is never
    /// taken while a ledger lock is held).
    pub fn retire_driver(&self, id: Pid, scope: ScopeIdx, claim: impl FnOnce() -> bool) -> bool {
        {
            let mut drivers = lock(&self.drivers);
            if claim() {
                return false;
            }
            if let Some(entry) = drivers.get_mut(&scope) {
                entry.retain(|&d| d != id);
                if entry.is_empty() {
                    drivers.remove(&scope);
                }
            }
        }
        self.settle_slot(id, None, false);
        self.slots
            .shard(id.0)
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .slots
            .remove(&id.0);
        true
    }

    // --- helper entries of restricted Level 0 (ADR-022 C.3, C.5, H.1, H10; slice M8.0) ---
    //
    // WS-L's functions of this file (ADR-022 L.7): the drivers' functions above are WS-A12's.
    // Slice M8.0 landed them, tested in isolation below; WS-L1.1's issue, helpers and parks call
    // them.

    /// Whether `id` names a helper entry (ADR-022 C.3): helper ids lie beyond the drivers', from
    /// [`HELPER_IDS`] up — one comparison with a constant, which every pick makes.
    pub const fn is_helper(id: Pid) -> bool {
        id.0 >= HELPER_IDS
    }

    /// Offers the speculative attempt `reference` names in its owner's `table` as a helper entry
    /// (ADR-022 C.3 (c), H10 step 1): a [`SlotKind::Helper`] entry with a fresh id beyond the
    /// drivers', runnable in the owner's `band` and `pool` — in parallel mode pushed onto the
    /// **issuing worker's own deque** (the pool's injection queue from a thread that is not one
    /// of the pool's workers) with one idle worker woken, none while a worker spins (spinners find
    /// it by stealing, as they find spawns), so the continuation keeps its worker; in reference
    /// mode into the one queue, where the seed interleaves it with the continuation (F.4). The
    /// entry is live (it counts in [`live_count`](Self::live_count)) and never reflected as a
    /// process. The owner wrote the shell into the slot before it published the slot `Issued`, so
    /// whichever worker pops the token finds it. `false` — the send then runs inline (C.2) — for
    /// a pool the scheduler does not have, or a reference of another table. Called by nothing in
    /// slice M8.0.
    pub fn offer_level0(
        &self,
        table: &Arc<Level0Table>,
        reference: Level0Ref,
        band: u8,
        pool: PoolId,
    ) -> bool {
        if !self.has_pool(pool) || reference.pid != table.pid() {
            return false;
        }
        let band = band.min(2);
        let id = Pid(self.next_helper.fetch_add(1, Ordering::Relaxed));
        let mut entry = ProcessSlot::of_kind(SlotKind::Helper(reference), band, pool);
        entry.level0 = Some(Arc::clone(table));
        let slot = Arc::new(entry);
        self.slots
            .shard(id.0)
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .slots
            .insert(id.0, Arc::clone(&slot));
        self.helpers.fetch_add(1, Ordering::AcqRel);
        slot.set_state(SlotState::Runnable);
        let live = self.live.fetch_add(1, Ordering::AcqRel) + 1;
        self.reserve_injection(live);
        if self.is_reference() {
            self.push_runnable(id, band);
        } else {
            self.push_parallel(id, &slot, true);
        }
        true
    }

    /// The token helper entry `id` carries (ADR-022 C.3): `None` for a process, a driver or an id
    /// without a slot.
    pub fn helper_of(&self, id: Pid) -> Option<Level0Ref> {
        match self.slot(id)?.kind() {
            SlotKind::Helper(reference) => Some(reference),
            SlotKind::Process | SlotKind::Driver(_) => None,
        }
    }

    /// The live helper entries — queued, picked or running a shell (ADR-022 C.3).
    pub fn helper_count(&self) -> usize {
        self.helpers.load(Ordering::Acquire)
    }

    /// H10 step 2 through the token of the picked helper entry `id` (ADR-022 C.3): the claim's
    /// compare-and-swap on the owner's slot — `Issued → Running` or `Preempted → Running`, at the
    /// token's generation — with the shell moved out under it ([`Level0Table::claim`]). On success
    /// the entry stays, `Running`, until the taker requeues it at a quantum's end
    /// ([`requeue_level0`](Self::requeue_level0)) or retires it at the attempt's end
    /// ([`retire_level0`](Self::retire_level0)). A token whose claim fails — the owner claimed
    /// first, the slot's generation moved, the attempt was abandoned — is dropped on the floor:
    /// the entry is retired and `None` answered. A hold's entry, which only its release queues,
    /// is the one token that claims `Held → Running` as well (F.4; slice WS-L1.2:
    /// `Level0Table::claim(reference, true)`).
    pub fn claim_level0(&self, id: Pid) -> Option<Level0Claim> {
        let slot = self.slot(id)?;
        let (SlotKind::Helper(reference), Some(table)) = (slot.kind(), slot.level0.clone()) else {
            return None;
        };
        let from_hold = slot.level0_hold;
        drop(slot);
        match table.claim(reference, from_hold) {
            Some(shell) => Some(Level0Claim {
                table,
                reference,
                shell,
            }),
            None => {
                self.retire_level0(id);
                None
            }
        }
    }

    /// H10 step 3's requeue (ADR-022 C.3, C.4): puts helper entry `id` back into its band after
    /// its taker handed the shell back `Preempted` at a quantum's end — onto this worker's deque
    /// in parallel mode, an idle worker woken only when the deque holds other work too (as a
    /// driver's requeue) —, so that the next pick, or the owner helping (C.5), claims it again.
    pub fn requeue_level0(&self, id: Pid) {
        let Some(slot) = self.slot(id) else {
            return;
        };
        if !matches!(slot.kind(), SlotKind::Helper(_)) {
            return;
        }
        slot.set_state(SlotState::Runnable);
        if self.is_reference() {
            self.push(id, slot.band(), true);
        } else {
            let surplus = self.own_deque().is_none_or(|deque| deque.queue.len() > 0);
            self.push_parallel(id, &slot, surplus);
        }
    }

    /// Retires helper entry `id` (ADR-022 C.3): after its attempt completed or was dropped, or
    /// when its token went stale — the slot goes, the live counts drop. Idempotent.
    pub fn retire_level0(&self, id: Pid) {
        if !Self::is_helper(id) {
            return;
        }
        self.settle_slot(id, None, false);
        let removed = self
            .slots
            .shard(id.0)
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .slots
            .remove(&id.0);
        if removed.is_some() {
            self.helpers.fetch_sub(1, Ordering::AcqRel);
        }
    }

    /// Makes the entry of the hold `hold` describes (ADR-022 F.4; slice WS-L1.2), under the
    /// checkpoint lock of [`reach_level0`](Self::reach_level0)'s hold: a [`SlotKind::Helper`]
    /// slot for the held attempt's reference, a hold's (`level0_hold`), in the owner's band and
    /// pool (the default pool for an owner without a slot), `Running` — its runner still has the
    /// shell — and neither queued nor offered: the runner parks it once the shell is back
    /// ([`park_level0_hold`](Self::park_level0_hold)), the release wakes it. It is live and a live
    /// helper entry, as an offer's is. Answers its id.
    fn new_level0_hold(&self, hold: &HoldEntry<'_>) -> Pid {
        let pool = self
            .slot(Pid(hold.reference.pid))
            .map_or(PoolId::DEFAULT, |owner| owner.pool());
        let id = Pid(self.next_helper.fetch_add(1, Ordering::Relaxed));
        let mut entry =
            ProcessSlot::of_kind(SlotKind::Helper(hold.reference), hold.band.min(2), pool);
        entry.level0 = Some(Arc::clone(hold.table));
        entry.level0_hold = true;
        self.slots
            .shard(id.0)
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .slots
            .insert(id.0, Arc::new(entry));
        self.helpers.fetch_add(1, Ordering::AcqRel);
        let live = self.live.fetch_add(1, Ordering::AcqRel) + 1;
        self.reserve_injection(live);
        hold.made.set(Some(id));
        id
    }

    /// Parks the hold's entry `id` in the hold list once its runner has handed the held attempt's
    /// shell back `Held` (ADR-022 F.4, H10 step 3; slice WS-L1.2), as [`park`](Self::park) parks
    /// a process: the entry counted among the held ones, then `Waiting` published; a release that
    /// came since the hold was listed — its wake remembered in the entry's `wake_pending`, the
    /// entry still `Running` — makes it `Runnable` and queues it at once, the hold's token
    /// re-offered. Allocation-free (the injection queues are reserved for every live entry).
    /// Answers [`Parked::Waiting`] or [`Parked::WokenMeanwhile`].
    pub fn park_level0_hold(&self, id: Pid) -> Parked {
        let Some(slot) = self.slot(id) else {
            return Parked::Waiting;
        };
        debug_assert!(
            slot.level0_hold,
            "only a hold's entry parks in the hold list"
        );
        self.held_helpers.fetch_add(1, Ordering::AcqRel);
        slot.publish_waiting();
        #[cfg(test)]
        pause(Pause::ParkPublished);
        if slot.take_remembered_wake() {
            self.held_helpers.fetch_sub(1, Ordering::AcqRel);
            self.push_slot(id, &slot, true);
            return Parked::WokenMeanwhile;
        }
        Parked::Waiting
    }

    /// The `Helper` arm of [`pick`](Self::pick): `true` when helper entry `id`, just picked,
    /// carries a token nobody can claim any more — its slot freed or re-issued under another
    /// generation, or the attempt running, done, dropped or resolved — and has been retired;
    /// `false` for a token the executor may claim. A token of a `Held` slot stays only when it is
    /// the hold's entry, which its release queued (F.4; slice WS-L1.2): an ordinary token there —
    /// the one an owner's help left queued — can never claim the held attempt and is dropped.
    fn drop_stale_token(&self, id: Pid) -> bool {
        let Some(slot) = self.slot(id) else {
            return true;
        };
        let claimable = match (slot.kind(), &slot.level0) {
            (SlotKind::Helper(reference), Some(table)) => {
                table.is_current(reference)
                    && match table.state(reference.slot) {
                        Level0State::Issued | Level0State::Preempted => true,
                        Level0State::Held => slot.level0_hold,
                        _ => false,
                    }
            }
            _ => false,
        };
        drop(slot);
        if !claimable {
            self.retire_level0(id);
        }
        !claimable
    }

    /// C.5's park, the owner's side, both halves (ADR-022 C.5, H.1; §22.4): the owner `pid`,
    /// waiting at an observation or a barrier for the attempt in slot `slot` of its table
    /// (`Process.level0`), sets the slot's `waiting` and re-reads its state
    /// ([`Level0Table::begin_wait`]): when the attempt still runs or is held, the owner parks on
    /// [`WaitReason::Level0`] — a managed wait and a cancellation point, the helper waking it once
    /// it has published its outcome ([`wake_level0`](Self::wake_level0)), a wake arriving before
    /// the park is recorded answering [`Parked::WokenMeanwhile`] —; when the slot moved on
    /// meanwhile (`Done`, `Dropped`, or `Issued`/`Preempted` again, which the owner then helps),
    /// it clears `waiting` and proceeds without parking: the process is requeued with
    /// `last_wait` set, as a wake would leave it, so the re-executed operation finds the outcome,
    /// and `WokenMeanwhile` is answered. A wake the helper sends after the owner proceeded is
    /// stale and completes no other wait but a spurious one, which the re-executed primitive of
    /// that wait tolerates (ADR-011 B.2). A process without a table parks as any wait does.
    /// Called by nothing in slice M8.0.
    pub fn park_level0(&self, pid: Pid, mut process: Box<Process>, slot: u8) -> Parked {
        let reason = WaitReason::Level0(slot);
        let Some(table) = process.level0.clone() else {
            return self.park(pid, process, reason);
        };
        match table.begin_wait(slot) {
            Level0State::Running | Level0State::Held => self.park(pid, process, reason),
            _ => {
                table.end_wait(slot);
                process.last_wait = Some(reason);
                self.requeue(pid, process);
                Parked::WokenMeanwhile
            }
        }
    }

    /// C.5's wake, the helper's side (ADR-022 C.5, H10 step 4): after the helper published the
    /// attempt's outcome in slot `slot` of `table` ([`Level0Table::complete`],
    /// [`Level0Table::drop_attempt`], or a held attempt's completion), it wakes the owner when the
    /// owner waits on the slot — the read of `waiting` after the publication, the Dekker pair of
    /// [`park_level0`](Self::park_level0)'s. Answers whether the owner was waiting and is now
    /// runnable ([`wake`](Self::wake)'s answer; a wake that finds the owner still running is
    /// remembered for its park). Called by nothing in slice M8.0.
    pub fn wake_level0(&self, table: &Level0Table, slot: u8) -> bool {
        table.waiting(slot) && self.wake(Pid(table.pid()))
    }

    /// Nanoseconds on the monotonic clock since the scheduler was created (ADR-022 H.2; slice
    /// WS-L1.1): what the predictor's floor measures an attempt's issue and observation by under
    /// the parallel executor. The reference executor reads no clock for Level 0, so that a
    /// seeded run replays (F.4).
    pub fn level0_nanos(&self) -> u64 {
        self.origin.elapsed().as_nanos() as u64
    }

    /// Settles the slot: the process (if given back) stays for the host, the state is
    /// `Terminal`, the live count drops.
    pub fn terminal(&self, pid: Pid, process: Option<Box<Process>>) {
        self.settle_slot(pid, process, true);
    }

    fn settle_slot(&self, pid: Pid, process: Option<Box<Process>>, kept: bool) {
        let Some(slot) = self.slot(pid) else {
            return;
        };
        // Slice WS-K89: a process that watched withdraws its registrations as it ends.
        if slot.watching.swap(false, Ordering::AcqRel) {
            mt_authority::watch::unwatch_process(pid.0, std::ptr::from_ref(self).cast::<()>());
        }
        // Slice WS-LS2: and leaves the low-space lists.
        self.unlist_low_space(pid);
        let was_live = slot.state() != SlotState::Terminal && slot.counted.load(Ordering::Acquire);
        *lock(&slot.process) = process;
        slot.wake_pending.store(false, Ordering::Release);
        // The state goes terminal before the live count drops: a host that sees the count at
        // zero then finds every slot terminal (its target's outcome included).
        slot.set_state(SlotState::Terminal);
        let live = if was_live {
            self.live.fetch_sub(1, Ordering::AcqRel) - 1
        } else {
            self.live.load(Ordering::Acquire)
        };
        if self.is_reference() {
            let _serialised = lock(&self.queues.bands);
            self.runnable.notify_all();
            return;
        }
        // Parallel mode: a host waits for its own processes (`run_until`) and for quiescence
        // (`run_all`); a child's settlement wakes nobody (its observers are woken through the
        // ledger's wait list), so the idle workers are not stirred at every settlement.
        if kept || live == 0 {
            let _serialised = lock(&self.queues.bands);
            self.runnable.notify_all();
            drop(_serialised);
            self.idle.rouse_all();
        }
    }

    /// Settles a process nobody takes back — a child, whose handle carries its outcome — and
    /// forgets its slot: the `Box<Process>` is dropped, the pid no longer has a slot, and the
    /// Process object is garbage unless the program holds it (ADR-011 A.2; a long run, a soak
    /// or a server, no longer keeps every finished process). A wake or a lookup of the pid
    /// afterwards finds nothing, as for a pid that never existed.
    ///
    /// The pid is recorded for the next retirement batch (ADR-018 G.3): nobody can ever hold
    /// authority over the regions of its domain again, so they retire
    /// ([`take_forgotten`](Self::take_forgotten)). Recorded under the shard's write lock, which
    /// the forgetting takes anyway; it allocates only while the shard's list grows, outside every
    /// settlement (the executor forgets after settlement proper).
    pub fn forget_settled(&self, pid: Pid) {
        self.settle_slot(pid, None, false);
        let mut shard = self
            .slots
            .shard(pid.0)
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        let removed = shard.slots.remove(&pid.0);
        if removed.is_some() {
            shard.forgotten.push(pid.0);
            self.count_forgotten();
        }
        drop(shard);
        if let Some(slot) = removed {
            ProcessSlot::recycle(slot);
        }
    }

    /// The pids forgotten since a retirement batch last took them (ADR-018 G.3): an
    /// approximate count, read without a lock (a batch that runs meanwhile may have taken some).
    /// A worker asking publishes its own pids first, so the count lags only by what the other
    /// workers forgot since they last asked — every scheduling decision asks
    /// (`Interpreter::retire_settled`) — and fewer than `FORGOTTEN_PUBLISHED` (32) each.
    pub fn forgotten_count(&self) -> usize {
        if let Some(deque) = self.own_deque() {
            let own = deque.forgotten.load(Ordering::Relaxed);
            if own > 0 {
                deque.forgotten.store(0, Ordering::Relaxed);
                self.forgotten.fetch_add(own, Ordering::Relaxed);
            }
        }
        self.forgotten.load(Ordering::Relaxed)
    }

    /// Moves the pids forgotten since the last call into `out` (ADR-018 G.3, a retirement batch:
    /// the regions of their domains retire). Answers how many it moved. Each pid is taken once,
    /// by one caller.
    pub fn take_forgotten(&self, out: &mut Vec<u64>) -> usize {
        let before = out.len();
        for shard in self.slots.shards.iter() {
            let mut shard = shard.write().unwrap_or_else(PoisonError::into_inner);
            out.append(&mut shard.forgotten);
        }
        let taken = out.len() - before;
        // Some of the pids may not have been published yet (`count_forgotten`): the count
        // stops at zero, and their later publication starts at most one batch early.
        let _ = self
            .forgotten
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |count| {
                Some(count.saturating_sub(taken))
            });
        taken
    }

    /// Counts one forgotten pid (under its shard's lock): a worker publishes its count in steps
    /// of [`FORGOTTEN_PUBLISHED`], any other thread at once. The count is approximate — a batch
    /// that is due starts a little later — and a forced batch never asks it
    /// (`Interpreter::retire_settled`).
    fn count_forgotten(&self) {
        match self.own_deque() {
            Some(deque) => {
                let n = deque.forgotten.load(Ordering::Relaxed) + 1;
                if n >= FORGOTTEN_PUBLISHED {
                    deque.forgotten.store(0, Ordering::Relaxed);
                    self.forgotten.fetch_add(n, Ordering::Relaxed);
                } else {
                    deque.forgotten.store(n, Ordering::Relaxed);
                }
            }
            None => {
                self.forgotten.fetch_add(1, Ordering::Relaxed);
            }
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
        if self.is_reference() {
            return lock(&self.queues.bands).len();
        }
        self.queues.len()
            + self.secondary_queue.len()
            + self.deques.iter().map(|d| d.queue.len()).sum::<usize>()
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

    /// Blocks the calling worker until a process is runnable or `timeout` passes, or until
    /// [`wake_workers`](Self::wake_workers); `true` iff one is runnable. Wakes and spawns notify, so no
    /// runnable process is missed. In reference mode it may come back early for nothing.
    pub fn wait_for_runnable(&self, timeout: Duration) -> bool {
        if !self.is_reference()
            && let Some(w) = self.current_worker()
        {
            return self.idle_parallel(w, timeout);
        }
        self.idle_workers.fetch_add(1, Ordering::AcqRel);
        let queues = lock(&self.queues.bands);
        if queues.len() > 0 || self.deques.iter().any(|d| d.queue.len() > 0) {
            drop(queues);
            self.idle_workers.fetch_sub(1, Ordering::AcqRel);
            return true;
        }
        let (queues, _) = self
            .runnable
            .wait_timeout(queues, timeout)
            .unwrap_or_else(PoisonError::into_inner);
        let runnable = queues.len() > 0 || self.deques.iter().any(|d| d.queue.len() > 0);
        drop(queues);
        self.idle_workers.fetch_sub(1, Ordering::AcqRel);
        runnable
    }

    /// Whether worker `w` has work to look at: its own deque, its pool's injection queue, or a
    /// deque of its pool to steal from.
    fn has_work_for(&self, w: usize) -> bool {
        let pool = self.deques[w].pool;
        self.deques[w].queue.len() > 0
            || self.injector(pool).len() > 0
            || self
                .pool_range(pool)
                .any(|v| self.deques[v].queue.len() > 0)
    }

    /// The scheduler's stirs so far, for a `host`'s loop or another's. An executor reads them before
    /// it looks at what no queue shows — its stop bit, whether its target has settled, whether all
    /// are parked — and gives them to [`wait_for_work`](Self::wait_for_work).
    pub fn stirs(&self, host: bool) -> u64 {
        let stirs = self.idle.stirs.load(Ordering::SeqCst);
        if !host {
            return stirs;
        }
        // Both only grow, so their sum changes when either does.
        stirs + self.idle.host_stirs.load(Ordering::SeqCst)
    }

    /// The idle wait of a worker's loop in parallel mode: whether there is work to look at.
    ///
    /// The first 16 waits in a row (`IDLE_LOOKS`) that bring nothing last 2 ms each, later ones until
    /// the worker is woken. None lasts beyond `limit`, the time to a host's own deadline, nor beyond
    /// the image's next deadline, a sleep's or the idle trigger's, unless another worker keeps that
    /// one. None begins when the scheduler was stirred since `seen` ([`stirs`](Self::stirs)).
    /// `host`: the loop is a host's, which looks for a deadlock after a wait that brought nothing.
    pub fn wait_for_work(&self, seen: u64, limit: Option<Duration>, host: bool) -> Waited {
        let Some(w) = self.current_worker() else {
            let slice = limit.map_or(IDLE_SLICE, |limit| limit.min(IDLE_SLICE));
            return Waited::slept(self.wait_for_runnable(slice));
        };
        let idle = &self.idle;
        if idle.hosts[w].load(Ordering::Relaxed) != host {
            idle.hosts[w].store(host, Ordering::SeqCst);
        }
        let fruitless = idle.fruitless[w].load(Ordering::Relaxed);
        idle.announce(w);
        if fruitless == 0 && self.poll_for_work(w) {
            return Waited::Polled;
        }
        // Counted before it reads the queues, the deadlines and who keeps them. Whoever queues
        // something without a wake, brings a deadline or stops keeping one does that first and reads
        // the counts then: one of the two sees the other.
        let looks = if host { HOST_LOOKS } else { IDLE_LOOKS };
        let counted = if fruitless < looks {
            &*idle.looking
        } else {
            idle.asleep(self.deques[w].pool)
        };
        counted.fetch_add(1, Ordering::SeqCst);
        idle.sleeping[w].store(true, Ordering::SeqCst);
        if fruitless == looks && idle.looking.load(Ordering::SeqCst) == 0 {
            // This worker is done with all it had and nobody looks any more: a host may find now
            // that nothing can run. Who still looks comes to this place, or has work.
            idle.rouse_hosts(Some(w));
        }
        let wait = if fruitless < looks {
            IDLE_SLICE
        } else {
            IDLE_BACKSTOP
        };
        let wait = limit.map_or(wait, |limit| limit.min(wait));
        let (wait, kept) = self.keep_a_deadline(wait);
        let sleeps = idle.is_announced(w) && !self.has_work_for(w) && seen == self.stirs(host);
        if sleeps {
            #[cfg(test)]
            idle.has_looked[w].store(true, Ordering::SeqCst);
            #[cfg(test)]
            let began = Instant::now();
            std::thread::park_timeout(wait);
            #[cfg(test)]
            idle.has_looked[w].store(false, Ordering::SeqCst);
            #[cfg(test)]
            lock(&idle.waited[w]).push(AWait::Slept {
                asked: wait,
                took: began.elapsed(),
                claimed: !idle.is_announced(w),
                stirred: seen != self.stirs(host),
            });
        } else {
            #[cfg(test)]
            lock(&idle.waited[w]).push(AWait::None {
                claimed: !idle.is_announced(w),
                work: self.has_work_for(w),
                stirred: seen != self.stirs(host),
            });
        }
        idle.sleeping[w].store(false, Ordering::SeqCst);
        if let Some(kept) = kept {
            // Where another worker keeps an earlier one by now, that stays.
            let _ = idle.attended.compare_exchange(
                kept,
                UNATTENDED,
                Ordering::SeqCst,
                Ordering::SeqCst,
            );
        }
        counted.fetch_sub(1, Ordering::SeqCst);
        // Still announced: nobody claimed this worker. Its time is over, or the park ended for nothing,
        // which it does on Windows when a thread elsewhere is woken (ADR-011 A.2, "A park that ends for
        // nothing"): a look more, and it sleeps again.
        let unclaimed = idle.is_announced(w);
        idle.retract(w);
        let work = self.has_work_for(w);
        if work || !unclaimed {
            idle.fruitless[w].store(0, Ordering::Relaxed);
        } else if sleeps || fruitless == looks {
            idle.fruitless[w].store(fruitless.saturating_add(1), Ordering::Relaxed);
        }
        if work {
            self.wake_beyond(w);
        }
        Waited::slept(work)
    }

    /// A worker is about to sleep for `wait`: for how long it sleeps, and the deadline it keeps, if
    /// the image's next one comes before that and no other worker wakes for it or an earlier one.
    fn keep_a_deadline(&self, wait: Duration) -> (Duration, Option<u64>) {
        let Some(next) = self.next_deadline() else {
            return (wait, None);
        };
        let until = Duration::from_nanos(next).saturating_sub(self.origin.elapsed());
        if until >= wait || self.idle.attended.fetch_min(next, Ordering::SeqCst) <= next {
            return (wait, None);
        }
        (until, Some(next))
    }

    /// The image's next deadline that a worker has to wake for, in nanoseconds after the
    /// scheduler's origin: the earliest sleep's, on Windows only where no timer thread fires it
    /// (ADR-026 B.4), or the idle trigger's next decision
    /// ([`idle_decision_at`](Self::idle_decision_at)).
    fn next_deadline(&self) -> Option<u64> {
        #[cfg(windows)]
        let fired = self.timer_thread.fires();
        #[cfg(not(windows))]
        let fired = false;
        let sleep = if fired
            || self.clock != Clock::Monotonic
            || self.timer_count.load(Ordering::SeqCst) == 0
        {
            None
        } else {
            lock(&self.timers)
                .peek()
                .map(|Reverse((deadline, _))| deadline.0.saturating_mul(1_000_000))
        };
        let next = sleep.into_iter().chain(self.idle_decision_at()).min()?;
        Some(next.min(UNATTENDED - 1))
    }

    /// The current worker has waited, or registered a sleep, and its pick has found something to run:
    /// it doesn't count as one that looks in vain any more, whatever it was that it found, a
    /// process, a driver or a helper's entry, and whoever pushed it; and the deadlines go to others
    /// ([`hand_deadlines_on`](Self::hand_deadlines_on)).
    pub fn back_to_work(&self) {
        if let Some(w) = self.current_worker()
            && !self.is_reference()
        {
            self.idle.fruitless[w].store(0, Ordering::Relaxed);
            self.hand_deadlines_on();
        }
    }

    /// The current worker turns to other things than waiting: to a process it has found, or out of
    /// its loop. A deadline that nobody else wakes for, one it kept or would have seen until now or
    /// a sleep it has just registered, goes to a sleeping worker, which is woken for it. Nothing
    /// while no worker is in its long sleep, and nothing while another looks every slice: that one
    /// reads the deadlines before it sleeps again.
    pub fn hand_deadlines_on(&self) {
        if self.is_reference()
            || !self.idle.any_asleep()
            || self.idle.looking.load(Ordering::SeqCst) > 0
        {
            return;
        }
        if self
            .next_deadline()
            .is_some_and(|next| next < self.idle.attended.load(Ordering::SeqCst))
        {
            self.look_again();
        }
    }

    /// Something that an idle worker decides from has changed, and no queue shows it: one that
    /// waits, in any pool, goes round its loop.
    pub fn look_again(&self) {
        self.idle.stirs.fetch_add(1, Ordering::SeqCst);
        let all = 0..self.deques.len();
        if let Some(w) = self.idle.claim(all, self.current_worker(), false) {
            self.idle.rouse(w);
        }
    }

    /// The current worker, a host's, begins its loop. It serves its deque itself again, and
    /// whatever it found in vain in its last loop, it looks once before it sleeps for long, and for a
    /// deadlock then: what it is to wait for may have run, and all may be parked, before it came.
    pub fn enter_loop(&self) {
        if let Some(w) = self.current_worker()
            && !self.is_reference()
        {
            self.stalled.clear(w);
            self.idle.fruitless[w].fetch_min(HOST_LOOKS - 1, Ordering::Relaxed);
        }
    }

    /// The current worker, a host's, leaves its loop. Until it comes back nobody but thieves serves
    /// its deque, as that of a worker that waits in a call of the host, so it is marked as one
    /// ([`mark_stalled`](Self::mark_stalled)). A push may have woken this worker for something it
    /// leaves without having picked, in its own deque or in any queue of the pool; the deadlines it
    /// kept, or was woken for, need another; and another host may count on its looks.
    pub fn leave_loop(&self) {
        if self.is_reference() {
            return;
        }
        if let Some(w) = self.current_worker() {
            self.stalled.mark(w);
            if self.has_work_for(w) {
                self.wake_one(self.deques[w].pool, Some(w));
            }
            self.hand_deadlines_on();
            self.idle.rouse_hosts(Some(w));
        }
    }

    /// Whether at least two processes wait in the queues of `pool`.
    fn two_queued(&self, pool: PoolId) -> bool {
        let mut queued = self.injector(pool).len();
        queued >= 2
            || self.pool_range(pool).any(|v| {
                queued += self.deques[v].queue.len();
                queued >= 2
            })
    }

    /// Worker `w` found work after a sleep and takes one process. Where more waits and a worker of
    /// the pool is in its long sleep, it wakes the next: a push wakes nobody while a worker polls,
    /// and that one finds one process and wakes one worker, however many were pushed meanwhile. One
    /// load while none sleeps for long.
    fn wake_beyond(&self, w: usize) {
        let pool = self.deques[w].pool;
        if self.idle.asleep(pool).load(Ordering::SeqCst) > 0 && self.two_queued(pool) {
            self.wake_one(pool, Some(w));
        }
    }

    /// The announced worker `w` polls for work for a few tens of microseconds, unless enough of its
    /// pool do; whether it found some, or was handed some. It isn't announced any more then.
    fn poll_for_work(&self, w: usize) -> bool {
        let pool = self.deques[w].pool;
        let spinners = self.idle.spinners(pool);
        if spinners.fetch_add(1, Ordering::SeqCst) >= SPINNERS_MAX {
            spinners.fetch_sub(1, Ordering::SeqCst);
            return false;
        }
        let mut found = false;
        for spin in 0..IDLE_SPINS {
            if !self.idle.is_announced(w) || self.has_work_for(w) {
                found = true;
                break;
            }
            if spin % 64 == 63 {
                std::thread::yield_now();
            } else {
                std::hint::spin_loop();
            }
        }
        let last = spinners.fetch_sub(1, Ordering::SeqCst) == 1;
        if found {
            self.idle.retract(w);
            // The last spinner leaves to work: another worker takes over the polling, so
            // the next push finds a spinner instead of paying a wake itself.
            if last {
                self.wake_one(pool, Some(w));
            }
        }
        found
    }

    /// Parallel mode's idle wait for a fixed time (ADR-011 A.2, the lost-wake protocol; that of
    /// [`wait_for_work`](Self::wait_for_work) too): the worker announces itself idle, polls for
    /// work, then sleeps on its own thread until a push claims and unparks it or `timeout` passes.
    /// The announcement and a pusher's queue length are both sequentially consistent: either the
    /// worker's last look sees the pushed process, or the pusher sees the announcement and wakes
    /// the worker, and an unpark that comes before the park makes the park return at once.
    fn idle_parallel(&self, w: usize, timeout: Duration) -> bool {
        let (began, seen) = (Instant::now(), self.stirs(true));
        self.idle.announce(w);
        if self.poll_for_work(w) {
            return true;
        }
        self.idle.sleeping[w].store(true, Ordering::SeqCst);
        // A park may end for nothing.
        while self.idle.is_announced(w) && !self.has_work_for(w) && seen == self.stirs(true) {
            let left = timeout.saturating_sub(began.elapsed());
            if left.is_zero() {
                break;
            }
            std::thread::park_timeout(left);
        }
        self.idle.sleeping[w].store(false, Ordering::SeqCst);
        self.idle.retract(w);
        self.has_work_for(w)
    }

    /// Wakes every worker waiting in [`wait_for_runnable`](Self::wait_for_runnable) (the
    /// executor's shutdown, after setting the workers' stop bits).
    pub fn wake_workers(&self) {
        self.runnable.notify_all();
        self.idle.rouse_all();
    }

    // --- low space (ADR-032 E.11.4 part 2, E.11.10; slice WS-LS2) ---

    /// The executor's look at the heap's low-space counts at a scheduling point: `signals`, the
    /// entries into either level, and `changes`, entries and exits (`mt_heap::SharedHeap`'s
    /// `low_space_signals` and `low_space_changes`, one relaxed load each). The first worker that
    /// sees a count moved since the last look acts on it: a moved signal count wakes every process
    /// parked in `awaitLowSpaceAfter:` — each re-executes its send, which compares again —, a
    /// moved change count signals every registered watcher's events (`watchLowSpace`). So a
    /// signal from any collection, whoever led it, wakes them after its round, never inside a
    /// stop, and under the reference executor at the same step of every run of a seed. Two
    /// relaxed loads and two compares while nothing moved.
    #[inline]
    pub fn low_space_poll(&self, signals: u64, changes: u64) {
        let low = &self.low_space;
        if low.signals.load(Ordering::Relaxed) != signals
            && low.signals.swap(signals, Ordering::AcqRel) != signals
        {
            self.wake_low_space_waiters();
        }
        if low.changes.load(Ordering::Relaxed) != changes
            && low.changes.swap(changes, Ordering::AcqRel) != changes
        {
            self.signal_low_space_watchers();
        }
    }

    #[cold]
    fn wake_low_space_waiters(&self) {
        let waiters = std::mem::take(&mut *lock(&self.low_space.waiters));
        self.low_space
            .listed
            .fetch_sub(waiters.len(), Ordering::AcqRel);
        for pid in waiters {
            self.wake(pid);
        }
    }

    #[cold]
    fn signal_low_space_watchers(&self) {
        let watchers = lock(&self.low_space.watchers);
        for &pid in watchers.iter() {
            self.signal_event(pid);
        }
    }

    /// Lists process `pid` among the low-space waiters before its send parks on
    /// `WaitReason::LowSpace` (`awaitLowSpaceAfter:`); listed once.
    pub fn await_low_space(&self, pid: Pid) {
        let mut waiters = lock(&self.low_space.waiters);
        if !waiters.contains(&pid) {
            waiters.push(pid);
            self.low_space.listed.fetch_add(1, Ordering::AcqRel);
        }
    }

    /// The processes listed as waiting for a low-space signal (`RuntimeDiagnostics lowSpace`'s
    /// `waiting`).
    pub fn low_space_waiting(&self) -> u64 {
        lock(&self.low_space.waiters).len() as u64
    }

    /// Registers process `pid` as a low-space watcher (`RuntimeDiagnostics watchLowSpace`;
    /// E.11.10): every later level change, entry or exit, signals its events. Registered once;
    /// its settlement and `unwatchAll` withdraw it.
    pub fn watch_low_space(&self, pid: Pid) {
        let mut watchers = lock(&self.low_space.watchers);
        if !watchers.contains(&pid) {
            watchers.push(pid);
            self.low_space.listed.fetch_add(1, Ordering::AcqRel);
        }
    }

    /// Withdraws process `pid`'s low-space registration (`unwatchLowSpace`, `unwatchAll`);
    /// `true` when it had one.
    pub fn unwatch_low_space(&self, pid: Pid) -> bool {
        let mut watchers = lock(&self.low_space.watchers);
        let Some(k) = watchers.iter().position(|&p| p == pid) else {
            return false;
        };
        watchers.swap_remove(k);
        self.low_space.listed.fetch_sub(1, Ordering::AcqRel);
        true
    }

    /// A settled process leaves the low-space lists (a lock each only while any is listed).
    fn unlist_low_space(&self, pid: Pid) {
        if self.low_space.listed.load(Ordering::Acquire) == 0 {
            return;
        }
        self.unwatch_low_space(pid);
        let mut waiters = lock(&self.low_space.waiters);
        if let Some(k) = waiters.iter().position(|&p| p == pid) {
            waiters.swap_remove(k);
            self.low_space.listed.fetch_sub(1, Ordering::AcqRel);
        }
    }

    // --- events (slice WS-K89) ---

    /// Signals process `pid` (slice WS-K89; ADR-011 B.1 as amended): its event count rises by one
    /// and the process is woken — a `Waiting` one queued, a running or queued one left the wake
    /// for its next park, from whatever thread the signal comes (`WokenBy::Signal`). The count
    /// rises before the wake, so that a re-executed `processAwaitEvent` the wake starts reads it.
    /// `false` when `pid` has no process slot (it ended). Allocation-free, as a settlement's wake.
    pub fn signal_event(&self, pid: Pid) -> bool {
        let Some(slot) = self.slot(pid) else {
            return false;
        };
        if slot.kind != SlotKind::Process {
            return false;
        }
        drop(slot);
        self.wake_by(pid, WokenBy::Signal, true);
        true
    }

    /// Notes that process `pid` registered a watch (slice WS-K89; `sharedWatchCell`): its settlement
    /// withdraws its registrations ([`terminal`](Self::terminal)).
    pub fn note_watching(&self, pid: Pid) {
        if let Some(slot) = self.slot(pid) {
            slot.watching.store(true, Ordering::Release);
        }
    }

    /// Process `pid`'s event count ([`signal_event`](Self::signal_event)), or `None` without a
    /// process slot.
    pub fn events_of(&self, pid: Pid) -> Option<u64> {
        self.slot(pid)
            .map(|slot| slot.events.load(Ordering::SeqCst))
    }

    /// Withdraws one pending timer of `pid` at `deadline` (slice WS-K89): a `processAwaitEvent`
    /// that an event ended before its deadline takes its timer back, so that it fires no spurious
    /// wake later. A timer already fired or taken (Windows' timer thread) is no error.
    /// Allocation-free (`BinaryHeap::retain` rebuilds in place).
    pub fn cancel_timer(&self, pid: Pid, deadline: Deadline) {
        let mut timers = lock(&self.timers);
        let mut found = false;
        timers.retain(|Reverse((at, of))| {
            if !found && *of == pid && *at == deadline {
                found = true;
                return false;
            }
            true
        });
        if found {
            self.timer_count.fetch_sub(1, Ordering::AcqRel);
        }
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

    /// A completion arrived (the `CompletionQueue` waker, on a thread of the blocking-service
    /// pool, §27.1): wakes the registered process, or remembers the completion for a
    /// registration still to come ([`early_completions`](Self::early_completions)). Only an
    /// operation a process registers for may be told here; a host's synchronous operations,
    /// which its own thread waits for, bypass the waker (ADR-011 notes "WS-K6").
    ///
    /// The registration is removed only after the wake, once the process is in a run queue (or,
    /// still running, has the wake remembered for its park), so the operation stays pending
    /// ([`pending_services`](Self::pending_services)) while it is handed over. An executor may
    /// ask for the [deadlock report](Self::deadlock_report) at any moment of the handover; were
    /// the registration removed first, it could see the operation gone and its process not yet
    /// queued — a `Runnable` slot, which the reference executor skips — and report the processes
    /// parked for good beside it as a deadlock (WS-K4: `manytalk serve` exited on such a report
    /// while its listener's accept completed beside an evaluation's actor cycle; ADR-011
    /// A.1–A.2, notes "WS-K4").
    ///
    /// The wake is not the executor's own, so a wake that finds its process anything but
    /// waiting leaves `wake_pending` set under either executor (WS-K5; ADR-011 B.2, notes
    /// "WS-K5"). A completion can arrive while its process still runs, between the registration
    /// and the park: the wake's transition fails, and the flag is where the park finds it. Were
    /// this wake to clear the flag, as the reference executor's own moot wakes do, the clear
    /// could land after the park had published `Waiting` and before it looked at the flag, and
    /// the process would wait for ever on a completed operation. At worst a flag left so is a
    /// spurious wake at a later park, which the re-executed primitive tolerates (B.2).
    pub fn service_completed(&self, id: ServiceId) -> Option<Pid> {
        let pid = {
            let mut services = lock(&self.services);
            match services.waiting.get(&id) {
                Some(&pid) => pid,
                None => {
                    services.early.insert(id);
                    return None;
                }
            }
        };
        let woken = self.wake_by(pid, WokenBy::ServicePool, false);
        lock(&self.services).waiting.remove(&id);
        if !woken {
            // Nobody runs for it, and one operation fewer is pending: a host may find now that
            // nothing can run.
            self.idle.rouse_hosts(None);
        }
        Some(pid)
    }

    /// Service operations registered and not yet handed back: from their registration until
    /// the completion's wake has made their process runnable again
    /// ([`service_completed`](Self::service_completed); §27.1).
    pub fn pending_services(&self) -> usize {
        lock(&self.services).waiting.len()
    }

    /// Completions told to [`service_completed`](Self::service_completed) before their
    /// operation's registration, each kept until [`register_service`](Self::register_service)
    /// claims it (B.3): in a session, a completion that has outrun the registration following
    /// its submission, for that instant. An entry no registration claims stays for the
    /// session's lifetime, so only an operation a process registers for may be told here; a
    /// host's synchronous operations, which its own thread waits for, bypass the waker
    /// (`mt_net::SyncNet`; ADR-011 notes "WS-K6").
    pub fn early_completions(&self) -> usize {
        lock(&self.services).early.len()
    }

    /// The clock sleeps are measured on ([`Clock`]), in milliseconds: the virtual clock (advanced
    /// only by [`advance_to_next_timer`](Self::advance_to_next_timer)) or the whole milliseconds
    /// elapsed on the monotonic clock since the scheduler was created.
    pub fn now(&self) -> u64 {
        match self.clock {
            Clock::Virtual => self.virtual_millis.load(Ordering::Acquire),
            Clock::Monotonic => self.origin.elapsed().as_millis() as u64,
        }
    }

    /// The deadline `millis` from now. On the monotonic clock the current millisecond is
    /// rounded up, so a sleep never ends before its duration has passed.
    pub fn deadline_in(&self, millis: u64) -> Deadline {
        let now = match self.clock {
            Clock::Virtual => self.now(),
            Clock::Monotonic => {
                let elapsed = self.origin.elapsed().as_nanos().div_ceil(1_000_000);
                u64::try_from(elapsed).unwrap_or(u64::MAX)
            }
        };
        Deadline(now.saturating_add(millis))
    }

    /// Wakes every process whose deadline has passed; answers how many. Without a pending
    /// timer this is one atomic load (the executor asks before every pick).
    pub fn fire_timers(&self) -> usize {
        self.fire_timers_by(WokenBy::Executor)
    }

    /// [`fire_timers`](Self::fire_timers) on `by`'s behalf: the executor's, or on Windows the
    /// timer thread's (ADR-026 B.4), whose timers count as pending from their pop until their
    /// wake has queued the process ([`pending_timers`](Self::pending_timers)).
    #[inline]
    fn fire_timers_by(&self, by: WokenBy) -> usize {
        if self.timer_count.load(Ordering::Acquire) == 0 {
            return 0;
        }
        let now = self.now();
        let mut fired = 0;
        loop {
            let next = {
                let mut timers = lock(&self.timers);
                match timers.peek() {
                    Some(Reverse((deadline, _))) if deadline.0 <= now => {
                        self.timer_count.fetch_sub(1, Ordering::AcqRel);
                        #[cfg(windows)]
                        if by == WokenBy::TimerThread {
                            self.timer_thread.in_hand.fetch_add(1, Ordering::SeqCst);
                        }
                        timers.pop()
                    }
                    _ => None,
                }
            };
            match next {
                Some(Reverse((_, pid))) => {
                    let woken = self.wake_by(pid, by, false);
                    #[cfg(windows)]
                    if by == WokenBy::TimerThread {
                        self.timer_thread.in_hand.fetch_sub(1, Ordering::SeqCst);
                    }
                    if !woken {
                        // As in `service_completed`: one timer fewer, and nobody runs for it.
                        self.idle.rouse_hosts(None);
                    }
                    fired += 1;
                }
                None => return fired,
            }
        }
    }

    /// Reference mode, nothing runnable, no service pending: jumps the virtual clock to the
    /// earliest deadline so the sleep ends now; `false` when no timer is pending (or the clock
    /// is the monotonic one, which nobody advances).
    pub fn advance_to_next_timer(&self) -> bool {
        if self.clock != Clock::Virtual {
            return false;
        }
        let earliest = lock(&self.timers).peek().map(|Reverse((d, _))| d.0);
        match earliest {
            Some(deadline) => {
                self.virtual_millis.fetch_max(deadline, Ordering::AcqRel);
                true
            }
            None => false,
        }
    }

    /// On the monotonic clock, how long until the earliest pending deadline passes (zero once it
    /// has): the reference executor waits at most this long when idle, so a sleep ends on time
    /// even while a service operation is pending — a served image's accept (ADR-011 notes
    /// "WS-K3"). `None` without a pending timer, and on the virtual clock, whose deadlines pass
    /// only when it is advanced.
    pub fn until_next_timer(&self) -> Option<Duration> {
        if self.clock != Clock::Monotonic || self.timer_count.load(Ordering::Acquire) == 0 {
            return None;
        }
        let earliest = lock(&self.timers).peek().map(|Reverse((d, _))| d.0)?;
        Some(Duration::from_millis(earliest).saturating_sub(self.origin.elapsed()))
    }

    /// Timers not yet fired. On Windows a timer the timer thread has taken from the heap counts
    /// until the wake has queued its process (ADR-026 B.4), as a completion stays registered until
    /// then ([`service_completed`](Self::service_completed); ADR-011 notes "WS-K4"); the thread
    /// raises that count under the heap's lock, where it is read here.
    pub fn pending_timers(&self) -> usize {
        let timers = lock(&self.timers);
        #[cfg(windows)]
        let in_hand = self.timer_thread.in_hand.load(Ordering::SeqCst);
        #[cfg(not(windows))]
        let in_hand = 0;
        timers.len() + in_hand
    }

    // --- checkpoints (A.1) ---

    /// The shared spelling of `name` (allocated the first time it is met).
    fn intern(state: &mut CheckpointState, name: &str) -> Arc<str> {
        if let Some(shared) = state.names.get(name) {
            return Arc::clone(shared);
        }
        let shared: Arc<str> = Arc::from(name);
        state.names.insert(name.to_owned(), Arc::clone(&shared));
        shared
    }

    fn record_pass(&self, state: &mut CheckpointState, name: &str) {
        if !self.is_reference() {
            self.note_parallel(name, true);
            return;
        }
        let name = Self::intern(state, name);
        let seq = state.trace_seq;
        state.trace_seq += 1;
        state.trace.push(seq, name);
    }

    /// Parallel mode: the current thread's pass log.
    fn pass_log(&self) -> &Mutex<PassLog> {
        let last = self.pass_logs.len().saturating_sub(1);
        &self.pass_logs[self.current_worker().unwrap_or(last).min(last)]
    }

    /// Parallel mode: makes `name` the last name `log` met — `log.last` holds its shared record
    /// and this worker's copy of its spelling —, through the log's cache of the names this worker
    /// met. Meeting the last name again clones nothing: the shared record's reference count is
    /// not touched at every pass (ADR-018 G.4).
    fn meet_name(&self, log: &mut PassLog, name: &str) {
        if log.last.as_ref().is_some_and(|(_, text)| &**text == name) {
            return;
        }
        let entry = match log.names.get(name) {
            Some(entry) => entry.clone(),
            None => {
                let record = Arc::clone(
                    lock(&self.name_records)
                        .entry(name.to_owned())
                        .or_insert_with(|| {
                            Arc::new(NameRecord {
                                arrived: AtomicU64::new(0),
                            })
                        }),
                );
                let entry = (record, Arc::from(name));
                log.names.insert(name.to_owned(), entry.clone());
                entry
            }
        };
        log.last = Some(entry);
    }

    /// Records the arrival at `record` in the current clear epoch, sequentially consistent;
    /// a record that already carries the epoch is not written again, so the workers passing one
    /// name do not take turns owning its cache line (ADR-018 G.4).
    fn note_arrival(&self, record: &NameRecord) {
        let epoch = self.trace_epoch.load(Ordering::SeqCst);
        if record.arrived.load(Ordering::SeqCst) != epoch {
            record.arrived.store(epoch, Ordering::SeqCst);
        }
    }

    /// Parallel mode: records that `name` was arrived at in the current clear epoch (for
    /// `await:`) and, with `pass`, the pass in this worker's part of the trace while a trace is
    /// being recorded (`Scheduler::trace_recording`).
    fn note_parallel(&self, name: &str, pass: bool) {
        let mut log = lock(self.pass_log());
        self.meet_name(&mut log, name);
        let (record, text) = log.last.as_ref().expect("met above");
        self.note_arrival(record);
        if pass && self.trace_recording.load(Ordering::Relaxed) {
            let text = Arc::clone(text);
            Self::push_pass(&mut log, self.origin.elapsed().as_nanos() as u64, text);
        }
    }

    /// Appends a pass recorded at `at` (ns since the scheduler's origin) to a worker's log, the
    /// oldest of its class dropped once the log holds [`TRACE_LIMIT`] passes of it.
    fn push_pass(log: &mut PassLog, at: u64, text: Arc<str>) {
        log.passes.push(at, text);
    }

    /// Parallel mode's pass of an unscripted checkpoint without the checkpoint lock: records the
    /// arrival, then — when nobody awaits a checkpoint — the pass, and answers `true`; `false`
    /// when an awaiter must be woken under the lock (the caller takes the locked path, which
    /// records the pass). The pass enters the trace — with the clock read the merged trace
    /// orders it by — only while a trace is being recorded (`Scheduler::trace_recording`;
    /// ADR-021 E.4 d, slice WS-A11.2): otherwise the arrival is all that is recorded, and no
    /// clock is read.
    fn pass_unscripted(&self, name: &str) -> bool {
        let mut log = lock(self.pass_log());
        self.meet_name(&mut log, name);
        let (record, text) = log.last.as_ref().expect("met above");
        self.note_arrival(record);
        if self.awaiting.load(Ordering::SeqCst) > 0 {
            return false;
        }
        if self.trace_recording.load(Ordering::Relaxed) {
            let text = Arc::clone(text);
            Self::push_pass(&mut log, self.origin.elapsed().as_nanos() as u64, text);
        }
        true
    }

    /// Whether the pass trace is being recorded (see `Scheduler::trace_recording`): always in
    /// reference mode; in parallel mode once a host or a script asked for a trace.
    pub fn records_trace(&self) -> bool {
        self.is_reference() || self.trace_recording.load(Ordering::Relaxed)
    }

    /// `Checkpoint reach:`'s pass in parallel mode without a script (ADR-011 A.1: a no-op save
    /// the bookkeeping), for a caller that has not yet worked out what only a scripted or
    /// awaited checkpoint needs — the arriving process's name and frame (ADR-018 G.4): `true`
    /// when the pass is recorded and the process proceeds, `false` when [`reach`](Self::reach)
    /// must decide (reference mode, a script, an awaiter to wake).
    pub fn pass_if_unscripted(&self, name: &str) -> bool {
        !self.is_reference()
            && !self.script_installed.load(Ordering::SeqCst)
            && self.pass_unscripted(name)
    }

    /// Whether `name` was arrived at since the last clear.
    fn has_arrived(&self, state: &CheckpointState, name: &str) -> bool {
        if self.is_reference() {
            return state.arrived.contains(name);
        }
        let mut log = lock(self.pass_log());
        self.meet_name(&mut log, name);
        let (record, _) = log.last.as_ref().expect("met above");
        record.arrived.load(Ordering::SeqCst) == self.trace_epoch.load(Ordering::SeqCst)
    }

    /// Forgets the passes and arrivals of parallel mode: a new clear epoch.
    fn clear_parallel(&self) {
        self.trace_epoch.fetch_add(1, Ordering::SeqCst);
        for log in self.pass_logs.iter() {
            lock(log).passes.clear();
        }
    }

    /// Wakes the processes awaiting `name` and the held processes whose predecessors are now
    /// complete; the lists shrink, nothing is allocated.
    fn release(&self, state: &mut CheckpointState, name: &str) {
        if !self.is_reference() {
            self.note_parallel(name, false);
        } else if !state.arrived.contains(name) {
            let name = Self::intern(state, name);
            state.arrived.insert(name);
        }
        let mut i = 0;
        while i < state.awaiters.len() {
            if state.awaiters[i].1 == name {
                let (pid, _) = state.awaiters.swap_remove(i);
                self.awaiting.fetch_sub(1, Ordering::SeqCst);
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
        self.reach_as(pid, name, process_name, context, None)
    }

    /// A helper checkpoint of restricted Level 0 — `#level0Started`, `#level0Completed` — reached
    /// by the attempt `reference` of `table`, whose shell runs under its owner's pid and name
    /// (ADR-022 C.2, F.4, N.2; slice WS-L1.2): arrived at as [`reach`](Self::reach) arrives, the
    /// owner's pid the holder of a declared name, but a hold parks the attempt's **entry**, not a
    /// process — a hold's entry ([`ProcessSlot`]'s `level0_hold`) made under the checkpoint lock
    /// in the owner's band and pool and listed in the hold list, so that the release wakes it,
    /// re-offering the hold's token, the one that claims `Held → Running` (H10 step 2). The entry
    /// is made `Running`: its runner, which still has the shell, hands it back `Held` and then
    /// parks the entry ([`park_level0_hold`](Self::park_level0_hold)), and a release that comes
    /// in between is remembered by the entry's `wake_pending` (the window `level0_model.rs`
    /// checks). `rearrival` says that the runner arrives again after its hold's release — the
    /// holder's re-arrival, which passes —; any other arrival is a new one, which an
    /// occurrence-qualified binding counts even while the owner holds the name (a second attempt
    /// of the role is another arrival of it, ADR-018 I) and which, held under a plain binding the
    /// owner already holds, lists an entry of its own. Answers [`Level0Reach::Hold`] with the
    /// entry listed: the caller hands the shell back and parks the entry. An owner without a slot
    /// (it ended) gives the entry the default pool.
    #[allow(clippy::too_many_arguments)]
    pub fn reach_level0(
        &self,
        name: &str,
        process_name: Option<&str>,
        context: &FrameContext,
        table: &Arc<Level0Table>,
        reference: Level0Ref,
        band: u8,
        rearrival: bool,
    ) -> Level0Reach {
        let hold = HoldEntry {
            table,
            reference,
            band,
            rearrival,
            made: std::cell::Cell::new(None),
        };
        let reach = self.reach_as(Pid(reference.pid), name, process_name, context, Some(&hold));
        match (reach, hold.made.get()) {
            (Reach::Hold(_), Some(entry)) => Level0Reach::Hold(entry),
            _ => Level0Reach::Proceed,
        }
    }

    /// [`reach`](Self::reach)'s body: `entry` `None` for a process's arrival — a hold lists
    /// `pid` —, `Some` for a helper checkpoint's ([`reach_level0`](Self::reach_level0)).
    fn reach_as(
        &self,
        pid: Pid,
        name: &str,
        process_name: Option<&str>,
        context: &FrameContext,
        entry: Option<&HoldEntry<'_>>,
    ) -> Reach {
        // A process's re-arrival is told by the holder's pid; a helper checkpoint's by its runner.
        let rearrival = entry.is_none_or(|e| e.rearrival);
        // Parallel mode without a script (ADR-011 A.1: an unscripted checkpoint is a no-op
        // there, save the bookkeeping): the arrival and the pass go to this worker's own log.
        // The arrival is recorded before the awaiters are counted and `await:` counts itself
        // before it looks for the arrival, both sequentially consistent: either the awaiter sees
        // this arrival, or this pass sees the awaiter and takes the lock to wake it.
        if !self.is_reference()
            && !self.script_installed.load(Ordering::SeqCst)
            && self.pass_unscripted(name)
        {
            return Reach::Proceed;
        }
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
                    checkpoint.occurrence().is_some(),
                )
            })
        });
        // An occurrence-qualified binding (ADR-018 I) binds one arrival of its role: the holding
        // process's re-arrival (a re-executed primitive) is not a new one, every other arrival
        // of the role is counted, and only the n-th is bound — the others are unconstrained. A
        // helper checkpoint's arrival is a re-arrival only when its runner says so: another
        // attempt of the owner arriving while the owner holds the name is a new arrival.
        let state_ref = &mut *state;
        let declared = declared.filter(|&(_, _, counted)| {
            !counted
                || (rearrival && state_ref.holders.get(name) == Some(&pid))
                || state_ref
                    .script
                    .as_mut()
                    .is_some_and(|installed| installed.progress.count_arrival(name))
        });
        let Some((pin, index, counted)) = declared else {
            // Unconstrained (rule 3): a seeded decision point in reference mode when another
            // process could run instead (rule 4).
            self.record_pass(&mut state, name);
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
                    if counted {
                        // The bound arrival has passed: the role's later arrivals, this
                        // process's included, are new ones, counted and unconstrained.
                        state.holders.remove(name);
                    }
                    self.record_pass(&mut state, name);
                    Reach::Proceed
                } else {
                    // A held process re-arrives listed already; another attempt of an owner
                    // whose earlier attempt holds the name is held too, under an entry of its
                    // own (ADR-022 F.4) — as is a helper's re-arrival that finds the name held
                    // again, whose earlier entry the release took off the list. A holder whose
                    // cancellation withdrew its entry and that arrives again from an `ensure:`
                    // block is listed again (slice WS-K29, `withdraw_checkpoint_waits`).
                    if let Some(hold) = entry {
                        let made = self.new_level0_hold(hold);
                        state.held.push((made, name.to_owned()));
                    } else if !state.held.iter().any(|(p, n)| *p == pid && n == name) {
                        state.held.push((pid, name.to_owned()));
                    }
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
                        // A bound occurrence that proceeds at once is spent; a later arrival of
                        // the same process is a new one (ADR-018 I).
                        if !counted {
                            state.holders.insert(name.to_owned(), pid);
                        }
                        self.record_pass(&mut state, name);
                        self.release(&mut state, name);
                        Reach::Proceed
                    }
                    Ok(Arrival { proceed: false }) => {
                        state.holders.insert(name.to_owned(), pid);
                        // ADR-022 F.4 (slice WS-L1.2): a held helper checkpoint lists the
                        // attempt's hold entry, which the release wakes, not the owner.
                        let held = match entry {
                            Some(hold) => self.new_level0_hold(hold),
                            None => pid,
                        };
                        state.held.push((held, name.to_owned()));
                        self.release(&mut state, name);
                        Reach::Hold(id)
                    }
                    Err(error) => Reach::Error(error.to_string()),
                }
            }
        }
    }

    /// A runtime-internal checkpoint that never holds (ADR-018 I): `pid`, a process named
    /// `process_name` in frame `context`, arrives at `name` and passes at once — a mandatory
    /// return's `#leaseReturned`, recorded by the settlement once the holder's leases returned
    /// and before its outcome becomes visible, when the settled process can no longer park. The
    /// arrival is recorded and released as [`reach`](Self::reach) records a pass; a script may
    /// order other processes after it, but whatever it orders before it does not hold it. Never
    /// a seeded decision point (a settlement does not yield). It allocates no heap object; the
    /// checkpoint bookkeeping's own tables grow only with new names. `Err` with the message of a
    /// script error — another process at a consumed name, a frame-context mismatch — for the
    /// caller to report; nothing holds either way.
    pub fn pass(
        &self,
        pid: Pid,
        name: &str,
        process_name: Option<&str>,
        context: &FrameContext,
    ) -> Result<(), String> {
        if !self.is_reference()
            && !self.script_installed.load(Ordering::SeqCst)
            && self.pass_unscripted(name)
        {
            return Ok(());
        }
        let mut state = lock(&self.checkpoints);
        let declared = state.script.as_ref().and_then(|installed| {
            let checkpoint = installed.progress.validated().checkpoint(name)?;
            let role_matches = checkpoint
                .role()
                .is_none_or(|role| process_name == Some(role));
            role_matches.then(|| {
                (
                    checkpoint.context().map(str::to_owned),
                    checkpoint.occurrence().is_some(),
                )
            })
        });
        let state_ref = &mut *state;
        let declared = declared.filter(|&(_, counted)| {
            !counted
                || state_ref
                    .script
                    .as_mut()
                    .is_some_and(|installed| installed.progress.count_arrival(name))
        });
        let Some((pin, counted)) = declared else {
            self.record_pass(&mut state, name);
            self.release(&mut state, name);
            return Ok(());
        };
        if let Some(pin) = pin
            && !context.matches(&pin)
        {
            return Err(format!(
                "checkpoint #{name} reached in {} {} instead of {pin}",
                context.kind, context.selector
            ));
        }
        if state.holders.get(name).is_some_and(|&holder| holder != pid) {
            return Err(format!(
                "checkpoint #{name} was already reached by another process"
            ));
        }
        if let Some(installed) = state.script.as_mut()
            && let Err(error) = installed.progress.arrive(name)
        {
            return Err(error.to_string());
        }
        if !counted {
            state.holders.insert(name.to_owned(), pid);
        }
        self.record_pass(&mut state, name);
        self.release(&mut state, name);
        Ok(())
    }

    /// `Checkpoint await:`: proceeds once `name` has been arrived at by anyone since the last
    /// clear, holds otherwise; records nothing.
    pub fn await_checkpoint(&self, pid: Pid, name: &str) -> Reach {
        let mut state = lock(&self.checkpoints);
        let registered = state.awaiters.iter().any(|(p, n)| *p == pid && n == name);
        // Counted before the arrival is looked for (see `reach`).
        if !registered {
            self.awaiting.fetch_add(1, Ordering::SeqCst);
        }
        if self.has_arrived(&state, name) {
            if registered {
                state.awaiters.retain(|(p, n)| !(*p == pid && n == name));
            }
            self.awaiting.fetch_sub(1, Ordering::SeqCst);
            return Reach::Proceed;
        }
        let id = state
            .script
            .as_ref()
            .and_then(|s| s.progress.validated().index_of(name))
            .map_or(AWAIT_UNDECLARED, |i| CheckpointId(i as u16));
        if !registered {
            state.awaiters.push((pid, name.to_owned()));
        }
        Reach::Hold(id)
    }

    /// Withdraws `pid` from the checkpoints it waits at (ADR-011 A.1, B.2, B.4; slice WS-K29): a
    /// cancellation is being delivered to it where a wait resumes, so the wait is left unperformed
    /// and the process arrives nowhere again — or its join goes on past a hold at
    /// `#scopeJoinParked` without arriving there again (ADR-018 E.5, ADR-020 D.1). Its hold-list
    /// entry goes — a held process is listed
    /// for the one hold it parked at —, and so does its registration among the awaiters, with its
    /// count: before this a release woke it out of whatever it waited for next, the deadlock
    /// report named the hold or the await it had left, and a counted awaiter kept parallel mode's
    /// every unscripted pass on the checkpoint lock. The arrival stays recorded (the script's
    /// progress and the name's holder): should the process arrive at the name again — from an
    /// `ensure:` block — it is the holder's re-arrival, held until the release and listed again
    /// ([`reach`](Self::reach)). A helper's hold entry is never `pid`: the entry of an attempt
    /// its owner's cancellation abandoned is retired at its release's pick, its token stale
    /// (ADR-022 C.8, F.4). While a script is installed or any process awaits a checkpoint, the
    /// checkpoints' lock once; without either, two loads.
    pub fn withdraw_checkpoint_waits(&self, pid: Pid) {
        if !self.script_installed.load(Ordering::SeqCst)
            && self.awaiting.load(Ordering::SeqCst) == 0
        {
            return;
        }
        let mut state = lock(&self.checkpoints);
        state.held.retain(|(held, _)| *held != pid);
        let awaiters = state.awaiters.len();
        state.awaiters.retain(|(awaiter, _)| *awaiter != pid);
        let gone = awaiters - state.awaiters.len();
        if gone > 0 {
            self.awaiting.fetch_sub(gone, Ordering::SeqCst);
        }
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
        state.installs += 1;
        let serial = state.installs;
        state.script = Some(Installed {
            name: name.to_owned(),
            progress: script.into_progress(),
            serial,
        });
        self.clear_parallel();
        // A script's run is a trace being recorded (ADR-021 E.4 d).
        self.trace_recording.store(true, Ordering::Relaxed);
        self.script_installed.store(true, Ordering::SeqCst);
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
        self.awaiting.fetch_sub(awaiters.len(), Ordering::SeqCst);
        self.script_installed.store(false, Ordering::SeqCst);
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
        let trace = if self.is_reference() {
            state.trace.merged()
        } else {
            // The workers' logs merged in the order the passes happened, the newest
            // `TRACE_LIMIT` of each budget (`TraceRings`).
            let (mut program, mut level0) = (Vec::new(), Vec::new());
            for log in self.pass_logs.iter() {
                let log = lock(log);
                program.extend(log.passes.program.iter().cloned());
                level0.extend(log.passes.level0.iter().cloned());
            }
            merge_by_key(newest_by_key(program), newest_by_key(level0))
        };
        ScriptStatus {
            installed,
            complete,
            remaining,
            trace,
        }
    }

    /// Forgets the pass trace and the arrivals (the host does this before every test), and
    /// records the trace from now on (ADR-021 E.4 d: in parallel mode a pass trace is recorded
    /// once a host or a script asked for one, `Scheduler::trace_recording`).
    pub fn clear_trace(&self) {
        let mut state = lock(&self.checkpoints);
        state.trace.clear();
        state.arrived.clear();
        self.clear_parallel();
        self.trace_recording.store(true, Ordering::Relaxed);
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

    /// The installed script's serial number — each install counts one more from 1 —, or `None`
    /// without a script (`scheduleInstalled`; slice WS-MC2, ADR-035 E.3): which script is
    /// installed, as the image's test runner compares it before and after a test.
    pub fn installed_serial(&self) -> Option<u64> {
        lock(&self.checkpoints)
            .script
            .as_ref()
            .map(|installed| installed.serial)
    }

    /// Whether `pid` still holds at the declared checkpoint `id` (the id `reach` answered with its
    /// `Reach::Hold`; ADR-011 A.1): the hold list names `pid` at that checkpoint, an entry that a
    /// release and an uninstall remove before they wake its process, and the next install
    /// clears. The executor asks before it resumes a settlement parked at a hold (C.3; slice
    /// WS-K28) and before the step of any other process it held (slice WS-WK; a request ends that
    /// hold), because any wake but the release — a moot wake left for a park in parallel mode
    /// ([`wake`]), a cancellation request — makes such a process runnable while its hold still
    /// stands. Only the hold's own checkpoint counts (the WS-K28 review's m1): a process cancelled
    /// while held elsewhere kept that entry until slice WS-K29 withdrew it at the cancellation's
    /// delivery ([`withdraw_checkpoint_waits`](Self::withdraw_checkpoint_waits)), and its later
    /// settlement hold must not wait for that checkpoint's release either way. A helper's hold
    /// entry is never `pid`.
    ///
    /// [`wake`]: Self::wake
    pub fn holds_at_checkpoint(&self, pid: Pid, id: CheckpointId) -> bool {
        if !self.script_installed.load(Ordering::SeqCst) {
            return false;
        }
        let state = lock(&self.checkpoints);
        let Some(installed) = &state.script else {
            return false;
        };
        let script = installed.progress.validated();
        state.held.iter().any(|(held, name)| {
            *held == pid
                && script.index_of(name).map(|index| {
                    // `reach_as`'s id of a declared name.
                    CheckpointId(index.min(usize::from(u16::MAX - 1)) as u16)
                }) == Some(id)
        })
    }

    /// Whether a script is installed, without the checkpoint lock: one load, for a hot path that
    /// takes a different course under a script (ADR-020 D.1 as amended, slice WS-A11.2: a family
    /// member establishes itself only while none is, so that every `#childEstablished` a script
    /// may hold is the owner's arrival).
    pub fn script_installed(&self) -> bool {
        self.script_installed.load(Ordering::SeqCst)
    }

    // --- the workers' runs (ADR-022 L.5 as amended by D43; slice WS-E9.2) ---
    //
    // WS-E9.2's functions of this file (ADR-022 L.7: the drivers' functions above are WS-A12's,
    // the helper entry's WS-L's): each worker publishes the process it runs, read by the
    // diagnostics only — `RuntimeDiagnostics workers` and the Workers column of
    // `RuntimeDiagnostics processes` (§31: physical workers by number, never which runs what).

    /// The run records of `workers` worker threads (at least one: reference mode's worker).
    fn runs_for(workers: usize) -> Box<[WorkerRun]> {
        (0..workers.max(1)).map(|_| WorkerRun::default()).collect()
    }

    /// Publishes that `worker` runs the process `pid` from now on (ADR-022 L.5 as amended by D43;
    /// slice WS-E9.2) — a speculative attempt's shell, under its owner's pid, when `shell` —: one
    /// relaxed store into the worker's own line, which no scheduling decision reads. The executor
    /// publishes at the start of every run of a process and clears at its end
    /// ([`clear_run`](Self::clear_run)); a worker outside the scheduler's range (a test's
    /// executor over a heap of its own) publishes nothing.
    #[inline]
    pub fn publish_run(&self, worker: WorkerId, pid: u64, shell: bool) {
        if let Some(run) = self.runs.get(worker.0 as usize) {
            let mark = if shell { RUN_SHELL } else { 0 };
            run.word.store(pid | mark, Ordering::Relaxed);
        }
    }

    // --- a transaction that runs alone (§16.8.2; `mt_authority::precedence`) ---

    /// `worker` has picked something and is about to run it. Before it looks whether a transaction
    /// runs alone (`Precedence::pauses_ordered`): the transaction writes that state and then reads
    /// this word, so one of the two sees the other.
    ///
    /// What waits in its deque meanwhile may have woken nobody, or somebody who came too early: a
    /// process that was requeued alone, since this worker was to run it next; one that came with
    /// others from another queue; one that a spawn handed to this worker as it polled. So a worker
    /// in its long sleep is woken for it. One load of the own deque's length where nothing waits.
    #[inline]
    pub fn begin_run(&self, worker: WorkerId) {
        let w = worker.0 as usize;
        if let Some(run) = self.runs.get(w) {
            let word = run.turn.load(Ordering::Relaxed);
            run.turn.store(runs_after(word), Ordering::SeqCst);
        }
        if let Some(deque) = self.deques.get(w)
            && deque.queue.len() > 0
            && self.idle.asleep(deque.pool).load(Ordering::SeqCst) > 0
        {
            self.wake_one(deque.pool, Some(w));
        }
    }

    /// `worker` goes on with more than the end of its run after a call that
    /// [`come_back`](Self::come_back) found a transaction running alone, so that it still counts as
    /// away: it counts as running from here on. One relaxed load otherwise.
    #[inline]
    pub fn run_on(&self, worker: WorkerId) {
        if let Some(run) = self.runs.get(worker.0 as usize)
            && run.turn.load(Ordering::Relaxed) & TURN == AWAY
        {
            self.begin_run(worker);
        }
    }

    /// `worker` has ended what it ran: whoever sees it finds all the run wrote.
    #[inline]
    pub fn rest(&self, worker: WorkerId) {
        if let Some(run) = self.runs.get(worker.0 as usize) {
            let word = run.turn.load(Ordering::Relaxed);
            run.turn.store(word & !TURN, Ordering::Release);
        }
    }

    /// `worker` enters a call that may wait in the operating system: it counts as at rest until
    /// [`come_back`](Self::come_back), which takes what this answers: whether it was in a run.
    pub fn go_away(&self, worker: WorkerId) -> bool {
        self.runs.get(worker.0 as usize).is_some_and(|run| {
            let word = run.turn.load(Ordering::Relaxed);
            run.turn.store((word & !TURN) | AWAY, Ordering::SeqCst);
            word & TURN != 0
        })
    }

    /// `worker` is back from such a call.
    pub fn come_back(&self, worker: WorkerId, ran: bool) {
        if let Some(run) = self.runs.get(worker.0 as usize) {
            let word = run.turn.load(Ordering::Relaxed);
            let word = if ran { runs_after(word) } else { word & !TURN };
            run.turn.store(word, Ordering::SeqCst);
        }
    }

    /// The words `turn` of every worker but `worker`.
    fn other_turns(&self, worker: WorkerId) -> impl Iterator<Item = u64> + '_ {
        self.runs
            .iter()
            .enumerate()
            .filter(move |&(w, _)| w != worker.0 as usize)
            .map(|(_, run)| run.turn.load(Ordering::SeqCst))
    }

    /// Whether every worker but `worker` runs nothing or is in a call that may wait in the
    /// operating system.
    pub fn others_rest(&self, worker: WorkerId) -> bool {
        self.other_turns(worker).all(|word| word & TURN != RUNS)
    }

    /// Whether there was a moment during this call in which no other worker ran anything and
    /// nothing could run, asked by `worker`, which runs nothing itself (§16.8.2). A process in a
    /// call that may wait in the operating system counts as one that cannot run, and so does what
    /// is set aside ([`put_aside`](Self::put_aside)).
    ///
    /// The queues and the workers' words are not one observation: a worker takes a process out of a
    /// queue before it publishes the run, and queues one again before it publishes the end. So the
    /// words are read twice. If none says that its worker runs and none has changed, no run began
    /// or ended in between, and nothing that could run at the first reading has parked since. What
    /// was on its way out of a queue all that time shows in its slot, `Runnable` or `Running`, as
    /// it does for [`deadlock_report`](Self::deadlock_report). That one looks again in a stopped
    /// world; a stop would wait here for a worker in a call of the host.
    pub fn nothing_can_run(&self, worker: WorkerId) -> bool {
        if self.runnable_count() > 0 {
            return false;
        }
        if self.is_reference() {
            return true;
        }
        #[cfg(test)]
        pause(Pause::QueuesRead);
        let turns: Vec<u64> = self.other_turns(worker).collect();
        if turns.iter().any(|word| word & TURN == RUNS) {
            return false;
        }
        #[cfg(test)]
        pause(Pause::TurnsRead);
        !self.any_can_run() && self.other_turns(worker).eq(turns)
    }

    /// Whether a queue holds anything, or a slot or a count shows something on its way into or out
    /// of one: [`nothing_can_run`](Self::nothing_can_run) between its two readings.
    fn any_can_run(&self) -> bool {
        if self.runnable_count() > 0 {
            return true;
        }
        let aside = lock(&self.aside).clone();
        // A live driver is queued, stepped or set aside; so is a live helper entry, or it is held.
        let drivers = lock(&self.drivers)
            .values()
            .flatten()
            .any(|driver| !aside.contains(driver));
        let helpers = self.helpers.load(Ordering::Acquire);
        let still = self.held_helpers.load(Ordering::Acquire)
            + aside.iter().filter(|&&id| Self::is_helper(id)).count();
        if drivers || helpers > still {
            return true;
        }
        let away: Vec<u64> = self
            .runs
            .iter()
            .filter(|run| run.turn.load(Ordering::SeqCst) & TURN == AWAY)
            .map(|run| run.word.load(Ordering::Relaxed))
            .collect();
        self.pids().into_iter().any(|pid| {
            self.slot(pid).is_some_and(|slot| match slot.state() {
                SlotState::Runnable => !aside.contains(&pid),
                SlotState::Running => !away.contains(&pid.0),
                SlotState::Waiting | SlotState::Terminal => false,
            })
        })
    }

    /// Sets aside the entry `id` that a worker has just picked, a process, a driver or a helper
    /// entry, as long as `alone` answers that a transaction runs alone; whether it did. It stays
    /// `Runnable`, in no queue, until [`take_back`](Self::take_back). `alone` is asked under the
    /// list's lock, which `take_back` takes after the state has changed, so none is left behind.
    pub fn put_aside(&self, id: Pid, alone: impl FnOnce() -> bool) -> bool {
        let mut aside = lock(&self.aside);
        if !alone() {
            return false;
        }
        if let Some(slot) = self.slot(id) {
            slot.set_state(SlotState::Runnable);
        }
        aside.push(id);
        true
    }

    /// Queues what [`put_aside`](Self::put_aside) set aside, in the order it was picked. Allocates
    /// nothing: the bands have room for every live process.
    pub fn take_back(&self) {
        let aside = std::mem::take(&mut *lock(&self.aside));
        for &id in &aside {
            if let Some(slot) = self.slot(id) {
                self.push_slot(id, &slot, true);
            }
        }
    }

    /// Publishes that `worker` runs nothing any more (the end of a run; slice WS-E9.2).
    #[inline]
    pub fn clear_run(&self, worker: WorkerId) {
        if let Some(run) = self.runs.get(worker.0 as usize) {
            run.word.store(0, Ordering::Relaxed);
        }
    }

    /// Publishes, as `worker` parks at a safepoint with the process it runs, that process's
    /// `Process` object and steps (slice WS-E9.2) — a shell's when `shell`: its owner's object
    /// (L1.1's departure 1) with the shell's own steps —, for the leader of a world stop, which
    /// reads them while the worker stays parked: the worker's release of its parked state orders
    /// these stores before the leader's reads, and no collection moves the object inside a
    /// quiescence round. One that moves it in a round between two that the worker parks through
    /// without running ([`Heap::safepoint_between`](mt_heap::Heap::safepoint_between)) changes the
    /// published word with it: it is a root ([`trace_roots`](Self::trace_roots)).
    /// [`clear_parked`](Self::clear_parked) withdraws it when the worker resumes.
    pub fn publish_parked(&self, worker: WorkerId, object: Oop, steps: u64, shell: bool) {
        if let Some(run) = self.runs.get(worker.0 as usize) {
            run.steps.store(steps, Ordering::Relaxed);
            run.parked_shell.store(shell, Ordering::Relaxed);
            run.object.store(object.raw(), Ordering::Relaxed);
        }
    }

    /// Withdraws what [`publish_parked`](Self::publish_parked) published (the worker resumed).
    pub fn clear_parked(&self, worker: WorkerId) {
        if let Some(run) = self.runs.get(worker.0 as usize) {
            run.object.store(Oop::NULL.raw(), Ordering::Relaxed);
        }
    }

    /// Every worker's published run, in worker order (slice WS-E9.2): relaxed reads, a snapshot
    /// as approximate as every diagnostic; the parked objects are valid only inside a world stop.
    pub fn worker_runs(&self) -> Vec<WorkerRunInfo> {
        self.runs
            .iter()
            .enumerate()
            .map(|(w, run)| {
                let word = run.word.load(Ordering::Relaxed);
                let pid = word & !RUN_SHELL;
                WorkerRunInfo {
                    pool: self.pool_of_worker(WorkerId(w as u32)),
                    pid: (pid != 0).then_some(Pid(pid)),
                    shell: word & RUN_SHELL != 0,
                    object: Oop::from_raw(run.object.load(Ordering::Relaxed)),
                    steps: run.steps.load(Ordering::Relaxed),
                    parked_shell: run.parked_shell.load(Ordering::Relaxed),
                }
            })
            .collect()
    }

    /// Whether a worker other than `worker` publishes a run now (slice WS-E9.2): the diagnostics
    /// stop the world to name what the others run only when one runs something.
    pub fn others_running(&self, worker: WorkerId) -> bool {
        self.runs
            .iter()
            .enumerate()
            .any(|(w, run)| w != worker.0 as usize && run.word.load(Ordering::Relaxed) != 0)
    }

    /// The workers of each pool the scheduler has, counted (ADR-021 D.7, ADR-022 J row 9; slice
    /// WS-E9.2): the threads, the busy ones (a published run), those running a speculative
    /// attempt, and the idle ones polling for work or asleep — counts only. Reference mode's one
    /// worker is the default pool's; a secondary pool it also serves counts no worker of its own.
    pub fn worker_counts(&self) -> Vec<PoolWorkers> {
        let runs = self.worker_runs();
        let count = |range: std::ops::Range<usize>, f: &dyn Fn(&WorkerRunInfo) -> bool| {
            runs[range.start.min(runs.len())..range.end.min(runs.len())]
                .iter()
                .filter(|run| f(run))
                .count() as u32
        };
        let mut pools = vec![PoolId::DEFAULT];
        if self.secondary {
            pools.push(PoolId::SECONDARY);
        }
        pools
            .into_iter()
            .map(|pool| {
                let range = if self.is_reference() {
                    if pool == PoolId::DEFAULT { 0..1 } else { 0..0 }
                } else {
                    self.pool_range(pool)
                };
                let (spinning, sleeping) = if self.is_reference() {
                    (0, 0)
                } else {
                    (
                        self.idle.spinners(pool).load(Ordering::Relaxed) as u32,
                        range
                            .clone()
                            .filter(|&w| self.idle.sleeping[w].load(Ordering::Relaxed))
                            .count() as u32,
                    )
                };
                PoolWorkers {
                    pool,
                    workers: range.len() as u32,
                    busy: count(range.clone(), &|run| run.pid.is_some()),
                    attempts: count(range, &|run| run.pid.is_some() && run.shell),
                    spinning,
                    sleeping,
                }
            })
            .collect()
    }

    // --- diagnostics ---

    /// The wait edge of every parked process (§31.1; ADR-017 F.2): its pid, what it waits on
    /// and the actor whose turn it runs, if any, in pid order. A process a worker runs has no
    /// edge; the caller runs inside a world stop under the parallel executor, so the edges form
    /// one consistent snapshot.
    pub fn wait_edges(&self) -> Vec<(Pid, WaitReason, Option<mt_core::ActorId>)> {
        let mut pids = self.pids();
        pids.sort_unstable_by_key(|p| p.0);
        pids.into_iter()
            .filter_map(|pid| {
                let slot = self.slot(pid)?;
                if slot.state() != SlotState::Waiting {
                    return None;
                }
                let process = lock(&slot.process);
                let process = process.as_deref()?;
                let reason = process.wait_edge?;
                Some((pid, reason, process.turn.map(|t| t.actor)))
            })
            .collect()
    }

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
                    pool: slot.pool(),
                })
            })
            .collect()
    }

    /// The `deadlock: parked at #x waiting for #y` report (ADR-011 A.1) when nothing is
    /// runnable, no service or timer wait is pending and a process is parked; `None`
    /// otherwise.
    ///
    /// A service completion may be handed over while this runs, under either executor: the
    /// threads of the blocking-service pool (§27.1) are never stopped. The operation stays
    /// pending until its process is queued ([`service_completed`](Self::service_completed)),
    /// and the services are read before the run queues, so no handover escapes both reads —
    /// read the other way round, a handover that queued its process after the first read and
    /// left the services before the second was seen by neither (WS-K4; ADR-011 A.1–A.2, notes
    /// "WS-K4"). On Windows the timer thread hands over fired timers the same way (ADR-026 B.4):
    /// a timer it has taken stays pending until its process is queued, and the timers are read
    /// before the run queues too.
    pub fn deadlock_report(&self) -> Option<String> {
        self.deadlock_report_in_words(&|_| None)
    }

    /// As [`deadlock_report`](Self::deadlock_report), where `words` may say for a process that
    /// waits for a change (`WaitReason::Change`) what it waits for, read from its own stack with
    /// the heap at hand, such as "an element of a SharedQueue".
    pub fn deadlock_report_in_words(
        &self,
        words: &dyn Fn(&Process) -> Option<String>,
    ) -> Option<String> {
        // On Windows the timer thread hands a fired timer over from a thread of its own, as the
        // pool's threads hand over completions (ADR-026 B.4): the timer stays pending until its
        // process is queued (`pending_timers`), so the timers too are read before the run queues.
        #[cfg(windows)]
        let pending =
            self.pending_services() > 0 || self.pending_timers() > 0 || self.runnable_count() > 0;
        #[cfg(not(windows))]
        let pending =
            self.pending_services() > 0 || self.runnable_count() > 0 || self.pending_timers() > 0;
        if pending {
            return None;
        }
        // A live driver of a structured operation (ADR-018 G.1) is queued or stepping: it may be
        // materialising an invocation — whose process has no slot yet — across a GC point or a
        // world stop (a sequential lending of shared storage, B.5), where a confirming check
        // would see every process parked. It retires once nothing is ready, so while one lives
        // progress is possible (WS-F3.6).
        if !lock(&self.drivers).is_empty() {
            return None;
        }
        // A live helper entry of restricted Level 0 (ADR-022 C.3, H.1) is queued, or a worker
        // runs its attempt's shell, for which its owner may wait on `#level0`: progress is
        // possible while one lives (none without `--level0`) — but for a hold's entry parked in
        // the hold list, which only a release moves, as a held process is (F.4; slice WS-L1.2).
        if self.helpers.load(Ordering::Acquire) > self.held_helpers.load(Ordering::Acquire) {
            return None;
        }
        // Parallel mode: a worker on its way into or out of a queue is not visible in the
        // queues' lengths, but its slot says `Runnable` or `Running` (checked per slot below).
        let state = lock(&self.checkpoints);
        let mut parts = Vec::new();
        for pid in self.pids() {
            let Some(slot) = self.slot(pid) else {
                continue;
            };
            match slot.state() {
                SlotState::Waiting => {}
                // Parallel mode (ADR-011 A.2): another worker is stepping it, or it sits in a
                // queue, so progress is possible. The reference worker asks between steps, when
                // only a completion's wake from the blocking-service pool changes a slot — and
                // its operation stays pending until the process is queued (WS-K4) —, so with the
                // services and the run queue read empty no slot is `Runnable` or `Running`, and
                // this skips the settled ones.
                SlotState::Running | SlotState::Runnable if !self.is_reference() => return None,
                _ => continue,
            }
            let (reason, change) = {
                let process = lock(&slot.process);
                let reason = process.as_deref().and_then(|p| p.wait_edge);
                let change = (reason == Some(WaitReason::Change))
                    .then(|| process.as_deref().and_then(words))
                    .flatten();
                (reason, change)
            };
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
                // ADR-032 E.11.4 part 2 (slice WS-LS2): a low-space wait waits for allocation
                // alone, no pending service.
                Some(WaitReason::LowSpace) => {
                    format!("process {} waiting for low space", pid.0)
                }
                Some(WaitReason::Change) => {
                    let what = change.as_deref().unwrap_or("a change of a shared storage");
                    format!("process {} waiting for {what}", pid.0)
                }
                Some(other) => {
                    let kind = other.kind();
                    let article = if kind.starts_with(['a', 'e', 'i', 'o', 'u']) {
                        "an"
                    } else {
                        "a"
                    };
                    format!("process {} waiting on {article} {kind}", pid.0)
                }
                None => format!("process {} parked", pid.0),
            };
            parts.push(part);
        }
        if parts.is_empty() {
            return None;
        }
        // ADR-022 F.4 (slice WS-L1.2): the attempts held at a helper checkpoint, by their owners —
        // what an owner waiting on `#level0` waits for.
        for (entry, name) in state.held.iter().filter(|(id, _)| Self::is_helper(*id)) {
            let Some(owner) = self.helper_of(*entry).map(|reference| reference.pid) else {
                continue;
            };
            let pending = state
                .script
                .as_ref()
                .map(|s| s.progress.pending_predecessors(name))
                .unwrap_or_default();
            parts.push(if pending.is_empty() {
                format!("an attempt of process {owner} held at #{name}")
            } else {
                format!(
                    "an attempt of process {owner} held at #{name} waiting for #{}",
                    pending.join(", #")
                )
            });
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
    /// worker's root), and the objects that parked workers have published
    /// ([`publish_parked`](Self::publish_parked)): a worker that waits at the gate of a clean stop
    /// (§28.3) parks through several rounds, and a leader after a collecting one reads them too.
    pub fn trace_roots(&self, visit: mt_heap::Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        for run in &self.runs {
            let was = Oop::from_raw(run.object.load(Ordering::Relaxed));
            let mut object = was;
            if object.is_reference() {
                visitor(&mut object);
            }
            // Only what has moved: the checks of the local space look at the roots beside workers that
            // run, and would undo what one of these publishes or withdraws meanwhile.
            if object != was {
                run.object.store(object.raw(), Ordering::Relaxed);
            }
        }
        for pid in self.pids() {
            if let Some(slot) = self.slot(pid)
                && let Some(process) = lock(&slot.process).as_deref_mut()
            {
                mt_heap::Roots::trace(process, visit, visitor);
            }
        }
    }

    /// Hands `see` every process that the scheduler holds; one that runs is its worker's. The world is stopped.
    pub fn each_parked(&self, see: &mut dyn FnMut(&mut Process)) {
        for pid in self.pids() {
            if let Some(slot) = self.slot(pid)
                && let Some(process) = lock(&slot.process).as_deref_mut()
            {
                see(process);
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

/// A watched cell's publication signals its watcher through its session's scheduler (slice
/// WS-K89; `mt_authority::watch`).
impl mt_authority::watch::EventSink for Scheduler {
    fn signal(&self, pid: u64) -> bool {
        self.signal_event(Pid(pid))
    }

    fn holds(&self, pid: u64) -> bool {
        self.slot(Pid(pid)).is_some()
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

    fn process(pid: u64) -> Box<Process> {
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
                let pid = sched.next_pid().expect("a pid");
                sched.spawn(process(pid), band, PoolId::DEFAULT)
            })
            .collect()
    }

    /// Picks, "runs" and requeues `rounds` times; answers the pick sequence and the quanta.
    fn run_rounds(sched: &Scheduler, rounds: usize) -> (Vec<u64>, Vec<u32>) {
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
    fn a_pid_block_is_contiguous_and_never_passes_the_limit() {
        // ADR-018 F.2: a collection's positions take pids base .. base + count in one draw.
        let sched = reference(1);
        let first = sched.next_pid().expect("a pid");
        let base = sched.next_pids(5).expect("a block");
        assert_eq!(base, first + 1);
        assert_eq!(sched.next_pid(), Some(base + 5), "the block is spent");
        sched.next_pid.store(Pid::LIMIT - 3, Ordering::Relaxed);
        assert_eq!(sched.next_pids(3), Some(Pid::LIMIT - 3), "up to the limit");
        sched.next_pid.store(Pid::LIMIT - 3, Ordering::Relaxed);
        assert_eq!(
            sched.next_pids(4),
            None,
            "never past it: a resource failure"
        );
        assert_eq!(sched.next_pids(u64::MAX), None, "never a wrap");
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
    fn drivers_are_entries_of_the_bands_that_no_reflection_lists() {
        // ADR-018 G.1: a driver is a runnable entry beside the processes — picked in turn with
        // them, FIFO within its band (fairness), helped by its operation's owner — whose id lies
        // beyond the pid space, so no pid listing, snapshot or wait chain shows it.
        let sched = reference(5);
        let scope = ScopeIdx::new(3, 1);
        let other = ScopeIdx::new(4, 1);
        let p = spawn_n(&sched, 1, 1)[0];
        assert_eq!(sched.request_drivers(scope, 2, 1, PoolId::DEFAULT), 2);
        assert_eq!(
            sched.request_drivers(scope, 2, 1, PoolId::DEFAULT),
            2,
            "only the missing ones are added"
        );
        assert_eq!(sched.request_drivers(scope, 1, 1, PoolId::DEFAULT), 2);
        let drivers = sched.drivers_of(scope);
        assert_eq!(drivers.len(), 2);
        assert!(drivers.iter().all(|&d| Scheduler::is_driver(d)));
        assert!(!Scheduler::is_driver(p));
        assert_eq!(sched.driver_scope(drivers[0]), Some(scope));
        assert_eq!(sched.driver_scope(p), None);
        assert_eq!(sched.pids(), vec![p], "drivers are not processes");
        assert_eq!(sched.snapshot().len(), 1);
        assert_eq!((sched.live_count(), sched.runnable_count()), (3, 3));
        assert_eq!(sched.pool_workers(PoolId::DEFAULT), 1, "reference mode");
        // The owner joining the operation helps one of its runnable drivers; another
        // operation's wait finds none.
        let hint = sched.helper_hint(&WaitReason::Scope(scope), |_| None);
        assert!(hint.is_some_and(|d| drivers.contains(&d)));
        assert_eq!(sched.helper_hint(&WaitReason::Scope(other), |_| None), None);
        // FIFO within the band: the process, then both drivers, then the process again.
        let first = sched.pick(WorkerId(0)).unwrap();
        assert_eq!(first, p);
        let proc_box = sched.take(p).unwrap();
        sched.requeue(p, proc_box);
        let d1 = sched.pick(WorkerId(0)).unwrap();
        assert_eq!(d1, drivers[0]);
        assert_eq!(
            sched.take(d1).map(|_| ()),
            None,
            "a driver holds no process"
        );
        sched.requeue_driver(d1);
        let d2 = sched.pick(WorkerId(0)).unwrap();
        assert_eq!(d2, drivers[1]);
        // A driver that finds nothing ready retires, unless a position became ready meanwhile.
        assert!(!sched.retire_driver(d2, scope, || true), "it claimed one");
        sched.requeue_driver(d2);
        assert_eq!(sched.pick(WorkerId(0)), Some(p));
        assert_eq!(sched.pick(WorkerId(0)), Some(d1));
        assert!(sched.retire_driver(d1, scope, || false));
        assert_eq!(sched.pick(WorkerId(0)), Some(d2));
        assert!(sched.retire_driver(d2, scope, || false));
        assert!(sched.drivers_of(scope).is_empty() && sched.driver_count() == 0);
        assert_eq!(sched.slot(d1).map(|_| ()), None, "the slot goes");
        assert_eq!(sched.live_count(), 1, "the process alone");
        assert_eq!(
            sched.request_drivers(scope, 1, 1, PoolId::DEFAULT),
            1,
            "a readiness after the last retirement requests a new one"
        );
        assert_ne!(sched.drivers_of(scope), vec![d1], "ids are never reused");
    }

    #[test]
    fn parallel_drivers_take_the_pools_worker_count() {
        // ADR-018 G.1: an operation starts with as many drivers as its pool has workers.
        let sched = Scheduler::new(Mode::Parallel { workers: 4 }).with_secondary_pool(2);
        assert_eq!(sched.pool_workers(PoolId::DEFAULT), 4);
        assert_eq!(sched.pool_workers(PoolId::SECONDARY), 2);
        let scope = ScopeIdx::new(0, 0);
        assert_eq!(sched.request_drivers(scope, 4, 1, PoolId::DEFAULT), 4);
        assert_eq!(sched.runnable_count(), 4);
        assert!(sched.pids().is_empty());
    }

    #[test]
    fn forgotten_pids_wait_for_a_retirement_batch() {
        // ADR-018 G.3: every pid forgotten is recorded once, under its shard's lock, and a batch
        // takes them all; forgetting an unknown or already forgotten pid records nothing, and a
        // terminal host process kept in its slot is not forgotten.
        let sched = reference(1);
        let pids = spawn_n(&sched, 70, 1);
        for &pid in &pids[..69] {
            let p = sched.take(pid);
            drop(p);
            sched.forget_settled(pid);
        }
        sched.forget_settled(pids[0]);
        sched.forget_settled(Pid(9999));
        sched.terminal(pids[69], None);
        assert_eq!(sched.forgotten_count(), 69);
        let mut taken = vec![1];
        assert_eq!(sched.take_forgotten(&mut taken), 69);
        taken.remove(0);
        taken.sort_unstable();
        assert_eq!(taken, pids[..69].iter().map(|p| p.0).collect::<Vec<u64>>());
        assert_eq!(sched.forgotten_count(), 0);
        assert_eq!(sched.take_forgotten(&mut taken), 0, "taken once");
        assert!(sched.slot(pids[69]).is_some(), "the host's process stays");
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
    fn a_pass_never_holds_and_releases_what_follows_it() {
        // ADR-018 I (WS-F3.6): `#leaseReturned` is passed by a settling holder, which can no
        // longer park. The pass is an arrival — recorded in the trace, consuming the declared
        // name, releasing what the script orders after it — that never holds, not even when the
        // script orders it after a name nobody has reached.
        let sched = reference(3);
        let pids = spawn_n(&sched, 3, 1);
        let (holder, owner, late) = (pids[0], pids[1], pids[2]);
        let script = ScheduleScript::new()
            .checkpoint("leaseReturned")
            .checkpoint("ownerJoined")
            .checkpoint("neverReached")
            .checkpoint("lateReturn")
            .order("leaseReturned", "ownerJoined")
            .order("neverReached", "lateReturn")
            .validate()
            .unwrap();
        sched.install_script("passes", script).unwrap();
        let ctx = FrameContext::none();
        sched.pick(WorkerId(0));
        sched.pick(WorkerId(0));
        sched.pick(WorkerId(0));
        // The owner arrives first and holds, parked as the executor would park it.
        assert_eq!(
            sched.reach(owner, "ownerJoined", None, &ctx),
            Reach::Hold(CheckpointId(1))
        );
        let p = sched.take(owner).unwrap();
        assert_eq!(
            sched.park(owner, p, WaitReason::Checkpoint(CheckpointId(1))),
            Parked::Waiting
        );
        // The holder's pass releases it and never holds itself.
        assert_eq!(sched.pass(holder, "leaseReturned", None, &ctx), Ok(()));
        assert_eq!(sched.slot(owner).unwrap().state(), SlotState::Runnable);
        assert_eq!(
            sched.reach(owner, "ownerJoined", None, &ctx),
            Reach::Proceed
        );
        // A pass ordered after a name nobody reached is recorded without holding.
        assert_eq!(sched.pass(late, "lateReturn", None, &ctx), Ok(()));
        // A second process at a consumed name is the script's error, for the caller to report.
        assert!(
            sched
                .pass(late, "leaseReturned", None, &ctx)
                .is_err_and(|e| e.contains("already reached"))
        );
        let status = sched.script_status();
        assert_eq!(status.remaining, vec!["neverReached"]);
        assert_eq!(
            status.trace,
            vec!["leaseReturned", "ownerJoined", "lateReturn"],
            "every pass is traced in pass order"
        );
        assert_eq!(sched.uninstall_script(), Some(false));
        // Without a script a pass is an unconstrained arrival.
        assert_eq!(sched.pass(holder, "leaseReturned", None, &ctx), Ok(()));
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
    fn occurrence_bindings_hold_only_the_nth_arrival_of_the_role() {
        // ADR-018 I: the second turn of 'A' at #turn holds until #release; the role's other
        // turns, another role and the holder's own later arrivals pass unconstrained.
        let sched = reference(3);
        let pids = spawn_n(&sched, 5, 1);
        let (first, other, second, third, releaser) = (pids[0], pids[1], pids[2], pids[3], pids[4]);
        let nth = |n| std::num::NonZeroU32::new(n).unwrap();
        let script = ScheduleScript::new()
            .checkpoint_for_occurrence("turn", Some("A".into()), nth(2))
            .checkpoint("release")
            .checkpoint_for_occurrence("callback", None, nth(2))
            .order("release", "turn")
            .validate()
            .unwrap();
        sched.install_script("secondTurn", script).unwrap();
        let ctx = FrameContext::none();
        for _ in 0..5 {
            sched.pick(WorkerId(0));
        }
        // Everything runs, so unconstrained passes never yield.
        assert_eq!(sched.reach(first, "turn", Some("A"), &ctx), Reach::Proceed);
        assert_eq!(sched.reach(other, "turn", Some("B"), &ctx), Reach::Proceed);
        assert_eq!(sched.reach(other, "turn", None, &ctx), Reach::Proceed);
        assert_eq!(
            sched.script_status().remaining,
            vec!["release", "turn", "callback"],
            "unconstrained arrivals record nothing"
        );
        // The role's second arrival is the bound one: recorded, and held for #release.
        assert_eq!(
            sched.reach(second, "turn", Some("A"), &ctx),
            Reach::Hold(CheckpointId(0))
        );
        let p = sched.take(second).unwrap();
        sched.park(second, p, WaitReason::Checkpoint(CheckpointId(0)));
        assert_eq!(
            sched.reach(second, "turn", Some("A"), &ctx),
            Reach::Hold(CheckpointId(0)),
            "the holder's re-arrival is not counted and holds again"
        );
        // A third turn passes while the second holds: no AlreadyReached.
        assert_eq!(sched.reach(third, "turn", Some("A"), &ctx), Reach::Proceed);
        assert!(
            sched
                .deadlock_report()
                .is_none_or(|r| r.contains("parked at #turn waiting for #release"))
        );
        // Without a role every process counts: the releaser's arrival is the first, the third
        // turn's the second (bound, it proceeds: nothing precedes #callback).
        assert_eq!(
            sched.reach(releaser, "callback", None, &ctx),
            Reach::Proceed
        );
        assert_eq!(
            sched.reach(third, "callback", Some("A"), &ctx),
            Reach::Proceed
        );
        assert_eq!(
            sched.reach(releaser, "callback", None, &ctx),
            Reach::Proceed,
            "a later arrival of the bound process's role is unconstrained"
        );
        assert_eq!(sched.reach(releaser, "release", None, &ctx), Reach::Proceed);
        assert_eq!(sched.slot(second).unwrap().state(), SlotState::Runnable);
        assert_eq!(sched.reach(second, "turn", Some("A"), &ctx), Reach::Proceed);
        // Spent: the same process arriving again is a new, unconstrained arrival — a seeded
        // decision point, since the released process is runnable — never a hold or an error.
        assert!(matches!(
            sched.reach(second, "turn", Some("A"), &ctx),
            Reach::Proceed | Reach::Yield
        ));
        let status = sched.script_status();
        assert!(status.complete);
        assert_eq!(
            status.trace,
            vec![
                "turn", "turn", "turn", "turn", "callback", "callback", "callback", "release",
                "turn", "turn"
            ],
            "every pass is traced, bound or not"
        );
        assert_eq!(sched.uninstall_script(), Some(true));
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
    fn a_release_between_the_look_at_a_hold_and_its_park_is_that_parks_wake() {
        // Slice WS-WK (ADR-011 B.2): the executor takes a held process that a wake for nothing
        // made runnable, finds its hold standing (`holds_at_checkpoint`) and parks it there again.
        // The release may come between the look and the park, from another worker: it takes the
        // entry off the hold list, then wakes the process, which is `Running` — remembered, so the
        // park answers it and the next look finds no hold. Under both executors, though the
        // reference one has nobody to release in between.
        for sched in [reference(3), parallel(2)] {
            sched.enter_worker(WorkerId(0));
            let ctx = FrameContext::none();
            let script = ScheduleScript::new()
                .sequence(&["late", "held"])
                .validate()
                .unwrap();
            sched.install_script("s", script).unwrap();
            let holder = sched.spawn(process(1), 1, PoolId::DEFAULT);
            let releaser = Pid(sched.next_pid().unwrap());
            assert_eq!(sched.pick(WorkerId(0)), Some(holder));
            let p = sched.take(holder).unwrap();
            let Reach::Hold(id) = sched.reach(holder, "held", None, &ctx) else {
                panic!("#held waits for #late");
            };
            assert_eq!(
                sched.park(holder, p, WaitReason::Checkpoint(id)),
                Parked::Waiting
            );
            assert!(sched.wake(holder), "a wake for nothing");
            assert_eq!(sched.pick(WorkerId(0)), Some(holder));
            let p = sched.take(holder).unwrap();
            assert_eq!(p.last_wait, Some(WaitReason::Checkpoint(id)));
            assert!(sched.holds_at_checkpoint(holder, id), "the hold stands");
            assert_eq!(sched.reach(releaser, "late", None, &ctx), Reach::Proceed);
            assert_eq!(
                sched.park(holder, p, WaitReason::Checkpoint(id)),
                Parked::WokenMeanwhile,
                "the release was lost: {:?}",
                sched.deadlock_report()
            );
            assert_eq!(sched.pick(WorkerId(0)), Some(holder), "it runs again");
            assert!(!sched.holds_at_checkpoint(holder, id), "released");
        }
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
    fn a_parallel_pass_enters_the_trace_once_a_trace_is_asked_for() {
        // ADR-021 E.4 d (slice WS-A11.2): in parallel mode an unscripted checkpoint's pass records
        // its arrival always — `await:` sees it — and enters the trace, with the clock read the
        // merged trace orders it by, only once a host or a script asked for a trace: the host's
        // `clear_trace` before every test, or an installed script. Reference mode records always.
        let sched = parallel(2);
        sched.enter_worker(WorkerId(0));
        let ctx = FrameContext::none();
        let waiter = Pid(sched.next_pid().unwrap());
        assert!(!sched.records_trace());
        assert!(sched.pass_if_unscripted("before"));
        assert_eq!(sched.reach(waiter, "beforeToo", None, &ctx), Reach::Proceed);
        assert!(sched.script_status().trace.is_empty(), "no trace asked for");
        assert_eq!(
            sched.await_checkpoint(waiter, "before"),
            Reach::Proceed,
            "the arrival is recorded all the same"
        );
        sched.clear_trace();
        assert!(sched.records_trace());
        assert!(sched.pass_if_unscripted("first"));
        assert!(sched.pass_if_unscripted("second"));
        assert_eq!(sched.script_status().trace, vec!["first", "second"]);
        // A script asks for one as well.
        let scripted = parallel(2);
        scripted.enter_worker(WorkerId(0));
        let script = ScheduleScript::new().sequence(&["x"]).validate().unwrap();
        scripted.install_script("x", script).unwrap();
        assert!(scripted.records_trace());
        assert_eq!(scripted.uninstall_script(), Some(false));
        assert!(scripted.pass_if_unscripted("after"));
        assert_eq!(scripted.script_status().trace, vec!["after"]);
        assert!(reference(1).records_trace());
    }

    #[test]
    fn level0_passes_never_evict_a_program_pass_from_the_trace() {
        // ADR-011 A.1 as amended by ADR-028 (slice WS-D9.2; slice WS-L2.1's finding 7): the trace
        // keeps two budgets, Level 0's runtime-internal checkpoints and every other name, so a
        // flood of `level0…` passes beyond TRACE_LIMIT drops the oldest of them and keeps the
        // program's passes; below the cap the trace is one ring's, pass for pass.
        let solo = reference(3);
        let p = spawn_n(&solo, 1, 1);
        solo.pick(WorkerId(0));
        let ctx = FrameContext::none();
        assert_eq!(solo.reach(p[0], "begins", None, &ctx), Reach::Proceed);
        assert_eq!(solo.reach(p[0], "level0Issued", None, &ctx), Reach::Proceed);
        assert_eq!(
            solo.reach(p[0], "atomicRetrying", None, &ctx),
            Reach::Proceed
        );
        assert_eq!(
            solo.script_status().trace,
            vec!["begins", "level0Issued", "atomicRetrying"],
            "below the cap: the passes in pass order"
        );
        for _ in 0..TRACE_LIMIT + 100 {
            assert_eq!(
                solo.reach(p[0], "level0Resolving", None, &ctx),
                Reach::Proceed
            );
        }
        assert_eq!(solo.reach(p[0], "ends", None, &ctx), Reach::Proceed);
        let trace = solo.script_status().trace;
        assert_eq!(trace.len(), TRACE_LIMIT + 3);
        assert_eq!(&trace[..2], ["begins", "atomicRetrying"]);
        assert_eq!(trace.last().map(String::as_str), Some("ends"));
        assert!(
            !trace.iter().any(|name| name == "level0Issued"),
            "the oldest level0 pass dropped"
        );
        assert_eq!(
            trace
                .iter()
                .filter(|name| name.starts_with(LEVEL0_PREFIX))
                .count(),
            TRACE_LIMIT
        );
        // Program passes beyond the cap drop the oldest program pass, as one ring did.
        for _ in 0..TRACE_LIMIT {
            assert_eq!(solo.reach(p[0], "note", None, &ctx), Reach::Proceed);
        }
        let trace = solo.script_status().trace;
        assert!(!trace.iter().any(|name| name == "begins" || name == "ends"));
        assert_eq!(trace.len(), 2 * TRACE_LIMIT);
    }

    #[test]
    fn the_parallel_trace_keeps_each_budget_across_the_workers_logs() {
        // The parallel mode's per-worker logs split by class too: the merge keeps the newest
        // TRACE_LIMIT passes of each class over every worker's log, in the order they happened.
        let sched = parallel(2);
        sched.enter_worker(WorkerId(0));
        sched.clear_trace();
        assert!(sched.pass_if_unscripted("first"));
        for _ in 0..TRACE_LIMIT + 10 {
            assert!(sched.pass_if_unscripted("level0Validated"));
        }
        assert!(sched.pass_if_unscripted("second"));
        let trace = sched.script_status().trace;
        assert_eq!(trace.len(), TRACE_LIMIT + 2);
        // The clock may read one value for two neighbouring passes, so the test asserts the
        // program passes' order, not their exact neighbours.
        let program: Vec<&str> = trace
            .iter()
            .map(String::as_str)
            .filter(|name| !name.starts_with(LEVEL0_PREFIX))
            .collect();
        assert_eq!(program, ["first", "second"]);
        assert_eq!(
            merge_by_key(
                vec![(1, Arc::from("a")), (4, Arc::from("d"))],
                vec![(2, Arc::from("level0b")), (3, Arc::from("level0c"))]
            ),
            vec!["a", "level0b", "level0c", "d"]
        );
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
        assert_eq!(sched.early_completions(), 0);
        assert_eq!(
            sched.service_completed(ServiceId(1)),
            None,
            "unknown: kept as early"
        );
        assert_eq!(
            sched.early_completions(),
            1,
            "no registration claims it: kept for good (WS-K6)"
        );
        assert_eq!(sched.slot(b).unwrap().state(), SlotState::Runnable);
        // A completion that arrives before its registration is not lost (B.3): the later
        // registration wakes the process at once (here: a pending wake for a running process).
        assert_eq!(sched.pending_services(), 0);
        sched.pick(WorkerId(0));
        let pb = sched.take(b).unwrap();
        assert_eq!(sched.service_completed(ServiceId(2)), None);
        assert_eq!(sched.early_completions(), 2);
        sched.register_service(ServiceId(2), b);
        assert_eq!(sched.pending_services(), 0, "already complete, not waiting");
        assert_eq!(
            sched.early_completions(),
            1,
            "the registration claims its early completion"
        );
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

    /// Spawns a listener and a process parked for good on a future (an evaluation's actor cycle),
    /// and parks the listener on the service operation `id`, as `manytalk serve` has them.
    fn a_listener_beside_a_stuck_process(sched: &Scheduler, id: ServiceId) -> (Pid, Pid) {
        let pids = spawn_n(sched, 2, 1);
        let (listener, stuck) = (pids[0], pids[1]);
        sched.pick(WorkerId(0));
        sched.pick(WorkerId(0));
        let p = sched.take(stuck).unwrap();
        sched.park(stuck, p, WaitReason::Future(ChildIdx::new(3, 1)));
        let p = sched.take(listener).unwrap();
        sched.register_service(id, listener);
        assert_eq!(
            sched.park(listener, p, WaitReason::Service(id)),
            Parked::Waiting
        );
        (listener, stuck)
    }

    #[test]
    fn a_completion_handed_over_to_its_process_is_never_a_deadlock() {
        // WS-K4 (§27.1; ADR-011 A.1–A.2): the blocking-service pool's thread wakes the process a
        // completion belongs to while the executor may be asking whether anything can run. Held
        // inside that wake — the slot already `Runnable`, the process not yet in a run queue —
        // the operation must still count as pending: `manytalk serve` ended on the report.
        let sched = Arc::new(reference(1));
        let (listener, stuck) = a_listener_beside_a_stuck_process(&sched, ServiceId(7));
        assert_eq!(sched.deadlock_report(), None, "the accept is pending");
        let slot = sched.slot(listener).unwrap();
        // The wake takes the slot's process lock after its transition and before its push.
        let held = lock(&slot.process);
        let completer = {
            let sched = Arc::clone(&sched);
            std::thread::spawn(move || sched.service_completed(ServiceId(7)))
        };
        let deadline = Instant::now() + Duration::from_secs(60);
        while slot.state() != SlotState::Runnable {
            assert!(
                Instant::now() < deadline,
                "the completion never woke the listener"
            );
            std::thread::yield_now();
        }
        assert_eq!(sched.runnable_count(), 0, "inside the wake: not yet queued");
        assert_eq!(
            sched.deadlock_report(),
            None,
            "a completion being handed over is still pending"
        );
        drop(held);
        assert_eq!(completer.join().unwrap(), Some(listener));
        assert_eq!(sched.pending_services(), 0);
        assert_eq!(sched.pick(WorkerId(0)), Some(listener));
        // A listener that then parks on anything but a service is in a real deadlock.
        let p = sched.take(listener).unwrap();
        sched.park(listener, p, WaitReason::Future(ChildIdx::new(5, 1)));
        assert_eq!(
            sched.deadlock_report(),
            Some(format!(
                "deadlock: process {} waiting on a future; process {} waiting on a future",
                listener.0, stuck.0
            ))
        );
    }

    #[test]
    fn completions_from_another_thread_never_look_like_a_deadlock() {
        // WS-K4: the stress form of the test above, every window at once. This thread is the
        // reference executor — it alone picks, parks and asks for the deadlock report, as
        // `Executor::run_one` does whenever nothing is runnable — and another thread completes
        // each operation the listener registers, as the blocking-service pool does (§27.1).
        // Before the fix the report came at the second round (50 runs of 50); with the
        // registration held but the run queues read before the services, between the 2nd and
        // the 1822nd (50 of 50). So at least 5000 rounds run whatever the load, then more, up to
        // 20 000, for up to 2 s (20 000 take about 0.1 s on an idle machine).
        let sched = Arc::new(reference(1));
        let (listener, _stuck) = a_listener_beside_a_stuck_process(&sched, ServiceId(1));
        let (submit, submitted) = std::sync::mpsc::channel::<u64>();
        let completer = {
            let sched = Arc::clone(&sched);
            std::thread::spawn(move || {
                for id in submitted {
                    sched.service_completed(ServiceId(id));
                }
            })
        };
        submit.send(1).unwrap();
        let (mut next, mut checks) = (2u64, 0u64);
        let started = Instant::now();
        while next <= 20_000 && (next <= 5_000 || started.elapsed() < Duration::from_secs(2)) {
            assert!(
                started.elapsed() < Duration::from_secs(120),
                "only {next} rounds in 120 s"
            );
            match sched.pick(WorkerId(0)) {
                Some(pid) => {
                    assert_eq!(pid, listener);
                    let p = sched.take(pid).unwrap();
                    let id = ServiceId(next);
                    next += 1;
                    sched.register_service(id, pid);
                    submit.send(id.0).unwrap();
                    // A completion faster than the park is a wake remembered for it (B.3).
                    sched.park(pid, p, WaitReason::Service(id));
                }
                None => {
                    checks += 1;
                    if let Some(report) = sched.deadlock_report() {
                        panic!("round {next}, check {checks}: {report}");
                    }
                }
            }
        }
        drop(submit);
        completer.join().unwrap();
        assert!(next > 5_000, "only {next} rounds ran");
    }

    /// This thread's [`PAUSE`] hook, installed until the guard is dropped (WS-K5).
    struct Paused;

    impl Paused {
        fn at(hook: impl Fn(Pause) + 'static) -> Paused {
            PAUSE.with(|slot| *slot.borrow_mut() = Some(Box::new(hook)));
            Paused
        }
    }

    impl Drop for Paused {
        fn drop(&mut self) {
            PAUSE.with(|slot| *slot.borrow_mut() = None);
        }
    }

    #[test]
    fn a_completion_that_meets_its_process_running_is_kept_for_its_park() {
        // WS-K5 (§27.1; ADR-011 B.2–B.3; decision D34): the blocking-service pool's thread
        // completes an operation while its process still runs, between the registration and the
        // park. The completion's wake finds the slot `Running`, so its transition fails, and it is
        // held there until the park has published `Waiting`; the park is held in turn, before it
        // looks at the flag, until the wake has ended. Before the fix the wake then read
        // `Waiting`, took itself for a moot wake and cleared the flag: the park found no wake
        // remembered and the process waited for ever on a completed operation — a hang, not a
        // deadlock report, its wait edge being a service. The completion's wake now leaves the
        // flag for the park.
        let sched = Arc::new(reference(1));
        let pid = spawn_n(&sched, 1, 1)[0];
        assert_eq!(sched.pick(WorkerId(0)), Some(pid));
        let p = sched.take(pid).unwrap();
        let id = ServiceId(5);
        sched.register_service(id, pid);
        let limit = Duration::from_secs(60);
        let (met, wake_met) = std::sync::mpsc::channel::<SlotState>();
        let (published, park_published) = std::sync::mpsc::channel::<()>();
        let (ended, wake_ended) = std::sync::mpsc::channel::<()>();
        let completer = {
            let sched = Arc::clone(&sched);
            let slot = sched.slot(pid).unwrap();
            std::thread::spawn(move || {
                let _held = Paused::at(move |at| {
                    if at == Pause::WakeMissed {
                        met.send(slot.state()).unwrap();
                        park_published
                            .recv_timeout(limit)
                            .expect("the park published `Waiting`");
                    }
                });
                let woke = sched.service_completed(id);
                ended.send(()).unwrap();
                woke
            })
        };
        assert_eq!(
            wake_met.recv_timeout(limit),
            Ok(SlotState::Running),
            "the completion's wake meets its process running"
        );
        let parked = {
            let _held = Paused::at(move |at| {
                if at == Pause::ParkPublished {
                    published.send(()).unwrap();
                    wake_ended
                        .recv_timeout(limit)
                        .expect("the wake ends inside the park");
                }
            });
            sched.park(pid, p, WaitReason::Service(id))
        };
        assert_eq!(completer.join().unwrap(), Some(pid));
        assert_eq!(
            parked,
            Parked::WokenMeanwhile,
            "the completion's wake is kept for the park, not lost"
        );
        assert_eq!(sched.pending_services(), 0);
        assert_eq!(sched.pick(WorkerId(0)), Some(pid), "the process runs again");
        assert_eq!(
            sched.with_process(pid, |p| p.last_wait),
            Some(Some(WaitReason::Service(id))),
            "and its re-executed primitive takes the completion"
        );
    }

    #[test]
    fn a_late_look_of_a_park_leaves_the_wake_remembered_for_the_next_park() {
        // WS-MW (ADR-011 B.2): worker 0 publishes a park on a first future and is held before it
        // looks at the flag, as a descheduled thread is. The first future's settlement ends that
        // park, worker 1 picks the process, and it registers at a second future, which settles
        // while the process still runs: the wake is remembered for the park to come. Worker 0
        // goes on. Before the fix its look took the flag, then found the slot `Running`: the
        // second park found no wake remembered, and the process waited for ever on a settled
        // future — the deadlock report named it, `process 1 waiting on a future`. No wake here is
        // a moot one.
        let sched = Arc::new(parallel(2));
        let pid = sched.spawn(process(1), 1, PoolId::DEFAULT);
        let limit = Duration::from_secs(60);
        let (published, park_published) = std::sync::mpsc::channel::<()>();
        let (go, may_look) = std::sync::mpsc::channel::<()>();
        let first = {
            let sched = Arc::clone(&sched);
            std::thread::spawn(move || {
                sched.enter_worker(WorkerId(0));
                assert_eq!(sched.pick(WorkerId(0)), Some(pid));
                let p = sched.take(pid).unwrap();
                let _held = Paused::at(move |at| {
                    if at == Pause::ParkPublished {
                        published.send(()).unwrap();
                        may_look.recv_timeout(limit).expect("worker 0 goes on");
                    }
                });
                sched.park(pid, p, WaitReason::Future(ChildIdx::new(1, 1)))
            })
        };
        park_published
            .recv_timeout(limit)
            .expect("worker 0 published `Waiting`");
        sched.enter_worker(WorkerId(1));
        assert!(
            sched.wake(pid),
            "the first future's settlement ends the park"
        );
        assert_eq!(sched.pick(WorkerId(1)), Some(pid), "worker 1 runs it");
        let p = sched.take(pid).unwrap();
        assert!(!sched.wake(pid), "the second future's meets it running");
        go.send(()).unwrap();
        assert_eq!(
            first.join().unwrap(),
            Parked::Waiting,
            "the late look moves nothing"
        );
        assert_eq!(
            sched.park(pid, p, WaitReason::Future(ChildIdx::new(2, 1))),
            Parked::WokenMeanwhile,
            "the second future's wake was lost: {:?}",
            sched.deadlock_report()
        );
        assert_eq!(sched.pick(WorkerId(1)), Some(pid), "the process runs again");
        assert!(
            !sched
                .slot(pid)
                .unwrap()
                .wake_pending
                .load(Ordering::Acquire),
            "the wake is spent"
        );
        assert_eq!(sched.pick(WorkerId(1)), None, "and queued it once");
    }

    #[test]
    fn a_late_look_may_end_the_next_park_itself_and_queues_the_process_once() {
        // WS-MW: the same interleaving with worker 0 held until the second park is published,
        // before worker 1's own look. Either look may take the remembered wake; here worker 0's
        // does, and worker 1's finds the flag gone and the slot `Runnable`.
        let sched = Arc::new(parallel(2));
        let pid = sched.spawn(process(1), 1, PoolId::DEFAULT);
        let limit = Duration::from_secs(60);
        let (published, park_published) = std::sync::mpsc::channel::<()>();
        let (go, may_look) = std::sync::mpsc::channel::<()>();
        let (looked, late_look) = std::sync::mpsc::channel::<Parked>();
        let first = {
            let sched = Arc::clone(&sched);
            std::thread::spawn(move || {
                sched.enter_worker(WorkerId(0));
                assert_eq!(sched.pick(WorkerId(0)), Some(pid));
                let p = sched.take(pid).unwrap();
                let _held = Paused::at(move |at| {
                    if at == Pause::ParkPublished {
                        published.send(()).unwrap();
                        may_look.recv_timeout(limit).expect("worker 0 goes on");
                    }
                });
                let parked = sched.park(pid, p, WaitReason::Future(ChildIdx::new(1, 1)));
                looked.send(parked).unwrap();
            })
        };
        park_published
            .recv_timeout(limit)
            .expect("worker 0 published `Waiting`");
        sched.enter_worker(WorkerId(1));
        assert!(
            sched.wake(pid),
            "the first future's settlement ends the park"
        );
        assert_eq!(sched.pick(WorkerId(1)), Some(pid), "worker 1 runs it");
        let p = sched.take(pid).unwrap();
        assert!(!sched.wake(pid), "the second future's meets it running");
        let second = {
            let _held = Paused::at(move |at| {
                if at == Pause::ParkPublished {
                    go.send(()).unwrap();
                    assert_eq!(
                        late_look.recv_timeout(limit),
                        Ok(Parked::WokenMeanwhile),
                        "worker 0's look ends the second park"
                    );
                }
            });
            sched.park(pid, p, WaitReason::Future(ChildIdx::new(2, 1)))
        };
        first.join().unwrap();
        assert_eq!(second, Parked::Waiting, "worker 1's look moves nothing");
        assert_eq!(sched.pick(WorkerId(1)), Some(pid), "the process runs again");
        assert_eq!(sched.pick(WorkerId(1)), None, "queued once");
    }

    #[test]
    fn the_executors_moot_wake_clears_the_flag_and_a_completions_leaves_it() {
        // WS-K5: a completion whose process another wake has queued meanwhile — a cancellation's,
        // say, while it waited on the operation — is moot. Its wake leaves the flag, under either
        // executor, and the next pick takes it, so the process meets no spurious wake. The
        // reference executor's own moot wake still clears the flag, so a seeded run without
        // services replays as before.
        let sched = reference(1);
        let pid = spawn_n(&sched, 1, 1)[0];
        let slot = sched.slot(pid).unwrap();
        assert_eq!(sched.pick(WorkerId(0)), Some(pid));
        let p = sched.take(pid).unwrap();
        let id = ServiceId(6);
        sched.register_service(id, pid);
        assert_eq!(sched.park(pid, p, WaitReason::Service(id)), Parked::Waiting);
        assert!(sched.wake(pid), "a cancellation's wake queues it");
        assert!(!sched.wake(pid), "moot: it is runnable");
        assert!(
            !slot.wake_pending.load(Ordering::Acquire),
            "the executor's moot wake clears the flag"
        );
        assert_eq!(sched.service_completed(id), Some(pid));
        assert_eq!(sched.pending_services(), 0);
        assert!(
            slot.wake_pending.load(Ordering::Acquire),
            "the completion's moot wake leaves it"
        );
        assert_eq!(sched.pick(WorkerId(0)), Some(pid));
        assert!(
            !slot.wake_pending.load(Ordering::Acquire),
            "the pick takes it"
        );
        let p = sched.take(pid).unwrap();
        assert_eq!(
            sched.park(pid, p, WaitReason::Future(ChildIdx::new(1, 1))),
            Parked::Waiting,
            "no spurious wake at the next park"
        );
    }

    #[test]
    fn a_signal_counts_an_event_and_wakes_and_a_cancelled_timer_never_fires() {
        // Slice WS-K89 (ADR-011's amendment): a signal raises the count and wakes a sleeper —
        // whose timer the woken wait withdraws —; a signal while it runs is counted and left for
        // its next park; a wait list's wake raises the count too.
        let sched = reference(1);
        let pid = spawn_n(&sched, 1, 1)[0];
        assert_eq!(sched.events_of(pid), Some(0));
        assert_eq!(sched.pick(WorkerId(0)), Some(pid));
        let p = sched.take(pid).unwrap();
        let deadline = sched.deadline_in(1000);
        assert_eq!(
            sched.park(pid, p, WaitReason::Sleep(deadline)),
            Parked::Waiting
        );
        assert_eq!(sched.pending_timers(), 1);
        assert!(sched.signal_event(pid));
        assert_eq!(sched.events_of(pid), Some(1));
        assert_eq!(sched.slot(pid).unwrap().state(), SlotState::Runnable);
        sched.cancel_timer(pid, deadline);
        assert_eq!(sched.pending_timers(), 0, "withdrawn");
        assert!(!sched.advance_to_next_timer(), "nothing left to fire");
        // Running: counted, and the wake is kept for the next park.
        assert_eq!(sched.pick(WorkerId(0)), Some(pid));
        let p = sched.take(pid).unwrap();
        assert!(sched.signal_event(pid));
        assert_eq!(sched.events_of(pid), Some(2));
        assert_eq!(
            sched.park(pid, p, WaitReason::Sleep(sched.deadline_in(1000))),
            Parked::WokenMeanwhile
        );
        // A wait list's wake raises the count of each waiter it wakes.
        assert_eq!(sched.pick(WorkerId(0)), Some(pid));
        let p = sched.take(pid).unwrap();
        let _ = sched.park(pid, p, WaitReason::Sleep(sched.deadline_in(10)));
        let mut waiters = WaitList::new();
        waiters.push(pid);
        sched.wake_all(&mut waiters);
        assert_eq!(sched.events_of(pid), Some(3));
        assert!(!sched.signal_event(Pid(999)), "no such process");
        assert_eq!(sched.events_of(Pid(999)), None);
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
        assert_eq!(sched.clock(), Clock::Virtual, "reference mode's default");
        assert_eq!(
            sched.until_next_timer(),
            None,
            "nobody waits for the virtual clock"
        );
    }

    /// ADR-011 notes "WS-K3": reference mode on the monotonic clock (`manytalk run`, `serve`)
    /// ends a sleep in real time — never by a jump, and never before its duration has passed;
    /// parallel mode has no virtual clock to choose.
    #[test]
    fn sleeps_run_on_the_monotonic_clock_when_the_host_chooses_it() {
        let sched = reference(1).with_clock(Clock::Monotonic);
        assert_eq!(sched.clock(), Clock::Monotonic);
        assert_eq!(
            Scheduler::new(Mode::Parallel { workers: 1 })
                .with_clock(Clock::Virtual)
                .clock(),
            Clock::Monotonic
        );
        let pids = spawn_n(&sched, 1, 1);
        let a = pids[0];
        sched.pick(WorkerId(0));
        let pa = sched.take(a).unwrap();
        let started = Instant::now();
        sched.park(a, pa, WaitReason::Sleep(sched.deadline_in(200)));
        assert!(
            !sched.advance_to_next_timer(),
            "the monotonic clock never jumps"
        );
        assert_eq!(sched.fire_timers(), 0, "200 ms have not passed");
        assert!(sched.deadlock_report().is_none(), "a timer is pending");
        let until = sched.until_next_timer().expect("a pending timer");
        assert!(
            until > Duration::ZERO && until <= Duration::from_millis(201),
            "{until:?}"
        );
        std::thread::sleep(until);
        while sched.fire_timers() == 0 {
            // `until` rounds to the deadline's millisecond: at most a moment more.
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "the timer never fired"
            );
            std::thread::sleep(sched.until_next_timer().unwrap_or_default());
        }
        assert!(
            started.elapsed() >= Duration::from_millis(200),
            "a sleep never ends early: {:?}",
            started.elapsed()
        );
        assert_eq!(sched.slot(a).unwrap().state(), SlotState::Runnable);
        assert_eq!(sched.until_next_timer(), None);
        assert_eq!(sched.pending_timers(), 0);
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
        sched.trace_roots(mt_heap::Visit::Read, &mut |_| visited += 1);
        assert_eq!(visited, 2, "the Process object of each parked process");
        assert!(format!("{sched:?}").contains("Reference"));
    }

    fn parallel(workers: u32) -> Scheduler {
        Scheduler::new(Mode::Parallel { workers })
    }

    /// What worker 1, idle, answers when worker 0 does `step` at the point `at` of its look.
    fn looks_while(sched: &Scheduler, at: Pause, step: impl FnOnce() + 'static) -> bool {
        let step = std::cell::Cell::new(Some(step));
        let _held = Paused::at(move |point| {
            if point == at
                && let Some(step) = step.take()
            {
                step();
            }
        });
        sched.nothing_can_run(WorkerId(1))
    }

    #[test]
    fn a_look_finds_what_is_on_its_way_into_a_run_or_out_of_it() {
        // §16.8.2: an idle worker ends a pause only when nothing could run. Neither the queues nor
        // the workers' words show a process whose run has not been published yet, and one that
        // yields between the two is in neither of them at its reading.
        let sched = Arc::new(parallel(2));
        let pid = spawn_n(&sched, 1, 1)[0];
        assert!(!sched.nothing_can_run(WorkerId(1)), "it is queued");
        assert_eq!(sched.pick(WorkerId(0)), Some(pid));
        assert_eq!(sched.runnable_count(), 0);
        assert!(sched.others_rest(WorkerId(1)));
        assert!(!sched.nothing_can_run(WorkerId(1)), "it is picked");
        sched.begin_run(WorkerId(0));
        assert!(!sched.nothing_can_run(WorkerId(1)), "it runs");
        let process = sched.take(pid).unwrap();
        let yields = {
            let sched = Arc::clone(&sched);
            move || {
                sched.requeue(pid, process);
                sched.rest(WorkerId(0));
            }
        };
        assert!(!looks_while(&sched, Pause::QueuesRead, yields));
        // In a call that may wait in the operating system it cannot run, whatever the call takes.
        assert_eq!(sched.pick(WorkerId(0)), Some(pid));
        sched.begin_run(WorkerId(0));
        sched.publish_run(WorkerId(0), pid.0, false);
        let ran = sched.go_away(WorkerId(0));
        assert!(sched.nothing_can_run(WorkerId(1)));
        sched.come_back(WorkerId(0), ran);
        assert!(!sched.nothing_can_run(WorkerId(1)));
        let process = sched.take(pid).unwrap();
        sched.park(pid, process, WaitReason::Precedence);
        sched.rest(WorkerId(0));
        assert!(sched.nothing_can_run(WorkerId(1)));
    }

    #[test]
    fn who_goes_on_beside_a_transaction_running_alone_is_waited_for() {
        // §16.8.2: a call returned beside the transaction, and its worker still counts as away. It
        // counts as running once it goes on, and a worker at rest stays at rest.
        let sched = parallel(2);
        sched.begin_run(WorkerId(0));
        let ran = sched.go_away(WorkerId(0));
        sched.come_back(WorkerId(0), ran);
        assert!(!sched.others_rest(WorkerId(1)), "it is back");
        sched.go_away(WorkerId(0));
        assert!(
            sched.others_rest(WorkerId(1)),
            "it leaves the transaction alone"
        );
        sched.run_on(WorkerId(0));
        assert!(!sched.others_rest(WorkerId(1)), "it goes on");
        sched.rest(WorkerId(0));
        sched.run_on(WorkerId(0));
        assert!(sched.others_rest(WorkerId(1)), "it runs nothing");
    }

    #[test]
    fn a_look_during_which_a_run_ended_finds_nothing_out() {
        // The run may have woken a process whose slot had been read before, and parked before its
        // own slot was read.
        let sched = Arc::new(parallel(2));
        let pid = spawn_n(&sched, 1, 1)[0];
        assert_eq!(sched.pick(WorkerId(0)), Some(pid));
        let process = sched.take(pid).unwrap();
        let runs = {
            let sched = Arc::clone(&sched);
            move || {
                sched.begin_run(WorkerId(0));
                sched.park(pid, process, WaitReason::Precedence);
                sched.rest(WorkerId(0));
            }
        };
        assert!(!looks_while(&sched, Pause::TurnsRead, runs));
        assert!(sched.nothing_can_run(WorkerId(1)));
    }

    #[test]
    fn what_is_set_aside_cannot_run() {
        // A transaction runs alone and its family waits for somebody: the look finds nothing.
        let sched = parallel(2);
        let pid = spawn_n(&sched, 1, 1)[0];
        assert_eq!(sched.pick(WorkerId(0)), Some(pid));
        sched.begin_run(WorkerId(0));
        assert!(sched.put_aside(pid, || true));
        sched.rest(WorkerId(0));
        assert!(sched.nothing_can_run(WorkerId(1)));
        sched.take_back();
        assert!(!sched.nothing_can_run(WorkerId(1)));
    }

    #[test]
    fn an_inline_run_joins_the_live_count_only_when_it_outlives_its_driver_step() {
        // ADR-018 G.4 (WS-A7, slice A7.3): a process a driver runs inline has a `Running` slot
        // — a wake is remembered, diagnostics list it — but is not one of the live count while
        // it runs; settling then leaves the count alone, a yield or a park counts it first, and
        // its own settlement uncounts it again. A forgotten slot is re-used by this thread's next
        // spawn; a local spawn queues on the spawning worker's own deque.
        let sched = parallel(2);
        sched.enter_worker(WorkerId(0));
        let settled = Pid(sched.next_pid().unwrap());
        sched.install_running(settled, 1, PoolId::DEFAULT);
        assert_eq!(sched.slot(settled).unwrap().state(), SlotState::Running);
        assert_eq!(sched.live_count(), 0);
        assert_eq!(sched.pids(), vec![settled], "listed as any running process");
        assert!(!sched.wake(settled), "remembered, not queued");
        sched.forget_settled(settled);
        assert_eq!(sched.live_count(), 0, "settled inline: the count untouched");
        assert!(sched.slot(settled).is_none());
        // It yields: counted when requeued, uncounted when it settles.
        let yielded = Pid(sched.next_pid().unwrap());
        sched.install_running(yielded, 1, PoolId::DEFAULT);
        sched.requeue(yielded, process(yielded.0));
        assert_eq!(sched.live_count(), 1);
        assert_eq!(sched.pick(WorkerId(0)), Some(yielded));
        let p = sched.take(yielded).unwrap();
        // It parks: counted already, the remembered wake answers at once.
        assert!(!sched.wake(yielded));
        assert_eq!(
            sched.park(yielded, p, WaitReason::Checkpoint(CheckpointId(0))),
            Parked::WokenMeanwhile
        );
        assert_eq!(sched.live_count(), 1);
        assert_eq!(sched.pick(WorkerId(0)), Some(yielded));
        let _ = sched.take(yielded).unwrap();
        sched.forget_settled(yielded);
        assert_eq!(sched.live_count(), 0);
        // The forgotten slots are re-used, counted again; a local spawn stays on this worker.
        let local = Pid(sched.next_pid().unwrap());
        sched.spawn_local(process(local.0), 1, PoolId::DEFAULT);
        assert_eq!(sched.live_count(), 1);
        assert_eq!(
            sched.deques[0].queue.len(),
            1,
            "the spawning worker's own deque"
        );
        // A worker publishes its forgotten pids in steps, and whenever it asks the count itself;
        // a batch takes them all.
        assert_eq!(
            sched.forgotten.load(Ordering::Relaxed),
            0,
            "not published yet"
        );
        assert_eq!(sched.forgotten_count(), 2, "published by asking");
        let mut pids = Vec::new();
        assert_eq!(sched.take_forgotten(&mut pids), 2);
        assert_eq!(sched.forgotten_count(), 0);
        for _ in 0..FORGOTTEN_PUBLISHED {
            let pid = Pid(sched.next_pid().unwrap());
            sched.install_running(pid, 1, PoolId::DEFAULT);
            sched.forget_settled(pid);
        }
        assert_eq!(
            sched.forgotten.load(Ordering::Relaxed),
            FORGOTTEN_PUBLISHED,
            "published at the step"
        );
    }

    #[test]
    fn a_band_change_moves_a_queued_process_and_reaches_a_parked_one() {
        // Reference mode: the one queue; the change is a relocation, deterministic.
        let sched = reference(1);
        let pids = spawn_n(&sched, 3, 1);
        assert!(sched.set_band(pids[2], 2));
        assert_eq!(sched.slot(pids[2]).unwrap().band(), 2);
        // Two bands with work: the high band wins 16 of 21 draws, so it is picked first here
        // under seed 1 and the normal band holds the other two.
        let picked = sched.pick(WorkerId(0)).unwrap();
        assert_eq!(picked, pids[2], "the relocated process is in the high band");
        let p = sched.take(picked).unwrap();
        // A parked process takes its new band when woken.
        sched.park(picked, p, WaitReason::Future(ChildIdx::new(1, 1)));
        assert!(sched.set_band(picked, 0));
        assert!(sched.wake(picked));
        assert_eq!(
            lock(&sched.queues.bands).bands[0]
                .iter()
                .copied()
                .collect::<Vec<_>>(),
            vec![picked]
        );
        // A terminal process keeps its band.
        let first = sched.pick(WorkerId(0)).unwrap();
        let p = sched.take(first).unwrap();
        sched.terminal(first, Some(p));
        assert!(!sched.set_band(first, 2));
        assert!(!sched.set_band(Pid(9999), 2), "no such process");
    }

    #[test]
    fn parallel_band_changes_relocate_wherever_the_process_waits() {
        let sched = parallel(2);
        // Pushed from a thread that is no worker: the injection queue.
        let pid = spawn_n(&sched, 1, 1)[0];
        assert_eq!(sched.queues.len(), 1);
        assert!(sched.set_band(pid, 2));
        assert_eq!(
            lock(&sched.queues.bands).bands[2].len(),
            1,
            "moved within the injector"
        );
        assert_eq!(sched.pick(WorkerId(1)), Some(pid));
        // Requeued by worker 1 onto its own deque, then changed there.
        sched.enter_worker(WorkerId(1));
        let p = sched.take(pid).unwrap();
        sched.requeue(pid, p);
        assert_eq!(sched.deques[1].queue.len(), 1);
        assert!(sched.set_band(pid, 0));
        assert_eq!(lock(&sched.deques[1].queue.bands).bands[0].len(), 1);
        CURRENT_WORKER.with(|w| w.set(None));
    }

    #[test]
    fn a_thief_takes_half_of_a_victims_deque_in_one_steal() {
        let sched = parallel(2);
        // Six runnable processes in worker 0's deque (spawned from this thread, which is no
        // worker, into the injection queue, then moved there as worker 0's own requeues would).
        let pids = spawn_n(&sched, 6, 1);
        {
            let mut injector = sched.queues.lock();
            let mut own = sched.deques[0].queue.lock();
            while let Some(pid) = injector.bands[1].pop_front() {
                own.bands[1].push_back(pid);
            }
        }
        assert_eq!(sched.deques[0].queue.len(), 6);
        // Worker 1 has nothing: it steals the front half (the oldest three), runs the first.
        let stolen = sched.pick(WorkerId(1)).expect("a steal");
        assert_eq!(stolen, pids[0]);
        assert_eq!(sched.deques[0].queue.len(), 3);
        assert_eq!(
            sched.deques[1].queue.len(),
            2,
            "the rest of the batch stays with the thief"
        );
        assert_eq!(sched.steals(), 3);
        // Each deque stays FIFO: the thief runs its batch in order, the victim its remainder.
        assert_eq!(sched.pick(WorkerId(1)), Some(pids[1]));
        assert_eq!(sched.pick(WorkerId(0)), Some(pids[3]));
    }

    #[test]
    fn what_waits_in_the_deques_of_ended_workers_runs_beside_an_endless_process() {
        let sched = parallel(3);
        // Worker 0 has a process that never ends, so it never steals.
        let endless = queue_at(&sched, 0, 1)[0];
        let waiting = [queue_at(&sched, 1, 3), queue_at(&sched, 2, 2)].concat();
        assert_eq!(beside_an_endless(&sched, 0, endless, 64), []);
        sched.enter_worker(WorkerId(0));
        sched.gather_deques();
        assert_eq!(sched.deques[0].queue.len(), 1, "the caller keeps its own");
        assert_eq!(beside_an_endless(&sched, 0, endless, 64), waiting);
        CURRENT_WORKER.with(|w| w.set(None));
    }

    #[test]
    fn a_spawn_into_the_deque_of_a_worker_that_ends_at_that_moment_is_not_left_behind() {
        let sched = Arc::new(parallel(3));
        let endless = queue_at(&sched, 0, 1)[0];
        // Worker 2 polls for work; worker 1 begins a process, an actor's turn say, and claims it.
        sched.idle.announce(2);
        sched.enter_worker(WorkerId(1));
        let ends = Arc::clone(&sched);
        PAUSE.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(move |at| {
                if matches!(at, Pause::Claimed) {
                    // Worker 2 sees that it was claimed, comes to its loop's top and ends there.
                    assert!(!ends.idle.is_announced(2));
                }
            }));
        });
        let pid = sched.next_pid().expect("a pid");
        sched.spawn(process(pid), 1, PoolId::DEFAULT);
        PAUSE.with(|slot| *slot.borrow_mut() = None);
        assert_eq!(sched.deques[2].queue.len(), 1, "filled after its end");
        // Worker 1 ends as well, and the host's goes on alone.
        sched.enter_worker(WorkerId(0));
        sched.gather_deques();
        assert_eq!(beside_an_endless(&sched, 0, endless, 64), [Pid(pid)]);
    }

    /// The same window with real threads, in 400 seeded rounds, and more until one leaves something in
    /// an ended worker's deque: one worker spawns three processes, two others poll, take what they
    /// find and end after a few rounds of their loop, and each waits here and there for a time that
    /// the seed draws. Whatever nobody ran is left to worker 0.
    #[test]
    fn nothing_is_left_behind_however_the_workers_end() {
        let mut left_behind = false;
        for seed in 1..=4000u64 {
            if seed > 400 && left_behind {
                break;
            }
            let sched = Arc::new(parallel(4));
            let ran = Arc::new(Mutex::new(Vec::new()));
            let start = Arc::new(std::sync::Barrier::new(3));
            let workers: Vec<_> = (1..=3u32)
                .map(|w| {
                    let (sched, ran) = (Arc::clone(&sched), Arc::clone(&ran));
                    let start = Arc::clone(&start);
                    std::thread::spawn(move || {
                        sched.enter_worker(WorkerId(w));
                        let rng = Mutex::new(crate::Xorshift64Star::new(seed * 8 + u64::from(w)));
                        let dawdle = move || {
                            for _ in 0..lock(&rng).next_below(400) {
                                std::hint::spin_loop();
                            }
                        };
                        let dawdle = Arc::new(dawdle);
                        let claimed = Arc::clone(&dawdle);
                        PAUSE.with(|slot| {
                            *slot.borrow_mut() = Some(Box::new(move |at| {
                                if matches!(at, Pause::Claimed) {
                                    claimed();
                                }
                            }));
                        });
                        start.wait();
                        for _ in 0..3 {
                            dawdle();
                            if w == 1 {
                                let pid = sched.next_pid().expect("a pid");
                                sched.spawn(process(pid), 1, PoolId::DEFAULT);
                                continue;
                            }
                            sched.wait_for_runnable(Duration::from_micros(20));
                            if let Some(pid) = sched.pick(WorkerId(w)) {
                                let process = sched.take(pid).unwrap();
                                sched.terminal(pid, Some(process));
                                lock(&ran).push(pid);
                            }
                        }
                    })
                })
                .collect();
            for worker in workers {
                worker.join().unwrap();
            }
            left_behind |= (1..4).any(|w| sched.deques[w].queue.len() > 0);
            let endless = queue_at(&sched, 0, 1)[0];
            sched.enter_worker(WorkerId(0));
            sched.gather_deques();
            let mut all = beside_an_endless(&sched, 0, endless, 64);
            all.extend(lock(&ran).iter());
            assert_eq!(all.len(), 3, "seed {seed}: {all:?}");
        }
    }

    #[test]
    fn a_secondary_pool_has_its_own_workers_and_queue() {
        let sched = parallel(2).with_secondary_pool(1);
        assert_eq!(sched.worker_threads(), 3);
        assert!(sched.has_pool(PoolId::SECONDARY));
        assert_eq!(sched.pool_of_worker(WorkerId(2)), PoolId::SECONDARY);
        assert_eq!(sched.pool_of_worker(WorkerId(1)), PoolId::DEFAULT);
        let pid = sched.next_pid().expect("a pid");
        sched.spawn(process(pid), 1, PoolId::SECONDARY);
        let pid = Pid(pid);
        // The default pool's workers never see it (§6.6: pool eligibility constrains execution).
        assert_eq!(sched.pick(WorkerId(0)), None);
        assert_eq!(sched.pick(WorkerId(1)), None);
        assert_eq!(sched.pick(WorkerId(2)), Some(pid));
        // Helping is pool-checked too: a default worker does not take a secondary process.
        sched.enter_worker(WorkerId(0));
        let p = sched.take(pid).unwrap();
        CURRENT_WORKER.with(|w| w.set(None));
        sched.requeue(pid, p);
        sched.enter_worker(WorkerId(0));
        assert!(!sched.prefer(pid));
        CURRENT_WORKER.with(|w| w.set(None));
        // Reference mode: one worker serves every pool.
        let reference = reference(1).with_secondary_pool(4);
        assert!(reference.has_pool(PoolId::SECONDARY));
        assert_eq!(reference.worker_threads(), 1);
        let pid = reference.next_pid().expect("a pid");
        reference.spawn(process(pid), 1, PoolId::SECONDARY);
        assert_eq!(reference.pick(WorkerId(0)), Some(Pid(pid)));
        assert!(!reference_has_no_secondary());
    }

    fn reference_has_no_secondary() -> bool {
        reference(1).has_pool(PoolId::SECONDARY)
    }

    /// The loop of worker `w` as the executor makes it, on a thread of its own, until `stop`: it
    /// fires timers, takes what it finds and waits. Each process taken goes to `taken` and occupies
    /// the worker until `free` is set. Answers the waits it made.
    fn worker_loop(
        sched: &Arc<Scheduler>,
        w: u32,
        stop: &Arc<AtomicBool>,
        taken: &Arc<AtomicUsize>,
        free: &Arc<AtomicBool>,
    ) -> std::thread::JoinHandle<usize> {
        let (sched, stop) = (Arc::clone(sched), Arc::clone(stop));
        let (taken, free) = (Arc::clone(taken), Arc::clone(free));
        std::thread::spawn(move || {
            sched.enter_worker(WorkerId(w));
            let mut waits = 0;
            let mut rested = true;
            let mut seen = sched.stirs(false);
            while !stop.load(Ordering::SeqCst) {
                sched.fire_timers();
                if let Some(pid) = sched.pick(WorkerId(w)) {
                    if std::mem::take(&mut rested) {
                        sched.back_to_work();
                    }
                    sched.begin_run(WorkerId(w));
                    let process = sched.take(pid).unwrap();
                    taken.fetch_add(1, Ordering::SeqCst);
                    while !free.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    sched.terminal(pid, Some(process));
                    sched.rest(WorkerId(w));
                    continue;
                }
                waits += 1;
                rested |= sched.wait_for_work(seen, None, false) != Waited::Polled;
                seen = sched.stirs(false);
            }
            waits
        })
    }

    /// How long a worker may take for what it is woken for. Where the wake is lost the build
    /// `idle-events-only` tells, whose [`IDLE_BACKSTOP`] is longer than this. In the others the
    /// backstop wakes the worker after a second, which a busy machine takes too.
    const SOON: Duration = Duration::from_secs(60);

    /// Waits until `holds` does; fails after [`SOON`].
    fn soon(what: &str, holds: impl Fn() -> bool) {
        let started = Instant::now();
        while !holds() {
            assert!(started.elapsed() < SOON, "{what}: not after {SOON:?}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Several workers' loops and what they share.
    struct Loops {
        sched: Arc<Scheduler>,
        stop: Arc<AtomicBool>,
        taken: Arc<AtomicUsize>,
        free: Arc<AtomicBool>,
        threads: Vec<std::thread::JoinHandle<usize>>,
    }

    impl Loops {
        /// The loops of workers `1..=workers`, all of them in their long sleep.
        fn asleep(workers: u32) -> Loops {
            let sched = Scheduler::shared(parallel(workers + 1));
            let (stop, free) = (Arc::default(), Arc::default());
            let taken = Arc::default();
            let threads = (1..=workers)
                .map(|w| worker_loop(&sched, w, &stop, &taken, &free))
                .collect();
            let loops = Loops {
                sched,
                stop,
                taken,
                free,
                threads,
            };
            loops.wait_until_asleep(workers as usize);
            loops
        }

        /// Waits until so many are in their long sleep and past their last look at the queues, which comes
        /// after they count as asleep: from then on only a wake shows them what is pushed.
        fn wait_until_asleep(&self, workers: usize) {
            let idle = &self.sched.idle;
            soon("asleep", || {
                let looked = |looked: &&AtomicBool| looked.load(Ordering::SeqCst);
                idle.asleep(PoolId::DEFAULT).load(Ordering::SeqCst) == workers
                    && idle.has_looked.iter().filter(looked).count() == workers
            });
        }

        /// Ends the loops, whose stop no queue shows: their waits.
        fn end(self) -> Vec<usize> {
            self.free.store(true, Ordering::SeqCst);
            self.stop.store(true, Ordering::SeqCst);
            self.sched.wake_workers();
            self.threads
                .into_iter()
                .map(|t| t.join().unwrap())
                .collect()
        }
    }

    /// Worker `w` has waited so many times, and no more than `most` but for the parks that ended for nothing.
    fn loops_waited(sched: &Scheduler, w: usize, waits: usize, most: usize) {
        let waited = lock(&sched.idle.waited[w]);
        let for_nothing = |wait: &&AWait| {
            matches!(wait, AWait::Slept { asked, took, claimed: false, stirred: false }
                if *took < *asked / 2)
        };
        let for_nothing = waited.iter().filter(for_nothing).count();
        assert!(
            waits <= most + for_nothing,
            "{waits} waits of worker {w}, {for_nothing} of them parks that ended for nothing: {:#?}",
            waited.iter().take(40).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_worker_without_work_looks_a_few_times_and_sleeps_until_it_is_woken() {
        let loops = Loops::asleep(3);
        std::thread::sleep(Duration::from_millis(200));
        // A hundred slices later nobody has looked again, and a stop still ends all at once.
        let (started, sched) = (Instant::now(), Arc::clone(&loops.sched));
        let waits = loops.end();
        assert!(started.elapsed() < SOON, "the stop waited");
        for (w, waits) in (1..).zip(waits) {
            loops_waited(&sched, w, waits, IDLE_LOOKS as usize + 3);
        }
    }

    /// The parks end for nothing again and again, as they do on Windows while threads elsewhere are woken. A
    /// worker looks each time and sleeps again, a push still finds one, and who waits for a time waits for
    /// all of it.
    #[test]
    fn a_park_that_ends_for_nothing_is_no_wake() {
        let loops = Loops::asleep(3);
        let sched = Arc::clone(&loops.sched);
        let end_the_parks = || {
            for thread in sched.idle.threads.iter().filter_map(OnceLock::get) {
                thread.unpark();
            }
        };
        for _ in 0..200 {
            end_the_parks();
            std::thread::sleep(Duration::from_micros(100));
        }
        let pid = sched.next_pid().expect("a pid");
        sched.spawn(process(pid), 1, PoolId::DEFAULT);
        loops.free.store(true, Ordering::SeqCst);
        soon("taken", || {
            end_the_parks();
            loops.taken.load(Ordering::SeqCst) == 1
        });
        for (w, waits) in (1..).zip(loops.end()) {
            // The worker that ran the process looks as often again after it.
            loops_waited(&sched, w, waits, 2 * (IDLE_LOOKS as usize + 3));
        }
        let sched = Arc::new(parallel(2));
        let waiter = {
            let sched = Arc::clone(&sched);
            std::thread::spawn(move || {
                sched.enter_worker(WorkerId(1));
                let began = Instant::now();
                let found = sched.wait_for_runnable(Duration::from_millis(50));
                (found, began.elapsed())
            })
        };
        while !waiter.is_finished() {
            waiter.thread().unpark();
            std::thread::yield_now();
        }
        let (found, waited) = waiter.join().unwrap();
        assert!(!found && waited >= Duration::from_millis(50), "{waited:?}");
    }

    #[test]
    fn one_wake_brings_as_many_sleeping_workers_as_processes_wait() {
        let loops = Loops::asleep(3);
        // Three processes and one wake for them, as when a polling worker took the pushes' wakes.
        for _ in 0..3 {
            let pid = loops.sched.next_pid().expect("a pid");
            let (pid, _, slot) = loops.sched.install(process(pid), 1, PoolId::DEFAULT);
            loops.sched.push_parallel(pid, &slot, false);
        }
        loops.sched.wake_one(PoolId::DEFAULT, None);
        soon("all three run at once", || {
            loops.taken.load(Ordering::SeqCst) == 3
        });
        loops.end();
    }

    /// A process that sleeps for `millis` from now, registered by worker 0.
    fn sleeper(sched: &Scheduler, millis: u64) {
        let pid = sched.next_pid().expect("a pid");
        // In worker 0's hands from the start: a push would wake the loops.
        sched.install_running(Pid(pid), 1, PoolId::DEFAULT);
        let (pid, process) = (Pid(pid), process(pid));
        sched.park(pid, process, WaitReason::Sleep(sched.deadline_in(millis)));
    }

    #[test]
    fn a_busy_workers_new_deadline_is_kept_by_a_sleeping_one() {
        let loops = Loops::asleep(3);
        CURRENT_WORKER.with(|w| w.set(Some(0)));
        // Worker 0 registers a sleep and turns to other work, which it doesn't come back from.
        let started = Instant::now();
        sleeper(&loops.sched, 60);
        loops.sched.hand_deadlines_on();
        soon("the sleep ends", || loops.taken.load(Ordering::SeqCst) == 1);
        assert!(started.elapsed() >= Duration::from_millis(60));
        CURRENT_WORKER.with(|w| w.set(None));
        loops.end();
    }

    // On Windows the timer thread fires a sleep's deadline, and no worker keeps it.
    #[cfg(not(windows))]
    #[test]
    fn a_worker_that_kept_a_deadline_and_is_given_work_hands_it_on() {
        // Whether a worker kept the deadline of a sleep of `millis`, seen before the sleep ended.
        let kept = |millis| {
            let loops = Loops::asleep(2);
            CURRENT_WORKER.with(|w| w.set(Some(0)));
            sleeper(&loops.sched, millis);
            loops.sched.hand_deadlines_on();
            soon("kept, or over", || {
                loops.sched.idle.attended.load(Ordering::SeqCst) != UNATTENDED
                    || loops.taken.load(Ordering::SeqCst) == 1
            });
            let kept = loops.taken.load(Ordering::SeqCst) == 0;
            // Whichever of the two gets this one: the other has the deadline, or is given it.
            let pid = loops.sched.next_pid().expect("a pid");
            loops.sched.spawn(process(pid), 1, PoolId::DEFAULT);
            soon("the other fires it", || {
                loops.taken.load(Ordering::SeqCst) == 2
            });
            CURRENT_WORKER.with(|w| w.set(None));
            loops.end();
            kept
        };
        // A busy machine may look for it when the sleep is over: then a longer one.
        assert!([250, 2_500, 25_000].into_iter().any(kept));
    }

    #[test]
    fn a_host_that_leaves_its_loop_leaves_nothing_behind() {
        // Whether the process stayed where it was until the host left its loop, and was taken then.
        let waited = || {
            let loops = Loops::asleep(1);
            CURRENT_WORKER.with(|w| w.set(Some(0)));
            // Requeued alone, for which nobody is woken: worker 0 would run it next.
            let pid = loops.sched.next_pid().expect("a pid");
            let (pid, _, slot) = loops.sched.install(process(pid), 1, PoolId::DEFAULT);
            loops.sched.push_parallel(pid, &slot, false);
            std::thread::sleep(Duration::from_millis(20));
            let waited = loops.taken.load(Ordering::SeqCst) == 0;
            loops.sched.leave_loop();
            soon("taken", || loops.taken.load(Ordering::SeqCst) == 1);
            CURRENT_WORKER.with(|w| w.set(None));
            loops.end();
            waited
        };
        // A thread may wake by itself, and looks then: it is tried again.
        assert!((0..20).any(|_| waited()), "nobody is woken for it");
    }

    #[test]
    fn what_waits_in_a_deque_when_its_worker_begins_something_else_wakes_a_sleeping_one() {
        let loops = Loops::asleep(1);
        let sched = &loops.sched;
        CURRENT_WORKER.with(|w| w.set(Some(0)));
        // The next pick of worker 0 looks at the injection queue first.
        let ticks = &sched.deques[0].ticks;
        ticks.store(INJECTOR_EVERY, Ordering::Relaxed);
        let own = sched.next_pid().expect("a pid");
        let (own, _, slot) = sched.install(process(own), 1, PoolId::DEFAULT);
        sched.push_parallel(own, &slot, false);
        CURRENT_WORKER.with(|w| w.set(None));
        let injected = sched.next_pid().expect("a pid");
        let (injected, _, slot) = sched.install(process(injected), 1, PoolId::DEFAULT);
        sched.push_parallel(injected, &slot, false);
        CURRENT_WORKER.with(|w| w.set(Some(0)));
        assert_eq!(sched.pick(WorkerId(0)), Some(injected));
        sched.begin_run(WorkerId(0));
        soon("the own one runs", || {
            loops.taken.load(Ordering::SeqCst) == 1
        });
        CURRENT_WORKER.with(|w| w.set(None));
        loops.end();
    }

    #[test]
    fn a_stir_before_the_wait_is_not_slept_through() {
        let sched = parallel(2);
        sched.enter_worker(WorkerId(1));
        // As many waits as bring the worker to its long sleep, none of them interrupted.
        let limit = Some(Duration::from_millis(1));
        for _ in 0..=IDLE_LOOKS {
            assert_eq!(
                sched.wait_for_work(sched.stirs(true), limit, true),
                Waited::Nothing
            );
        }
        for stir in [
            Scheduler::wake_workers,
            Scheduler::look_again,
            |s: &Scheduler| s.idle.rouse_hosts(None),
        ] {
            let seen = sched.stirs(true);
            stir(&sched);
            let started = Instant::now();
            assert_eq!(sched.wait_for_work(seen, None, true), Waited::Nothing);
            assert!(started.elapsed() < Duration::from_millis(500), "it slept");
        }
        // The hosts' own stir is none of a pool worker's.
        let seen = sched.stirs(false);
        sched.idle.rouse_hosts(None);
        assert_eq!(seen, sched.stirs(false));
        CURRENT_WORKER.with(|w| w.set(None));
    }

    #[test]
    fn a_host_asleep_is_woken_when_the_last_worker_goes_to_sleep() {
        let sched = Scheduler::shared(parallel(2));
        let woken = Arc::new(AtomicUsize::new(0));
        let host = {
            let (sched, woken) = (Arc::clone(&sched), Arc::clone(&woken));
            std::thread::spawn(move || {
                sched.enter_worker(WorkerId(0));
                // Asleep for long, until something is stirred.
                let mut seen = sched.stirs(true);
                while woken.load(Ordering::SeqCst) < 2 {
                    sched.wait_for_work(seen, None, true);
                    let now = sched.stirs(true);
                    if now != seen {
                        woken.fetch_add(1, Ordering::SeqCst);
                    }
                    seen = now;
                }
            })
        };
        let asleep = sched.idle.asleep(PoolId::DEFAULT);
        soon("the host sleeps", || asleep.load(Ordering::SeqCst) == 1);
        let before = woken.load(Ordering::SeqCst);
        sched.enter_worker(WorkerId(1));
        for _ in 0..=IDLE_LOOKS {
            sched.wait_for_work(sched.stirs(false), Some(Duration::from_millis(1)), false);
        }
        soon("the host looks", || woken.load(Ordering::SeqCst) > before);
        CURRENT_WORKER.with(|w| w.set(None));
        while !host.is_finished() {
            sched.wake_workers();
            std::thread::sleep(Duration::from_millis(1));
        }
        host.join().unwrap();
    }

    /// Runs `body` as worker 0's thread, beside `loops`.
    fn as_worker_0(body: impl FnOnce()) {
        CURRENT_WORKER.with(|w| w.set(Some(0)));
        body();
        CURRENT_WORKER.with(|w| w.set(None));
    }

    /// `n` of the loops' workers have taken a process each.
    fn taken_soon(loops: &Loops, n: usize) {
        soon("a sleeping worker takes it", || {
            loops.taken.load(Ordering::SeqCst) == n
        });
    }

    #[test]
    fn the_last_worker_that_polls_and_finds_work_wakes_a_sleeping_one() {
        // Two processes come while worker 0 polls: it is to find them, and nobody is woken. A thread may wake
        // by itself, though, and finds them: then it is tried again.
        let polled = || {
            let loops = Loops::asleep(2);
            loops.sched.idle.announce(0);
            let polling = loops.sched.idle.spinners(PoolId::DEFAULT);
            polling.fetch_add(1, Ordering::SeqCst);
            spawn_n(&loops.sched, 2, 1);
            std::thread::sleep(Duration::from_millis(20));
            polling.fetch_sub(1, Ordering::SeqCst);
            if loops.taken.load(Ordering::SeqCst) == 0 {
                return Some(loops);
            }
            loops.end();
            None
        };
        let loops = (0..20)
            .find_map(|_| polled())
            .expect("nobody is woken while a worker polls");
        let sched = &loops.sched;
        let mut takes_one = false;
        as_worker_0(|| {
            assert!(sched.poll_for_work(0));
            takes_one = sched.pick(WorkerId(0)).is_some();
        });
        // Who is woken and sees two waiting wakes the next. Where this thread lies asleep between its two steps,
        // those two may have taken both.
        taken_soon(&loops, if takes_one { 1 } else { 2 });
        loops.end();
    }

    #[test]
    fn what_was_set_aside_wakes_sleeping_workers_when_it_comes_back() {
        let loops = Loops::asleep(2);
        let sched = &loops.sched;
        for _ in 0..2 {
            let pid = sched.next_pid().expect("a pid");
            let (pid, _, _) = sched.install(process(pid), 1, PoolId::DEFAULT);
            assert!(sched.put_aside(pid, || true));
        }
        // From a thread that is no worker, as from a pool thread: both go to the injection queue.
        sched.take_back();
        taken_soon(&loops, 2);
        loops.end();
    }

    #[test]
    fn a_completion_for_a_vanished_process_wakes_a_sleeping_host() {
        let sched = Scheduler::shared(parallel(2));
        let woken = Arc::new(AtomicUsize::new(0));
        let end = Arc::new(AtomicBool::new(false));
        let host = {
            let (sched, woken, end) = (Arc::clone(&sched), Arc::clone(&woken), Arc::clone(&end));
            std::thread::spawn(move || {
                sched.enter_worker(WorkerId(0));
                while !end.load(Ordering::SeqCst) {
                    let seen = sched.stirs(true);
                    sched.wait_for_work(seen, None, true);
                    woken.fetch_add(1, Ordering::SeqCst);
                }
            })
        };
        let pid = Pid(sched.next_pid().expect("a pid"));
        sched.install_running(pid, 1, PoolId::DEFAULT);
        sched.register_service(ServiceId(77), pid);
        sched.forget_settled(pid);
        soon("the host sleeps", || {
            sched.idle.asleep(PoolId::DEFAULT).load(Ordering::SeqCst) == 1
        });
        std::thread::sleep(Duration::from_millis(20));
        let before = woken.load(Ordering::SeqCst);
        sched.service_completed(ServiceId(77));
        soon("the host looks", || woken.load(Ordering::SeqCst) > before);
        end.store(true, Ordering::SeqCst);
        while !host.is_finished() {
            sched.wake_workers();
            std::thread::sleep(Duration::from_millis(1));
        }
        host.join().unwrap();
    }

    #[test]
    fn a_host_that_leaves_its_loop_wakes_another_that_counts_on_its_looks() {
        let sched = Scheduler::shared(parallel(3));
        let woken = Arc::new(AtomicUsize::new(0));
        let end = Arc::new(AtomicBool::new(false));
        let other = {
            let (sched, woken, end) = (Arc::clone(&sched), Arc::clone(&woken), Arc::clone(&end));
            std::thread::spawn(move || {
                sched.enter_worker(WorkerId(1));
                while !end.load(Ordering::SeqCst) {
                    let seen = sched.stirs(true);
                    sched.wait_for_work(seen, None, true);
                    woken.fetch_add(1, Ordering::SeqCst);
                }
            })
        };
        soon("the other host sleeps", || {
            sched.idle.asleep(PoolId::DEFAULT).load(Ordering::SeqCst) == 1
        });
        std::thread::sleep(Duration::from_millis(20));
        let before = woken.load(Ordering::SeqCst);
        as_worker_0(|| sched.leave_loop());
        soon("the other host looks", || {
            woken.load(Ordering::SeqCst) > before
        });
        end.store(true, Ordering::SeqCst);
        while !other.is_finished() {
            sched.wake_workers();
            std::thread::sleep(Duration::from_millis(1));
        }
        other.join().unwrap();
    }

    #[test]
    fn a_host_that_was_woken_for_a_push_and_leaves_its_loop_wakes_another() {
        let loops = Loops::asleep(2);
        let sched = &loops.sched;
        // The host waits as well, and a push from elsewhere wakes it, of the three.
        sched.idle.announce(0);
        sched.idle.rotor.store(0, Ordering::SeqCst);
        spawn_n(sched, 1, 1);
        assert!(!sched.idle.is_announced(0), "the host was woken");
        // Its target has settled, or its time is over: it leaves before it picks.
        as_worker_0(|| sched.leave_loop());
        taken_soon(&loops, 1);
        loops.end();
    }

    #[cfg(not(windows))]
    #[test]
    fn a_deadline_handed_to_a_polling_worker_that_takes_other_work_is_kept() {
        let loops = Loops::asleep(2);
        let sched = &loops.sched;
        // Worker 0 polls, announced and not asleep, and is claimed for the deadline.
        sched.idle.announce(0);
        sched.idle.rotor.store(0, Ordering::SeqCst);
        sleeper(sched, 60);
        sched.hand_deadlines_on();
        assert!(!sched.idle.is_announced(0), "the polling one was claimed");
        // It finds other work at its pick, and hands no deadline on after its polling.
        as_worker_0(|| assert!(sched.poll_for_work(0)));
        taken_soon(&loops, 1);
        loops.end();
    }

    #[test]
    fn a_spawn_handed_to_a_polling_worker_that_has_found_other_work_is_taken() {
        let loops = Loops::asleep(2);
        let sched = &loops.sched;
        // Worker 0 polls. Another worker, its place taken by this thread, begins a process and
        // claims it; worker 0 has just taken something else, which it computes for long.
        sched.idle.announce(0);
        CURRENT_WORKER.with(|w| w.set(Some(1)));
        let pid = sched.next_pid().expect("a pid");
        sched.spawn(process(pid), 1, PoolId::DEFAULT);
        assert_eq!(sched.deques[0].queue.len(), 1, "in the claimed one's deque");
        as_worker_0(|| assert!(sched.poll_for_work(0)));
        taken_soon(&loops, 1);
        loops.end();
    }

    #[test]
    fn a_spawn_into_the_deque_of_a_worker_that_begins_something_else_meanwhile_is_taken() {
        let loops = Loops::asleep(2);
        let sched = Arc::clone(&loops.sched);
        sched.idle.announce(0);
        let begins = Arc::clone(&sched);
        PAUSE.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(move |at| {
                if matches!(at, Pause::Claimed) {
                    // Its deque is still empty when it looks there.
                    begins.begin_run(WorkerId(0));
                }
            }));
        });
        CURRENT_WORKER.with(|w| w.set(Some(1)));
        let pid = sched.next_pid().expect("a pid");
        sched.spawn(process(pid), 1, PoolId::DEFAULT);
        CURRENT_WORKER.with(|w| w.set(None));
        PAUSE.with(|slot| *slot.borrow_mut() = None);
        taken_soon(&loops, 1);
        loops.end();
    }

    #[test]
    fn processes_that_came_along_from_the_injection_queue_wake_a_sleeping_worker() {
        let loops = Loops::asleep(1);
        let sched = &loops.sched;
        // Four processes whose wakes are spent: worker 0 takes one and another along.
        for _ in 0..4 {
            let pid = sched.next_pid().expect("a pid");
            let (pid, _, slot) = sched.install(process(pid), 1, PoolId::DEFAULT);
            sched.push_parallel(pid, &slot, false);
        }
        as_worker_0(|| {
            assert!(sched.pick(WorkerId(0)).is_some());
            assert_eq!(sched.deques[0].queue.len(), 1, "one came along");
            sched.begin_run(WorkerId(0));
        });
        taken_soon(&loops, 1);
        loops.end();
    }

    #[test]
    fn a_worker_that_ran_what_its_deadline_woke_tells_the_host_when_it_is_done() {
        // The waits of a worker that kept a deadline, ran what woke, and has nothing now.
        let sched = parallel(2);
        sched.enter_worker(WorkerId(1));
        let limit = Some(Duration::from_millis(1));
        let wait_until_asleep = || {
            for _ in 0..=IDLE_LOOKS {
                sched.wait_for_work(sched.stirs(false), limit, false);
            }
        };
        wait_until_asleep();
        // The timer fires at its next look, and it picks and runs the process, which parks for good.
        let pid = sched.next_pid().expect("a pid");
        let (pid, _, slot) = sched.install(process(pid), 1, PoolId::DEFAULT);
        sched.push_parallel(pid, &slot, true);
        assert_eq!(sched.pick(WorkerId(1)), Some(pid));
        sched.back_to_work();
        let ran = sched.take(pid).unwrap();
        sched.park(pid, ran, WaitReason::Precedence);
        let hosts = sched.idle.host_stirs.load(Ordering::SeqCst);
        wait_until_asleep();
        assert!(
            sched.idle.host_stirs.load(Ordering::SeqCst) > hosts,
            "nobody told the host that nothing runs"
        );
        CURRENT_WORKER.with(|w| w.set(None));
    }

    #[test]
    fn a_host_looks_once_in_each_loop_before_it_sleeps_for_long() {
        let sched = parallel(2);
        sched.enter_worker(WorkerId(0));
        let limit = Some(Duration::from_millis(1));
        for _ in 0..HOST_LOOKS + 3 {
            sched.wait_for_work(sched.stirs(true), limit, true);
        }
        sched.leave_loop();
        // What it waits for next has run and parked for good before it comes back, on a worker that
        // told the hosts so while it was away.
        sched.enter_loop();
        let started = Instant::now();
        assert_eq!(
            sched.wait_for_work(sched.stirs(true), None, true),
            Waited::Nothing
        );
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "it slept before it looked for a deadlock"
        );
        CURRENT_WORKER.with(|w| w.set(None));
    }

    #[test]
    fn the_deque_of_a_host_outside_its_loop_is_served_beside_a_process_that_never_ends() {
        let sched = parallel(2);
        let endless = queue_at(&sched, 1, 1)[0];
        let behind = queue_at(&sched, 0, 3);
        assert_eq!(beside_an_endless(&sched, 1, endless, 64), []);
        sched.enter_worker(WorkerId(0));
        sched.leave_loop();
        assert_eq!(beside_an_endless(&sched, 1, endless, 64), behind);
        // Back in its loop it serves the deque itself.
        let behind = queue_at(&sched, 0, 3);
        sched.enter_worker(WorkerId(0));
        sched.enter_loop();
        assert_eq!(beside_an_endless(&sched, 1, endless, 64), []);
        assert_eq!(sched.deques[0].queue.len(), behind.len());
        CURRENT_WORKER.with(|w| w.set(None));
    }

    #[test]
    fn an_idle_worker_sleeps_until_a_push_from_another_thread() {
        let sched = Arc::new(parallel(2));
        let waiter = {
            let sched = Arc::clone(&sched);
            std::thread::spawn(move || {
                sched.enter_worker(WorkerId(1));
                let started = Instant::now();
                // Long enough that only the push can end it early.
                let found = sched.wait_for_runnable(Duration::from_secs(20));
                (found, started.elapsed())
            })
        };
        std::thread::sleep(Duration::from_millis(30));
        let pid = sched.next_pid().expect("a pid");
        sched.spawn(process(pid), 1, PoolId::DEFAULT);
        let (found, waited) = waiter.join().unwrap();
        assert!(found, "the push is seen");
        assert!(
            waited < Duration::from_secs(10),
            "woken, not timed out: {waited:?}"
        );
        // A pushed process is never missed: many rounds of wait-and-push from two threads.
        for _ in 0..200 {
            let sched2 = Arc::clone(&sched);
            let waiter = std::thread::spawn(move || {
                sched2.enter_worker(WorkerId(1));
                while !sched2.wait_for_runnable(Duration::from_secs(20)) {}
                let pid = sched2.pick(WorkerId(1)).expect("the pushed process");
                let p = sched2.take(pid).unwrap();
                sched2.terminal(pid, Some(p));
            });
            let pid = sched.next_pid().expect("a pid");
            sched.spawn(process(pid), 1, PoolId::DEFAULT);
            waiter.join().unwrap();
        }
    }

    /// Puts `n` processes into worker `w`'s deque, as that worker's own requeues would.
    fn queue_at(sched: &Scheduler, w: u32, n: u32) -> Vec<Pid> {
        let before = CURRENT_WORKER.with(Cell::get);
        sched.enter_worker(WorkerId(w));
        let pool = sched.pool_of_worker(WorkerId(w));
        let pids = (0..n)
            .map(|_| {
                let pid = sched.next_pid().expect("a pid");
                sched.spawn_local(process(pid), 1, pool)
            })
            .collect();
        CURRENT_WORKER.with(|worker| worker.set(before));
        pids
    }

    /// Picks `rounds` times as worker `w`, whose process `endless` only yields: every other process
    /// picked ends at once. Answers those, in the order they ran.
    fn beside_an_endless(sched: &Scheduler, w: u32, endless: Pid, rounds: u32) -> Vec<Pid> {
        sched.enter_worker(WorkerId(w));
        let mut others = Vec::new();
        for _ in 0..rounds {
            let pid = sched.pick(WorkerId(w)).expect("the endless process waits");
            let process = sched.take(pid).expect("in its slot");
            if pid == endless {
                sched.requeue(pid, process);
            } else {
                sched.terminal(pid, Some(process));
                others.push(pid);
            }
        }
        CURRENT_WORKER.with(|worker| worker.set(None));
        others
    }

    #[test]
    fn what_waits_behind_a_stalled_worker_runs_beside_a_process_that_never_parks() {
        // §27.2: worker 0 holds five processes; worker 1's deque never runs empty, so it never
        // steals on its own account, however often it picks.
        let sched = parallel(2);
        let endless = queue_at(&sched, 1, 1)[0];
        let behind = queue_at(&sched, 0, 5);
        assert!(beside_an_endless(&sched, 1, endless, 200).is_empty());
        // Worker 0 is stalled: each eighth pick of worker 1 takes the front one and runs it.
        sched.enter_worker(WorkerId(0));
        let stalled = sched.mark_stalled();
        let ran = beside_an_endless(&sched, 1, endless, 5 * INJECTOR_EVERY);
        assert_eq!(ran, behind, "all that waited behind it, in their order");
        // The wait is over: the worker serves its deque itself again.
        drop(stalled);
        queue_at(&sched, 0, 5);
        assert!(beside_an_endless(&sched, 1, endless, 200).is_empty());
    }

    #[test]
    fn processes_that_all_make_short_calls_all_go_on_running() {
        // §27.2: two workers take turns, each with 24 processes that end every turn in a call, so
        // each look finds the other worker stalled. Were half its deque taken, the processes that do
        // not run at once would go behind this worker's own, and some of them so for ever.
        const PROCESSES: usize = 48;
        let sched = parallel(2);
        let pids = [0, 1].map(|w| queue_at(&sched, w, 24)).concat();
        let mut ran: HashMap<Pid, usize> = pids.into_iter().map(|pid| (pid, 0)).collect();
        let mut in_call = [None, None];
        let last = 1000 * PROCESSES;
        for turn in 1..=last {
            let w = turn % 2;
            let worker = WorkerId(w as u32);
            sched.enter_worker(worker);
            if let Some((stalled, pid, process)) = in_call[w].take() {
                drop::<Stalled<'_>>(stalled);
                sched.requeue(pid, process);
            }
            let pid = sched.pick(worker).expect("a process waits");
            let process = sched.take(pid).expect("in its slot");
            in_call[w] = Some((sched.mark_stalled(), pid, process));
            ran.insert(pid, turn);
        }
        CURRENT_WORKER.with(|worker| worker.set(None));
        // Nobody can wait longer than for all the others in one deque, but for the looks between.
        let stood = ran.values().filter(|&&turn| last - turn > 4 * PROCESSES);
        assert_eq!(stood.count(), 0, "processes that no longer run");
    }

    #[test]
    fn the_injection_queue_and_the_stalled_workers_take_turns() {
        // Neither keeps the other waiting: one is refilled before every pick, the other holds one
        // process, which runs within two looks.
        for injector_refilled in [true, false] {
            let sched = parallel(2);
            let endless = queue_at(&sched, 1, 1)[0];
            sched.enter_worker(WorkerId(0));
            let _stalled = sched.mark_stalled();
            CURRENT_WORKER.with(|worker| worker.set(None));
            let refill = |held: bool| {
                if held {
                    queue_at(&sched, 0, 1)[0]
                } else {
                    spawn_n(&sched, 1, 1)[0]
                }
            };
            let single = refill(injector_refilled);
            let mut ran = Vec::new();
            for _ in 0..2 * INJECTOR_EVERY {
                refill(!injector_refilled);
                ran.extend(beside_an_endless(&sched, 1, endless, 1));
            }
            assert!(ran.contains(&single), "{injector_refilled}");
        }
    }

    #[test]
    fn a_worker_stalled_for_many_short_waits_hides_none_in_a_long_one() {
        // Whenever worker 7 looks, `short` is stalled with something in its deque, and something
        // waits in the injection queue; `long` stands in one wait throughout, with one process
        // behind it. The process runs once the round has started at each of the eight workers.
        for (short, long) in (0..7).flat_map(|a| (0..7).map(move |b| (a, b))) {
            if short == long {
                continue;
            }
            let sched = parallel(8);
            let endless = queue_at(&sched, 7, 1)[0];
            let behind = queue_at(&sched, long, 1)[0];
            let stalled = [short, long].map(|w| {
                sched.enter_worker(WorkerId(w));
                sched.mark_stalled()
            });
            CURRENT_WORKER.with(|worker| worker.set(None));
            let mut ran = Vec::new();
            for _ in 0..8 * 2 * INJECTOR_EVERY {
                queue_at(&sched, short, 1);
                spawn_n(&sched, 1, 1);
                ran.extend(beside_an_endless(&sched, 7, endless, 1));
            }
            assert!(ran.contains(&behind), "{short} hides {long}");
            drop(stalled);
        }
    }

    #[test]
    fn a_sleeping_worker_is_woken_for_a_process_behind_a_stalled_one() {
        // Worker 0 creates a process for worker 1, which it found polling. When the process is in
        // its deque, worker 1 is stalled already, or is so next; every other worker sleeps. Worker 2
        // does so here by its record alone, this thread as its thread: the wake has cleared its bit
        // and left this thread's next park an unpark.
        for stalled_before in [true, false] {
            let sched = parallel(3);
            sched.enter_worker(WorkerId(2));
            sched.idle.announce(2);
            sched.idle.sleeping[2].store(true, Ordering::SeqCst);
            let stall = || {
                sched.enter_worker(WorkerId(1));
                sched.mark_stalled()
            };
            sched.idle.announce(1);
            let early = stalled_before.then(stall);
            assert!(sched.idle.is_announced(2), "nothing to wake it for yet");
            sched.enter_worker(WorkerId(0));
            let pid = Pid(sched.next_pid().expect("a pid"));
            sched.spawn(process(pid.0), 1, PoolId::DEFAULT);
            assert_eq!(sched.deques[1].queue.len(), 1, "the polling worker's");
            if !stalled_before {
                assert!(sched.idle.is_announced(2), "worker 1 is there to take it");
            }
            let late = (!stalled_before).then(stall);
            assert!(!sched.idle.is_announced(2), "claimed: {stalled_before}");
            let asleep = Instant::now();
            std::thread::park_timeout(Duration::from_secs(60));
            assert!(
                asleep.elapsed() < Duration::from_secs(30),
                "{stalled_before}"
            );
            assert_eq!(sched.pick(WorkerId(2)), Some(pid), "{stalled_before}");
            drop((early, late));
            CURRENT_WORKER.with(|worker| worker.set(None));
        }
    }

    #[test]
    fn a_look_at_stalled_workers_stays_in_its_pool_and_knows_every_worker() {
        // 70 default workers and two secondary ones: worker 66's mark is in the second word, the
        // secondary pool's worker 71 beside it.
        let sched = parallel(70).with_secondary_pool(2);
        let near = queue_at(&sched, 3, 1)[0];
        let secondary = queue_at(&sched, 70, 1)[0];
        let (own, other) = (queue_at(&sched, 66, 2), queue_at(&sched, 71, 2));
        let stalled = [66, 71].map(|w| {
            sched.enter_worker(WorkerId(w));
            sched.mark_stalled()
        });
        assert_eq!(
            beside_an_endless(&sched, 3, near, 4 * INJECTOR_EVERY),
            own,
            "the default pool's, and only those"
        );
        assert_eq!(
            beside_an_endless(&sched, 70, secondary, 4 * INJECTOR_EVERY),
            other
        );
        drop(stalled);
    }

    #[test]
    fn a_stalled_workers_mark_ends_with_the_outermost_wait_also_in_a_panic() {
        let sched = parallel(2);
        sched.enter_worker(WorkerId(1));
        let outer = sched.mark_stalled();
        drop(sched.mark_stalled());
        assert!(sched.stalled.is_marked(1), "the outer wait goes on");
        drop(outer);
        assert!(!sched.stalled.is_marked(1));
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _stalled = sched.mark_stalled();
            std::panic::resume_unwind(Box::new("the wait panics"));
        }));
        assert!(panicked.is_err());
        assert!(!sched.stalled.is_marked(1));
        CURRENT_WORKER.with(|worker| worker.set(None));
        // A thread that is no worker, and the reference executor, mark nothing.
        drop(sched.mark_stalled());
        let reference = reference(1);
        reference.enter_worker(WorkerId(0));
        let stalled = reference.mark_stalled();
        assert!(stalled.marked.is_none());
        CURRENT_WORKER.with(|worker| worker.set(None));
    }

    /// An attempt issued in slot `slot` of `table`, its shell a fresh process of the owner's.
    fn issued_attempt(table: &Level0Table, slot: u8) -> Level0Ref {
        let mut shell = process(table.pid());
        shell.kind = mt_process::ProcessKind::Shell {
            owner: table.pid(),
            slot,
        };
        table.issue(slot, shell, |_| {})
    }

    fn small(v: i64) -> Oop {
        Oop::small_integer(v).unwrap()
    }

    #[test]
    fn helper_entries_are_tokens_beyond_the_drivers_that_no_reflection_lists() {
        // ADR-022 C.3, H10 steps 1–4 (slice M8.0; called by nothing in the runtime): an offered
        // attempt is a runnable entry in its owner's band, its id beyond the drivers', listed by
        // no pid listing or snapshot; the taker claims the shell under the slot's compare-and-
        // swap, hands it back preempted and requeues the token, claims it again, completes and
        // retires it.
        let sched = reference(3);
        let owner = spawn_n(&sched, 1, 1)[0];
        let table = Arc::new(Level0Table::new(owner.0));
        let r = issued_attempt(&table, 0);
        assert!(sched.offer_level0(&table, r, 1, PoolId::DEFAULT));
        assert_eq!(sched.helper_count(), 1);
        assert_eq!((sched.live_count(), sched.runnable_count()), (2, 2));
        assert_eq!(sched.pids(), vec![owner], "an entry is not a process");
        assert_eq!(sched.snapshot().len(), 1);
        // FIFO within the band: the owner, then the token.
        assert_eq!(sched.pick(WorkerId(0)), Some(owner));
        let owner_box = sched.take(owner).unwrap();
        sched.requeue(owner, owner_box);
        let id = sched.pick(WorkerId(0)).expect("the token");
        assert!(Scheduler::is_helper(id) && Scheduler::is_driver(id) && id.0 >= HELPER_IDS);
        assert!(!Scheduler::is_helper(owner) && !Scheduler::is_helper(Pid(Pid::LIMIT)));
        assert_eq!(sched.helper_of(id), Some(r));
        assert_eq!(sched.helper_of(owner), None);
        assert_eq!(sched.driver_scope(id), None, "not a driver");
        assert_eq!(sched.slot(id).unwrap().kind(), SlotKind::Helper(r));
        assert!(sched.take(id).is_none(), "an entry holds no process");
        let claim = sched.claim_level0(id).expect("the claim");
        assert_eq!(claim.reference, r);
        assert!(Arc::ptr_eq(&claim.table, &table));
        assert_eq!(table.state(0), Level0State::Running);
        // A quantum's end: the shell back as Preempted, the token requeued, claimed again.
        table.hand_back(r, claim.shell, Level0State::Preempted);
        sched.requeue_level0(id);
        assert_eq!(sched.slot(id).unwrap().state(), SlotState::Runnable);
        assert_eq!(sched.pick(WorkerId(0)), Some(owner));
        let owner_box = sched.take(owner).unwrap();
        sched.requeue(owner, owner_box);
        assert_eq!(
            sched.pick(WorkerId(0)),
            Some(id),
            "a preempted attempt is claimable"
        );
        let claim = sched.claim_level0(id).expect("claimed again");
        // Completion: nobody waits, so nobody is woken; the entry retires.
        assert!(!table.complete(r, claim.shell, small(42)));
        assert!(!sched.wake_level0(&table, 0));
        sched.retire_level0(id);
        sched.retire_level0(id);
        assert!(sched.slot(id).is_none(), "the entry goes");
        assert_eq!((sched.helper_count(), sched.live_count()), (0, 1));
        assert_eq!(table.resolve(0), Some(small(42)));
        assert!(table.free(0));
        // An offer is refused for a pool the scheduler lacks and for another table's attempt.
        let r2 = issued_attempt(&table, 1);
        assert!(!sched.offer_level0(&table, r2, 1, PoolId::SECONDARY));
        assert!(!sched.offer_level0(&table, Level0Ref { pid: 99, ..r2 }, 1, PoolId::DEFAULT));
        assert_eq!((sched.helper_count(), sched.runnable_count()), (0, 1));
    }

    #[test]
    fn a_held_helper_checkpoint_parks_the_attempts_entry_and_its_release_reoffers_it() {
        // ADR-022 F.4, H10 steps 2–3 (slice WS-L1.2): a helper checkpoint's held arrival lists a
        // hold's entry — not the owner — which the runner parks once the shell is back `Held`; a
        // parked entry is no progress (the deadlock report names the held attempt); an ordinary
        // token never claims `Held`; the release re-offers the entry, whose claim takes `Held →
        // Running`, and the runner's re-arrival passes. Another attempt of the owner arriving
        // meanwhile is another arrival, which the occurrence-qualified binding leaves free.
        let sched = reference(7);
        let owner = spawn_n(&sched, 1, 1)[0];
        let table = Arc::new(Level0Table::new(owner.0));
        let nth = |n| std::num::NonZeroU32::new(n).unwrap();
        let script = ScheduleScript::new()
            .checkpoint_for_occurrence("level0Completed", Some("A".into()), nth(1))
            .checkpoint("release")
            .order("release", "level0Completed")
            .validate()
            .unwrap();
        sched.install_script("held", script).unwrap();
        let ctx = FrameContext::none();
        assert_eq!(sched.pick(WorkerId(0)), Some(owner));
        let mut owner_box = sched.take(owner).unwrap();
        owner_box.level0 = Some(Arc::clone(&table));
        // The owner helps its attempt (no token) and the help reaches #level0Completed: held.
        let r = issued_attempt(&table, 0);
        let shell = table.claim(r, false).expect("the owner's help");
        let entry =
            match sched.reach_level0("level0Completed", Some("A"), &ctx, &table, r, 1, false) {
                Level0Reach::Hold(entry) => entry,
                other => panic!("the bound arrival holds: {other:?}"),
            };
        assert!(Scheduler::is_helper(entry));
        assert_eq!(sched.helper_of(entry), Some(r));
        assert_eq!(sched.slot(entry).unwrap().state(), SlotState::Running);
        assert_eq!(sched.helper_count(), 1);
        // A second attempt of the owner: a new arrival of the role, the second, free.
        let r1 = issued_attempt(&table, 1);
        assert_eq!(
            sched.reach_level0("level0Completed", Some("A"), &ctx, &table, r1, 1, false),
            Level0Reach::Proceed
        );
        // The hand-back, then the park: the entry waits in the hold list, the owner on `Held`.
        table.hand_back(r, shell, Level0State::Held);
        assert_eq!(sched.park_level0_hold(entry), Parked::Waiting);
        assert_eq!(sched.park_level0(owner, owner_box, 0), Parked::Waiting);
        let report = sched
            .deadlock_report()
            .expect("a held attempt is no progress");
        assert!(
            report.contains(&format!(
                "an attempt of process {} held at #level0Completed waiting for #release",
                owner.0
            )),
            "{report}"
        );
        // An ordinary token of the held attempt is dropped on the floor by the pick.
        assert!(sched.offer_level0(&table, r, 1, PoolId::DEFAULT));
        assert_eq!(
            sched.pick(WorkerId(0)),
            None,
            "an ordinary token never claims Held"
        );
        assert_eq!(sched.helper_count(), 1, "the hold's entry stays");
        // The release re-offers the entry: queued, its claim from `Held`.
        let releaser = spawn_n(&sched, 1, 1)[0];
        assert_eq!(sched.pick(WorkerId(0)), Some(releaser));
        assert_eq!(sched.reach(releaser, "release", None, &ctx), Reach::Proceed);
        assert_eq!(sched.slot(entry).unwrap().state(), SlotState::Runnable);
        assert_eq!(sched.deadlock_report(), None);
        assert_eq!(sched.pick(WorkerId(0)), Some(entry));
        let claim = sched
            .claim_level0(entry)
            .expect("the hold's token claims Held");
        assert_eq!(table.state(0), Level0State::Running);
        // The runner arrives again: the holder's re-arrival passes.
        assert_eq!(
            sched.reach_level0("level0Completed", Some("A"), &ctx, &table, r, 1, true),
            Level0Reach::Proceed
        );
        assert!(table.complete(r, claim.shell, small(3)), "the owner waits");
        assert!(sched.wake_level0(&table, 0));
        sched.retire_level0(entry);
        assert_eq!(sched.helper_count(), 0);
        assert_eq!(sched.uninstall_script(), Some(true));
    }

    #[test]
    fn a_release_before_the_hold_entry_parks_is_remembered() {
        // The window `level0_model.rs` checks (slice WS-L1.2; its seeded defect
        // `ReleaseLostBeforeHandBack`): the release comes between the hold's listing and the
        // runner's hand-back; the entry, still `Running`, remembers the wake, and its park queues
        // it at once — the hold's token offered. And an uninstalled script releases every hold.
        let sched = reference(8);
        let table = Arc::new(Level0Table::new(41));
        let script = ScheduleScript::new()
            .checkpoint("level0Started")
            .checkpoint("go")
            .order("go", "level0Started")
            .validate()
            .unwrap();
        sched.install_script("early", script).unwrap();
        let ctx = FrameContext::none();
        let r = issued_attempt(&table, 0);
        let shell = table.claim(r, false).unwrap();
        let Level0Reach::Hold(entry) =
            sched.reach_level0("level0Started", None, &ctx, &table, r, 1, false)
        else {
            panic!("held")
        };
        let releaser = spawn_n(&sched, 1, 1)[0];
        assert_eq!(sched.pick(WorkerId(0)), Some(releaser));
        assert_eq!(sched.reach(releaser, "go", None, &ctx), Reach::Proceed);
        assert_eq!(
            sched.slot(entry).unwrap().state(),
            SlotState::Running,
            "not parked yet"
        );
        table.hand_back(r, shell, Level0State::Held);
        assert_eq!(sched.park_level0_hold(entry), Parked::WokenMeanwhile);
        assert_eq!(sched.slot(entry).unwrap().state(), SlotState::Runnable);
        assert_eq!(sched.pick(WorkerId(0)), Some(entry));
        let claim = sched.claim_level0(entry).expect("claimed from Held");
        // A second hold of the attempt, parked, released by the script's uninstall.
        table.hand_back(r, claim.shell, Level0State::Held);
        sched.retire_level0(entry);
        let script = ScheduleScript::new()
            .checkpoint("level0Started")
            .checkpoint("never")
            .order("never", "level0Started")
            .validate()
            .unwrap();
        assert_eq!(sched.uninstall_script(), Some(true));
        sched.install_script("never", script).unwrap();
        let shell = table
            .claim(r, true)
            .expect("from Held, as its next token would");
        let Level0Reach::Hold(again) =
            sched.reach_level0("level0Started", None, &ctx, &table, r, 1, false)
        else {
            panic!("held again")
        };
        table.hand_back(r, shell, Level0State::Held);
        assert_eq!(sched.park_level0_hold(again), Parked::Waiting);
        assert_eq!(sched.uninstall_script(), Some(false));
        assert_eq!(sched.slot(again).unwrap().state(), SlotState::Runnable);
        assert_eq!(sched.pick(WorkerId(0)), Some(again));
        assert!(sched.claim_level0(again).is_some());
    }

    #[test]
    fn a_stale_token_is_dropped_on_the_floor_by_the_pick_and_by_the_claim() {
        // H10 step 2: the owner helps — claims its attempt itself (C.5) — while the token is
        // queued, and the pick retires the token instead of handing it to the executor; a token
        // whose attempt the owner abandons after the pick fails its claim and is retired by it.
        let sched = reference(4);
        let table = Arc::new(Level0Table::new(9));
        let r = issued_attempt(&table, 0);
        assert!(sched.offer_level0(&table, r, 1, PoolId::DEFAULT));
        let helped = table.claim(r, false).expect("the owner helps");
        assert_eq!(
            sched.pick(WorkerId(0)),
            None,
            "the stale token never reaches the executor"
        );
        assert_eq!((sched.helper_count(), sched.live_count()), (0, 0));
        assert!(!table.complete(r, helped, small(1)));
        assert_eq!(table.resolve(0), Some(small(1)));
        assert!(table.free(0));
        // Re-issued under a fresh generation: the old token would claim nothing either.
        let again = issued_attempt(&table, 0);
        assert_ne!(again.generation, r.generation);
        assert!(sched.offer_level0(&table, again, 1, PoolId::DEFAULT));
        let id = sched.pick(WorkerId(0)).expect("a live token");
        assert!(table.abandon(0, mt_process::DropCause::Cancelled));
        assert!(
            sched.claim_level0(id).is_none(),
            "the abandoned attempt claims nothing"
        );
        assert!(sched.slot(id).is_none(), "and its token is retired");
        assert_eq!((sched.helper_count(), sched.live_count()), (0, 0));
        assert!(table.free(0));
    }

    #[test]
    fn the_owner_parks_on_its_running_attempt_and_the_helper_wakes_it() {
        // ADR-022 C.5, H.1: the owner sets `waiting`, re-reads the state and parks only while the
        // attempt runs — a managed wait of kind #level0 —; the helper publishes and wakes it. An
        // attempt that completed before the park leaves the owner runnable without parking. With
        // no helper entry live, a parked owner is part of a deadlock report.
        let sched = reference(5);
        let owner = spawn_n(&sched, 1, 1)[0];
        let table = Arc::new(Level0Table::new(owner.0));
        let r = issued_attempt(&table, 0);
        assert!(sched.offer_level0(&table, r, 1, PoolId::DEFAULT));
        assert_eq!(sched.pick(WorkerId(0)), Some(owner));
        let mut owner_box = sched.take(owner).unwrap();
        owner_box.level0 = Some(Arc::clone(&table));
        // A helper on another worker claims the attempt (its queued token goes stale).
        let shell = table.claim(r, false).expect("a helper runs it");
        assert_eq!(sched.park_level0(owner, owner_box, 0), Parked::Waiting);
        assert!(table.waiting(0));
        let info = sched.snapshot();
        assert_eq!(info[0].wait_kind, Some("level0"));
        assert_eq!(info[0].state, SlotState::Waiting);
        assert_eq!(
            sched.wait_edges(),
            vec![(owner, WaitReason::Level0(0), None)]
        );
        assert_eq!(
            sched.deadlock_report(),
            None,
            "a live helper entry is progress"
        );
        // The helper publishes, then reads `waiting` and wakes the owner.
        assert!(table.complete(r, shell, small(7)));
        assert!(sched.wake_level0(&table, 0), "the owner was waiting");
        assert_eq!(sched.pick(WorkerId(0)), Some(owner), "past the stale token");
        assert_eq!(sched.helper_count(), 0);
        let mut owner_box = sched.take(owner).unwrap();
        assert_eq!(owner_box.take_last_wait(), Some(WaitReason::Level0(0)));
        table.end_wait(0);
        assert_eq!(table.resolve(0), Some(small(7)));
        // The attempt completed before the park: no park, the owner requeued as if woken.
        let r1 = issued_attempt(&table, 1);
        let shell = table.claim(r1, false).unwrap();
        assert!(!table.complete(r1, shell, small(8)));
        assert_eq!(
            sched.park_level0(owner, owner_box, 1),
            Parked::WokenMeanwhile
        );
        assert!(!table.waiting(1), "cleared: a later wake is stale");
        assert!(!sched.wake_level0(&table, 1), "and none is sent");
        assert_eq!(sched.pick(WorkerId(0)), Some(owner));
        let owner_box = sched.take(owner).unwrap();
        assert_eq!(owner_box.last_wait, Some(WaitReason::Level0(1)));
        // A running attempt no entry stands for (its helper vanished): a reported deadlock.
        let r2 = issued_attempt(&table, 2);
        let _gone = table.claim(r2, false).unwrap();
        assert_eq!(sched.park_level0(owner, owner_box, 2), Parked::Waiting);
        let report = sched.deadlock_report().expect("nothing can wake it");
        assert!(
            report.contains(&format!("process {} waiting on a level0", owner.0)),
            "{report}"
        );
    }

    #[test]
    fn a_parallel_offer_goes_onto_the_issuing_workers_own_deque() {
        // ADR-022 C.3 (c): the token is pushed onto the issuing worker's own deque in the owner's
        // band — the continuation keeps its worker, a thief steals the token —, onto the pool's
        // injection queue from a thread that is no worker of the pool.
        let sched = parallel(2);
        sched.enter_worker(WorkerId(0));
        let table = Arc::new(Level0Table::new(7));
        let r = issued_attempt(&table, 0);
        assert!(sched.offer_level0(&table, r, 2, PoolId::DEFAULT));
        assert_eq!(
            sched.deques[0].queue.len(),
            1,
            "the issuing worker's own deque"
        );
        assert_eq!(sched.injector(PoolId::DEFAULT).len(), 0);
        let id = sched.pick(WorkerId(1)).expect("a thief steals the token");
        assert_eq!(sched.slot(id).unwrap().band(), 2, "the owner's band");
        let claim = sched.claim_level0(id).expect("claimed by the thief");
        assert!(!table.complete(r, claim.shell, small(3)));
        sched.retire_level0(id);
        assert_eq!(table.resolve(0), Some(small(3)));
        assert!(table.free(0));
        let other = std::thread::spawn({
            let table = Arc::clone(&table);
            let r = issued_attempt(&table, 1);
            let sched = Arc::new(sched);
            move || {
                assert!(sched.offer_level0(&table, r, 1, PoolId::DEFAULT));
                assert_eq!(sched.injector(PoolId::DEFAULT).len(), 1, "not a worker");
                assert_eq!(sched.helper_count(), 1);
            }
        });
        other.join().unwrap();
    }

    #[test]
    fn each_worker_publishes_the_process_it_runs_for_the_diagnostics() {
        // ADR-022 L.5 as amended by D43 (slice WS-E9.2): a worker's word names the process it
        // runs — a shell under its owner's pid, marked —, cleared at the run's end; the parked
        // object and steps are published at a safepoint and withdrawn when the worker resumes;
        // the counts are per pool, never which worker runs what.
        let sched = parallel(3).with_secondary_pool(2);
        assert_eq!(sched.worker_runs().len(), 5, "one record per worker thread");
        assert!(sched.worker_runs().iter().all(|run| run.pid.is_none()));
        sched.publish_run(WorkerId(0), 41, false);
        sched.publish_run(WorkerId(2), 41, true);
        sched.publish_run(WorkerId(3), 77, false);
        sched.publish_run(WorkerId(9), 5, false); // beyond the threads: ignored
        let runs = sched.worker_runs();
        assert_eq!(runs[0].pid, Some(Pid(41)));
        assert!(!runs[0].shell);
        assert_eq!(
            (runs[2].pid, runs[2].shell),
            (Some(Pid(41)), true),
            "the owner's pid, marked"
        );
        assert_eq!(
            (runs[3].pid, runs[3].pool),
            (Some(Pid(77)), PoolId::SECONDARY)
        );
        assert!(runs[1].pid.is_none() && runs[4].pid.is_none());
        assert!(sched.others_running(WorkerId(0)));
        let counts = sched.worker_counts();
        assert_eq!(counts.len(), 2);
        assert_eq!(
            (
                counts[0].pool,
                counts[0].workers,
                counts[0].busy,
                counts[0].attempts
            ),
            (PoolId::DEFAULT, 3, 2, 1)
        );
        assert_eq!(
            (
                counts[1].pool,
                counts[1].workers,
                counts[1].busy,
                counts[1].attempts
            ),
            (PoolId::SECONDARY, 2, 1, 0)
        );
        let object = Oop::from_address(0x1000);
        sched.publish_parked(WorkerId(3), object, 1234, false);
        let parked = sched.worker_runs()[3];
        assert_eq!(
            (parked.object, parked.steps, parked.parked_shell),
            (object, 1234, false)
        );
        // A collection in a round that the worker parks through moves it.
        let moved = Oop::from_address(0x2000);
        let mut visited = Vec::new();
        sched.trace_roots(mt_heap::Visit::Copy, &mut |oop| {
            visited.push(*oop);
            *oop = moved;
        });
        assert_eq!(visited, [object], "the one published object is a root");
        assert_eq!(sched.worker_runs()[3].object, moved);
        sched.clear_parked(WorkerId(3));
        assert_eq!(
            sched.worker_runs()[3].object,
            Oop::NULL,
            "withdrawn on resuming"
        );
        for w in [0, 2, 3] {
            sched.clear_run(WorkerId(w));
        }
        assert!(!sched.others_running(WorkerId(1)));
        assert!(sched.worker_counts().iter().all(|pool| pool.busy == 0));
        // Reference mode: one worker, the default pool's; a secondary pool it serves has none of
        // its own.
        let reference = reference(1).with_secondary_pool(4);
        reference.publish_run(WorkerId(0), 8, false);
        let counts = reference.worker_counts();
        assert_eq!(
            counts
                .iter()
                .map(|p| (p.workers, p.busy))
                .collect::<Vec<_>>(),
            [(1, 1), (0, 0)]
        );
        assert!(!reference.others_running(WorkerId(0)));
    }

    /// Windows' timer thread (ADR-026 B.4; the owner's decision D62): nothing here fires timers
    /// but the thread — no executor loop calls `fire_timers` —, so a sleep that ends at all ended
    /// by the thread.
    #[cfg(windows)]
    mod timer_thread {
        use super::*;

        /// A reference scheduler on the monotonic clock, shared as a session shares it
        /// (`manytalk run`, `serve`).
        fn shared_monotonic() -> Arc<Scheduler> {
            reference(1).with_clock(Clock::Monotonic).shared()
        }

        /// Spawns a process, picks it and parks it on a sleep of `millis` (`deadline_in`, the
        /// sleep primitive's deadline).
        fn sleeper(sched: &Scheduler, millis: u64) -> Pid {
            let (pid, parked) = sleeping(sched, millis);
            assert_eq!(parked, Parked::Waiting);
            pid
        }

        /// `sleeper` with the park's answer: a deadline that passes before the park has ended —
        /// a short one, this thread held up — meets the process still running, and the park
        /// answers the thread's wake (`WokenMeanwhile`, the process queued at once; WS-K49).
        fn sleeping(sched: &Scheduler, millis: u64) -> (Pid, Parked) {
            let pid = spawn_n(sched, 1, 1)[0];
            assert_eq!(sched.pick(WorkerId(0)), Some(pid));
            (pid, park_sleep(sched, pid, millis))
        }

        /// Parks `pid`, picked, on a sleep of `millis`.
        fn park_sleep(sched: &Scheduler, pid: Pid, millis: u64) -> Parked {
            let p = sched.take(pid).unwrap();
            let deadline = sched.deadline_in(millis);
            sched.park(pid, p, WaitReason::Sleep(deadline))
        }

        /// Waits, as the reference executor does when idle, until a process is queued; panics
        /// after `limit`.
        fn until_runnable(sched: &Scheduler, limit: Duration) {
            let started = Instant::now();
            while !sched.wait_for_runnable(limit) {
                assert!(started.elapsed() < limit, "nothing was queued in {limit:?}");
            }
        }

        /// Yields until `done`, at most `limit`.
        fn until(limit: Duration, what: &str, mut done: impl FnMut() -> bool) {
            let started = Instant::now();
            while !done() {
                assert!(started.elapsed() < limit, "{what}: not in {limit:?}");
                std::thread::yield_now();
            }
        }

        /// `sched` out of its `Arc` once this thread holds its last reference, at most `limit`:
        /// `Arc::try_unwrap` leaves nothing for the timer thread's `Weak` to upgrade in the same
        /// step, so the drop runs here. The thread holds the scheduler for a moment in each round
        /// (`run`'s upgrade), and a drop of the last `Arc` there runs on the thread (WS-K49).
        fn the_last_reference(mut sched: Arc<Scheduler>, limit: Duration) -> Scheduler {
            let started = Instant::now();
            loop {
                match Arc::try_unwrap(sched) {
                    Ok(alone) => return alone,
                    Err(shared) => {
                        assert!(
                            started.elapsed() < limit,
                            "the timer thread held the scheduler for {limit:?}"
                        );
                        sched = shared;
                        std::thread::yield_now();
                    }
                }
            }
        }

        #[test]
        fn the_timer_thread_ends_a_sleep_without_the_executor() {
            let sched = shared_monotonic();
            let started = Instant::now();
            let pid = sleeper(&sched, 5);
            until_runnable(&sched, Duration::from_secs(10));
            let elapsed = started.elapsed();
            assert!(elapsed >= Duration::from_millis(5), "early: {elapsed:?}");
            assert!(
                elapsed < Duration::from_secs(5),
                "the thread, not the timeout: {elapsed:?}"
            );
            // The timer counts as pending until the wake has queued the process: queued, it stops
            // counting once the thread has gone on from the wake (WS-K49).
            until(Duration::from_secs(10), "the timer handed over", || {
                sched.pending_timers() == 0
            });
            assert_eq!(sched.pick(WorkerId(0)), Some(pid));
            assert!(
                matches!(
                    sched.with_process(pid, |p| p.last_wait),
                    Some(Some(WaitReason::Sleep(_)))
                ),
                "the re-executed primitive finds its sleep woken"
            );
        }

        #[test]
        fn an_earlier_deadline_registered_during_a_later_wait_ends_first() {
            let sched = shared_monotonic();
            let late = sleeper(&sched, 2_000);
            let waits = &sched.timer_thread.control.waits;
            // The registration's signal ends the thread's first wait at once (the event remembers
            // it): its second is the wait for the late deadline (WS-K49).
            until(
                Duration::from_secs(10),
                "the thread armed the late deadline",
                || waits.load(Ordering::SeqCst) >= 2,
            );
            let started = Instant::now();
            let early = sleeper(&sched, 10);
            until_runnable(&sched, Duration::from_secs(10));
            assert!(
                started.elapsed() < Duration::from_millis(1_000),
                "the earlier deadline waited for the later one: {:?}",
                started.elapsed()
            );
            assert_eq!(sched.slot(early).unwrap().state(), SlotState::Runnable);
            assert_eq!(sched.slot(late).unwrap().state(), SlotState::Waiting);
            until(
                Duration::from_secs(10),
                "the signal re-armed the timer",
                || waits.load(Ordering::SeqCst) >= 3,
            );
        }

        #[test]
        fn the_timer_thread_ends_and_is_joined_with_its_scheduler() {
            // While it waits for a deadline far off, and while it waits for a signal alone (a park
            // held up past 1 ms meets the thread's wake: `sleeping`). The registration's signal
            // ends the thread's first wait at once (the event remembers it), so once a wait is
            // counted the thread may be going round again, the scheduler in hand: a plain `drop`
            // of the `Arc` here could leave the last reference to the thread, whose own drop the
            // next test pins (WS-K49; the release gate of 2026-11-27).
            for millis in [60_000u64, 1] {
                let sched = shared_monotonic();
                let (pid, parked) = sleeping(&sched, millis);
                assert!(
                    parked == Parked::Waiting || (millis == 1 && parked == Parked::WokenMeanwhile),
                    "{parked:?} ({millis} ms)"
                );
                let timer = sched
                    .timer_thread
                    .timer()
                    .expect("the first deadline started the thread");
                let control = &sched.timer_thread.control;
                if millis == 1 {
                    until_runnable(&sched, Duration::from_secs(10));
                    assert_eq!(sched.slot(pid).unwrap().state(), SlotState::Runnable);
                    until(Duration::from_secs(10), "a wait without a deadline", || {
                        control.idle_waits.load(Ordering::SeqCst) > 0
                    });
                } else {
                    until(Duration::from_secs(10), "the wait for the deadline", || {
                        control.waits.load(Ordering::SeqCst) > 0
                    });
                }
                let dropped = Instant::now();
                drop(the_last_reference(sched, Duration::from_secs(10)));
                assert!(
                    timer.upgrade().is_none(),
                    "the drop ended the thread, joined it and closed its timer ({millis} ms)"
                );
                assert!(dropped.elapsed() < Duration::from_secs(10));
            }
            // A scheduler shared another way, and the virtual clock, start no thread.
            let plain = Arc::new(reference(1).with_clock(Clock::Monotonic));
            sleeper(&plain, 1);
            assert!(plain.timer_thread.timer().is_none(), "not shared");
            let virtual_clock = reference(1).shared();
            sleeper(&virtual_clock, 1);
            assert!(virtual_clock.timer_thread.timer().is_none(), "virtual");
        }

        #[test]
        fn a_scheduler_dropped_on_its_timer_thread_ends_it_and_closes_the_timer() {
            // The module's "The end": when the thread's round held the last reference, the drop
            // runs on the thread, which does not join itself, and the thread ends at its next look
            // — the drop's signal ends its wait —, its timer closed (WS-K49). The round is held
            // inside its wake, the scheduler in hand, as in the handover test below.
            let sched = shared_monotonic();
            let pid = spawn_n(&sched, 1, 1)[0];
            let slot = sched.slot(pid).unwrap();
            let started = Instant::now();
            let held = loop {
                assert!(
                    started.elapsed() < Duration::from_secs(10),
                    "no wake held in 10 s"
                );
                assert_eq!(sched.pick(WorkerId(0)), Some(pid));
                if park_sleep(&sched, pid, 20) == Parked::Waiting {
                    let held = lock(&slot.process);
                    if slot.state() == SlotState::Waiting {
                        break held;
                    }
                }
                // This thread held up past the deadline before the park ended or before the lock
                // was taken (`sleeping`): the process is queued again, for another try.
                until_runnable(&sched, Duration::from_secs(10));
            };
            let timer = sched
                .timer_thread
                .timer()
                .expect("the first deadline started the thread");
            until(Duration::from_secs(10), "the thread's wake", || {
                slot.state() == SlotState::Runnable
            });
            assert_eq!(
                Arc::strong_count(&sched),
                2,
                "the round holds the scheduler"
            );
            drop(sched);
            drop(held);
            until(
                Duration::from_secs(10),
                "the thread's own drop ended it and closed its timer",
                || timer.upgrade().is_none(),
            );
        }

        #[test]
        fn a_timer_the_thread_hands_over_is_still_pending() {
            // ADR-011 notes "WS-K4" for timers: the thread wakes the sleeper while the reference
            // executor may ask whether anything can run. Held inside that wake — the slot already
            // `Runnable`, the process not yet queued — the timer must still count as pending,
            // else the process parked for good beside it is reported as a deadlock.
            let sched = shared_monotonic();
            let stuck = spawn_n(&sched, 1, 1)[0];
            assert_eq!(sched.pick(WorkerId(0)), Some(stuck));
            let p = sched.take(stuck).unwrap();
            sched.park(stuck, p, WaitReason::Future(ChildIdx::new(3, 1)));
            let pid = sleeper(&sched, 20);
            assert_eq!(sched.deadlock_report(), None, "the sleep is pending");
            let slot = sched.slot(pid).unwrap();
            // The wake takes the slot's process lock after its transition and before its push.
            let held = lock(&slot.process);
            until(Duration::from_secs(60), "the thread's wake", || {
                slot.state() == SlotState::Runnable
            });
            assert_eq!(sched.runnable_count(), 0, "inside the wake: not yet queued");
            assert_eq!(
                sched.deadlock_report(),
                None,
                "a timer being handed over is still pending"
            );
            assert_eq!(sched.pending_timers(), 1, "the timer the thread holds");
            drop(held);
            until(Duration::from_secs(60), "the push", || {
                sched.runnable_count() == 1 && sched.pending_timers() == 0
            });
            assert_eq!(sched.pick(WorkerId(0)), Some(pid));
            let p = sched.take(pid).unwrap();
            sched.park(pid, p, WaitReason::Future(ChildIdx::new(5, 1)));
            assert!(
                sched.deadlock_report().is_some(),
                "a real deadlock is still reported"
            );
        }

        #[test]
        fn timers_the_thread_fires_never_look_like_a_deadlock() {
            // The stress form of the test above: this thread is the reference executor, which
            // alone picks, parks and asks for the report whenever nothing is runnable; the timer
            // thread fires each sleep. At least 300 rounds, then more for up to 2 s.
            let sched = shared_monotonic();
            let stuck = spawn_n(&sched, 1, 1)[0];
            assert_eq!(sched.pick(WorkerId(0)), Some(stuck));
            let p = sched.take(stuck).unwrap();
            sched.park(stuck, p, WaitReason::Future(ChildIdx::new(3, 1)));
            let pid = spawn_n(&sched, 1, 1)[0];
            let started = Instant::now();
            let (mut rounds, mut checks) = (0u32, 0u64);
            while rounds < 300 || (rounds < 3_000 && started.elapsed() < Duration::from_secs(2)) {
                assert!(
                    started.elapsed() < Duration::from_secs(120),
                    "only {rounds} rounds in 120 s"
                );
                match sched.pick(WorkerId(0)) {
                    Some(picked) => {
                        assert_eq!(picked, pid);
                        let p = sched.take(pid).unwrap();
                        rounds += 1;
                        let deadline = sched.deadline_in(0);
                        sched.park(pid, p, WaitReason::Sleep(deadline));
                    }
                    None => {
                        checks += 1;
                        if let Some(report) = sched.deadlock_report() {
                            panic!("round {rounds}, check {checks}: {report}");
                        }
                    }
                }
            }
        }

        #[test]
        fn the_deadlines_are_the_workers_again_when_the_thread_has_ended() {
            let sched = Scheduler::shared(parallel(2));
            let pid = Pid(sched.next_pid().expect("a pid"));
            sched.install_running(pid, 1, PoolId::DEFAULT);
            let deadline = sched.deadline_in(60_000);
            sched.park(pid, process(pid.0), WaitReason::Sleep(deadline));
            assert!(sched.timer_thread.fires());
            assert_eq!(sched.next_deadline(), None, "the thread fires it");
            sched
                .timer_thread
                .control
                .ended
                .store(true, Ordering::SeqCst);
            assert_eq!(sched.next_deadline(), Some(deadline.0 * 1_000_000));
        }

        #[test]
        fn the_timer_thread_wakes_an_idle_parallel_worker() {
            // ADR-011 A.2: the thread's push goes to the injection queue and claims an idle
            // worker, as a completion's from the pool does; the worker's 20 s park ends at the
            // deadline, not at its timeout.
            let sched = Scheduler::new(Mode::Parallel { workers: 2 }).shared();
            let raw = sched.next_pid().expect("a pid");
            let pid = sched.spawn(process(raw), 1, PoolId::DEFAULT);
            assert_eq!(sched.pick(WorkerId(0)), Some(pid));
            let p = sched.take(pid).unwrap();
            let started = Instant::now();
            let deadline = sched.deadline_in(200);
            sched.park(pid, p, WaitReason::Sleep(deadline));
            let worker = {
                let sched = Arc::clone(&sched);
                std::thread::spawn(move || {
                    sched.enter_worker(WorkerId(1));
                    while !sched.wait_for_runnable(Duration::from_secs(20)) {
                        assert!(started.elapsed() < Duration::from_secs(20));
                    }
                    let found = sched.pick(WorkerId(1));
                    (found, started.elapsed())
                })
            };
            let (found, waited) = worker.join().unwrap();
            assert_eq!(found, Some(pid), "the worker takes the woken sleeper");
            assert!(
                waited >= Duration::from_millis(200) && waited < Duration::from_secs(10),
                "woken at the deadline: {waited:?}"
            );
        }
    }
}
