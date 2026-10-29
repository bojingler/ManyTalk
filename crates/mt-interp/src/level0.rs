//! Restricted Level 0 (ADR-022; specification stage 7, §21–26, §34.2–34.4): the session's switch,
//! its counters, the runtime-internal checkpoints and the diagnostics primitives of N.1,
//! implemented beside [`crate::transactions`] as that module is beside the interpreter loop.
//!
//! # What slice M8.0 lands here (ADR-022 L.3), nothing of which speculates
//!
//! - **The switch** ([`crate::World::level0`]): `--level0` (`--level0=restricted`, A.1) sets it
//!   before anything runs, `manytalk build` never (the boot phase never speculates). `run_for`
//!   dispatches on it after a shell's and a transaction's tests (C.4): `Shell → Speculative`,
//!   `txn → InAttempt`, `World.level0 → Level0`, else `Plain`; the two new modes are skeletons
//!   whose access is `Plain`'s ([`crate::transactions::Level0`],
//!   [`crate::transactions::Speculative`]), so under the flag every send runs inline as today.
//! - **The counters** ([`Level0Counters`], N.1, N.3, B.4): what `RuntimeDiagnostics levelZero`
//!   answers beside the mode — zeros until WS-L1.1 counts.
//! - **The checkpoint names** of N.2 ([`CHECKPOINTS`]), registered and arrived at by nothing
//!   (WS-L1.1 arrives at them, WS-L1.2 holds an attempt at the helper's).
//! - **The primitives** of N.1, in the kernel table: [`prim_level0_mode`] (`level0Mode`, built:
//!   `#disabled` or `#restricted`, the one fact of the staged-conformance statement that is the
//!   session's, A.3), [`prim_level0_stats`] (`level0Stats`, built over the zero counters) and
//!   `level0WithoutDo`, registered as the always-failing placeholder
//!   (`crate::primitives::not_implemented`) with no corpus façade until WS-L1.2 builds it: a
//!   façade declaring an unimplemented primitive would fail R-21.1-04's test (`statement.rs`:
//!   every primitive the image uses is implemented).
//!
//! Every one of them is an implementation observation outside the whole-execution refinement
//! guarantee (§21.6, §31): a diagnostic, which changes no reference semantics.

use std::sync::atomic::{AtomicU64, Ordering};

use mt_core::Oop;
use mt_heap::Heap;
use mt_process::Process;

use crate::primitives::{PrimCall, PrimResult};
use crate::runtime::small;
use crate::{Interpreter, VmError};

/// `#level0Issued`: the continuation, after the hand-off, before it goes on (ADR-022 N.2; a hold
/// parks it with the attempt offered).
pub const ISSUED: &str = "level0Issued";
/// `#level0Started`: the helper, before the attempt's first instruction, through the
/// `Level0Boundary` frame's phase (N.2).
pub const STARTED: &str = "level0Started";
/// `#level0Completed`: the helper, the result computed, before the slot publishes it (N.2; a
/// hold keeps the attempt in flight while the continuation observes and waits, F.4).
pub const COMPLETED: &str = "level0Completed";
/// `#level0Resolving`: the continuation at an observation or a barrier, before it resolves
/// (N.2; a hold parks it with the attempt untouched).
pub const RESOLVING: &str = "level0Resolving";
/// `#level0Accepted`: after the slot's outcome, before the substitution (N.2).
pub const ACCEPTED: &str = "level0Accepted";
/// `#level0Dropped`: after the slot's outcome, before the rewind; the cancellation path arrives
/// once per slot it drops, before its rewind (N.2, C.8).
pub const DROPPED: &str = "level0Dropped";
/// `#level0Rewound`: after the rewind, before the inline send or the cancellation's delivery
/// (N.2, C.7, C.8).
pub const REWOUND: &str = "level0Rewound";

/// The runtime-internal checkpoints of restricted Level 0 (ADR-022 N.2, F.4; ADR-011 A.1 rule 5:
/// each before or after an effect, never inside one; an attempt's arrivals are recorded and never
/// rolled back), in the order an accepted attempt passes them — the names `tools/stage_plan.py`'s
/// stage-7 vocabulary carries beside the reused `childAccepted`, `leaseGranted`,
/// `leaseReturned`, `atomicEntered`, `scopeJoinParked`, `awaitOutcomeParked` and
/// `sharedWriteBeforeAcceptance` (K.1). Registered by slice M8.0, arrived at by nothing before
/// WS-L1.1.
pub const CHECKPOINTS: [&str; 7] = [
    ISSUED, STARTED, COMPLETED, RESOLVING, ACCEPTED, DROPPED, REWOUND,
];

/// The session's counters of restricted Level 0 (ADR-022 N.1, N.3, B.4; §31, §21.6): what
/// `RuntimeDiagnostics levelZero` answers after the mode, session-wide and relaxed — an
/// implementation observation, never a decision of the program's (§21.6). Slice M8.0 declares
/// them and nothing moves them, so the record answers zeros; WS-L1.1 counts (the candidates
/// considered, the attempts issued, their acceptances and drops by cause, the helped and the
/// waited-for observations, the rewinds, the predictor's suppressions and the attempts live).
#[derive(Debug, Default)]
pub struct Level0Counters {
    /// Sends considered for an attempt (C.1).
    pub candidates: AtomicU64,
    /// Attempts issued (C.3).
    pub attempts: AtomicU64,
    /// Attempts accepted at observation (C.5).
    pub accepted: AtomicU64,
    /// Attempts dropped, every cause (C.7).
    pub dropped: AtomicU64,
    /// Drops by a guard (B.2).
    pub dropped_by_guard: AtomicU64,
    /// Drops by a signal inside the attempt (§25.4).
    pub dropped_by_exception: AtomicU64,
    /// Drops by a moved code epoch (I; hook 8).
    pub dropped_by_epoch: AtomicU64,
    /// Drops by a cancellation or a termination (C.8).
    pub dropped_by_cancellation: AtomicU64,
    /// Drops by a resource refusal inside the attempt.
    pub dropped_by_pressure: AtomicU64,
    /// Observations that ran the attempt on the continuation's own worker (helping, C.5, H.1).
    pub helped: AtomicU64,
    /// Observations that waited on `#level0` for a running or held attempt (C.5).
    pub waited: AtomicU64,
    /// Rewinds of an issuing frame to its send (C.7, C.8).
    pub rewinds: AtomicU64,
    /// Candidacies the predictor suppressed (H.2).
    pub suppressed: AtomicU64,
    /// Attempts live now, issued and neither resolved nor freed (D.6, §29.1).
    pub live_attempts: AtomicU64,
}

