//! Rust-side conformance suites: GC stress, randomised scheduling, ledger invariants, fault
//! injection, sequential-consistency litmus tests and model checks.
//!
//! Specification: §34.3 (required interaction tests), §27.6.10 (required exhaustion tests);
//! ADR-003 (admission ledger, `AllocationClass`, schedule-injection hook).
//!
//! Milestone M1 contents are the API shapes that the runtime and the tests share:
//!
//! - [`fault`]: the seven injection points of §27.6.10 ([`InjectionPoint`]), the class of every
//!   runtime allocation ([`AllocationClass`]), the [`Governor`] decision trait, the
//!   [`CountingGovernor`] ("fail the n-th allocation of class C at point P") and the
//!   [`FaultInjection`] handle the runtime consults before allocating.
//! - [`rng`]: [`Xorshift64Star`], the seeded generator behind randomised tests and the
//!   `--reference` scheduler's deterministic choices.
//! - [`schedule`]: [`ScheduleScript`], named checkpoints and the order a test wants them reached,
//!   validated against cycles before a run starts.
//!
//! Requirement IDs follow `docs/conformance.md`. A Rust test that covers a matrix row names the
//! row in a `// conforms: X-27.6.10-01` comment; the corpus side uses the `<conforms: 'ID'>`
//! pragma that `tools/conformance_sync.py` collects.

pub mod fault;
pub mod rng;
pub mod schedule;

pub use fault::{
    AllocationClass, CountingGovernor, FaultInjection, Governor, InjectedFailure, InjectionPoint,
    NeverFail, UnknownSymbol,
};
pub use rng::Xorshift64Star;
pub use schedule::{Checkpoint, ScheduleError, ScheduleProgress, ScheduleScript, ValidatedScript};
