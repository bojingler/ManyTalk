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
//!   timers (jumping the virtual clock in reference mode), waits for a service completion or
//!   reports a deadlock ([`Scheduler::deadlock_report`]).
//! - **Reference mode** (`Mode::Reference { seed }`) draws every scheduling decision from one
//!   [`Xorshift64Star`]: the band when several have runnable work, the quantum when another
//!   process is runnable, the order of simultaneous wakes, the yield at an unscripted
//!   checkpoint. Randomness is consumed only on real choices, so a fully constrained script is
//!   seed-independent (ADR-011 A.1 rule 4) and `--seed N` replays a run.
//! - **Parallel mode** (`Mode::Parallel { workers }`, ADR-011 A.2) keeps one deque per worker
//!   (three band queues under a mutex; the owner pops the front and requeues at the back,
//!   thieves take the back, pool-checked) beside the injection queue that takes the wakes and
//!   spawns of threads that are not workers; [`Scheduler::enter_worker`] binds a thread to its
//!   deque. The band is a deterministic weighted round-robin, the clock is real, nothing is
//!   drawn from the seed, and [`Scheduler::deadlock_report`] answers `None` while any process
//!   runs or waits in a queue (the executor confirms a suspected deadlock with the world
//!   stopped).
//!
//! # Invariants maintained
//!
//! - A slot is `Runnable` iff its pid is in exactly one run queue; `Running` iff a worker holds
//!   the `Box<Process>` (the slot's `process` is `None`); `Waiting` iff the process is in the
//!   slot with `wait_edge` set; `Terminal` once settled (a host's process stays in the slot
//!   for the host that created it, see [`Scheduler::take_terminal`]; a child's slot is
//!   forgotten, [`Scheduler::forget_settled`]).
//! - A wake of a `Running` process is remembered in `wake_pending` and consumed by the next
//!   `park` (`Parked::WokenMeanwhile`); a wake of a `Runnable` or `Terminal` process is a no-op;
//!   waking never removes entries from a wait list (spurious wakes are tolerated, ADR-011 B.2).
//! - Every process the scheduler holds is a GC root ([`Scheduler::trace_roots`]).
//! - [`Scheduler::wake_all`] allocates nothing (settlement calls it, §27.6.8); the in-place
//!   shuffle of simultaneous wakes needs no buffer.
//! - Checkpoint names a script does not declare are unconstrained and never errors (rule 3); a
//!   name bound to a role constrains only the process whose name is the role (rule 1); a
//!   process re-arriving at the name it holds passes through once released (ADR-011 B.2);
//!   a second process at a consumed name is the script error `AlreadyReached`.
//! - No API exposes a worker identity (ADR-006 hook 10); pids are the §31 diagnostic.

pub mod schedule;
mod scheduler;

pub use mt_core::Xorshift64Star;
pub use schedule::{
    Arrival, Checkpoint, ScheduleError, ScheduleProgress, ScheduleScript, ValidatedScript,
};
pub use scheduler::{
    DEFAULT_BAND, DEFAULT_QUANTUM, DEFAULT_WEIGHTS, FrameContext, Mode, Parked, ProcessInfo,
    ProcessSlot, Reach, Scheduler, ScriptStatus, SlotState,
};