impl Level0Counters {
    /// The fields of `RuntimeDiagnostics levelZero`'s record, in order (ADR-022 N.1; the corpus's
    /// names, a corpus choice): the session's mode, then the counters of
    /// [`snapshot`](Self::snapshot).
    pub const FIELDS: [&'static str; 15] = [
        "mode",
        "candidates",
        "attempts",
        "accepted",
        "dropped",
        "droppedByGuard",
        "droppedByException",
        "droppedByEpoch",
        "droppedByCancellation",
        "droppedByPressure",
        "helped",
        "waited",
        "rewinds",
        "suppressed",
        "liveAttempts",
    ];

    /// The counters in the record's order after the mode.
    pub fn snapshot(&self) -> [u64; 14] {
        [
            &self.candidates,
            &self.attempts,
            &self.accepted,
            &self.dropped,
            &self.dropped_by_guard,
            &self.dropped_by_exception,
            &self.dropped_by_epoch,
            &self.dropped_by_cancellation,
            &self.dropped_by_pressure,
            &self.helped,
            &self.waited,
            &self.rewinds,
            &self.suppressed,
            &self.live_attempts,
        ]
        .map(|counter| counter.load(Ordering::Relaxed))
    }
}

/// The Symbol `RuntimeDiagnostics levelZeroMode` answers for the session (ADR-022 N.1, A.3):
/// `restricted` under `--level0`, `disabled` otherwise.
pub fn mode_name(level0: bool) -> &'static str {
    if level0 { "restricted" } else { "disabled" }
}

/// `RuntimeDiagnostics class >> levelZeroMode` (`level0Mode`; ADR-022 N.1, A.3; §21.1, §21.6):
/// `#restricted` when the session runs with `--level0`, `#disabled` otherwise — the session's
/// switch ([`crate::World::level0`]), the one fact of the staged-conformance statement that is
/// the session's and not the image's (`StagedConformance current` reads it). Built in slice
/// M8.0 (L.3 names a placeholder; `levelZeroMode` must answer `#restricted` under the flag,
/// which a placeholder cannot). A diagnostic: never signals.
pub fn prim_level0_mode(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _call: &PrimCall,
) -> Result<PrimResult, VmError> {
    let name = mode_name(interp.world.level0());
    let symbol = interp.intern(heap, process, name.as_bytes())?;
    Ok(PrimResult::Return(symbol))
}

/// `RuntimeDiagnostics class >> levelZero` (`level0Stats`; ADR-022 N.1, N.3, B.4; §31, §21.6):
/// the read-only record `{ mode. candidates. attempts. accepted. dropped. droppedByGuard.
/// droppedByException. droppedByEpoch. droppedByCancellation. droppedByPressure. helped. waited.
/// rewinds. suppressed. liveAttempts }` ([`Level0Counters::FIELDS`]) — the session's mode as
/// `levelZeroMode` answers it, then the session-wide counters, Integers, never a value or a
/// location. Built in slice M8.0 over the counters nothing moves yet, so every count is 0; WS-L1.1
/// counts. A diagnostic: never signals.
pub fn prim_level0_stats(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _call: &PrimCall,
) -> Result<PrimResult, VmError> {
    let name = mode_name(interp.world.level0());
    let mode = interp.intern(heap, process, name.as_bytes())?;
    let counts = interp.world.level0_counters().snapshot();
    let mut values = [Oop::NULL; Level0Counters::FIELDS.len()];
    values[0] = mode;
    for (value, count) in values[1..].iter_mut().zip(counts) {
        *value = small(i64::try_from(count).unwrap_or(i64::MAX));
    }
    let record = crate::primitives::read_only_record(interp, heap, process, &values)?;
    Ok(PrimResult::Return(record))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_vocabulary_of_n_1_and_n_2() {
        // ADR-022 N.1, N.2 (slice M8.0): seven checkpoint names, distinct, all `level0…`; fifteen
        // record fields, the mode first; the counters answer zeros until WS-L1.1 counts.
        assert_eq!(CHECKPOINTS.len(), 7);
        let mut names = CHECKPOINTS.to_vec();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 7);
        assert!(CHECKPOINTS.iter().all(|n| n.starts_with("level0")));
        assert_eq!(Level0Counters::FIELDS[0], "mode");
        assert_eq!(Level0Counters::FIELDS[14], "liveAttempts");
        let counters = Level0Counters::default();
        assert_eq!(counters.snapshot(), [0; 14]);
        counters.dropped_by_epoch.fetch_add(2, Ordering::Relaxed);
        assert_eq!(
            counters.snapshot()[6],
            2,
            "droppedByEpoch is the seventh count"
        );
        assert_eq!(Level0Counters::FIELDS[7], "droppedByEpoch");
        assert_eq!(
            (mode_name(false), mode_name(true)),
            ("disabled", "restricted")
        );
    }
}
