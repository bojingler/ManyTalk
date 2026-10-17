//! Rust-side conformance suites: GC stress, randomised scheduling, ledger invariants, fault
//! injection, sequential-consistency litmus tests and model checks.
//!
//! Specification: §34.3 (required interaction tests), §27.6.10 (required exhaustion tests);
//! ADR-003 (admission ledger, `AllocationClass`, schedule-injection hook); ADR-011 A.1
//! (arrive-and-hold checkpoints), G (the fault hook with its operation discriminator).
//!
//! Milestone M1 contents are the API shapes that the runtime and the tests share, amended by M2
//! slice 0:
//!
//! - [`fault`]: the seven injection points of §27.6.10 ([`InjectionPoint`]), the class of every
//!   runtime allocation ([`AllocationClass`]) and the operation discriminator
//!   ([`FaultOperation`]) — all `mt-core` types re-exported —, the allocator-level [`Governor`]
//!   decision trait and the runtime-wide [`FaultGovernor`] of `mt-ledger`, the
//!   [`CountingGovernor`] ("fail the n-th allocation of class C at point P during operation O")
//!   implementing both, and the [`FaultInjection`] handle the runtime consults before allocating.
//! - [`rng`]: [`Xorshift64Star`], the seeded generator behind randomised tests and the
//!   `--reference` scheduler's deterministic choices (`mt_core::rng` since M2 slice 1).
//! - [`schedule`]: [`ScheduleScript`], named checkpoints and the order a test wants them reached,
//!   validated against cycles before a run starts; [`ScheduleProgress`] with `arrive` (the
//!   arrival recorded, the hold decided separately) beside the strict `reach`; role bindings
//!   (`checkpoint_for`, `thread`). The module is `mt_sched::schedule` since M2 slice 1 (the
//!   scheduler installs scripts runtime-wide) and re-exported here under its old path.
//!
//! Requirement IDs follow `docs/conformance.md`. A Rust test that covers a matrix row names the
//! row in a `// conforms: X-27.6.10-01` comment; the corpus side uses the `<conforms: 'ID'>`
//! pragma that `tools/conformance_sync.py` collects.

pub mod fault;
pub mod rng;
/// Schedule scripts (`mt_sched::schedule`, re-exported under the M1 path).
pub mod schedule {
    pub use mt_sched::schedule::*;
}

pub use fault::{
    AllocationClass, CountingGovernor, FaultGovernor, FaultInjection, FaultOperation, Governor,
    InjectedFailure, InjectionPoint, NeverFail, UnknownSymbol,
};
pub use rng::Xorshift64Star;
pub use schedule::{
    Arrival, Checkpoint, ScheduleError, ScheduleProgress, ScheduleScript, ValidatedScript,
};
