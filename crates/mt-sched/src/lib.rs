//! The scheduler of ADR-011 A.1: process slots, priority bands, park and wake, the seeded
//! decisions of reference mode, arrive-and-hold checkpoints with installed schedule scripts,
//! service and timer completions, deadlock detection; implements the `Quiescer` trait.
//!
//! Specification: §27.1–27.3 (scheduling, blocking-service pool, helping), §8.2 (cancellation
//! points), §31.1 (wait edges), §34.3 stage 2 (scripted interleavings); ADR-003 (scheduler,
//! schedule-injection hook), ADR-011 A.1 (the reference executor), B (the wait protocol).
//!
//! # Shape (M2 slices 1 and 2)
//!
//! - [`Scheduler`] is shared scheduling state behind interior mutability: every method takes
//!   `&self`, so the one worker of slice 1 and the N workers of slice 2 use the same API. It
//!   owns every `Process` that is not being stepped ([`ProcessSlot`], indexed by `Pid`), the
//!   three run queues, the seeded generator, the installed [`schedule::ScheduleScript`], the
//!   service table and the timer heap.
//! - The executor loop (`mt_interp::executor`, which steps the interpreter) is: `pick` →
//!   `take` → run a quantum → `requeue` / `park` / settle; when nothing is runnable it fires
//!   timers (jumping the virtual clock when no service operation is pending), waits for a
//!   service completion — on the monotonic clock at most until the earliest deadline
//!   ([`Scheduler::until_next_timer`]) — or reports a deadlock ([`Scheduler::deadlock_report`]).
//! - **The clock** ([`Clock`], ADR-011 notes "WS-K3"): sleeps end on the virtual clock in
//!   reference mode unless the host chooses the monotonic one ([`Scheduler::with_clock`]):
//!   `manytalk test` and the boot phase keep the virtual clock, a test device whose sleeps end
//!   as soon as nothing else can run and no service operation is pending; `manytalk run` and
//!   `manytalk serve` sleep in real time, as the parallel executor always does.
//! - **Windows' timer thread** (ADR-026 B.4; the owner's decision D62): Windows ends the standard
//!   library's timed waits on its 15.6 ms tick, so there a scheduler shared through
//!   [`Scheduler::shared`] fires its deadlines on the monotonic clock from a thread of its own,
//!   which waits on a high-resolution waitable timer (`mt_platform::HighResolutionTimer`) for the
//!   earliest one: started at the first such deadline a park registers, signalled by a park whose
//!   deadline comes before every pending one, ended and joined when the scheduler is dropped. Its
//!   wakes leave `wake_pending`, as a completion's do, and a timer it has taken counts as pending
//!   until its process is queued. The idle workers' parks and the reference executor's waits stay
//!   as they are; elsewhere nothing of it exists.
//! - **Reference mode** (`Mode::Reference { seed }`) draws every scheduling decision from one
//!   [`Xorshift64Star`]: the band when several have runnable work, the quantum when another
//!   process is runnable, the order of simultaneous wakes, the yield at an unscripted
//!   checkpoint. Randomness is consumed only on real choices, so a fully constrained script is
//!   seed-independent (ADR-011 A.1 rule 4) and `--seed N` replays a run.
//! - **Parallel mode** (`Mode::Parallel { workers }`, ADR-011 A.2) keeps one deque per worker
//!   (three band queues under a mutex with a lock-free length mirror; the owner pops the front
//!   and requeues at the back) beside an injection queue per pool that takes the wakes and
//!   spawns of threads that are not workers of the pool and the wakes made inside settlement;
//!   [`Scheduler::enter_worker`] binds a thread to its deque. A worker with nothing to do takes
//!   a share of its pool's injection queue or **steals half** of another worker's deque in one
//!   batch (the oldest work, highest band first); a spawn goes straight into the deque of a
//!   **spinning idle worker** of the child's pool, or into the injection queue; an idle worker
//!   polls for a few tens of microseconds, then sleeps on its own thread until a push claims and
//!   unparks it (one wake per push, none while a worker of the pool spins). A secondary pool
//!   ([`Scheduler::with_secondary_pool`], `--secondary-pool N`) has workers and an injection
//!   queue of its own, so pool eligibility (§6.6) is structural: no worker ever holds another
//!   pool's process. The band is a deterministic weighted round-robin, the clock is real,
//!   nothing is drawn from the seed, an unscripted checkpoint pass is logged per worker without
//!   a shared lock, and [`Scheduler::deadlock_report`] answers `None` while any process runs or
//!   waits in a queue (the executor confirms a suspected deadlock with the world stopped).
//! - **Stalled workers** (§27.2; ADR-011, "A host call and the queue behind its caller"): a worker
//!   marks itself for as long as it waits inside a step, as in a host call
//!   ([`Scheduler::mark_stalled`]), and on every eighth pick the pool's other workers look at the
//!   deques of the marked ones, so that what is queued behind the process it runs gets its turns
//!   although nobody else is idle.
//! - **Base priority** (§6.6, §8.11.6): [`Scheduler::set_band`] changes a live process's band
//!   wherever it is — a queued process moves into the new band of its queue, a waiting one is
//!   queued in it when woken, a running one when it next yields or parks; a push that read the
//!   old band meanwhile relocates the process itself, so the change is never lost.
//! - **Forgotten pids** (ADR-018 G.3, M4): [`Scheduler::forget_settled`] records every pid it
//!   forgets in the pid's slot shard, under the write lock it takes anyway, and
//!   [`Scheduler::take_forgotten`] hands them to the interpreter's next retirement batch, which
//!   retires the regions of their domains (`mt_interp::retirement`).
//! - **Drivers** (ADR-018 G.1, M4): a structured operation's invocations are started by drivers,
//!   slots of kind [`SlotKind::Driver`] without a process, whose ids lie beyond the pid space
//!   ([`Scheduler::is_driver`]): ordinary runnable entries of the bands, picked, requeued and
//!   stolen like processes, never listed by [`Scheduler::pids`] or [`Scheduler::snapshot`].
//!   [`Scheduler::request_drivers`] adds the missing ones of an operation,
//!   [`Scheduler::retire_driver`] retires one that found nothing ready unless a position became
//!   ready meanwhile, and [`Scheduler::helper_hint`] answers a runnable driver to an owner that
//!   joins its operation; the executor steps them (`mt_interp::executor`).
//! - **Helper entries** (ADR-022 C.3, C.5, H.1, H10; slice M8.0 lands them, called by nothing):
//!   a speculative attempt of restricted Level 0 is offered as a token, a slot of kind
//!   [`SlotKind::Helper`] whose id lies beyond the drivers' ([`HELPER_IDS`],
//!   [`Scheduler::is_helper`]) and which carries its owner's attempt table:
//!   [`Scheduler::offer_level0`] pushes it onto the issuing worker's own deque in the owner's
//!   band and pool and wakes one idle worker; [`Scheduler::claim_level0`] performs the claim's
//!   compare-and-swap on the owner's slot and hands the taker the shell ([`Level0Claim`]), a
//!   stale token being dropped on the floor — as [`Scheduler::pick`]'s `Helper` arm drops one
//!   before the executor sees it —; [`Scheduler::requeue_level0`] and
//!   [`Scheduler::retire_level0`] end a run; [`Scheduler::park_level0`] and
//!   [`Scheduler::wake_level0`] are the owner's wait on `WaitReason::Level0` under the slot's
//!   protocol (set `waiting`, re-read the state, park; publish, read `waiting`, wake). The
//!   functions are WS-L's in this file, the drivers' WS-A12's (ADR-022 L.7).
//!
//! # Invariants maintained
//!
//! - A slot is `Runnable` iff its pid is in exactly one run queue (or, in parallel mode, in
//!   transit from a victim's deque to a thief's during one batch steal); `Running` iff a worker holds
//!   the `Box<Process>` (the slot's `process` is `None`); `Waiting` iff the process is in the
//!   slot with `wait_edge` set; `Terminal` once settled (a host's process stays in the slot
//!   for the host that created it, see [`Scheduler::take_terminal`]; a child's slot is
//!   forgotten, [`Scheduler::forget_settled`]).
//! - A wake of a `Running` process is remembered in `wake_pending` and taken by the next `park`
//!   (`Parked::WokenMeanwhile`), which clears the flag only once its own transition has ended
//!   that park: by then the process may run elsewhere, the flag its next park's (slice WS-MW). A
//!   wake of a `Runnable` or `Terminal` process queues nothing, and only the reference worker's
//!   own such wake clears the flag again — parallel mode's wakes, and under either executor a
//!   completion's from the blocking-service pool (§27.1, [`Scheduler::service_completed`];
//!   ADR-011 notes "WS-K5") and on Windows the timer thread's (ADR-026 B.4), leave it for the
//!   next park, at worst a spurious wake; waking never removes entries from a wait list (spurious
//!   wakes are tolerated, ADR-011 B.2).
//! - Every process the scheduler holds is a GC root ([`Scheduler::trace_roots`]).
//! - [`Scheduler::wake_all`] allocates nothing (settlement calls it, §27.6.8); the in-place
//!   shuffle of simultaneous wakes needs no buffer.
//! - Checkpoint names a script does not declare are unconstrained and never errors (rule 3); a
//!   name bound to a role constrains only the process whose name is the role (rule 1); a
//!   process re-arriving at the name it holds passes through once released (ADR-011 B.2);
//!   a second process at a consumed name is the script error `AlreadyReached`, unless the
//!   binding is occurrence-qualified (ADR-018 I): then only the role's n-th arrival is
//!   constrained and its other arrivals, before and after, pass unconstrained.
//! - No API exposes a worker identity (ADR-006 hook 10); pids are the §31 diagnostic. Each worker
//!   publishes the process it runs ([`Scheduler::publish_run`], ADR-022 L.5 as amended by D43;
//!   slice WS-E9.2) for the diagnostics only, which answer counts: the workers of each pool
//!   ([`Scheduler::worker_counts`]) and, per process, the workers running it, its speculative
//!   attempts and its structured operations' members — never which worker runs what.

// ADR-032 E.10 (slice WS-K92, round GC0's M1): the idle trigger's quiet, kept by the scheduler.
pub mod quiet;
pub mod schedule;
mod scheduler;

pub use mt_core::Xorshift64Star;
pub use quiet::{IdleDue, IdleKind, IdleOutcome, IdleReport, IdleSetting};
pub use schedule::{
    Arrival, Checkpoint, ScheduleError, ScheduleProgress, ScheduleScript, ValidatedScript,
};
pub use scheduler::{
    BANDS, Clock, DEFAULT_BAND, DEFAULT_QUANTUM, DEFAULT_WEIGHTS, FrameContext, HELPER_IDS,
    Level0Claim, Level0Reach, Mode, Parked, PoolWorkers, ProcessInfo, ProcessSlot, Reach,
    Scheduler, ScriptStatus, SlotKind, SlotState, Stalled, Waited, WorkerRunInfo,
};
