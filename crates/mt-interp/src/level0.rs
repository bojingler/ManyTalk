//! Restricted Level 0 (ADR-022; specification stage 7, §21–26, §34.2–34.4): the session's switch,
//! its counters, the runtime-internal checkpoints, the diagnostics primitives of N.1, and since
//! slice WS-L1.1 the mechanism itself — implemented beside [`crate::transactions`] as that module
//! is beside the interpreter loop.
//!
//! # What slice M8.0 landed (ADR-022 L.3)
//!
//! The switch ([`crate::World::level0`], `--level0`), `run_for`'s dispatch in C.4's order
//! (`Shell → Speculative`, `txn → InAttempt`, `World.level0 → Level0`, else `Plain`), the
//! checkpoint names of N.2 ([`CHECKPOINTS`]), the counters ([`Level0Counters`]) and the
//! primitives `level0Mode` ([`prim_level0_mode`]) and `level0Stats` ([`prim_level0_stats`]) beside
//! the placeholder `level0WithoutDo`, which WS-L1.2 builds with its façade.
//!
//! # What slice WS-L1.1 builds here (ADR-022 B–E, H.1–H.2, I, N.1–N.3)
//!
//! - **Candidacy** (`Interpreter::level0_classify`, `Interpreter::level0_consider`, C.1,
//!   B.1, B.3, H.2): at a `Send` or `SuperSend` of the [`crate::transactions::Level0`] mode
//!   resolved to a compiled method without a primitive, one bit test of the method-cache entry's
//!   summary byte (`SUMMARY_CANDIDATE`; the byte computed at the entry's first consideration on
//!   the worker from the static summary — [`mt_bytecode::summary::candidacy_of`] over the
//!   method's and its blocks' bytecodes, kept in the worker's predictor record, [`Predictor`],
//!   across the cache's emptying at a collection) — the summary says `MAY_SPECULATE` and the
//!   cost hint (`HAS_LOOP` or [`LEVEL0_ELIGIBLE_SENDS`] sends) holds —; then the predictor does
//!   not suppress it (its record of the method on the worker exists and counts down no
//!   suppression); the process
//!   is unmasked, has its home region, selects no allocation domain and has no default
//!   allocation lease, and is scheduled (a materialised frame issues too: its temporary stores
//!   are barriers); the receiver is
//!   an immediate, `nil`, `true`, `false`, a tag-1 object, a class, or an object of the
//!   process's home tag when the summary has `NO_RECEIVER_READ`; every argument is an immediate,
//!   a tag-1 object, a class, a block admitted by its manifest (B.2) or another object of the
//!   process's home tag — a borrowed, region-0 or shared object is refused (F.5's stance); the
//!   send is not the one a rewind left its frame at (H.3); a slot of the table is free.
//!   Otherwise the send runs inline, exactly as without the flag.
//! - **The issue** (C.3; H10 step 1): the slot's rewind point (the frame, the send's `pc`, the
//!   operand height below the receiver, the frame's temporaries and the operands pending under
//!   the receiver, the receiver and arguments),
//!   the shell prepared (`ProcessKind::Shell`, the owner's `Process` object, an authority
//!   context with the owner's home and no principal of its own, a `Level0` attempt record with
//!   a fresh id and the code epoch, a `Level0Boundary` frame and the method activated above it
//!   over the moved operands), the helper entry offered to the issuing worker's own deque
//!   (`Scheduler::offer_level0`), `Oop::deferred(slot, generation)` pushed as the send's result,
//!   `#level0Issued`.
//! - **Resolution** (`Interpreter::level0_resolve`, C.5, C.6, D.3, D.4): every live slot in
//!   issue order — `Done`: the code epoch validated, the chunks relabelled committed
//!   (`Heap::commit_attempt(id, None)`), `#level0Accepted`, the result substituted in every
//!   stack and temporary slot of the issuing frame and in the later slots' snapshots, the slot
//!   `Resolved` until its frame has returned (D.5; freed lazily, `Interpreter::level0_sweep`) —
//!   since slice WS-L1.5 freed at its acceptance;
//!   `Dropped`: `#level0Dropped`, the rewind, `#level0Rewound`; `Issued`, `Preempted`, `Running`
//!   or `Held`: the observing instruction waits (`ReExecuteWait::Level0`, `WaitReason::Level0`),
//!   the executor helping an unclaimed attempt or parking the owner under C.5's protocol
//!   (`Executor::level0_wait`).
//! - **The rewind** (`Interpreter::level0_rewind`, C.7): every later live slot dropped and
//!   freed, the frames above the issuing one dropped without their cleanups, the frame's region
//!   rebuilt from its base — the temporaries and the pending operands from the snapshot, then the
//!   send's receiver and arguments —, `pc` at the send, which then executes inline once (H.3).
//! - **Cancellation and termination** (`Interpreter::level0_cancel`, `Interpreter::level0_end`,
//!   C.8): every live slot dropped (`#level0Dropped` each), the frame rewound to the earliest
//!   live send (`#level0Rewound`), the cancellation delivered from there; a terminating process
//!   drops its slots the same way. The drop request is stored before the slot's compare-and-swap
//!   (C.8's order, which `level0_model.rs` checks against the other: the Dekker pair of the
//!   helper's `Running → Done` and its second look), so a running attempt stops at the request
//!   or its helper's second look drops it, and the slot is freed once its shell is back.
//! - **The speculative attempt's end** (`Interpreter::level0_drop`, C.4, B.2): a guard, a
//!   signal, a moved epoch or a drop request empties the shell's frames above its boundary
//!   without their cleanups and records the cause in the boundary's phase; the helper's loop
//!   (`Executor::run_level0_attempt`) discards the chunks and publishes the drop.
//! - **The predictor** (H.2): per worker, two-way sets of records keyed by the class index and the
//!   identity hashes of the selector and the method — stable across collections — (and the code
//!   epoch until slice WS-L2.3); since slice WS-K69 a method that may be a candidate always gets
//!   a record, a full set giving the way of a record unused since the set's last eviction, else
//!   of the one that keeps least alone, the evicted lesson published to the workers' shared
//!   table (until then a record with a history never gave its way, and a method without a
//!   record was no candidate on that worker); suppression after
//!   the first drop of any cause or after [`LEVEL0_ZERO_OVERLAP`] consecutive zero-overlap
//!   observations (the owner helped or waited, or the attempt was shorter than
//!   [`LEVEL0_FLOOR_NS`]) for the next 2^k candidacies, k from 1 to [`LEVEL0_BACKOFF_MAX`], then
//!   until the epoch moves (since slice WS-L2.3 until the method changes, the epoch no longer in
//!   the key). The reference executor reads no clock for it (F.4's replay).
//! - **The counters** ([`SessionCounters`], N.1, N.3): per worker, on their own cache lines,
//!   summed by `RuntimeDiagnostics levelZero`.
//! - **The checkpoints** of N.2 (`Interpreter::level0_arrive`): every arrival recorded in the
//!   checkpoint trace, an unconstrained one a seeded decision of the reference executor as
//!   every runtime-internal checkpoint is (ADR-011 A.1; the helper's under its owner's name);
//!   a hold at them is WS-L1.2's (L.5) and is passed.
//!
//! # What slice WS-L1.2 builds here (ADR-022 H.2, F.4, N.1–N.3)
//!
//! - **The predictor's policy** (`zero_overlap`, `Interpreter::level0_zero_overlap`, H.2): an
//!   attempt's overlap is credited for what it ran while its owner was busy. Under the parallel
//!   executor an attempt shorter from its issue to its completion than [`LEVEL0_FLOOR_NS`] — since
//!   slice WS-L1.5 an attempt whose own run is shorter than [`LEVEL0_RUN_FLOOR_NS`] — is
//!   zero overlap whatever its owner did; one its owner neither helped nor waited for is overlap;
//!   one it helped or waited for is overlap when that wait was shared with a later attempt — in
//!   flight on another worker or done beside it (the n-way kernel's first observation, its other
//!   attempts done behind it) — or when the attempt had run [`LEVEL0_CREDIT_NS`] on a helper before
//!   the owner came to wait (the kernel's last). The reference executor keeps L1.1's rule, helped
//!   or waited, and
//!   reads no clock. The thrash workload — attempts a guard drops, attempts observed at once,
//!   alone — stays suppressed. The lesson is learnt on the worker that observes, the method's
//!   record found by the send's keys (`SendKey`, kept in the issue record).
//! - **The suppression bit** (`SUMMARY_SUPPRESSED`, the byte's table at `SUMMARY_UNKNOWN`):
//!   a method the predictor suppresses for a count of candidacies has `SUPPRESSED` and not
//!   `CANDIDATE` in its cache entry's byte, which names its record in a parallel array; its send
//!   counts the back-off down there without the predictor's lookup
//!   (`Interpreter::level0_candidacy`, out of line), and the countdown's end sets `CANDIDATE`
//!   again. A method suppressed until the epoch moves has neither bit and costs the send one test
//!   of the byte, as a method the summary rejects: it is no candidate, counted as none.
//! - **`withoutLevelZeroDo:`** ([`prim_level0_without_do`], N.1, F.2): a count on the process,
//!   `Process.level0_off`, raised by the primitive and lowered by its `Level0Without` frame's drop
//!   hook on every exit of the block, tested at the head of a candidate send's consideration.
//! - **The holds** (F.4, N.2): a helper checkpoint — `#level0Started`, `#level0Completed` — held by
//!   a script holds the attempt, its entry parked in the hold list
//!   (`Interpreter::level0_arrive_helper`, `mt_sched::Scheduler::reach_level0`, the executor's
//!   `run_level0_attempt`): the shell handed back `Held`, its boundary frame's phase recording the
//!   checkpoint, the release re-offering the hold's token, the one that claims `Held → Running`.
//!   The continuation's own checkpoints hold its process: `#level0Resolving`, `#level0Accepted`
//!   and `#level0Dropped`, arrived at before their effects, park the observing instruction
//!   (`Resolution::Hold`) to execute again; `#level0Issued` and `#level0Rewound`, after theirs,
//!   park it under a `Level0Checkpoint` frame that arrives again; the cancellation's arrivals are
//!   passes that never hold (`Interpreter::level0_pass`).
//!
//! # What slice WS-L1.5 changes here (ADR-022 C.1, D.5, H.2)
//!
//! - **A refusal teaches the record** (`Interpreter::level0_refused`): a candidacy refused at
//!   C.1 item 2 — a receiver or an argument an attempt may not read — backs the method's record
//!   off as a drop does, and the method cache's entry follows the suppression; a send whose
//!   receiver is never admissible (`OrderedCollection >> roomFor:`) stops paying its candidacy
//!   test at every send.
//! - **An accepted slot is freed at its acceptance** (`Interpreter::level0_accept`; D.5 amended):
//!   its deferred reference substituted wherever it can stand — the issuing frame's region to the
//!   stack's top, the later live slots' snapshots (D.4) —, nothing reads the slot again, so a loop
//!   in a long-lived frame keeps speculating instead of filling the table with resolved slots.
//! - **One cap per kind of lesson**: a drop or a refusal backs off to
//!   [`LEVEL0_DROP_BACKOFF_MAX`], a run of zero-overlap observations to [`LEVEL0_BACKOFF_MAX`].
//! - **The floor on the attempt's own run** (`zero_overlap`): an attempt that ran is measured from
//!   its first run's start to its completion against [`LEVEL0_RUN_FLOOR_NS`]; one without a
//!   recorded start from its issue against [`LEVEL0_FLOOR_NS`].
//!
//! # The per-method attribution (slice WS-L1.5, for WS-C9.1)
//!
//! The measuring build `level0-stats` (never shipped) counts the session's events per candidate
//! method — candidacies, suppressions, refusals by C.1's cause, attempts, acceptances, drops by
//! cause, rewinds, the lessons that lengthen a suppression, the accepted attempts' own runs —
//! into the worker's table of `crate::level0_stats`, which `manytalk` reports at exit. Its
//! statements stand beside the session's counters under `#[cfg(feature = "level0-stats")]`, a
//! refusal the default build answers with `?` counted by a look of its own before it, so that the
//! default build compiles none of it.
//!
//! # What slice M9.0 declares here (ADR-028 O.3, A.2, B.4, B.7, R.1–R.3)
//!
//! The vocabulary of broader Level 0 (stage 8, `--level0=broad`), nothing of which opens a chain:
//! the session's form ([`Level0Form`]: `Off`, `Restricted`, `Broad`), which
//! `RuntimeDiagnostics levelZeroMode` answers as `#disabled`, `#restricted` or `#broad`; the three
//! checkpoints of R.2 ([`VALIDATED`], [`PUBLISHED`], [`RECOVERED`]) registered after N.2's seven in
//! [`CHECKPOINTS`] and arrived at by nothing; the chain's counters after N.1's in
//! [`Level0Counters`] — `segments` to `resolvedAtPickEnd`, zero —; the stream defaults
//! [`LEVEL0_CHAIN_ENTRIES`] and [`LEVEL0_CHAIN_STEPS`], read by nothing; and the primitive
//! `level0ResetPredictor` registered as an always-failing placeholder (R.1; slice WS-L2.3 builds it
//! with its façade). Under `broad` every send behaved as under `restricted` until slice WS-L2.1:
//! `run_for` dispatched both forms to the [`crate::transactions::Level0`] mode.
//!
//! # What slice WS-L2.1 builds (ADR-028 B–E, I.1, I.2, I.5, B.7, J.1–J.3, R.2, R.3)
//!
//! Broader Level 0's chain of segments, in [`crate::level0_chain`] (its module documentation has
//! the mechanism): under `--level0=broad` the issue opens a segment (`level0_issue`'s last
//! steps); a process with an open chain runs in the [`crate::transactions::Level0Chain`] mode,
//! whose barriers are this module's with E.1's row 10 changed (`level0_chain_barrier`); a
//! candidate send under an open chain refuses an operand an unreleased segment allocated; an
//! accepted slot is held `Resolved` until its segment is released or recovered
//! (`level0_accept_slot`, D.1 step 2); the cancellation and the termination recover the chain at
//! its frontier first (D.8); the three checkpoints of R.2 are arrived at and the chain's counters
//! counted (R.3).
//!
//! # What slice WS-L2.3 changes (ADR-028 J.4, R.1; WS-L2.1's finding 11)
//!
//! The predictor, in a module of its own since ([`crate::level0_predictor`], whose documentation
//! has the three tables): the method records keyed by the callee's identity rather than the code
//! epoch, so that a lesson lasts until its method changes (J.4 item 3); the workers' shared table
//! merged into a record at its classification and before each lesson, a lesson that changes a
//! record published (`Interpreter::level0_adopt`, `Interpreter::level0_publish`); the site
//! records, looked up by a candidacy only when its method's record says one of its sites has a
//! lesson (`Interpreter::level0_site_suppressed`, J.4 item 1) — the summary byte left alone —;
//! the recovery lessons a chain's recovery teaches (`Interpreter::level0_teach_site`, J.4 item 2,
//! called by [`crate::level0_chain`]); the reset [`prim_level0_reset_predictor`] (R.1) with
//! `Interpreter::level0_forget`, which `Interpreter::run_level0` calls on every worker after a
//! reset; and the issue's site, `Level0Issue.code`. A `Dropped` slot at the frontier of a chain a
//! barrier inside a primitive recovers is counted and teaches its method (finding 11).
//!
//! Every one of the diagnostics is an implementation observation outside the whole-execution
//! refinement guarantee (§21.6, §31): it changes no reference semantics.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use mt_bytecode::layout::{block, method};
use mt_bytecode::summary::{self, Candidacy};
use mt_core::layout::{block_closure, capture_manifest_object as cm, well_known_classes};
use mt_core::{AttemptId, CheckpointId, Oop, Pid, PoolId, Tag, WorkerId};
use mt_heap::Heap;
use mt_process::attempt::EntryCheckpoint;
use mt_process::{
    Attempt, AttemptKind, DropCause, FrameKind, FrameRef, LEVEL0_SLOTS, Level0Phase, Level0Ref,
    Level0State, Level0Table, Marker, NativeKind, Process, ProcessKind, ProcessState,
    ReExecuteWait, Termination, WaitReason,
};
use mt_sched::{Level0Reach, Reach};

use crate::level0_predictor::{LessonKey, PredictorRecord, SiteKey};
#[cfg(feature = "level0-stats")]
use crate::level0_stats::Refusal;
use crate::primitives::{PrimCall, PrimResult};
use crate::runtime::{rt_bytes, rt_slot, small};
use crate::{Interpreter, Step, VmError};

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
/// `#level0Validated`: the owner under `--level0=broad`, after a resolution's whole-chain
/// validation, before the first slot's resolution (ADR-028 R.2, D.1 step 1, D.2: a hold there lets
/// another process write after the validation, `F-34.3-127`). Registered by slice M9.0, arrived at
/// since slice WS-L2.1.
pub const VALIDATED: &str = "level0Validated";
/// `#level0Published`: the owner, after a segment's release, before the next slot's resolution
/// (ADR-028 R.2, D.3; D.7's step 3 and F.2's injection point). Registered by slice M9.0.
pub const PUBLISHED: &str = "level0Published";
/// `#level0Recovered`: the owner, after a recovery's discard and restoration, before the
/// re-execution, its cause in the arrival's record (ADR-028 R.2, D.4). Registered by slice M9.0.
pub const RECOVERED: &str = "level0Recovered";

/// The runtime-internal checkpoints of restricted Level 0 (ADR-022 N.2, F.4; ADR-011 A.1 rule 5:
/// each before or after an effect, never inside one; an attempt's arrivals are recorded and never
/// rolled back), in the order an accepted attempt passes them — the names `tools/stage_plan.py`'s
/// stage-7 vocabulary carries beside the reused `childAccepted`, `leaseGranted`,
/// `leaseReturned`, `atomicEntered`, `scopeJoinParked`, `awaitOutcomeParked` and
/// `sharedWriteBeforeAcceptance` (K.1). Arrived at since WS-L1.1 while a script declares them
/// or a process awaits them (`Interpreter::level0_arrive`). Since slice M9.0 (ADR-028 R.2) the
/// three of broader Level 0's chain follow N.2's seven — `#level0Validated`,
/// `#level0Published`, `#level0Recovered`, each before or after an effect —, registered here and
/// in `tools/stage_plan.py`'s stage-8 vocabulary and arrived at since slice WS-L2.1;
/// a [`NativeKind::Level0Checkpoint`] frame names a checkpoint by its index here, so the order of
/// the seven stays.
pub const CHECKPOINTS: [&str; 10] = [
    ISSUED, STARTED, COMPLETED, RESOLVING, ACCEPTED, DROPPED, REWOUND, VALIDATED, PUBLISHED,
    RECOVERED,
];

/// The predictor's floor (ADR-022 H.2, H.5; open question 13, a stream default P2.2 sets by its
/// numbers): under the parallel executor an attempt whose duration from its issue to its
/// completion is shorter than 15 µs counts as a zero-overlap observation, whatever its owner did
/// meanwhile. Slice WS-L1.1 measured the issue to the observation; slice WS-L1.2 measures H.2's
/// "`issued_ns` to `Done`". 30 µs until slice WS-L1.4 — three times the measured push wake of
/// A11.6 (7–13 µs) —; 15 µs since, on WS-P2.2's Hold 6 (a one-constant build against c28a66e at
/// an equal-length path; its Hold 7 measured it beside the full table's fail-fast): the eight-way
/// kernel of 10 µs bodies goes from 1.01× to 1.86× on 15 workers, its attempts no longer found
/// under the floor, while the four-way one stays at 1.00× (its attempts still finish under 15 µs)
/// and `thrash`, idle and the 1 µs and 100 µs kernels do not move. Since slice WS-L1.5 it measures
/// only an attempt without a recorded start; an attempt that ran is measured on its own run, the
/// wake left out, against [`LEVEL0_RUN_FLOOR_NS`].
pub const LEVEL0_FLOOR_NS: u64 = 15_000;

/// The run that credits an attempt its owner waited for or helped (ADR-022 H.2 as slice WS-L1.2
/// built it; a stream default P2.2 sets by its numbers): under the parallel executor, an attempt
/// that ran on a helper at least this long before its owner came to wait for it overlapped the
/// owner's own work by that much, and its observation is no zero-overlap one though the owner
/// waited for the rest. Set to [`LEVEL0_FLOOR_NS`] by definition, and so 15 µs since slice
/// WS-L1.4: an attempt that ran as long as the floor beside its owner has repaid its hand-off.
pub const LEVEL0_CREDIT_NS: u64 = LEVEL0_FLOOR_NS;

/// The floor on an attempt's own run (ADR-022 H.2; slice WS-L1.5, a stream default the slice sets
/// by its numbers): under the parallel executor an attempt whose own run —
/// its first run's start to its completion, `note_started` to `note_done` — is shorter than 5 µs
/// counts as a zero-overlap observation, whatever its owner did; an attempt without a recorded
/// start is measured from its issue against [`LEVEL0_FLOOR_NS`]. The run leaves the wake out, so
/// its floor is the attempt's fixed cost — the issue, the hand-off and the acceptance, about
/// 2.4 µs a round trip on 15 workers (WS-P2.2's `handoff` row with the zero-overlap lesson off) —
/// twice over, not the wake's: against 15 µs every 10 µs body would be zero overlap, the run being
/// never longer than the issue-to-completion time the issue's floor measures (the slice measured
/// the run against 15 µs as well: ADR-022's notes of slice L1.5).
pub const LEVEL0_RUN_FLOOR_NS: u64 = 5_000;

/// Consecutive zero-overlap observations after which the predictor suppresses a method (H.2; a
/// stream default).
pub const LEVEL0_ZERO_OVERLAP: u8 = 4;

/// The largest back-off exponent (H.2; a stream default P2.2 sets by its numbers): a method
/// suppressed for the 2^k candidacies after its k-th lesson, k from 1 to 10, and then until the
/// method changes (until the code epoch moved, before slice WS-L2.3). Slice WS-L1.4 tried 2 and
/// kept 10. WS-P2.2's Hold 6 measured the corpus's common tests at +9.9 % under the flag with the
/// cap at 2 against +12.0 % without, but its Hold
/// 7, beside the 15 µs floor and the full table's fail-fast, did not confirm it (10.9 % against
/// 10.0 %, the base ranging 10.0–12.1 % across holds) and cut the eight-way 10 µs kernel's gain to
/// 1.67× from the floor's 1.86×: a third back-off lasting until the epoch moves took 7 876 of
/// 100 000 sends out of candidacy. Since slice WS-L1.5 it serves the zero-overlap lessons alone:
/// a drop or a refusal backs off to [`LEVEL0_DROP_BACKOFF_MAX`].
pub const LEVEL0_BACKOFF_MAX: u8 = 10;

/// The largest back-off exponent after a lesson of the drop kind — a drop of any cause, or a
/// refusal of the send's operands — (H.2; slice WS-L1.5, a stream default): a method dropped or
/// refused is suppressed for 2 and then 4 candidacies, and after its third such lesson until the
/// method changes (since slice WS-L2.3; until the code epoch moved before), while a zero-overlap
/// lesson keeps
/// [`LEVEL0_BACKOFF_MAX`] (one exponent counts both kinds; each kind's lesson checks its own
/// cap). WS-P2.2's Hold 6 measured a cap of 2 shortening the corpus's drops (3 before a lasting
/// suppression instead of 11), and its Hold 7 found one cap of 2 for both kinds cutting the
/// floor's gain on the 10 µs kernels: zero-overlap lessons need the longer back-off.
pub const LEVEL0_DROP_BACKOFF_MAX: u8 = 2;

/// The cost hint's send count (H.2; a stream default): a method without a backward jump is
/// eligible when its code makes at least this many sends — a short straight-line method cannot
/// repay a wake.
pub const LEVEL0_ELIGIBLE_SENDS: u8 = 4;

/// The bound of a chain's logs under broader Level 0 (ADR-028 B.4, F.1; a stream default slice
/// WS-P6.2 sizes; declared by slice M9.0, read since slice WS-L2.1 by the chain's access): a chain whose undo
/// log, read set and redo buffer together hold 4 096 entries makes its next access that would log
/// a barrier — the chain resolved first, released or recovered, the access then run in the
/// `Level0` mode as ordinary execution —, as an entry that cannot be reserved does. Speculation is
/// constrained, never the program (§23.7.7).
pub const LEVEL0_CHAIN_ENTRIES: usize = 4096;

/// The owner's steps a chain may hold a buffered write for under broader Level 0 (ADR-028 B.7;
/// §26.1, §26.4; a stream default slice WS-P6.2 sets; declared by slice M9.0, read since slice
/// WS-L2.1 by `Interpreter::level0_chain_bound`): when a quantum of the `Level0Chain` mode ends, a
/// chain whose redo buffer
/// holds a write is resolved once its owner has run this many steps since the chain's first
/// buffered write — 65 536, the 64 quanta of 1 024 steps a pick runs (the executor's
/// `RUN_ON_QUANTA`, [`mt_sched::DEFAULT_QUANTUM`]) —, and any chain once it has been open for four
/// times as many, so that a buffered write reaches a polling peer.
pub const LEVEL0_CHAIN_STEPS: u64 = 65_536;

/// The owner's steps after which a live attempt is resolved though nothing has observed it (§26.3):
/// under restricted Level 0 counted from the issue of the earliest one (ADR-022 H.3 as amended;
/// `Interpreter::level0_bound`), under broader Level 0 from the opening of the chain (ADR-028 B.7;
/// `Interpreter::level0_chain_bound`). A loop that observes nothing ends only by what a send before
/// it does, so without the bound it would run for ever.
pub const LEVEL0_LIVE_STEPS: u64 = 4 * LEVEL0_CHAIN_STEPS;

/// The records of a worker's predictor at the least (H.2): [`PREDICTOR_WAYS`] per set, the set
/// chosen by the class index and the selector as the method cache's entry is. Since slice WS-K82
/// (the size audit's F3) the floor of [`crate::level0_predictor::Level0Sizes::records`], a
/// record per four of the image's methods: 4 096 for today's image.
pub const PREDICTOR_ENTRIES: usize = 1024;
/// The predictor's associativity (slice WS-L1.1): two records per set, so that two hot methods
/// whose sends meet in one set both keep their history.
pub const PREDICTOR_WAYS: usize = 2;

/// The method cache's summary byte of an entry not yet classified (ADR-022 B.1: `UNKNOWN` at
/// fill in every mode, computed at the first consideration in the `Level0` mode). The byte's
/// packing — [`SUMMARY_KNOWN`] (bit 7), [`SUMMARY_CANDIDATE`] (0), [`SUMMARY_NO_RECEIVER_READ`]
/// (1) and, since slice WS-L1.2, [`SUMMARY_SUPPRESSED`] (2), bits 3–6 unused — is tabled in
/// [`crate::send::MethodCache`]'s documentation. A method the predictor suppresses for ever (until
/// it changes, since slice WS-L2.3) has neither `CANDIDATE` nor `SUPPRESSED`: it costs the send
/// what a method the summary rejects costs, one test of the two bits, and counts as no candidate.
pub(crate) const SUMMARY_UNKNOWN: u8 = 0;
/// The summary byte's mark that the entry was classified.
pub(crate) const SUMMARY_KNOWN: u8 = 1 << 7;
/// The summary byte's bit of a method worth trying (B.3's `MAY_SPECULATE` and H.2's cost hint:
/// `HAS_LOOP` or [`LEVEL0_ELIGIBLE_SENDS`] sends), the predictor's say included since slice
/// WS-L1.2.
pub(crate) const SUMMARY_CANDIDATE: u8 = 1 << 0;
/// The summary byte's `NO_RECEIVER_READ` (B.3): an ordinary receiver is admitted (C.1).
pub(crate) const SUMMARY_NO_RECEIVER_READ: u8 = 1 << 1;
/// The summary byte's suppression bit (H.2; slice WS-L1.2): the predictor suppresses the method
/// for the next candidacies of its back-off, which a send counts down without the predictor's
/// lookup — one test of the byte and a decrement of the record the cache names —, the bit
/// cleared and [`SUMMARY_CANDIDATE`] set again when the countdown ends.
pub(crate) const SUMMARY_SUPPRESSED: u8 = 1 << 2;
/// The bits that send a send to [`Interpreter::level0_candidacy`]: one test of the byte for every
/// other method.
pub(crate) const SUMMARY_CONSIDER: u8 = SUMMARY_CANDIDATE | SUMMARY_SUPPRESSED;

/// The per-worker counter records a session keeps (N.3): workers beyond it share one record
/// modulo this count, which atomics keep exact.
const COUNTER_WORKERS: usize = 64;

/// The principal of a shell's authority context (ADR-022 C.2, C.4; slice WS-L1.1): beyond the
/// pid space, so that no region is its own — a barrier access a primitive makes in `Plain`'s mode
/// from inside an attempt finds no authority at the slow path and faults (the attempt drops),
/// whatever the owner may access. The shell's allocations still take the owner's home tag, which
/// its context's `home` names.
pub(crate) const SHELL_PRINCIPAL: u64 = Pid::LIMIT;

/// The session's counters of restricted Level 0 (ADR-022 N.1, N.3, B.4; §31, §21.6): one record
/// per worker ([`SessionCounters`]), relaxed — an implementation observation, never a decision of
/// the program's (§21.6). Counted since WS-L1.1: the candidates considered, the attempts issued,
/// their acceptances and drops by cause, the helped and the waited-for observations, the rewinds,
/// the predictor's suppressions and the attempts live (a gauge whose per-worker parts wrap; their
/// sum is exact while no worker counts). Since slice M9.0 (ADR-028 R.1) broader Level 0's chain
/// counters follow — the segments opened, released and recovered, the recoveries by cause, the
/// owned stores logged, the shared reads recorded and writes buffered, the writes released and the
/// chains B.7's bound resolved, since slice WS-K13 (ADR-029 K row 10) its two cases apart —,
/// counted since slice WS-L2.1 (`crate::level0_chain`).
#[derive(Debug, Default)]
pub struct Level0Counters {
    /// Sends considered for an attempt (C.1): the summary says `MAY_SPECULATE` and the cost hint
    /// holds.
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
    /// Drops by a cancellation, a termination, or a rewind past the slot (C.7, C.8).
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
    /// Attempts live now, issued and neither resolved nor dropped (D.6, §29.1).
    pub live_attempts: AtomicU64,
    /// Segments opened under `--level0=broad`, one per issue while a chain is open (ADR-028 B.1,
    /// B.3; slice M9.0 declared it, counted since WS-L2.1).
    pub segments: AtomicU64,
    /// Segments released, their writes published (ADR-028 D.3).
    pub released: AtomicU64,
    /// Segments recovered, every cause (ADR-028 D.4).
    pub recovered: AtomicU64,
    /// Recoveries by another process's write found at a release's validation (D.4 `Interference`).
    pub recovered_by_interference: AtomicU64,
    /// Recoveries by the segment's callee dropped (D.4 `Dropped`).
    pub recovered_by_drop: AtomicU64,
    /// Recoveries by a moved code epoch (D.4 `Epoch`; C.3).
    pub recovered_by_epoch: AtomicU64,
    /// Recoveries by an authority change met at a release (D.4 `Authority`; D.3 step 1).
    pub recovered_by_authority: AtomicU64,
    /// Recoveries by a cancellation or a termination (D.4 `Cancelled`; D.8).
    pub recovered_by_cancellation: AtomicU64,
    /// Recoveries by bookkeeping that could not be secured after a release (D.4 `Exhausted`; F.2).
    pub recovered_by_exhaustion: AtomicU64,
    /// Owned stores of a segment logged in the chain's undo log (C.1).
    pub stores_logged: AtomicU64,
    /// Shared reads of a segment recorded in the chain's read set (C.2).
    pub shared_reads: AtomicU64,
    /// Shared writes of a segment buffered in the chain's redo buffer (C.2).
    pub shared_writes: AtomicU64,
    /// Buffered writes published by the releases (D.3 step 3).
    pub writes_released: AtomicU64,
    /// Chains B.7's step bound resolved (ADR-028): a buffered write held for
    /// [`LEVEL0_CHAIN_STEPS`] steps of its owner, or any chain open for four times as many. Since
    /// slice WS-K13 (ADR-029 K row 10) apart from the pick's end
    /// ([`resolved_at_pick_end`](Self::resolved_at_pick_end)): every resolution counts in one of
    /// the two, their sum what `resolved_by_bound` counted before them. Counted when the bound is
    /// asked and due, so a resolution that parks for a callee counts again when asked again.
    pub resolved_by_step_bound: AtomicU64,
    /// Chains resolved at the owner's pick's end with a write buffered, before a step bound was
    /// due (ADR-028 B.7): the parallel executor's only, its worker about to be given up (slice
    /// WS-K13; ADR-029 K row 10). Counted when asked and due, as the step bound's count is.
    pub resolved_at_pick_end: AtomicU64,
}

impl Level0Counters {
    /// How many counts the record carries after the mode: ADR-022 N.1's fourteen and, since slice
    /// M9.0, ADR-028 R.1's chain counters, fifteen since slice WS-K13 (ADR-029 K row 10).
    pub const COUNTS: usize = 29;

    /// The fields of `RuntimeDiagnostics levelZero`'s record, in order (ADR-022 N.1; the corpus's
    /// names, a corpus choice): the session's mode, then the counters of
    /// [`snapshot`](Self::snapshot) — since slice M9.0 with ADR-028 R.1's after N.1's.
    pub const FIELDS: [&'static str; Self::COUNTS + 1] = [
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
        "segments",
        "released",
        "recovered",
        "recoveredByInterference",
        "recoveredByDrop",
        "recoveredByEpoch",
        "recoveredByAuthority",
        "recoveredByCancellation",
        "recoveredByExhaustion",
        "storesLogged",
        "sharedReads",
        "sharedWrites",
        "writesReleased",
        "resolvedByStepBound",
        "resolvedAtPickEnd",
    ];

    /// Where `liveAttempts`, the only count that is ever lowered, stands in a
    /// [`snapshot`](Self::snapshot).
    const LIVE_ATTEMPTS: usize = 13;

    fn all(&self) -> [&AtomicU64; Self::COUNTS] {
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
            &self.segments,
            &self.released,
            &self.recovered,
            &self.recovered_by_interference,
            &self.recovered_by_drop,
            &self.recovered_by_epoch,
            &self.recovered_by_authority,
            &self.recovered_by_cancellation,
            &self.recovered_by_exhaustion,
            &self.stores_logged,
            &self.shared_reads,
            &self.shared_writes,
            &self.writes_released,
            &self.resolved_by_step_bound,
            &self.resolved_at_pick_end,
        ]
    }

    /// The counters in the record's order after the mode.
    pub fn snapshot(&self) -> [u64; Self::COUNTS] {
        self.all().map(|counter| counter.load(Ordering::Relaxed))
    }

    /// Counts one drop of `cause` (C.7): the total and the cause's own count.
    fn count_drop(&self, cause: DropCause) {
        bump(&self.dropped);
        let by = match cause {
            DropCause::Guard | DropCause::None => &self.dropped_by_guard,
            DropCause::Exception => &self.dropped_by_exception,
            DropCause::Epoch => &self.dropped_by_epoch,
            DropCause::Cancelled => &self.dropped_by_cancellation,
            DropCause::Pressure => &self.dropped_by_pressure,
        };
        bump(by);
    }
}

/// One relaxed increment.
#[inline]
fn bump(counter: &AtomicU64) {
    counter.fetch_add(1, Ordering::Relaxed);
}

/// One relaxed decrement, of the live gauge alone: its per-worker parts wrap. Their sum is exact
/// while no worker counts; read beside workers that do, it may even be below 0
/// ([`SessionCounters::reading`]).
#[inline]
fn unbump(counter: &AtomicU64) {
    counter.fetch_sub(1, Ordering::Relaxed);
}

/// A worker's counter record alone on cache lines of its own (128 bytes, Apple silicon's line;
/// two of them since slice M9.0's chain counters).
#[derive(Debug, Default)]
#[repr(align(128))]
struct PaddedCounters(Level0Counters);

/// The session's counters (ADR-022 N.1, N.3; slice WS-L1.1): one [`Level0Counters`] per worker
/// on its own cache line, so that the counting of fifteen workers never contends on one line,
/// summed when `RuntimeDiagnostics levelZero` reads them.
#[derive(Debug)]
pub struct SessionCounters {
    workers: Box<[PaddedCounters]>,
}

impl Default for SessionCounters {
    fn default() -> SessionCounters {
        SessionCounters {
            workers: (0..COUNTER_WORKERS)
                .map(|_| PaddedCounters::default())
                .collect(),
        }
    }
}

impl SessionCounters {
    /// The record worker `worker` counts in.
    #[inline]
    pub fn worker(&self, worker: WorkerId) -> &Level0Counters {
        &self.workers[worker.0 as usize % COUNTER_WORKERS].0
    }

    /// The session's counts in the record's order after the mode: the workers' records summed
    /// (wrapping, so that the live gauge, raised on one worker and lowered on another, sums
    /// exactly while no worker counts). A program is answered a [`reading`](Self::reading).
    pub fn snapshot(&self) -> [u64; Level0Counters::COUNTS] {
        summed(self.workers.iter().map(|record| record.0.snapshot()))
    }

    /// The session's counts as `RuntimeDiagnostics levelZero` answers them, taken while the workers
    /// count on: the live gauge may be off by the attempts that began or ended meanwhile, and is
    /// never below 0 (`reading_of`).
    pub fn reading(&self) -> [u64; Level0Counters::COUNTS] {
        reading_of(self.workers.iter().map(|record| record.0.snapshot()))
    }
}

/// The sum of the workers' `parts`, wrapping.
fn summed(
    parts: impl Iterator<Item = [u64; Level0Counters::COUNTS]>,
) -> [u64; Level0Counters::COUNTS] {
    let mut sum = [0u64; Level0Counters::COUNTS];
    for part in parts {
        for (total, count) in sum.iter_mut().zip(part) {
            *total = total.wrapping_add(count);
        }
    }
    sum
}

/// The sum of `parts`, read one after the other while the workers count on. The live gauge is
/// raised on one worker and lowered on another: of an attempt that is issued on a worker already
/// read and ends on one read later, the reading has the end alone. So the gauge may be off by the
/// attempts that began or ended meanwhile, and is never answered below 0.
fn reading_of(
    parts: impl Iterator<Item = [u64; Level0Counters::COUNTS]>,
) -> [u64; Level0Counters::COUNTS] {
    let mut sum = summed(parts);
    let live = &mut sum[Level0Counters::LIVE_ATTEMPTS];
    *live = live.cast_signed().max(0).cast_unsigned();
    sum
}

/// The session's Level 0 form (ADR-028 A.2, A.6; ADR-022 A.1; declared by slice M9.0): off by
/// default; `--level0` or `--level0=restricted` runs restricted Level 0 (stage 7), the form 0.2
/// shipped, whose go/no-go and rows stand as measured; `--level0=broad` runs broader Level 0
/// (stage 8), restricted Level 0 with the chain of segments over the continuation (ADR-028 A.1,
/// B), which slice WS-L2.1 builds ([`crate::level0_chain`]).
/// The session's `World` keeps it as its byte ([`crate::World::level0_form`]); the boot phase never
/// sets it.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Level0Form {
    /// No Level 0: every execution is a reference execution (§21.1).
    #[default]
    Off = 0,
    /// Restricted Level 0 (ADR-022; stage 7): `--level0`, `--level0=restricted`.
    Restricted = 1,
    /// Broader Level 0 (ADR-028; stage 8): `--level0=broad`.
    Broad = 2,
}

impl Level0Form {
    /// The three forms, in their bytes' order.
    pub const ALL: [Level0Form; 3] = [Level0Form::Off, Level0Form::Restricted, Level0Form::Broad];

    /// Whether Level 0 is on in either form: what [`crate::World::level0`] answers, so that every
    /// test of M8's switch reads as before (ADR-028 A.2).
    #[inline]
    pub const fn is_on(self) -> bool {
        !matches!(self, Level0Form::Off)
    }

    /// The Symbol `RuntimeDiagnostics levelZeroMode` answers for the form (ADR-022 N.1, A.3;
    /// ADR-028 R.1, A.4): `disabled`, `restricted` or `broad`.
    pub const fn symbol(self) -> &'static str {
        match self {
            Level0Form::Off => "disabled",
            Level0Form::Restricted => "restricted",
            Level0Form::Broad => "broad",
        }
    }

    /// The form whose byte is `byte` (`World`'s word); `Off` for a byte that names none.
    #[inline]
    pub const fn from_u8(byte: u8) -> Level0Form {
        match byte {
            1 => Level0Form::Restricted,
            2 => Level0Form::Broad,
            _ => Level0Form::Off,
        }
    }
}

/// The Symbol `RuntimeDiagnostics levelZeroMode` answers for the session (ADR-022 N.1, A.3;
/// ADR-028 R.1): `restricted` under `--level0`, `broad` under `--level0=broad` (slice M9.0),
/// `disabled` otherwise — [`Level0Form::symbol`].
pub fn mode_name(form: Level0Form) -> &'static str {
    form.symbol()
}

/// `RuntimeDiagnostics class >> levelZeroMode` (`level0Mode`; ADR-022 N.1, A.3; §21.1, §21.6):
/// `#restricted` when the session runs with `--level0`, since slice M9.0 `#broad` with
/// `--level0=broad` (ADR-028 R.1), `#disabled` otherwise — the session's form
/// ([`crate::World::level0_form`]), the one fact of the staged-conformance statement that is
/// the session's and not the image's (`StagedConformance current` reads it). Built in slice
/// M8.0. A diagnostic: never signals.
pub fn prim_level0_mode(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _call: &PrimCall,
) -> Result<PrimResult, VmError> {
    let name = mode_name(interp.world.level0_form());
    let symbol = interp.intern(heap, process, name.as_bytes())?;
    Ok(PrimResult::Return(symbol))
}

/// `RuntimeDiagnostics class >> levelZero` (`level0Stats`; ADR-022 N.1, N.3, B.4; §31, §21.6):
/// the read-only record `{ mode. candidates. attempts. accepted. dropped. droppedByGuard.
/// droppedByException. droppedByEpoch. droppedByCancellation. droppedByPressure. helped. waited.
/// rewinds. suppressed. liveAttempts }` ([`Level0Counters::FIELDS`]) — the session's mode as
/// `levelZeroMode` answers it, then the session-wide counters ([`SessionCounters::snapshot`]),
/// Integers, never a value or a location. Built over zero counters in slice M8.0; counted since
/// WS-L1.1. Since slice M9.0 the record goes on with ADR-028 R.1's chain counters, `segments` to
/// `resolvedAtPickEnd` (B.7's two cases apart since slice WS-K13, ADR-029 K row 10), 30 fields in
/// all, counted since slice WS-L2.1. A reading while other workers count
/// ([`SessionCounters::reading`]). A diagnostic: never signals.
pub fn prim_level0_stats(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _call: &PrimCall,
) -> Result<PrimResult, VmError> {
    let name = mode_name(interp.world.level0_form());
    let mode = interp.intern(heap, process, name.as_bytes())?;
    let counts = interp.world.level0_counters().reading();
    let mut values = [Oop::NULL; Level0Counters::FIELDS.len()];
    values[0] = mode;
    for (value, count) in values[1..].iter_mut().zip(counts) {
        *value = small(i64::try_from(count).unwrap_or(i64::MAX));
    }
    let record = crate::primitives::read_only_record(interp, heap, process, &values)?;
    Ok(PrimResult::Return(record))
}

/// `RuntimeDiagnostics class >> resetLevelZeroPredictor` (`level0ResetPredictor`; ADR-028 R.1,
/// J.4 item 3; built by slice WS-L2.3, a placeholder since slice M9.0): Level 0's predictor
/// started afresh — the workers' shared table's generation moved, which its words of earlier ones
/// no longer answer to ([`crate::World::reset_level0_predictor`]), this worker's records and its
/// method cache's summary bytes forgotten at once, every other worker's at its next quantum under
/// Level 0 —, so that a method a lesson suppressed is a candidate again. Answers `nil`. A diagnostic, a barrier
/// that resolves the caller's live attempts first (ADR-022 E.1 row 12); candidacy is no part of
/// the reference language, so it changes no reference semantics (R.3). Never signals; under
/// neither form of the flag it forgets what nothing consults.
pub fn prim_level0_reset_predictor(
    interp: &mut Interpreter,
    _heap: &mut Heap,
    _process: &mut Process,
    _call: &PrimCall,
) -> Result<PrimResult, VmError> {
    let generation = interp.world.reset_level0_predictor();
    interp.level0_forget(generation);
    Ok(PrimResult::Return(interp.nil))
}

// ---------------------------------------------------------------------------------------------
// The predictor (H.2; ADR-028 J.4): its records, site records and shared table are
// `crate::level0_predictor`'s since slice WS-L2.3.
// ---------------------------------------------------------------------------------------------

pub use crate::level0_predictor::Predictor;

/// A worker's predictor at its first use: of the shared table's generation and of the session's
/// sizes, which follow the image's methods (slice WS-K82, [`crate::World::level0_sizes`]).
fn fresh_predictor(world: &crate::World) -> Box<Predictor> {
    Box::new(Predictor::new(
        world.level0_lessons().generation(),
        world.level0_sizes(),
    ))
}

/// Where a candidate send stands (ADR-022 C.1, C.3): its frame's index and the `pc` of the send
/// instruction — the rewind point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SendSite {
    /// The issuing frame's index.
    pub(crate) frame: usize,
    /// The `pc` of the `Send` or `SuperSend`.
    pub(crate) pc: u32,
}

/// The predictor's key of a candidate send and the method cache's set of its entry (ADR-022 H.2,
/// B.1; slice WS-L1.2; the set since slice WS-SC1, ADR-026 B.5), which the issue records so that
/// the observation's lesson finds the method's record, and its entry's byte in whichever way of the
/// set that worker's cache holds it, on whichever worker the owner then runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SendKey {
    /// The receiver's class index (the method cache's key).
    class: u32,
    /// The selector's identity hash.
    selector_hash: u32,
    /// The method cache's set of the send's entry (`MethodCache::set_of_slot`).
    cache_set: usize,
    /// The issuing code's identity hash (ADR-028 J.4 item 1; slice WS-L2.3): with the issue's
    /// `pc`, the site a recovery lesson teaches.
    code: u32,
}

/// What a resolution of the `Level0` mode found (ADR-022 C.5, C.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Resolution {
    /// Every live slot in scope was accepted and its result substituted: the observing operation
    /// proceeds (an instruction executes again, now finding values).
    Proceed,
    /// A dropped slot rewound its frame to its send (C.7): the observing operation is abandoned
    /// and the frame executes the send inline.
    Rewound,
    /// The slot's attempt has no outcome yet: the observing operation waits on
    /// `WaitReason::Level0` (C.5), the executor helping an unclaimed attempt.
    Wait(u8),
    /// A checkpoint the resolution arrives at before its effect — `#level0Resolving`,
    /// `#level0Accepted`, `#level0Dropped` — is held (F.4, N.2; slice WS-L1.2): nothing of the
    /// slot it was about is done yet, the observing operation parks on `WaitReason::Checkpoint`
    /// and executes again after the release, the resolution arriving there again.
    Hold(CheckpointId),
}

/// What the continuation's arrival at one of its Level 0 checkpoints answers its caller (ADR-022
/// N.2, F.4; slice WS-L1.2; `Interpreter::level0_arrive`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Level0Arrival {
    /// Go on.
    Proceed,
    /// Go on, the seed having drawn a yield there (the reference executor's unconstrained
    /// arrival, A.2): honoured where the caller can yield.
    Yield,
    /// Held: the caller parks the process on `WaitReason::Checkpoint` and arrives again after
    /// the release, the holder's re-arrival passing.
    Hold(CheckpointId),
}

/// The rows of category `Unclassified` whose effect is "that of the block": evaluating a block,
/// a safe callable or a re-dispatched send in the continuation is control flow, whose operations
/// the `Level0` mode checks as they execute — not a barrier (ADR-022 E.1).
const LEVEL0_BLOCK_ROWS: [&str; 5] = [
    "blockValue",
    "blockValueWithArguments",
    "performWithArguments",
    "safeCallableValue",
    "safeCallableValueWithArguments",
];

/// The rows of category `ManagedReadWrite` that only read or allocate fresh storage: no barrier
/// in the continuation (ADR-022 E.3: reads are not barriers; allocation is not one either). Every
/// other row of the category may write managed storage and is a barrier (E.1 row 10), resolving
/// first. Slice WS-K76 added the bound classes' and the linked classes' reads.
const LEVEL0_READING_ROWS: [&str; 17] = [
    "instVarAt",
    "instVarNamed",
    "basicAt",
    "elementAt",
    "basicNew",
    "basicNewSize",
    "shallowCopy",
    "behaviorMethodAt",
    "globalAt",
    "globalIncludesKey",
    "globalKeys",
    "globalBoundClasses",
    "linkedClassesByName",
    "linkedClassNamed",
    "valueFromFields",
    "bytesDecodeUtf8",
    "sharedAt",
];

/// Whether primitive `entry`, run by the continuation, is a barrier of ADR-022 E.1 — every row
/// whose category is not `Pure`, `ImmutableRead` or `ManagedReadWrite` (rows 1–9, 12), `objectId`
/// (row 15), and every row of `ManagedReadWrite` that may store (row 10) — but for the rows of
/// `Unclassified` that evaluate a block ([`LEVEL0_BLOCK_ROWS`]).
pub(crate) fn level0_barrier(entry: &crate::PrimitiveEntry) -> bool {
    use mt_bytecode::EffectCategory as E;
    match entry.effect {
        E::Pure | E::ImmutableRead => entry.name == "objectId",
        E::ManagedReadWrite => !LEVEL0_READING_ROWS.contains(&entry.name),
        E::Unclassified => !LEVEL0_BLOCK_ROWS.contains(&entry.name),
        _ => true,
    }
}

/// Whether primitive `entry`, run in broader Level 0's chain, is a barrier (ADR-028 B.5, I.1;
/// slice WS-L2.1): the `Level0` mode's gate ([`level0_barrier`]) with row 10 changed — a
/// primitive of the categories `Pure`, `ImmutableRead` or `ManagedReadWrite` runs in the chain only
/// when its `TxClass` is `Transactional` (the storage-free ones as `fun`, the others through
/// their `fun_in_attempt` column), so `basicResize` and `footprintUnion` stay barriers, no undo
/// entry restoring a resize; `objectId` (row 15) and every row of another category but the block
/// rows of control flow are barriers.
pub(crate) fn level0_chain_barrier(entry: &crate::PrimitiveEntry) -> bool {
    use mt_bytecode::EffectCategory as E;
    match entry.effect {
        E::Pure | E::ImmutableRead | E::ManagedReadWrite => {
            entry.name == "objectId" || entry.tx != crate::primitives::TxClass::Transactional
        }
        E::Unclassified => !LEVEL0_BLOCK_ROWS.contains(&entry.name),
        _ => true,
    }
}

/// What ends a speculative attempt that meets primitive `entry` without a `Speculative` column
/// (ADR-022 B.2, C.4): a signal's rows end it as `Exception` (§25.4: no handler ever runs inside
/// an attempt), every other row as `Guard`.
pub(crate) fn level0_guard_cause(entry: &crate::PrimitiveEntry) -> DropCause {
    if entry.name.starts_with("exception") || entry.name == "unhandledException" {
        DropCause::Exception
    } else {
        DropCause::Guard
    }
}

/// Whether a method whose static summary is `summary` may be a candidate (C.1 items 1 and 4, B.3,
/// H.2): one that may speculate, with a loop or at least [`LEVEL0_ELIGIBLE_SENDS`] sends (a short
/// straight-line method cannot repay a wake).
fn level0_eligible(summary: Candidacy) -> bool {
    summary.may_speculate()
        && (summary.has(Candidacy::HAS_LOOP) || summary.sends() >= LEVEL0_ELIGIBLE_SENDS)
}

/// The summary a record placed at a candidacy carries (slice WS-K69): what the method cache
/// entry's `byte`, which names a candidate, says of the method — eligible, and
/// [`Candidacy::NO_RECEIVER_READ`] as the byte has it — rather than the full summary, which a
/// classification walks the method's bytecodes for. Only a classification reads a record's
/// summary, to make the byte again, and from this one it makes the byte the full summary makes,
/// so a candidacy whose record has gone places it afresh without a second walk.
fn level0_summary_of_byte(byte: u8) -> Candidacy {
    let mut bits = Candidacy::NO_MANAGED_STORE
        | Candidacy::NO_THIS_CONTEXT
        | Candidacy::PRIMITIVE_OK
        | Candidacy::HAS_LOOP;
    if byte & SUMMARY_NO_RECEIVER_READ != 0 {
        bits |= Candidacy::NO_RECEIVER_READ;
    }
    Candidacy::from_bits(bits)
}

/// The predictor's say on a candidacy (H.2; slice WS-K69's [`Interpreter::level0_say`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Level0Say {
    /// No record — its set full — and the method's shared lesson lasts: suppressed until the
    /// method changes.
    Lasting,
    /// Record `at` suppresses the send: until the method changes (`forever`) or for the
    /// candidacies its countdown has left, now one fewer.
    Suppressed { at: usize, forever: bool },
    /// Record `at` lets the send through; `sites`: a site of the method has a lesson.
    Go { at: usize, sites: bool },
}

impl Interpreter {
    // -----------------------------------------------------------------------------------------
    // The Level0 mode: candidacy and the issue (C.1, C.3)
    // -----------------------------------------------------------------------------------------

    /// The summary byte of the method cache's slot `index` for `method`, the send of `selector` to
    /// an instance of class index `class` (ADR-022 B.1, B.3, H.2): computed at the entry's first
    /// consideration on this worker — from the worker's predictor record when it is the method's
    /// still (it survives a collection, which empties the method cache), else from the method's
    /// and its blocks' bytecodes, the record initialised then —, recorded in the entry and
    /// answered: [`SUMMARY_KNOWN`], with [`SUMMARY_NO_RECEIVER_READ`], and for a method that may
    /// speculate and whose cost hint holds [`SUMMARY_CANDIDATE`] — or, since slice WS-L1.2, the
    /// record's suppression: [`SUMMARY_SUPPRESSED`] while its back-off counts candidacies down,
    /// neither bit once it lasts until the method changes. The record's index goes beside the byte.
    /// Since slice WS-L2.3 (ADR-028 J.4 item 3) the record outlives the code epoch, and the
    /// workers' shared lesson of the method is merged into it here.
    pub(crate) fn level0_classify(
        &mut self,
        heap: &Heap,
        method: Oop,
        selector: Oop,
        class: u32,
        index: usize,
    ) -> u8 {
        let selector_hash = heap.ident_hash(selector);
        let method_hash = heap.ident_hash(method);
        let known = {
            let predictor = self.level0_predictor();
            predictor
                .find(class, selector_hash, method_hash)
                .map(|at| (at, predictor.records[at].summary))
        };
        let (summary, at) = match known {
            Some((at, bits)) => {
                // ADR-028 J.4 item 3 (slice WS-L2.3): what the other workers learnt of the
                // method, merged into this worker's record at its classification — off the
                // send's path. The record is used (slice WS-K69's second chance).
                self.level0_adopt(at);
                self.level0.as_mut().expect("allocated above").records[at].used = true;
                (Candidacy::from_bits(bits), Some(at))
            }
            None => {
                // B.1: the summary computed at the first consideration on this worker; the
                // placement merges the shared lesson (slice WS-K69: read first).
                let summary = self.level0_summary(heap, method);
                let placed = self.level0_place(heap, method, class, selector_hash, summary);
                (summary, placed)
            }
        };
        // C.1 items 1 and 4 (B.3, H.2): the static summary and the cost hint — a method that
        // passes them has a record since slice WS-K69 (ADR-029 K row 6's replacement rule; one
        // the predictor could not follow was never tried before) but where its shared lesson
        // lasts and its set is full, the byte then showing neither bit as for a lasting record
        // — and what that record's history says (slice WS-L1.2).
        let candidate = level0_eligible(summary) && at.is_some();
        let mut byte = SUMMARY_KNOWN;
        if candidate && let Some(at) = at {
            let record = &self.level0.as_ref().expect("allocated above").records[at];
            byte |= if record.forever {
                0
            } else if record.skip > 0 {
                SUMMARY_SUPPRESSED
            } else {
                SUMMARY_CANDIDATE
            };
        }
        if summary.has(Candidacy::NO_RECEIVER_READ) {
            byte |= SUMMARY_NO_RECEIVER_READ;
        }
        self.cache.set_level0_byte(index, byte, at.unwrap_or(0));
        byte
    }

    /// A send whose summary byte `byte` names [`SUMMARY_CONSIDER`]'s bits (slice WS-L1.2; see
    /// [`level0_consider`](Self::level0_consider) for the arguments): a candidate is considered,
    /// a method under the predictor's back-off counts one candidacy down. Out of line, so that
    /// the send's own path keeps one test of the byte.
    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn level0_candidacy(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        site: SendSite,
        method: Oop,
        selector: Oop,
        class: u32,
        index: usize,
        arity: usize,
        byte: u8,
    ) -> Option<Step> {
        // ADR-028 F.2 (slice WS-L2.4): an exhaustion's suppression of candidacy ends once its
        // issuing frame has returned.
        if process.level0_off != 0 {
            self.level0_chain_suppression_over(process);
        }
        if byte & SUMMARY_CANDIDATE != 0 {
            return self.level0_consider(
                heap, process, site, method, selector, class, index, arity, byte,
            );
        }
        #[cfg(feature = "level0-stats")]
        if process.level0_off == 0 {
            self.level0_stat(heap, method, |s| {
                s.candidates += 1;
                s.suppressed += 1;
            });
        }
        self.level0_countdown(process, index, class, heap.ident_hash(method));
        None
    }

    /// One candidacy of a method under the predictor's back-off (H.2; slice WS-L1.2): counted as a
    /// candidacy the predictor suppressed, without the predictor's lookup — the record is the one
    /// the cache's slot `index` names —, its countdown one shorter; at its end the entry is a
    /// candidate again ([`SUMMARY_CANDIDATE`]). Since slice WS-K69 a record with a history may
    /// give its way to another method (ADR-022 H.2 as amended,
    /// [`Predictor::place_evicting`]), so the record is the method's only when it is still the
    /// one of class index `class` and of the method whose identity hash is `method_hash`
    /// ([`PredictorRecord::is_for`]): else nothing of the other method's record changes and the
    /// entry is a candidate again, its countdown gone with its record — its next candidacy
    /// places it afresh with the workers' shared lesson, from the byte's verdict (no bytecode
    /// walk). A record found lasting — the method placed again in the same way with a lasting
    /// lesson — ends the entry's candidacy (neither bit), as `MethodCache::level0_follow`
    /// does. Inside `withoutLevelZeroDo:` nothing is counted (candidacy is off).
    fn level0_countdown(&mut self, process: &Process, index: usize, class: u32, method_hash: u32) {
        if process.level0_off != 0 {
            return;
        }
        let counters = self.world.level0_counters().worker(self.worker);
        bump(&counters.candidates);
        bump(&counters.suppressed);
        let at = self.cache.level0_record(index);
        let Some(predictor) = self.level0.as_mut() else {
            return;
        };
        let stamp = predictor.stamp;
        let Some(record) = predictor
            .records
            .get_mut(at)
            .filter(|record| record.is_for(stamp, class, method_hash))
        else {
            self.cache.level0_unsuppress(index);
            return;
        };
        record.used = true;
        if record.forever {
            self.cache.level0_last(index);
            return;
        }
        record.skip = record.skip.saturating_sub(1);
        if record.skip == 0 {
            self.cache.level0_unsuppress(index);
        }
    }

    /// The candidacy of a `Send` or `SuperSend` at `site` resolved to `method` — a compiled method
    /// without a primitive whose summary byte `byte`, in the method cache's slot `index`, says it
    /// is worth trying — sent as `selector` to an instance of class index `class` with `arity`
    /// arguments on the stack (ADR-022 C.1; see the module documentation), and the issue of its
    /// attempt (C.3) when every condition holds: `Some(step)` once issued, `None` for the send to
    /// run inline, exactly as without the flag. Inside `RuntimeDiagnostics withoutLevelZeroDo:`
    /// (N.1, F.2; slice WS-L1.2: the process's `level0_off`) candidacy is off before anything is
    /// counted. Since slice WS-L1.4 the table's free slot (C.1 item 5) is looked for right after
    /// the process's checks, its sweep first: a send that finds the table full — eight live
    /// slots; before slice WS-L1.5 freed an accepted slot at its acceptance, eight slots resolved
    /// in a loop's own frame (D.5) — runs inline before the operands' checks, the authority's
    /// verdict and the scheduler's slot.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn level0_consider(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        site: SendSite,
        method: Oop,
        selector: Oop,
        class: u32,
        index: usize,
        arity: usize,
        byte: u8,
    ) -> Option<Step> {
        if process.level0_off != 0 {
            return None;
        }
        let worker = self.worker;
        bump(&self.world.level0_counters().worker(worker).candidates);
        #[cfg(feature = "level0-stats")]
        self.level0_stat(heap, method, |s| s.candidates += 1);
        // H.2: the predictor's say, from this worker's record of the method (`level0_say`). The
        // byte follows the record's suppression since slice WS-L1.2; a record found suppressed
        // here (through a lesson that found the entry another method's, or a record placed afresh
        // with a lasting lesson) sets the byte.
        let epoch = self.code_epoch();
        let selector_hash = heap.ident_hash(selector);
        let method_hash = heap.ident_hash(method);
        let (say, evicted) = self.level0_say(class, selector_hash, method_hash, byte);
        #[cfg(feature = "level0-stats")]
        if evicted {
            self.level0_stat(heap, method, |s| s.evictions += 1);
        }
        #[cfg(not(feature = "level0-stats"))]
        let _ = evicted;
        let (at, sites) = match say {
            Level0Say::Go { at, sites } => (at, sites),
            Level0Say::Suppressed { at, forever } => {
                bump(&self.world.level0_counters().worker(worker).suppressed);
                let set = crate::send::MethodCache::set_of_slot(index);
                self.cache
                    .level0_follow(set, class, method, epoch, at, Some(forever));
                #[cfg(feature = "level0-stats")]
                self.level0_stat(heap, method, |s| s.suppressed += 1);
                return None;
            }
            Level0Say::Lasting => {
                bump(&self.world.level0_counters().worker(worker).suppressed);
                self.cache.level0_last(index);
                #[cfg(feature = "level0-stats")]
                self.level0_stat(heap, method, |s| s.suppressed += 1);
                return None;
            }
        };
        let summary = if byte & SUMMARY_NO_RECEIVER_READ != 0 {
            Candidacy::from_bits(Candidacy::NO_RECEIVER_READ)
        } else {
            Candidacy::NONE
        };
        // C.1 item 3: unmasked, outside a transaction, the home region bound, no allocation
        // domain selected, no default allocation lease (its fresh storage and its quota are the
        // lease's state), a bytecode frame, a scheduled process (an attempt is a scheduler
        // entry). A materialised frame issues too: a store into one of its temporaries, which
        // live in its heap `Context`, is a barrier (`exec`'s temporary stores), so no deferred
        // reference enters the heap (D.2) and a rewind finds the temporaries as they were.
        let frame = process.frames[site.frame];
        if process.cancel.mask_depth != 0
            || process.txn.is_some()
            || process.kind.is_shell()
            || !process.authority.has_home()
            || !process.authority.alloc_stack.is_empty()
            || process.authority.default.is_some()
            || !matches!(frame.kind, FrameKind::Method | FrameKind::Block)
        {
            #[cfg(feature = "level0-stats")]
            self.level0_stat(heap, method, |s| s.refuse(Refusal::Process));
            return None;
        }
        // ADR-028 J.4 item 1 (slice WS-L2.3): a site of the method has a lesson — the record's
        // bit, read above —, so this send's site is looked up, and a site its lesson suppresses
        // runs inline while the method's other sites speculate. A method none of whose sites has
        // a lesson pays nothing more.
        if sites && self.level0_site_suppressed(heap, process, site, method_hash) {
            bump(&self.world.level0_counters().worker(worker).suppressed);
            #[cfg(feature = "level0-stats")]
            self.level0_stat(heap, method, |s| s.suppressed += 1);
            return None;
        }
        // C.1 item 5 first (slice WS-L1.4, WS-L1.3's second try on WS-P2.2's finding): a table
        // without a free slot even after the sweep — its slots live; until slice WS-L1.5 freed an
        // accepted slot at its acceptance, also resolved in frames still running (D.5), so that a
        // loop sending from its own frame kept its eight — runs the send inline at once (C.2),
        // before the operands' checks, the authority's verdict and the scheduler's slot, which
        // the full table makes moot. The sweep comes first: it frees what a returned frame or a
        // returned shell let go. The predictor's say and the process's checks come before it, so
        // their side effects are as they were.
        if let Some(table) = process.level0.as_deref() {
            self.level0_sweep(heap, process, table);
            #[cfg(feature = "level0-stats")]
            if table.free_slot().is_none() {
                self.level0_stat(heap, method, |s| s.refuse(Refusal::Full));
            }
            table.free_slot()?;
        }
        // C.1 item 2: the operands, resolved already (D.3), admissible.
        let base = process.stack.len() - arity;
        let receiver = process.stack[base - 1];
        if !self.level0_admissible_receiver(heap, process, receiver, summary)
            || !(0..arity)
                .all(|i| self.level0_admissible_argument(heap, process, process.stack[base + i]))
        {
            // Slice WS-L1.5: the refusal teaches the method's record, as a drop does — a send whose
            // receiver is never admissible (`OrderedCollection >> roomFor:` reads its ordinary
            // receiver's slots) stops paying its candidacy on every send.
            #[cfg(feature = "level0-stats")]
            let lesson = self.level0_lesson(at);
            let set = crate::send::MethodCache::set_of_slot(index);
            self.level0_refused(at, set, class, method, epoch);
            #[cfg(feature = "level0-stats")]
            {
                let cause = if self.level0_admissible_receiver(heap, process, receiver, summary) {
                    Refusal::Argument
                } else {
                    Refusal::Receiver
                };
                let lengthened = lesson != self.level0_lesson(at);
                self.level0_stat(heap, method, |s| {
                    s.refuse(cause);
                    s.backoffs += u64::from(lengthened);
                });
            }
            return None;
        }
        // ADR-028 B.2 (slice WS-L2.1): under an open chain no operand an unreleased segment
        // allocated — its label's, which a recovery discards — reaches an attempt, so that no
        // helper's shell ever holds a reference into discarded chunks (ADR-019 B.7's check).
        if process.level0_chain_open() && !self.level0_chain_admits(heap, process, base, arity) {
            #[cfg(feature = "level0-stats")]
            self.level0_stat(heap, method, |s| s.refuse(Refusal::Argument));
            return None;
        }
        // B.2, C.1 (slice WS-L1.1): the owner's authority over its own home subdivision is whole
        // at the issue — no live grant suspends it —, so that the guarded dispatch's range test
        // admits the attempt's fresh objects exactly where the inline send's accesses would be
        // admitted; the continuation lends nothing while the attempt lives (an `Authority`
        // primitive is a barrier, E.1 row 5). One read of the tables per issue.
        let home = process.authority.home_tag();
        if !matches!(
            self.authority
                .verdict_at(
                    &process.authority,
                    home,
                    mt_authority::Access::Write,
                    || None
                )
                .verdict,
            Ok(mt_authority::Verdict::Owner)
        ) {
            #[cfg(feature = "level0-stats")]
            self.level0_stat(heap, method, |s| s.refuse(Refusal::Authority));
            return None;
        }
        #[cfg(feature = "level0-stats")]
        if self.sched.slot(Pid(process.pid)).is_none() {
            self.level0_stat(heap, method, |s| s.refuse(Refusal::Unscheduled));
        }
        let pool = self.sched.slot(Pid(process.pid))?.pool();
        let table = Arc::clone(
            process
                .level0
                .get_or_insert_with(|| Arc::new(Level0Table::new(process.pid))),
        );
        // H.3: a send a rewind left its frame at executes inline, once.
        if table.take_inline(process.frame_ref(site.frame), site.pc) {
            #[cfg(feature = "level0-stats")]
            self.level0_stat(heap, method, |s| s.refuse(Refusal::Inline));
            return None;
        }
        // C.1 item 5: a free slot (C.2: a full table makes the send inline, never a wait) — an
        // existing table swept above, a new one all free.
        #[cfg(feature = "level0-stats")]
        if table.free_slot().is_none() {
            self.level0_stat(heap, method, |s| s.refuse(Refusal::Full));
        }
        let slot = table.free_slot()?;
        let key = SendKey {
            class,
            selector_hash,
            cache_set: crate::send::MethodCache::set_of_slot(index),
            code: heap.ident_hash(frame.code),
        };
        self.level0_issue(heap, process, &table, slot, site, method, arity, key, pool)
    }

    /// C.3: issues the attempt of the candidate send at `site` in `slot` of `table` — the rewind
    /// point, the shell, the offer, the deferred reference, `#level0Issued` — and answers the
    /// step; `None` when no attempt id is left (the send runs inline).
    #[allow(clippy::too_many_arguments)]
    fn level0_issue(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        table: &Arc<Level0Table>,
        slot: u8,
        site: SendSite,
        method: Oop,
        arity: usize,
        key: SendKey,
        pool: PoolId,
    ) -> Option<Step> {
        let id = self.world.next_attempt_id()?;
        // ADR-028 B.2–B.4, F.1 (slices WS-L2.1, WS-L2.4): under `--level0=broad` the issue opens a
        // segment — its label, at the chain's opening the record, the layer's room and the rewind
        // point, secured before anything is issued: what cannot be had makes the send inline, as
        // a full table does.
        let segment = if self.world.level0_form() == Level0Form::Broad {
            Some(self.level0_chain_secure(process, table, slot, site.frame, arity)?)
        } else {
            None
        };
        let epoch = self.code_epoch();
        let height = process.stack.len() - arity - 1;
        let mut shell = table.take_kept_shell(slot).unwrap_or_else(|| {
            Box::new(Process::new(
                process.pid,
                Oop::NULL,
                mt_authority::AuthorityContext::unbound(SHELL_PRINCIPAL),
            ))
        });
        prepare_shell(&mut shell, process, slot, id, epoch);
        // The shell runs the process's code: what it begins is the process's (slice WS-K77).
        shell.origin = process.origin;
        let nil = self.nil;
        shell.push_native_fresh(
            NativeKind::Level0Boundary {
                slot,
                phase: Level0Phase::Start,
            },
            Marker::RuntimeCleanup,
            nil,
        );
        shell.stack.extend_from_slice(&process.stack[height..]);
        if crate::send::activate_method(self, heap, &mut shell, method, arity, Marker::None)
            .is_err()
        {
            // A wrong arity: the inline send reports it at its position.
            shell.frames.clear();
            shell.stack.clear();
            table.keep_shell(slot, shell);
            return None;
        }
        let issued_ns = if self.level0_reference() {
            0
        } else {
            self.sched.level0_nanos()
        };
        let frame = process.frames[site.frame];
        let frame_ref = process.frame_ref(site.frame);
        let reference = table.issue(slot, shell, |issue| {
            issue.frame = frame_ref;
            issue.pc = site.pc;
            issue.operand_height = height as u32;
            // C.7: the frame's temporaries and the operands pending under the receiver, which
            // the continuation may consume before any observation (a cascade's last part takes
            // the receiver its earlier parts duplicated).
            let base = frame.base as usize;
            issue.temps.extend_from_slice(&process.stack[base..height]);
            issue.operands.extend_from_slice(&process.stack[height..]);
            issue.method = method;
            issue.issued_ns = issued_ns;
            issue.steps = process.steps;
            issue.attempt = id.0;
            issue.code_epoch = epoch;
            issue.class_key = key.class;
            issue.selector_hash = key.selector_hash;
            // ADR-026 B.5 (slice WS-SC1): the set; the way is the observing worker's own.
            issue.cache_index = key.cache_set as u16;
            issue.code = key.code;
        });
        process.stack.truncate(height);
        process.stack.push(reference.deferred());
        // ADR-028 B.1–B.3: segment k begins after slot k's issue, its rewind point taken above.
        let opened = match segment {
            Some((label, record)) => {
                self.level0_chain_push(heap, process, table, slot, label, record, frame_ref)
            }
            None => false,
        };
        let counters = self.world.level0_counters().worker(self.worker);
        bump(&counters.attempts);
        bump(&counters.live_attempts);
        #[cfg(feature = "level0-stats")]
        {
            self.level0_stat(heap, method, |s| s.attempts += 1);
            // Slice WS-C9.1: the continuation's step count at the issue, for a rewind's count.
            crate::level0_stats::note_issue(process.pid, slot, process.steps);
        }
        // H10 step 1: the token to the issuing worker's own deque (the reference executor's one
        // queue), one idle worker woken; a refusal leaves the attempt to the continuation's help.
        let _ = self
            .sched
            .offer_level0(table, reference, process.priority, pool);
        match self.level0_arrive(heap, process, ISSUED) {
            Level0Arrival::Proceed => {}
            // F.4: an unscripted yield the seed draws at the issue, honoured after it.
            Level0Arrival::Yield => self.yield_requested = true,
            // N.2 (slice WS-L1.2): "a hold parks it with the attempt offered" — after the issue,
            // under a frame that arrives there again once the hold is released.
            Level0Arrival::Hold(id) => return Some(self.level0_hold_after(process, ISSUED, id)),
        }
        // B.5: the chain just opened — the next instruction runs in the `Level0Chain` mode.
        Some(if opened {
            Step::ModeSwitch
        } else {
            Step::Continue
        })
    }

    /// The static candidacy summary of `method` (B.1, B.3): [`summary::candidacy_of`] over the
    /// bytecodes of the method and of every block literal, nested ones included; a method whose
    /// layout does not read is summarised as [`Candidacy::NONE`].
    fn level0_summary(&self, heap: &Heap, method: Oop) -> Candidacy {
        let mut codes: Vec<&[u8]> = Vec::new();
        if self.collect_codes(heap, method, &mut codes, 0).is_err() {
            return Candidacy::NONE;
        }
        summary::candidacy_of(codes.iter().copied(), None)
    }

    /// Appends the bytecodes of `code` — a method or a block — and of its block literals.
    fn collect_codes<'h>(
        &self,
        heap: &'h Heap,
        code: Oop,
        out: &mut Vec<&'h [u8]>,
        depth: usize,
    ) -> Result<(), VmError> {
        if depth > 64 {
            return Err(VmError::Layout("blocks nested too deeply"));
        }
        debug_assert_eq!(method::BYTECODES, block::BYTECODES);
        debug_assert_eq!(method::LITERALS_START, block::LITERALS_START);
        let bytecodes = rt_slot(heap, code, method::BYTECODES)?;
        out.push(rt_bytes(heap, bytecodes)?);
        for i in method::LITERALS_START..heap.len(code) {
            let literal = rt_slot(heap, code, i)?;
            if literal.is_reference()
                && self.is_instance_of_well_known(heap, literal, well_known_classes::COMPILED_BLOCK)
            {
                self.collect_codes(heap, literal, out, depth + 1)?;
            }
        }
        Ok(())
    }

    /// Whether the session runs the reference executor (F.4: its Level 0 reads no clock).
    pub(crate) fn level0_reference(&self) -> bool {
        matches!(self.sched.mode(), mt_sched::Mode::Reference { .. })
    }

    /// Whether `oop` is a class object: its class is a metaclass.
    fn level0_is_class(&self, heap: &Heap, oop: Oop) -> bool {
        heap.class_index_of(oop)
            .and_then(|index| self.class_object(heap, index).ok())
            .is_some_and(|class| {
                self.is_instance_of_well_known(heap, class, well_known_classes::METACLASS)
            })
    }

    /// C.1 item 2's receiver rule: an immediate, `nil`, `true` or `false`, a tag-1 object, a
    /// class, or — when the method's own code never touches the receiver's slots
    /// (`NO_RECEIVER_READ`) — an object of the process's own home tag.
    fn level0_admissible_receiver(
        &self,
        heap: &Heap,
        process: &Process,
        oop: Oop,
        summary: Candidacy,
    ) -> bool {
        if !oop.is_reference() {
            return !oop.is_deferred();
        }
        if oop == self.nil || oop == self.true_object || oop == self.false_object {
            return true;
        }
        let tag = heap.tag(oop);
        tag == Tag::VALUE
            || self.level0_is_class(heap, oop)
            || (summary.has(Candidacy::NO_RECEIVER_READ) && tag == process.authority.home_tag())
    }

    /// C.1 item 2's argument rule: an immediate, `nil`, `true` or `false`, a tag-1 object, a
    /// class, a block admitted by its manifest (B.2), or another object of the process's own home
    /// tag, whose slots the method reaches only through sends (a read of mutable storage there is
    /// a guard the predictor remembers). A borrowed, region-0 or shared object, or one the
    /// runtime protects, is refused: the restricted form reads none (B.2; F.5's stance).
    fn level0_admissible_argument(&self, heap: &Heap, process: &Process, oop: Oop) -> bool {
        if !oop.is_reference() {
            return !oop.is_deferred();
        }
        if oop == self.nil || oop == self.true_object || oop == self.false_object {
            return true;
        }
        let tag = heap.tag(oop);
        if tag == Tag::VALUE || self.level0_is_class(heap, oop) {
            return true;
        }
        if tag != process.authority.home_tag() {
            return false;
        }
        if self.is_instance_of_well_known(heap, oop, well_known_classes::BLOCK_CLOSURE) {
            return self.level0_admissible_block(heap, oop);
        }
        true
    }

    /// B.2's manifest rule for a block argument: no mutable cell captured from outside the block,
    /// at any depth of its nested blocks, no non-local return, and — when the block refers to
    /// `self` — a receiver an attempt may read (an immediate, a tag-1 object or a class).
    fn level0_admissible_block(&self, heap: &Heap, closure: Oop) -> bool {
        let Ok(compiled) = rt_slot(heap, closure, block_closure::COMPILED_BLOCK) else {
            return false;
        };
        let Ok(manifest) = rt_slot(heap, compiled, block::MANIFEST) else {
            return false;
        };
        if !manifest.is_reference()
            || manifest == self.nil
            || !heap.format(manifest).holds_oops()
            || heap.len(manifest) < cm::SLOT_COUNT
        {
            return false;
        }
        if self.manifest_reaches_out(heap, manifest, 0).unwrap_or(true) {
            return false;
        }
        if rt_slot(heap, manifest, cm::HAS_NON_LOCAL_RETURN)
            .is_ok_and(|nlr| nlr != self.false_object)
        {
            return false;
        }
        if rt_slot(heap, manifest, cm::REFERENCES_SELF).is_ok_and(|refs| refs == self.true_object) {
            let Ok(receiver) = rt_slot(heap, closure, block_closure::RECEIVER) else {
                return false;
            };
            return !receiver.is_reference()
                || receiver == self.nil
                || receiver == self.true_object
                || receiver == self.false_object
                || heap.tag(receiver) == Tag::VALUE
                || self.level0_is_class(heap, receiver);
        }
        true
    }

    // -----------------------------------------------------------------------------------------
    // The Level0 mode: observation, acceptance, the rewind (C.5–C.8, D.3–D.5)
    // -----------------------------------------------------------------------------------------

    /// Resolves the live slots of `process`'s table whose issuing frame's index is at least
    /// `from_frame` (0: every live slot — an observation or a barrier, C.6; the returning frame's
    /// index: its own slots, D.5), in issue order: see [`Resolution`]. One load when no attempt
    /// lives.
    pub(crate) fn level0_resolve(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        from_frame: u32,
    ) -> Resolution {
        let Some(table) = process.level0.clone() else {
            return Resolution::Proceed;
        };
        if table.live() == 0 {
            return Resolution::Proceed;
        }
        // N.2 (slice WS-L1.2): "a hold parks it with the attempt untouched".
        if let Level0Arrival::Hold(id) = self.level0_arrive(heap, process, RESOLVING) {
            return Resolution::Hold(id);
        }
        let mut order = [0u8; LEVEL0_SLOTS];
        let n = table.live_slots_in_order(&mut order);
        for &slot in &order[..n] {
            if table.issuer(slot) < from_frame {
                continue;
            }
            if table.with_issue(slot, |issue| issue.abandoned) {
                self.level0_settle_abandoned(heap, &table, slot);
                continue;
            }
            match table.state(slot) {
                Level0State::Done => {
                    let epoch = table.with_issue(slot, |issue| issue.code_epoch);
                    if epoch != self.code_epoch() {
                        // C.5: a code modification published since the issue — the result is
                        // stale, the attempt treated as dropped (cause `Epoch`). The arrival
                        // comes before the drop, so that a hold there finds the slot as it was.
                        if let Level0Arrival::Hold(id) = self.level0_arrive(heap, process, DROPPED)
                        {
                            return Resolution::Hold(id);
                        }
                        self.level0_discard_stale(heap, &table, slot);
                        self.level0_count_drop(DropCause::Epoch, &table, slot, heap);
                        return self.level0_rewind_and_arrive(heap, process, &table, slot);
                    }
                    // N.2: `#level0Accepted` after the outcome, before the substitution; a hold
                    // there leaves the slot `Done` for the instruction's next execution.
                    if let Level0Arrival::Hold(id) = self.level0_arrive(heap, process, ACCEPTED) {
                        return Resolution::Hold(id);
                    }
                    self.level0_accept(heap, process, &table, slot);
                }
                Level0State::Dropped => {
                    if let Level0Arrival::Hold(id) = self.level0_arrive(heap, process, DROPPED) {
                        return Resolution::Hold(id);
                    }
                    let cause = table.cause(slot);
                    self.level0_count_drop(cause, &table, slot, heap);
                    return self.level0_rewind_and_arrive(heap, process, &table, slot);
                }
                Level0State::Issued
                | Level0State::Preempted
                | Level0State::Running
                | Level0State::Held => return Resolution::Wait(slot),
                Level0State::Free | Level0State::Resolved => {}
            }
        }
        Resolution::Proceed
    }

    /// The rewind of the dropped `slot` (C.7) and `#level0Rewound` after it (N.2): a hold there —
    /// after the rewind's effect — parks the process under a [`NativeKind::Level0Checkpoint`]
    /// frame above the rewound one, which the loop steps next (slice WS-L1.2). Answers
    /// [`Resolution::Rewound`] either way.
    fn level0_rewind_and_arrive(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        table: &Arc<Level0Table>,
        slot: u8,
    ) -> Resolution {
        self.level0_rewind(heap, process, table, slot);
        if let Level0Arrival::Hold(_) = self.level0_arrive(heap, process, REWOUND) {
            self.level0_push_checkpoint(process, REWOUND);
        }
        Resolution::Rewound
    }

    /// A `Done` `slot` whose code epoch moved since its issue (C.5): dropped with cause `Epoch` by
    /// the owner, its shell emptied and its chunks discarded.
    pub(crate) fn level0_discard_stale(&mut self, heap: &mut Heap, table: &Level0Table, slot: u8) {
        let attempt = table.with_issue(slot, |issue| issue.attempt);
        if table.abandon(slot, DropCause::Epoch) {
            table.empty_shell(slot);
            let _ = heap.discard_attempt(AttemptId(attempt));
        }
    }

    /// C.5's acceptance of the `Done` `slot`, its code epoch validated by the caller: the chunks
    /// relabelled into committed state, the result substituted (D.4) in every stack and temporary
    /// slot of the issuing frame and in the snapshots of the later live slots, the predictor told,
    /// the slot freed (D.5 as slice WS-L1.5 amends it; it stayed `Resolved` until its frame
    /// returned before). `#level0Accepted` is the caller's, before (slice WS-L1.2: so that a hold
    /// there leaves the slot untouched).
    fn level0_accept(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        table: &Arc<Level0Table>,
        slot: u8,
    ) {
        if self
            .level0_accept_slot(heap, process, table, slot)
            .is_none()
        {
            return;
        }
        // Slice WS-L1.5 (D.5 amended): the slot is freed at its acceptance. Its deferred
        // reference is substituted everywhere it can stand — the issuing frame's region, later
        // slots' snapshots (D.4); an operand of a send, a return, a store into the heap, a block's
        // creation resolve it first (D.3, E.1) —, so nothing reads the slot again: a loop in a
        // long-lived frame (a doit, a server's loop, an actor's turn method) no longer fills the
        // table with resolved slots, and the result and the snapshot stop being roots at once
        // (ADR-023's notes of slice W2.1, departure 7).
        table.free(slot);
    }

    /// [`level0_accept`](Self::level0_accept) but for the free: the slot left `Resolved`, its
    /// rewind point and result kept, and the result answered (`None` for a slot that was not
    /// `Done`). Broader Level 0 holds an accepted slot until its segment is released or
    /// recovered (ADR-028 D.1 step 2): its rewind point is the segment's checkpoint (D.4 step 1).
    pub(crate) fn level0_accept_slot(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        table: &Arc<Level0Table>,
        slot: u8,
    ) -> Option<Oop> {
        let attempt = table.with_issue(slot, |issue| issue.attempt);
        let committed = heap.commit_attempt(AttemptId(attempt), None);
        debug_assert!(committed.is_ok(), "a done attempt is open on no worker");
        let deferred = Oop::deferred(slot, table.generation(slot));
        let result = table.resolve(slot)?;
        let zero = self.level0_zero_overlap(table, slot);
        let frame = table.with_issue(slot, |issue| issue.frame);
        if let Some(fi) = process.live_index(frame) {
            let from = process.frames[fi].base as usize;
            substitute(&mut process.stack[from..], deferred, result);
        } else {
            debug_assert!(
                false,
                "an issuing frame returned with a live slot (ADR-022 D.5)"
            );
        }
        let mut order = [0u8; LEVEL0_SLOTS];
        let n = table.live_slots_in_order(&mut order);
        for &later in &order[..n] {
            table.with_issue(later, |issue| {
                substitute(&mut issue.temps, deferred, result)
            });
        }
        let counters = self.world.level0_counters().worker(self.worker);
        bump(&counters.accepted);
        unbump(&counters.live_attempts);
        self.level0_learn(heap, table, slot, Some(zero));
        #[cfg(feature = "level0-stats")]
        {
            let (started, done) = table.timing(slot);
            let run = if started != 0 {
                done.saturating_sub(started)
            } else {
                0
            };
            let method = table.with_issue(slot, |issue| issue.method);
            self.level0_stat(heap, method, |s| {
                s.accepted += 1;
                s.zero_overlap += u64::from(zero);
                s.attempt_ns += run;
            });
        }
        Some(result)
    }

    /// Whether the acceptance of `slot` is a **zero-overlap observation** (ADR-022 H.2; the policy
    /// of slice WS-L1.2), one of [`LEVEL0_ZERO_OVERLAP`] in a row that suppress the method. An
    /// attempt's overlap is credited for what it ran while its owner was busy:
    ///
    /// - under the reference executor, which reads no clock (F.4) and whose one worker overlaps
    ///   nothing, an attempt the owner helped or waited for — L1.1's rule, unchanged;
    /// - under the parallel executor, an attempt whose own run — its first run's start to its
    ///   completion — is under [`LEVEL0_RUN_FLOOR_NS`] (slice WS-L1.5: it cannot repay its own
    ///   fixed cost), or, without a recorded start, whose duration from its issue to its completion
    ///   is under [`LEVEL0_FLOOR_NS`] (H.2's floor: it cannot repay a wake), whatever its owner
    ///   did;
    /// - otherwise an attempt the owner neither helped nor waited for is overlap;
    /// - and one it helped or waited for is overlap when that wait was **shared** — a later
    ///   attempt of the owner was in flight on another worker when it began to wait, or done
    ///   beside it already, which the speculation let it issue before this one's result (the
    ///   n-way kernel's first observation: its other attempts overlap the wait, and are found done
    ///   after it) — or when the attempt
    ///   had run on a helper for at least [`LEVEL0_CREDIT_NS`] before the owner came to wait for
    ///   it (the kernel's last observation, its wait the tail of a long run beside the owner).
    ///
    /// So the thrash workload whose attempts are observed at once — one attempt in flight, helped
    /// or waited for at once — stays zero overlap, and is suppressed after four.
    fn level0_zero_overlap(&self, table: &Level0Table, slot: u8) -> bool {
        let reference = self.level0_reference();
        let (started, done) = table.timing(slot);
        let done = if done == 0 && !reference {
            self.sched.level0_nanos()
        } else {
            done
        };
        table.with_issue(slot, |issue| zero_overlap(reference, issue, started, done))
    }

    /// The rewind of C.7 for the dropped `slot`: every later live slot dropped and freed (the
    /// replay issues them again, or not), the issuing frame restored to the send
    /// ([`level0_restore`](Self::level0_restore)), the slot freed, the send marked to execute
    /// inline once (H.3).
    pub(crate) fn level0_rewind(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        table: &Arc<Level0Table>,
        slot: u8,
    ) {
        #[cfg(feature = "level0-stats")]
        let method = table.with_issue(slot, |issue| issue.method);
        // Slice WS-C9.1: the continuation's steps since the issue, thrown away by the rewind.
        #[cfg(feature = "level0-stats")]
        let rewound = crate::level0_stats::issued_at(process.pid, slot)
            .map_or(0, |at| process.steps.saturating_sub(at));
        let order = table.order(slot);
        let mut live = [0u8; LEVEL0_SLOTS];
        let n = table.live_slots_in_order(&mut live);
        for &later in &live[..n] {
            if later != slot && table.order(later) > order {
                self.level0_abandon(heap, table, later, DropCause::Cancelled);
            }
        }
        self.level0_restore(process, table, slot);
        if table.state(slot) == Level0State::Dropped {
            table.free(slot);
        }
        bump(&self.world.level0_counters().worker(self.worker).rewinds);
        #[cfg(feature = "level0-stats")]
        self.level0_stat(heap, method, |s| {
            s.rewinds += 1;
            s.steps_rewound += rewound;
        });
    }

    /// Restores the issuing frame of `slot` to its send (C.7): the frames above it dropped without
    /// their cleanups (their bounded runtime hooks run), the frame's region rebuilt from its base —
    /// the temporaries and the operands pending under the receiver from the snapshot, then the
    /// receiver and arguments —, `pc` at the send, which executes inline once
    /// ([`Level0Table::mark_inline`]). The pending operands are restored, not merely kept: the
    /// continuation may have consumed one since the issue without observing a deferred reference
    /// (a cascade's last part takes the receiver its earlier parts duplicated; slice WS-L1.1's
    /// departure from C.7's "the operand stack cut to the height below the receiver").
    pub(crate) fn level0_restore(&self, process: &mut Process, table: &Level0Table, slot: u8) {
        let mark = table.with_issue(slot, |issue| {
            let fi = process.live_index(issue.frame)?;
            process.drop_frames_above(fi);
            // The frame's region rebuilt from its base: the temporaries and the pending operands
            // as they were at the issue, then the send's receiver and arguments.
            let base = process.frames[fi].base as usize;
            process.stack.truncate(base);
            process.stack.extend_from_slice(&issue.temps);
            process.stack.extend_from_slice(&issue.operands);
            debug_assert_eq!(
                process.stack.len(),
                issue.operand_height as usize + issue.operands.len()
            );
            process.frames[fi].pc = issue.pc;
            Some((issue.frame, issue.pc))
        });
        match mark {
            Some((frame, pc)) => table.mark_inline(frame, pc),
            None => debug_assert!(false, "the issuing frame of a live slot returned (D.5)"),
        }
    }

    /// Drops `slot`, whose send the owner no longer wants (C.7's later slots, C.8): the drop
    /// request stored first (H10 step 6), then an attempt no worker runs — `Issued`, `Preempted`,
    /// `Done` — dropped at once, its shell emptied and its chunks discarded, and the slot freed;
    /// a running one stops at the request and is freed once its shell is back
    /// ([`level0_settle_abandoned`](Self::level0_settle_abandoned)).
    ///
    /// A running one gives up its rewind point here. Nobody reads it any more: the caller has
    /// restored the owner from it, where it did, before it abandoned the slot, and the attempt
    /// has its receiver and arguments on its shell's stack. Left in the table, which the owner's
    /// collections trace, it would keep alive what the replay lets go, until the next candidacy's
    /// sweep, and the replay after an error issues none.
    ///
    /// The order is C.8's ("first marks every live slot dropped"), which `level0_model.rs` checks:
    /// the request and the compare-and-swaps are the Dekker pair of the helper's publication and
    /// its second look (`Running → Done`, then the request read), so one of the two always drops
    /// the attempt. The other order — the compare-and-swaps first, the request when they found
    /// the attempt running — loses it: the helper publishes `Done` and finds no request between
    /// the owner's read and its store, and an owner that ends leaves the slot done with its chunks
    /// undecided for ever (the model's `RequestAfterRead` defect).
    pub(crate) fn level0_abandon(
        &mut self,
        heap: &mut Heap,
        table: &Level0Table,
        slot: u8,
        cause: DropCause,
    ) {
        let (attempt, already) = table.with_issue(slot, |issue| {
            let already = issue.abandoned;
            issue.abandoned = true;
            (issue.attempt, already)
        });
        if !already {
            let counters = self.world.level0_counters().worker(self.worker);
            counters.count_drop(cause);
            unbump(&counters.live_attempts);
            #[cfg(feature = "level0-stats")]
            self.level0_stat(heap, table.with_issue(slot, |issue| issue.method), |s| {
                s.drop_of(cause);
            });
        }
        table.request_drop(slot, cause);
        if table.abandon(slot, cause) {
            table.empty_shell(slot);
            let _ = heap.discard_attempt(AttemptId(attempt));
            table.free(slot);
        } else {
            table.with_issue(slot, |issue| {
                issue.temps.clear();
                issue.operands.clear();
            });
        }
    }

    /// The owner's look at an abandoned `slot` (C.8: "freed after the last hand-back"): dropped
    /// by its helper — freed; done, preempted, issued or held after all — dropped now, its chunks
    /// discarded, freed (a held one handed back since the abandonment, its runner's second look
    /// not yet taken; slice WS-L1.2); still running — left for a later look.
    pub(crate) fn level0_settle_abandoned(
        &mut self,
        heap: &mut Heap,
        table: &Level0Table,
        slot: u8,
    ) {
        match table.state(slot) {
            Level0State::Dropped => {
                table.free(slot);
            }
            Level0State::Done
            | Level0State::Preempted
            | Level0State::Issued
            | Level0State::Held => {
                let attempt = table.with_issue(slot, |issue| issue.attempt);
                if table.abandon(slot, DropCause::Cancelled) {
                    table.empty_shell(slot);
                    let _ = heap.discard_attempt(AttemptId(attempt));
                }
                table.free(slot);
            }
            _ => {}
        }
    }

    /// Frees what the table may let go (D.5, C.8): a `Resolved` slot whose issuing frame has
    /// returned — none since slice WS-L1.5 frees an accepted slot at its acceptance; the arm stays
    /// with the table's states —, an abandoned slot whose shell is back. The owner's, at a
    /// candidacy.
    pub(crate) fn level0_sweep(&mut self, heap: &mut Heap, process: &Process, table: &Level0Table) {
        for slot in 0..LEVEL0_SLOTS as u8 {
            match table.state(slot) {
                Level0State::Free => {}
                Level0State::Resolved => {
                    if !process.is_live(table.with_issue(slot, |issue| issue.frame)) {
                        table.free(slot);
                    }
                }
                _ => {
                    if table.with_issue(slot, |issue| issue.abandoned) {
                        self.level0_settle_abandoned(heap, table, slot);
                    }
                }
            }
        }
    }

    /// Counts the drop of `slot` (N.3) and tells the predictor (H.2: the first drop of any cause
    /// suppresses the method).
    pub(crate) fn level0_count_drop(
        &mut self,
        cause: DropCause,
        table: &Level0Table,
        slot: u8,
        heap: &Heap,
    ) {
        let counters = self.world.level0_counters().worker(self.worker);
        counters.count_drop(cause);
        unbump(&counters.live_attempts);
        #[cfg(feature = "level0-stats")]
        self.level0_stat(heap, table.with_issue(slot, |issue| issue.method), |s| {
            s.drop_of(cause);
        });
        self.level0_learn(heap, table, slot, None);
    }

    /// The back-off state of the predictor's record `at` (its exponent, whether it lasts until the
    /// method changes), for the measuring build's count of the lessons that lengthen a suppression
    /// (slice WS-L1.5's attribution, [`crate::level0_stats`]).
    #[cfg(feature = "level0-stats")]
    fn level0_lesson(&self, at: usize) -> Option<(u8, bool)> {
        let record = &self.level0.as_ref()?.records[at];
        Some((record.k, record.forever))
    }

    /// The predictor's lesson of a refusal of the candidate send's receiver or arguments (C.1 item
    /// 2; slice WS-L1.5): the method's record `at` — the one the predictor's say
    /// found for the send — backs off as after a drop, and the method's entry in the method cache's
    /// set `cache_set`, sent to class index `class`, follows its suppression (ADR-026 B.5; slice
    /// WS-SC1). A receiver of the same class refused once is refused again but for the arguments'
    /// kinds, so the back-off's countdown, and a renewed refusal at its end, is what the send pays
    /// instead of the whole candidacy test each time.
    fn level0_refused(&mut self, at: usize, cache_set: usize, class: u32, method: Oop, epoch: u64) {
        self.level0_adopt(at);
        let Some(predictor) = self.level0.as_mut() else {
            return;
        };
        let record = &mut predictor.records[at];
        let before = record.suppression();
        record.back_off(LEVEL0_DROP_BACKOFF_MAX);
        let after = record.suppression();
        if after != before {
            self.cache
                .level0_follow(cache_set, class, method, epoch, at, after);
        }
        self.level0_publish(at);
    }

    /// The predictor's lesson of `slot`'s outcome (H.2): `None` — a drop, which suppresses the
    /// method —, `Some(true)` — a zero-overlap acceptance, [`LEVEL0_ZERO_OVERLAP`] of which in a
    /// row suppress it —, `Some(false)` — an overlap, which clears the run. Since slice WS-L1.2
    /// the lesson is learnt on the worker that observes, its record of the method found by the
    /// send's keys (made there, should the owner observe on another worker than it issued on), and
    /// a lesson that suppresses the method sets the suppression bit of its entry on this worker
    /// when a way of the issue's set holds the method's entry still ([`SUMMARY_SUPPRESSED`], or
    /// neither bit once the suppression lasts until the method changes; ADR-026 B.5, slice
    /// WS-SC1: the way this worker's cache gave it, which need not be the issuing worker's).
    /// Since slice WS-L2.3 (ADR-028 J.4 item 3) the lesson builds on the workers' shared lesson
    /// of the method, merged in first, and a lesson that changes the record is published to the
    /// shared table. Since slice WS-K69 an observation evicts no record: a worker that keeps no
    /// record of the method makes one in a free way only (`level0_observer_record`; an overlap,
    /// which only ends a run, in none), and else learns on the shared lesson alone
    /// (`level0_apply`).
    fn level0_learn(&mut self, heap: &Heap, table: &Level0Table, slot: u8, zero: Option<bool>) {
        let (method, class, selector_hash, cache_set) = table.with_issue(slot, |issue| {
            (
                issue.method,
                issue.class_key,
                issue.selector_hash,
                usize::from(issue.cache_index),
            )
        });
        if method.is_null() {
            return;
        }
        let epoch = self.code_epoch();
        let method_hash = heap.ident_hash(method);
        let at =
            self.level0_observer_record(heap, method, class, selector_hash, zero != Some(false));
        let (before, after, _lengthened) =
            self.level0_apply(at, class, selector_hash, method_hash, zero);
        if let Some(at) = at
            && after != before
        {
            self.cache
                .level0_follow(cache_set, class, method, epoch, at, after);
        }
        #[cfg(feature = "level0-stats")]
        if _lengthened {
            self.level0_stat(heap, method, |s| s.backoffs += 1);
        }
    }

    /// The lesson `zero` (as [`level0_learn`](Self::level0_learn) takes it) of the method whose
    /// identity hash is `method_hash`, sent as the selector whose identity hash is
    /// `selector_hash` to class index `class`, learnt on its record `at` — the workers' shared
    /// lesson merged in first (ADR-028 J.4 item 3) — or, for a worker that keeps no record of it
    /// (slice WS-K69), on the shared lesson alone, its zero-overlap run included. Publishes what
    /// changed: a record's exponent, lasting bit or sites' bit (its run reaches the shared table
    /// at its eviction) and an overlap that ends a run the table holds, or, without a record,
    /// the whole lesson. Answers the record's suppression
    /// before and after and whether the lesson lengthened the back-off (`level0-stats`).
    fn level0_apply(
        &mut self,
        at: Option<usize>,
        class: u32,
        selector_hash: u32,
        method_hash: u32,
        zero: Option<bool>,
    ) -> (Option<bool>, Option<bool>, bool) {
        let world = &self.world;
        let predictor = self.level0.get_or_insert_with(|| fresh_predictor(world));
        let key = LessonKey::method(class, selector_hash, method_hash);
        let shared = world.level0_lessons().lesson(key, predictor.generation);
        let mut record = match at {
            Some(at) => {
                let mut record = predictor.records[at];
                record.adopt(shared);
                record.used = true;
                record
            }
            None => {
                let mut record = PredictorRecord::fresh(class, selector_hash, method_hash, 0);
                record.adopt_fresh(shared);
                record
            }
        };
        let taught = record.lesson();
        let before = record.suppression();
        let back_off = (record.k, record.forever);
        record.learn(zero);
        let after = record.suppression();
        let lengthened = back_off != (record.k, record.forever);
        let lesson = record.lesson();
        let publish = match at {
            Some(at) => {
                predictor.records[at] = record;
                // An overlap ends the shared run too (the re-review of ff2c0495): a record
                // without a history gives its way without publishing, and a run left in the
                // table would come back at the method's next placement.
                lesson.without_run() != taught.without_run()
                    || (zero == Some(false) && shared.zero != 0)
            }
            None => lesson != taught,
        };
        if publish {
            world
                .level0_lessons()
                .teach(key, lesson, predictor.generation);
        }
        (before, after, lengthened)
    }

    /// This worker's predictor (ADR-022 H.2), allocated at its first use under the shared
    /// table's generation (ADR-028 R.1; slice WS-L2.3), of the session's sizes (slice WS-K82).
    pub(crate) fn level0_predictor(&mut self) -> &mut Predictor {
        let world = &self.world;
        self.level0.get_or_insert_with(|| fresh_predictor(world))
    }

    /// The index of an observing worker's record of `method` sent as the selector whose identity
    /// hash is `selector_hash` to an instance of class index `class` (an outcome's lesson, a
    /// site's lesson): found, or with `place` placed fresh with the method's summary (B.1) in a
    /// free way of its set, the shared lesson merged in; `None` when its set has none (slice
    /// WS-K69: an observation evicts no record — the observing worker need not send the method,
    /// and the lesson reaches the shared table without a record, `level0_apply`). The summary
    /// is computed only for a way to place it in.
    fn level0_observer_record(
        &mut self,
        heap: &Heap,
        method: Oop,
        class: u32,
        selector_hash: u32,
        place: bool,
    ) -> Option<usize> {
        let method_hash = heap.ident_hash(method);
        let predictor = self.level0_predictor();
        if let Some(at) = predictor.find(class, selector_hash, method_hash) {
            return Some(at);
        }
        if !place
            || predictor
                .free_way(class, selector_hash, method_hash)
                .is_none()
        {
            return None;
        }
        let summary = self.level0_summary(heap, method);
        self.level0_place_keyed(class, selector_hash, method_hash, summary, false)
            .0
    }

    /// Places a fresh record of `method`, whose static summary is `summary`, at its
    /// classification ([`level0_place_keyed`](Self::level0_place_keyed), evicting), the
    /// eviction counted as the placed method's by the measuring build `level0-stats`.
    fn level0_place(
        &mut self,
        heap: &Heap,
        method: Oop,
        class: u32,
        selector_hash: u32,
        summary: Candidacy,
    ) -> Option<usize> {
        let method_hash = heap.ident_hash(method);
        let (at, evicted) =
            self.level0_place_keyed(class, selector_hash, method_hash, summary, true);
        #[cfg(feature = "level0-stats")]
        if evicted {
            self.level0_stat(heap, method, |s| s.evictions += 1);
        }
        #[cfg(not(feature = "level0-stats"))]
        let _ = evicted;
        at
    }

    /// Places a fresh record of the method whose identity hash is `method_hash` and whose static
    /// summary is `summary`, sent as the selector whose identity hash is `selector_hash` to
    /// class index `class` (ADR-022 H.2 as slice WS-K69 amends it; ADR-029 K row 6's replacement
    /// rule), and merges the workers' shared lesson of it in — read first, its zero-overlap run
    /// included ([`PredictorRecord::adopt_fresh`]). With `evict`, a method that may be a
    /// candidate (C.1 items 1 and 4) whose shared lesson does not last is placed always, a full
    /// set giving the way that comes first in [`PredictorRecord::eviction_order`]
    /// ([`Predictor::place_evicting`]) and the evicted record's lesson, its run included,
    /// published for its method's next placement; until the slice a set whose two ways kept
    /// other methods' histories left the method without a record, no candidate on this worker.
    /// Any other placement takes a free way only ([`Predictor::place`]): a method that may
    /// never be a candidate (its record keeps nothing but the summary), one whose shared lesson
    /// lasts (its byte shows neither bit without a record), and an observing worker's. Answers
    /// the record's index and whether a record was evicted.
    fn level0_place_keyed(
        &mut self,
        class: u32,
        selector_hash: u32,
        method_hash: u32,
        summary: Candidacy,
        evict: bool,
    ) -> (Option<usize>, bool) {
        let world = &self.world;
        let predictor = self.level0.get_or_insert_with(|| fresh_predictor(world));
        let lessons = world.level0_lessons();
        let generation = predictor.generation;
        let lesson = lessons.lesson(
            LessonKey::method(class, selector_hash, method_hash),
            generation,
        );
        let (at, evicted) = if evict && level0_eligible(summary) && !lesson.lasting {
            let (at, evicted) =
                predictor.place_evicting(class, selector_hash, method_hash, summary.bits());
            if let Some(evicted) = evicted {
                lessons.teach(
                    LessonKey::method(evicted.class, evicted.selector, evicted.method),
                    evicted.lesson(),
                    generation,
                );
            }
            (Some(at), evicted.is_some())
        } else {
            (
                predictor.place(class, selector_hash, method_hash, summary.bits()),
                false,
            )
        };
        if let Some(at) = at {
            predictor.records[at].adopt_fresh(lesson);
        }
        (at, evicted)
    }

    /// The predictor's say on a candidacy of the method whose identity hash is `method_hash`,
    /// sent as the selector whose identity hash is `selector_hash` to class index `class`, its
    /// method cache entry's byte `byte` naming a candidate (H.2): this worker's record of it,
    /// used (slice WS-K69's second chance), suppresses the send — its countdown one shorter —
    /// or lets it through. A record gone since the entry was classified — its way given to
    /// another method (ADR-029 K row 6's case (b)) — is placed afresh with the workers' shared
    /// lesson, as a classification does but from the byte's verdict
    /// ([`level0_summary_of_byte`]: no bytecode walk on the send's path); until slice WS-K69 the
    /// send ran inline until the entry was filled again. Without a way for it — its shared
    /// lesson lasting, its set full — the say is [`Level0Say::Lasting`]. Answers the say and
    /// whether a record was evicted.
    pub(crate) fn level0_say(
        &mut self,
        class: u32,
        selector_hash: u32,
        method_hash: u32,
        byte: u8,
    ) -> (Level0Say, bool) {
        let found = self
            .level0_predictor()
            .find(class, selector_hash, method_hash);
        let (at, evicted) = match found {
            Some(at) => (at, false),
            None => {
                // ADR-029 K row 6 (`level0-bound`): the record has gone since the classification.
                #[cfg(feature = "level0-bound")]
                crate::level0_bound::no_record_consider();
                let summary = level0_summary_of_byte(byte);
                match self.level0_place_keyed(class, selector_hash, method_hash, summary, true) {
                    (Some(at), evicted) => (at, evicted),
                    (None, evicted) => return (Level0Say::Lasting, evicted),
                }
            }
        };
        let record = &mut self.level0.as_mut().expect("found or placed above").records[at];
        record.used = true;
        let say = if record.forever || record.skip > 0 {
            record.skip = record.skip.saturating_sub(1);
            Level0Say::Suppressed {
                at,
                forever: record.forever,
            }
        } else {
            Level0Say::Go {
                at,
                sites: record.sites,
            }
        };
        (say, evicted)
    }

    /// Fills both ways of the predictor set of `selector` sent to an instance of `class`, a class
    /// object, with records of two made-up methods — other classes' and selectors' keys of the
    /// same set — that keep a countdown, 2 candidacies after one lesson each, as other methods'
    /// lessons can (a test's: slice WS-K69's test of ADR-022 H.2's replacement rule, which
    /// places the method all the same; until the slice a method of a full set got no record and
    /// was no candidate, which made its candidacy depend on the class table's size). Answers the
    /// set's first record.
    #[doc(hidden)]
    pub fn level0_crowd_predictor_set(
        &mut self,
        heap: &Heap,
        class: Oop,
        selector: Oop,
    ) -> Result<usize, VmError> {
        let class = self.class_index_of_class(heap, class)?.get();
        let predictor = self.level0_predictor();
        let set = predictor.set(class, heap.ident_hash(selector));
        let entries = predictor.records.len();
        let mut others = (1..u32::MAX)
            .map(|other| (class ^ other, other))
            .filter(|&(c, s)| Predictor::set_in(entries, c, s) == set);
        for method in [1, 2] {
            let (other_class, other_selector) = others.next().expect("keys of the set");
            let (at, _) = predictor.place_evicting(other_class, other_selector, method, 0);
            predictor.records[at].back_off(LEVEL0_DROP_BACKOFF_MAX);
        }
        Ok(set)
    }

    /// Merges the workers' shared lesson of record `at`'s method into it (ADR-028 J.4 item 3;
    /// slice WS-L2.3): at the method's classification and before each lesson, so that a worker
    /// builds on what the others learnt. The countdown stays this worker's.
    fn level0_adopt(&mut self, at: usize) {
        let world = &self.world;
        let Some(predictor) = self.level0.as_deref_mut() else {
            return;
        };
        let record = &mut predictor.records[at];
        let key = LessonKey::method(record.class, record.selector, record.method);
        record.adopt(world.level0_lessons().lesson(key, predictor.generation));
    }

    /// Publishes record `at`'s lesson to the workers' shared table (ADR-028 J.4 item 3; slice
    /// WS-L2.3): after a lesson changed it.
    fn level0_publish(&self, at: usize) {
        let Some(predictor) = self.level0.as_deref() else {
            return;
        };
        let record = &predictor.records[at];
        let key = LessonKey::method(record.class, record.selector, record.method);
        self.world
            .level0_lessons()
            .teach(key, record.lesson(), predictor.generation);
    }

    /// Whether the candidate send at `site` of the method whose identity hash is `method_hash`
    /// — a method one of whose sites has a lesson (its record's bit) — is suppressed by its own
    /// site's lesson (ADR-028 J.4 item 1; slice WS-L2.3): the site's record on this worker counts
    /// one candidacy down; a site this worker keeps no record of takes the workers' shared lesson
    /// of it, if any (J.4 item 3), placed here so that the next candidacy finds it. The method's
    /// summary byte is left alone: its other sites speculate.
    fn level0_site_suppressed(
        &mut self,
        heap: &Heap,
        process: &Process,
        site: SendSite,
        method_hash: u32,
    ) -> bool {
        let key = SiteKey {
            method: method_hash,
            code: heap.ident_hash(process.frames[site.frame].code),
            pc: site.pc,
        };
        let world = &self.world;
        let Some(predictor) = self.level0.as_deref_mut() else {
            return false;
        };
        predictor.site_suppressed(world.level0_lessons(), key)
    }

    /// The recovery lesson of `slot`'s site (ADR-028 J.4 item 2; slice WS-L2.3): a segment
    /// recovered by interference, an epoch or an authority change teaches the site of the send
    /// that opened it — the issuing code and the `pc`, with the callee — as a drop teaches a
    /// method (back-off to [`LEVEL0_DROP_BACKOFF_MAX`]): suppressed for 2 and then 4 candidacies,
    /// and after its third lesson until the callee changes, so that a continuation that keeps
    /// meeting another process's writes stops opening a segment there and runs inline (§26.3).
    /// The method's record gains the bit that a site of it has a lesson, and both lessons go to
    /// the workers' shared table. A stripe collision — another process's write of another
    /// location under the same stripe (WS-L2.1's finding 8) — teaches as a true conflict does:
    /// the stripe of a location is fixed by its identity hash and unit, so a collision with a hot
    /// location recurs at every segment of the site and costs what a true conflict costs.
    pub(crate) fn level0_teach_site(&mut self, heap: &Heap, table: &Level0Table, slot: u8) {
        let (method, class, selector_hash, code, pc) = table.with_issue(slot, |issue| {
            (
                issue.method,
                issue.class_key,
                issue.selector_hash,
                issue.code,
                issue.pc,
            )
        });
        if method.is_null() {
            return;
        }
        let key = SiteKey {
            method: heap.ident_hash(method),
            code,
            pc,
        };
        // The method's sites' bit: on its record, found or placed in a free way, or on its
        // shared lesson alone (slice WS-K69: an observation evicts no record).
        let at = self.level0_observer_record(heap, method, class, selector_hash, true);
        {
            let world = &self.world;
            let predictor = self.level0.as_deref_mut().expect("allocated above");
            let lesson_key = LessonKey::method(class, selector_hash, key.method);
            let shared = world
                .level0_lessons()
                .lesson(lesson_key, predictor.generation);
            let mut record = match at {
                Some(at) => predictor.records[at],
                None => PredictorRecord::fresh(class, selector_hash, key.method, 0),
            };
            if at.is_some() {
                record.adopt(shared);
                record.used = true;
            } else {
                record.adopt_fresh(shared);
            }
            if !record.sites {
                record.sites = true;
                world
                    .level0_lessons()
                    .teach(lesson_key, record.lesson(), predictor.generation);
            }
            if let Some(at) = at {
                predictor.records[at] = record;
            }
        }
        let world = &self.world;
        self.level0
            .get_or_insert_with(|| fresh_predictor(world))
            .teach_site(world.level0_lessons(), key);
    }

    /// Forgets this worker's predictor — its method and site records — and its method cache's
    /// Level 0 summary bytes (ADR-028 R.1; slice WS-L2.3), now of the shared table's `generation`:
    /// the reset's, at once on the worker that ran it and at the next quantum under Level 0 on
    /// every other (`Interpreter::run_level0`).
    pub(crate) fn level0_forget(&mut self, generation: u64) {
        if let Some(predictor) = self.level0.as_deref_mut() {
            predictor.forget(generation);
        }
        self.cache.level0_forget();
    }

    /// C.8, before a cancellation is delivered to `process` with live slots: every live slot
    /// dropped (`#level0Dropped` each), the issuing frame rewound to the earliest live send
    /// (`#level0Rewound`), so that the delivery that follows unwinds from that send's position —
    /// only the `ensure:` blocks established before the send run, none of the prefix's.
    pub(crate) fn level0_cancel(&mut self, heap: &mut Heap, process: &mut Process) {
        // ADR-028 D.8 (slice WS-L2.1): under an open chain the earliest unreleased segment is
        // recovered instead, the released ones staying published.
        if self.level0_chain_cancel(heap, process) {
            return;
        }
        let Some(table) = process.level0.clone() else {
            return;
        };
        if table.live() == 0 {
            return;
        }
        let mut order = [0u8; LEVEL0_SLOTS];
        let n = table.live_slots_in_order(&mut order);
        let wanted: Vec<u8> = order[..n]
            .iter()
            .copied()
            .filter(|&slot| !table.with_issue(slot, |issue| issue.abandoned))
            .collect();
        // N.2 (slice WS-L1.2): the cancellation's arrivals are passes that never hold — the
        // delivery is under way and cannot park —, as a settlement's `#leaseReturned` is; a
        // script orders other processes after them.
        for _ in &wanted {
            self.level0_pass(heap, process, DROPPED);
        }
        if let Some(&earliest) = wanted.first() {
            // Slice WS-C9.1: the continuation's steps since the earliest issue, thrown away.
            #[cfg(feature = "level0-stats")]
            let rewound = crate::level0_stats::issued_at(process.pid, earliest)
                .map_or(0, |at| process.steps.saturating_sub(at));
            self.level0_restore(process, &table, earliest);
            bump(&self.world.level0_counters().worker(self.worker).rewinds);
            #[cfg(feature = "level0-stats")]
            self.level0_stat(
                heap,
                table.with_issue(earliest, |issue| issue.method),
                |s| {
                    s.rewinds += 1;
                    s.steps_rewound += rewound;
                },
            );
            self.level0_pass(heap, process, REWOUND);
        }
        for &slot in &wanted {
            self.level0_abandon(heap, &table, slot, DropCause::Cancelled);
        }
    }

    /// The bound of a live attempt under restricted Level 0 (§26.3: "If speculation prevents
    /// advancement, the runtime eventually suppresses or constrains it and supplies a
    /// progress-capable path"; ADR-022 H.3 as amended), asked where a quantum of the `Level0` mode
    /// ends with a slot live. Once the owner has run [`LEVEL0_LIVE_STEPS`] steps since the earliest
    /// issue, every live slot is resolved as a barrier resolves it: a loop that observes nothing
    /// would else never come to the signal, or the acceptance, of a send before it.
    ///
    /// Answers the step that ends the run when the process must wait: for an attempt that nobody
    /// runs, which the executor then runs in its place, or at a checkpoint a script holds. An
    /// attempt that runs elsewhere, or that a script holds, is not waited for: it comes to an
    /// outcome without the owner, which goes on beside it and looks again where its next quantum
    /// ends.
    #[inline(never)]
    pub(crate) fn level0_bound(&mut self, heap: &mut Heap, process: &mut Process) -> Option<Step> {
        let table = process.level0.clone()?;
        let earliest = table.earliest()?;
        let issued = table.with_issue(earliest, |issue| issue.steps);
        if process.steps.saturating_sub(issued) < LEVEL0_LIVE_STEPS {
            return None;
        }
        let elsewhere =
            |slot| matches!(table.state(slot), Level0State::Running | Level0State::Held);
        if elsewhere(earliest) {
            return None;
        }
        match self.level0_resolve(heap, process, 0) {
            Resolution::Wait(slot) if !elsewhere(slot) => Some(self.level0_park(process, slot)),
            Resolution::Hold(id) => Some(self.level0_park_checkpoint(process, id)),
            Resolution::Rewound => {
                // An operation that had registered in a pending count and then waited for this
                // attempt in its place ([`level0_wait_met`](Self::level0_wait_met)) is not issued
                // again: its frame went with the rewind, and its registration goes too.
                self.release_pending(process);
                None
            }
            Resolution::Proceed | Resolution::Wait(_) => None,
        }
    }

    /// `step`, the end of a run of the continuation, but for a wait met while attempts live or a
    /// chain is open: then these are resolved first ([`level0_wait_met`](Self::level0_wait_met);
    /// §26.3, ADR-022 H.3 as amended). Whatever the process is about to wait for, and whoever makes
    /// it wait: a park ends the run here. The two reasons left out are Level 0's own: the wait for
    /// an attempt, which the resolution asks for, and a script's hold at a checkpoint, which leaves
    /// the attempts as they are (N.2).
    ///
    /// The condition is an attempt that the owner has not abandoned. [`Level0Table::live`] counts
    /// an abandoned one too, for as long as a worker runs it, and a barrier goes on beside it. So a
    /// wait behind a barrier never comes here, and its operation is not issued again: that is
    /// needed where it knows its second execution by `last_wait` alone
    /// ([`WaitReason::known_by_last_wait`]), which the wait has not set yet.
    #[inline]
    pub(crate) fn level0_before_wait(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        step: Step,
    ) -> Step {
        if let Step::Parked(reason) = step
            && !matches!(reason, WaitReason::Level0(_) | WaitReason::Checkpoint(_))
            && (process.level0_chain_open() || Self::level0_attempt_wanted(process))
        {
            debug_assert!(
                !reason.known_by_last_wait(),
                "a wait of kind {} met beside an attempt: its operation is a barrier (ADR-022 E.1)",
                reason.kind()
            );
            return self.level0_wait_met(heap, process);
        }
        step
    }

    /// The continuation is about to wait while attempts of its sends live, or with a chain open
    /// (ADR-022 H.3 as amended; §26.3). It takes no steps while it waits, so that no bound of steps
    /// would come, and what it waits for may depend on it: on the signal of a send before the wait,
    /// whose handler sets free what holds it up, or on a write that the chain has buffered. So a
    /// wait is a barrier like any other (E.1, ADR-028 I.1): every live slot is resolved, the chain
    /// released or recovered, and the process waits with neither.
    ///
    /// The frame on top is the one that issues the waiting operation again, a `Resend` or a
    /// `ReExecute`, and the process is registered where it waits. With every slot accepted the
    /// operation is issued again at once: it finds its registration and waits on it, or finds that
    /// it need not wait. A rewind drops those frames, whose hooks withdraw the registration, and
    /// with them the pending count's (ADR-020 I.5), as a cancellation of the wait does. An attempt
    /// without an outcome is waited for in the operation's place, a hold on its checkpoint.
    #[cold]
    #[inline(never)]
    fn level0_wait_met(&mut self, heap: &mut Heap, process: &mut Process) -> Step {
        use crate::level0_chain::ChainResolution as C;
        let resolution = if process.level0_chain_open() {
            match self.level0_chain_resolve(heap, process) {
                C::Closed | C::Again => Resolution::Proceed,
                C::Recovered => Resolution::Rewound,
                C::Wait(slot) => Resolution::Wait(slot),
                C::Hold(id) => Resolution::Hold(id),
            }
        } else {
            self.level0_resolve(heap, process, 0)
        };
        let wait = match resolution {
            Resolution::Proceed => return Step::ModeSwitch,
            Resolution::Rewound => {
                self.release_pending(process);
                return Step::ModeSwitch;
            }
            Resolution::Wait(slot) => WaitReason::Level0(slot),
            Resolution::Hold(id) => WaitReason::Checkpoint(id),
        };
        match park_or_deliver(process, wait) {
            Step::Continue => Step::ModeSwitch,
            parked => parked,
        }
    }

    /// `step`, the end of a run of the continuation, but for an error met while attempts live:
    /// then `Step::ModeSwitch`, the frame rewound to the earliest live send
    /// ([`level0_error_met`](Self::level0_error_met); ADR-022 C.8 as amended). One test of the
    /// step at the end of a run.
    #[inline]
    pub(crate) fn level0_past_error(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        step: Step,
    ) -> Step {
        if matches!(step, Step::Error(_)) && self.level0_error_met(heap, process) {
            return Step::ModeSwitch;
        }
        step
    }

    /// Whether an attempt lives in the table of `process` that it has not abandoned.
    pub(crate) fn level0_attempt_wanted(process: &Process) -> bool {
        (process.level0.as_ref()).is_some_and(|table| table.has_wanted())
    }

    /// Whether an error that `process` meets now goes back to the send of a live attempt
    /// ([`level0_error_met`](Self::level0_error_met)), so that it does not end the process.
    pub(crate) fn level0_error_goes_back(process: &Process) -> bool {
        !process.kind.is_shell() && Self::level0_attempt_wanted(process)
    }

    /// An error of the continuation — a `Step::Error`, which ends its process — met while attempts
    /// live (ADR-022 C.8 as amended; §21.4, §25.4). A live send may still signal, so that the
    /// reference execution never comes to the instruction that failed, or the error may be
    /// speculation's own: a rewind point keeps alive what the program has let go. So no error is
    /// told from another. The continuation goes back to the earliest live send as an accepted
    /// cancellation does, and from there runs without attempts until the frame that issued it
    /// returns, by the suppression of ADR-028 F.2. No attempt lives where the error is met again,
    /// and then it stands: one replay at the most. Answers whether an attempt lived.
    ///
    /// The instruction that failed leaves nothing behind. The issuing frame's temporaries and
    /// operands are those of the issue ([`level0_restore`](Self::level0_restore)) and the frames
    /// above it are gone; what it allocated is garbage, or under a chain discarded with the
    /// segment, whose stores are undone. No quota was charged: a process issues only while it
    /// allocates in its home domain with no lease (C.1 item 3), and selecting another is a barrier.
    /// An effect that cannot be taken back is a barrier too, so an operation that has one meets its
    /// error with no attempt live.
    ///
    /// Under an open chain the frontier's segment is recovered as for a barrier inside a primitive
    /// ([`level0_chain_recover_frontier`](Self::level0_chain_recover_frontier)): the released
    /// prefix stays, and the result of a finished callee stands. The step budget, a termination
    /// and a cancellation are no errors of a step and do not come here.
    #[cold]
    #[inline(never)]
    fn level0_error_met(&mut self, heap: &mut Heap, process: &mut Process) -> bool {
        let Some(table) = process.level0.clone() else {
            return false;
        };
        let Some(earliest) = table.earliest() else {
            return false;
        };
        let frame = table.with_issue(earliest, |issue| issue.frame);
        if process.level0_chain_open() {
            let _ = self.level0_chain_recover_frontier(heap, process);
        } else {
            self.level0_cancel(heap, process);
        }
        if table.set_exhaustion_frame(Some(frame)).is_none() {
            process.level0_off = process.level0_off.saturating_add(1);
        }
        true
    }

    /// C.8's termination: a process that ends — settled, terminated, failed — drops its live
    /// slots and frees what it can; the table goes with the process after the last hand-back.
    pub(crate) fn level0_end(&mut self, heap: &mut Heap, process: &mut Process) {
        // ADR-028 D.8 (slice WS-L2.1): an open chain's unreleased segments undone and discarded
        // first, then the slots dropped as below.
        self.level0_chain_end(heap, process);
        let Some(table) = process.level0.clone() else {
            return;
        };
        for slot in 0..LEVEL0_SLOTS as u8 {
            match table.state(slot) {
                Level0State::Free => {}
                Level0State::Resolved => {
                    table.free(slot);
                }
                _ => {
                    if table.with_issue(slot, |issue| issue.abandoned) {
                        self.level0_settle_abandoned(heap, &table, slot);
                    } else {
                        self.level0_abandon(heap, &table, slot, DropCause::Cancelled);
                    }
                }
            }
        }
    }

    /// The park of an observing instruction of the `Level0` mode whose `pc` is back at it (C.5):
    /// a `ReExecute` frame over a fresh `nil` receiver slot — whose step delivers a cancellation
    /// by C.8 and lets the instruction execute again — and `Step::Parked(WaitReason::Level0)`,
    /// which the executor turns into help or a park under the slot's protocol; `Step::Continue`
    /// instead when a cancellation is due ([`park_or_deliver`]).
    pub(crate) fn level0_park(&mut self, process: &mut Process, slot: u8) -> Step {
        let nil = self.nil;
        process.push_native_fresh(
            NativeKind::ReExecute {
                wait: ReExecuteWait::Level0(slot),
            },
            Marker::RuntimeCleanup,
            nil,
        );
        park_or_deliver(process, WaitReason::Level0(slot))
    }

    /// The park of an observing instruction of the `Level0` mode held at a checkpoint its
    /// resolution arrives at before its effect (N.2, F.4; slice WS-L1.2), its `pc` back at it: a
    /// `ReExecute` frame — its step delivers a cancellation and lets the instruction execute
    /// again, arriving there again — and `Step::Parked(WaitReason::Checkpoint)`.
    pub(crate) fn level0_park_checkpoint(
        &mut self,
        process: &mut Process,
        id: CheckpointId,
    ) -> Step {
        let nil = self.nil;
        process.push_native_fresh(
            NativeKind::ReExecute {
                wait: ReExecuteWait::Level0Checkpoint,
            },
            Marker::RuntimeCleanup,
            nil,
        );
        park_or_deliver(process, WaitReason::Checkpoint(id))
    }

    /// The park of a barrier primitive's send of the `Level0` mode (E.1): its receiver and
    /// arguments in place under a `Resend` frame, which re-issues the send — the gate resolving
    /// again — once the attempt has an outcome (C.5; ADR-011 B.2's park), or once the checkpoint
    /// the resolution was held at is released (`WaitReason::Checkpoint`, slice WS-L1.2).
    pub(crate) fn level0_park_send(
        &mut self,
        process: &mut Process,
        selector: Oop,
        arity: usize,
        lookup_class: Option<Oop>,
        method: Oop,
        wait: WaitReason,
    ) -> Step {
        process.push_native(
            NativeKind::Resend {
                selector,
                arity: arity as u32,
                lookup_class: lookup_class.unwrap_or(Oop::NULL),
            },
            Marker::None,
            arity,
        );
        process.frames.last_mut().expect("just pushed").code = method;
        park_or_deliver(process, wait)
    }

    /// A hold of the continuation at `name`, a checkpoint it arrived at after the effect it
    /// follows — `#level0Issued`, `#level0Rewound` (N.2, F.4; slice WS-L1.2): the
    /// [`NativeKind::Level0Checkpoint`] frame pushed above the frame that arrived, the process
    /// parked on `WaitReason::Checkpoint(id)`; stepped after the release, the frame arrives again
    /// and pops itself.
    pub(crate) fn level0_hold_after(
        &mut self,
        process: &mut Process,
        name: &str,
        id: CheckpointId,
    ) -> Step {
        self.level0_push_checkpoint(process, name);
        park_or_deliver(process, WaitReason::Checkpoint(id))
    }

    /// Pushes the [`NativeKind::Level0Checkpoint`] frame of `name` over a fresh `nil` receiver
    /// slot: the loop's next step of the process arrives at `name` again — held, it parks there.
    pub(crate) fn level0_push_checkpoint(&mut self, process: &mut Process, name: &str) {
        let checkpoint = CHECKPOINTS
            .iter()
            .position(|known| *known == name)
            .expect("a Level 0 checkpoint") as u8;
        let nil = self.nil;
        process.push_native_fresh(
            NativeKind::Level0Checkpoint { checkpoint },
            Marker::RuntimeCleanup,
            nil,
        );
    }

    /// The step of a [`NativeKind::Level0Checkpoint`] frame at `index`, on top (N.2, F.4; slice
    /// WS-L1.2): a cancellation requested while the process was held is delivered first (the
    /// park was a managed wait), its hold withdrawn (slice WS-K29,
    /// `Scheduler::withdraw_checkpoint_waits`); then the process arrives at the checkpoint again
    /// — held still, it parks there; released, the holder's re-arrival passes — and the frame
    /// pops itself, the frame below going on from where it was.
    pub(crate) fn step_level0_checkpoint(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        checkpoint: u8,
    ) -> Step {
        if let Some(step) = crate::exec::safepoint_at_wait(self, heap, process) {
            return step;
        }
        let name = CHECKPOINTS[usize::from(checkpoint) % CHECKPOINTS.len()];
        if let Level0Arrival::Hold(id) = self.level0_arrive(heap, process, name) {
            return Step::Parked(WaitReason::Checkpoint(id));
        }
        let frame = process.frames[index];
        if process.pop_frame().is_none() {
            return Step::Error(VmError::NotRunnable);
        }
        process.stack.truncate(frame.receiver_slot());
        Step::Continue
    }

    // -----------------------------------------------------------------------------------------
    // The Speculative mode (B.2, C.4)
    // -----------------------------------------------------------------------------------------

    /// Ends the speculative attempt `process` (a shell) runs as dropped with `cause` (ADR-022
    /// C.4, B.2): the frames above its `Level0Boundary` frame dropped without their cleanups — no
    /// `ensure:` block of an attempt ever runs, nothing was established —, the cause recorded in
    /// the boundary's phase, and `Step::Terminated` answered, which ends the shell's run; the
    /// helper's loop discards the chunks and publishes the drop. Outside a shell — a guard
    /// reaching ordinary execution — a defect: `Step::Error`.
    pub(crate) fn level0_drop(
        &mut self,
        _heap: &mut Heap,
        process: &mut Process,
        cause: DropCause,
    ) -> Step {
        let Some(slot) = process.kind.shell_slot() else {
            return Step::Error(VmError::Layout(
                "a speculative attempt's guard outside a speculative attempt (ADR-022 C.4)",
            ));
        };
        if process.frames.is_empty() {
            return Step::Error(VmError::Layout("a shell without its Level0Boundary frame"));
        }
        process.drop_frames_above(0);
        let boundary = &mut process.frames[0];
        boundary.kind = FrameKind::Native(NativeKind::Level0Boundary {
            slot,
            phase: Level0Phase::Dropped(cause),
        });
        let operands = boundary.operand_base();
        process.stack.truncate(operands);
        Step::Terminated(Termination::Cancelled)
    }

    /// The `Speculative` mode's poll at its safepoints (ADR-022 C.4, I; H10 step 6): a code
    /// epoch moved since the issue (`Epoch`), or the owner's drop request — read with the
    /// attention poll, the sequentially consistent pair of [`Level0Table::request_drop`].
    #[inline]
    pub(crate) fn level0_poll(&self, process: &Process) -> Option<DropCause> {
        if self.code_changed(process) {
            return Some(DropCause::Epoch);
        }
        let slot = process.kind.shell_slot()?;
        process.level0.as_ref()?.drop_requested(slot)
    }

    /// The step of a shell's `Level0Boundary` frame at `index` (ADR-022 C.4): the attempt's
    /// method returned its value here, or a drop emptied the frames above — `Step::Done(value)`
    /// for the helper to publish, or `Step::Terminated` with the phase's cause.
    pub(crate) fn step_level0_boundary(
        &mut self,
        process: &mut Process,
        index: usize,
        phase: Level0Phase,
    ) -> Step {
        if let Level0Phase::Dropped(_) = phase {
            return Step::Terminated(Termination::Cancelled);
        }
        let operands = process.frames[index].operand_base();
        if process.stack.len() > operands {
            let value = process.stack.pop().expect("an operand");
            process.stack.truncate(operands);
            return Step::Done(value);
        }
        Step::Error(VmError::Layout(
            "a Level0Boundary frame on top without the attempt's result",
        ))
    }

    /// Whether `ctx`, the outer context `level` scopes out of the block frame `frame` of a shell,
    /// may be read at temporary `index` inside the attempt (ADR-022 B.2): a context the attempt
    /// materialised itself (its own chunks), or a capture the block's manifest names an
    /// immutable binding — assign-once, bound before the capture (ADR-012), so a read of it is a
    /// read of a value; a mutable cell or anything unnamed is a guard.
    pub(crate) fn level0_outer_readable(
        &self,
        heap: &Heap,
        process: &mut Process,
        frame: &mt_process::Frame,
        ctx: Oop,
        level: u16,
        index: u16,
    ) -> bool {
        if process
            .attempt
            .as_deref_mut()
            .is_some_and(|attempt| attempt.owns(heap, ctx))
        {
            return true;
        }
        if frame.kind != FrameKind::Block {
            return false;
        }
        let Ok(manifest) = rt_slot(heap, frame.code, block::MANIFEST) else {
            return false;
        };
        if !manifest.is_reference() || manifest == self.nil || !heap.format(manifest).holds_oops() {
            return false;
        }
        let Ok(bindings) = rt_slot(heap, manifest, cm::IMMUTABLE_BINDINGS) else {
            return false;
        };
        if !bindings.is_reference() || bindings == self.nil || !heap.format(bindings).holds_oops() {
            return false;
        }
        (0..heap.len(bindings)).any(|i| {
            rt_slot(heap, bindings, i).is_ok_and(|entry| {
                crate::runtime::rt_int(heap, entry, mt_core::layout::manifest_entry::LEVEL)
                    .is_ok_and(|l| l == i64::from(level))
                    && crate::runtime::rt_int(heap, entry, mt_core::layout::manifest_entry::INDEX)
                        .is_ok_and(|x| x == i64::from(index))
            })
        })
    }

    // -----------------------------------------------------------------------------------------
    // The checkpoints (N.2)
    // -----------------------------------------------------------------------------------------

    /// The arriving process's name and frame for a Level 0 checkpoint — a shell's are its
    /// owner's —, worked out only while a script is installed, the only time they are compared.
    fn level0_role(
        &self,
        heap: &Heap,
        process: &Process,
    ) -> (Option<String>, mt_sched::FrameContext) {
        if self.sched.script_installed() {
            (
                self.process_name(heap, process),
                self.frame_context(heap, process),
            )
        } else {
            (None, mt_sched::FrameContext::none())
        }
    }

    /// The continuation `process` arrives at its Level 0 checkpoint `name` (ADR-022 N.2: every
    /// arrival recorded, never rolled back): [`Level0Arrival::Yield`] when the seed drew a yield
    /// there (reference mode, an unconstrained arrival with another entry runnable, A.2), and
    /// since slice WS-L1.2 [`Level0Arrival::Hold`] when a script holds it there — the caller
    /// parks the process, before the checkpoint's effect or after it as N.2 places the name; a
    /// process without a scheduler slot (a host steps it) cannot park and passes. In parallel
    /// mode without a script the pass goes to the worker's own log
    /// (`Scheduler::pass_if_unscripted`). A script error is dropped, as a settlement
    /// checkpoint's is: the arrival sits inside an observation, no place to signal from.
    pub(crate) fn level0_arrive(
        &mut self,
        heap: &Heap,
        process: &Process,
        name: &str,
    ) -> Level0Arrival {
        if self.sched.pass_if_unscripted(name) {
            return Level0Arrival::Proceed;
        }
        let (role, context) = self.level0_role(heap, process);
        match self
            .sched
            .reach(Pid(process.pid), name, role.as_deref(), &context)
        {
            Reach::Yield => Level0Arrival::Yield,
            Reach::Hold(id) if self.sched.slot(Pid(process.pid)).is_some() => {
                Level0Arrival::Hold(id)
            }
            Reach::Proceed | Reach::Hold(_) | Reach::Error(_) => Level0Arrival::Proceed,
        }
    }

    /// The continuation passes its Level 0 checkpoint `name` without ever holding there
    /// (`Scheduler::pass`; slice WS-L1.2): the cancellation's `#level0Dropped` and
    /// `#level0Rewound` (C.8), which come while a delivery is under way that cannot park.
    /// Recorded and released as any arrival; a script error is dropped.
    fn level0_pass(&mut self, heap: &Heap, process: &Process, name: &str) {
        if self.sched.pass_if_unscripted(name) {
            return;
        }
        let (role, context) = self.level0_role(heap, process);
        let _ = self
            .sched
            .pass(Pid(process.pid), name, role.as_deref(), &context);
    }

    /// The runner of the attempt `reference` of `table` — a helper, or the owner helping — arrives
    /// at the helper checkpoint `name`, `#level0Started` or `#level0Completed`, for the attempt's
    /// shell `shell`, which runs under its owner's pid and name (ADR-022 C.2, N.2, F.4; slice
    /// WS-L1.2): `Scheduler::reach_level0`, with `rearrival` when the runner arrives again after
    /// its hold's release. A hold answers the hold's entry ([`Level0Reach::Hold`]): the runner
    /// hands the shell back `Held` and parks it. Never a yield (a helper does not yield at its
    /// checkpoints; the reference executor's draw is made and unused, as slice WS-L1.1's).
    pub(crate) fn level0_arrive_helper(
        &mut self,
        heap: &Heap,
        shell: &Process,
        table: &Arc<Level0Table>,
        reference: Level0Ref,
        name: &str,
        rearrival: bool,
    ) -> Level0Reach {
        if self.sched.pass_if_unscripted(name) {
            return Level0Reach::Proceed;
        }
        let (role, context) = self.level0_role(heap, shell);
        self.sched.reach_level0(
            name,
            role.as_deref(),
            &context,
            table,
            reference,
            shell.priority,
            rearrival,
        )
    }

    // -----------------------------------------------------------------------------------------
    // withoutLevelZeroDo: (N.1, F.2)
    // -----------------------------------------------------------------------------------------

    /// The step of a [`NativeKind::Level0Without`] frame at `index`, on top: the block's value
    /// returned here is the answer of `withoutLevelZeroDo:`; the frame pops — its drop hook ends
    /// the extent (`Process.level0_off` lowered) — and the value replaces the send's receiver and
    /// argument.
    pub(crate) fn step_level0_without(&mut self, process: &mut Process, index: usize) -> Step {
        if process.stack.len() <= process.frames[index].operand_base() {
            return Step::Error(VmError::StackUnderflow);
        }
        let value = process
            .stack
            .pop()
            .expect("the block's value above the frame");
        let Some(frame) = process.pop_frame() else {
            return Step::Error(VmError::NotRunnable);
        };
        process.stack.truncate(frame.receiver_slot());
        process.stack.push(value);
        Step::Continue
    }
}

/// `RuntimeDiagnostics class >> withoutLevelZeroDo: aBlock` (`level0WithoutDo`; ADR-022 N.1,
/// F.2, N.3; §21.6; slice WS-L1.2): evaluates `aBlock` — a block without arguments — with
/// candidacy off for its extent in the calling process, and answers its value. The process's
/// `level0_off` count is raised and a [`NativeKind::Level0Without`] frame
/// ([`Marker::RuntimeCleanup`]) pushed over the send's receiver and argument, the block
/// evaluated above it: no send of the block's extent is considered for an attempt (the count is
/// tested at the head of the consideration, `Interpreter::level0_consider`, before anything is
/// counted), and the frame's drop hook lowers the count on every exit — the block's return into
/// the frame, a non-local return out of it, an exception's unwinding, a cancellation (the
/// `ensure:` semantics the brief asks, without a cleanup block). A diagnostic, a barrier of the
/// `Level0` mode (E.1 row 12): the caller's live attempts are resolved before it runs, so nothing
/// speculative is live inside the block that the block did not issue — and it issues nothing.
/// Both executions, with candidacy and without, are reference executions: it changes no
/// reference semantics (F.2). Without the flag it evaluates the block all the same (nothing is
/// ever a candidate there). Anything but a niladic block fails into the façade's body, which
/// signals `InvalidArgument` before effect.
pub fn prim_level0_without_do(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    let block = call.arg(process, 0);
    if call.arity != 1 || interp.block_arity(heap, block) != Some(0) {
        return Ok(PrimResult::Fail);
    }
    process.level0_off = process.level0_off.saturating_add(1);
    process.push_native(
        NativeKind::Level0Without,
        Marker::RuntimeCleanup,
        call.arity,
    );
    process.frames.last_mut().expect("just pushed").code = call.method(interp);
    let block = call.arg(process, 0);
    Ok(PrimResult::Control(interp.invoke_block(
        heap,
        process,
        block,
        &[],
    )))
}

/// The predictor's zero-overlap verdict on an accepted attempt (ADR-022 H.2; the policy of slice
/// WS-L1.2, `Interpreter::level0_zero_overlap`'s table): `reference` for the reference executor
/// (no clock: helped or waited), else from the owner's facts in `issue` and the attempt's first
/// run and completion, `started` and `done` (nanoseconds of the scheduler's clock, 0 unknown) —
/// zero overlap when the attempt's own run is under [`LEVEL0_RUN_FLOOR_NS`] (slice WS-L1.5), or,
/// without a recorded start, its duration from its issue to its completion is under
/// [`LEVEL0_FLOOR_NS`], or when the owner helped or waited for it alone — no later attempt in
/// flight or done beside it (`issue.shared` false) — before it had run [`LEVEL0_CREDIT_NS`] on a
/// helper.
pub(crate) fn zero_overlap(
    reference: bool,
    issue: &mt_process::Level0Issue,
    started: u64,
    done: u64,
) -> bool {
    if reference {
        return issue.helped || issue.waited;
    }
    // Slice WS-L1.5: the floor measures the attempt's own run, from its first run's start, against
    // a floor of its own, so that a wake's latency does not count against a short body.
    let (from, floor) = if started != 0 {
        (started, LEVEL0_RUN_FLOOR_NS)
    } else {
        (issue.issued_ns, LEVEL0_FLOOR_NS)
    };
    if from != 0 && done.saturating_sub(from) < floor {
        return true;
    }
    if !(issue.helped || issue.waited) || issue.shared {
        return false;
    }
    let credited =
        started != 0 && issue.wait_ns > started && issue.wait_ns - started >= LEVEL0_CREDIT_NS;
    !credited
}

/// The park of a `Level0`-mode wait whose frame has just been pushed — a `ReExecute`, `Resend`
/// or [`NativeKind::Level0Checkpoint`] frame, each of whose steps takes the safepoint first (C.5,
/// C.8, F.4; slice WS-L1.2): `Step::Parked(wait)`, unless a cancellation is due — requested,
/// unmasked, not yet accepted, what the safepoint would accept —, when it is `Step::Continue`,
/// so that the frame's step, which the loop runs next, delivers it. A park is a cancellation
/// point, and the request can be one no safepoint has met yet: recorded while the process sat in
/// the run queue between a `ReExecute` frame's step — its safepoint — and the instruction's
/// execution in its next quantum, its wake moot then (the reference executor clears the moot
/// wake of a runnable process, ADR-011 B.2). Parked regardless, the process would wait for a
/// wake that never comes when what it waits for follows from the cancellation itself — an
/// attempt held at `#level0Completed` until the scope that cancels its owner has delivered its
/// outcome (F-34.3-192, leg (a): the reference soak's seed 269 found it). Under the parallel
/// executor the canceller's wake remains for the park to consume, and this look only delivers
/// sooner.
pub(crate) fn park_or_deliver(process: &Process, wait: WaitReason) -> Step {
    if process.cancel.mask_depth == 0 && process.cancel.is_requested() {
        return Step::Continue;
    }
    Step::Parked(wait)
}

/// Replaces `deferred` by `result` in `words` (D.4: a scan of the issuing frame's stack area, or
/// of a later slot's snapshot).
fn substitute(words: &mut [Oop], deferred: Oop, result: Oop) {
    for word in words.iter_mut() {
        if *word == deferred {
            *word = result;
        }
    }
}

/// Prepares `shell` — a slot's kept shell or a fresh one — for the attempt `id` of `owner` in
/// `slot` (ADR-022 C.2, C.3): a shell of the owner's pid, the owner's `Process` object (the
/// `Context`s it materialises record it, so that a closure an accepted attempt answers is the
/// owner's, §25.3), an authority context with the owner's home and the shell principal (no
/// authority of its own, [`SHELL_PRINCIPAL`]), a `Level0` attempt record with the code epoch,
/// the owner's band, and nothing else of any earlier attempt.
fn prepare_shell(shell: &mut Process, owner: &Process, slot: u8, id: AttemptId, code_epoch: u64) {
    shell.frames.clear();
    shell.stack.clear();
    shell.pid = owner.pid;
    shell.kind = ProcessKind::Shell {
        owner: owner.pid,
        slot,
    };
    shell.object = owner.object;
    shell.state = ProcessState::Runnable;
    shell.authority = mt_authority::AuthorityContext::new(
        SHELL_PRINCIPAL,
        owner.authority.home.region,
        owner.authority.home.subdivision,
    );
    shell.alloc_authorities.clear();
    shell.cancel.mask_depth = 0;
    shell.dyn_bindings.clear();
    shell.proc_local.clear();
    shell.handlers.clear();
    shell.txn = None;
    let mut attempt = Attempt::new(
        id,
        FrameRef::default(),
        0,
        0,
        code_epoch,
        EntryCheckpoint::default(),
    );
    attempt.kind = AttemptKind::Level0;
    shell.attempt = Some(Box::new(attempt));
    shell.reserved_failure = Oop::NULL;
    shell.epoch = 0;
    shell.steps = 0;
    shell.priority = owner.priority;
    shell.wait_edge = None;
    shell.last_wait = None;
    shell.child = None;
    shell.turn = None;
    shell.invocation = None;
    shell.reserved_exhaustion = Oop::NULL;
    shell.tag_credit = false;
    shell.access_exit = None;
    shell.pending = None;
    shell.access_ticket = None;
    shell.copying = None;
    shell.level0 = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level0_predictor::{Lesson, Level0Sizes};

    #[test]
    fn the_vocabulary_of_n_1_and_n_2() {
        // ADR-022 N.1, N.2 (slice M8.0): seven checkpoint names, distinct, all `level0…`; fifteen
        // record fields, the mode first; a fresh record answers zeros. Since slice M9.0 the seven
        // come first among ten and the record goes on past its fifteenth field (ADR-028 R.1, R.2).
        assert_eq!(
            CHECKPOINTS[..7],
            [
                ISSUED, STARTED, COMPLETED, RESOLVING, ACCEPTED, DROPPED, REWOUND
            ]
        );
        let mut names = CHECKPOINTS.to_vec();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), CHECKPOINTS.len());
        assert!(CHECKPOINTS.iter().all(|n| n.starts_with("level0")));
        assert_eq!(Level0Counters::FIELDS[0], "mode");
        assert_eq!(Level0Counters::FIELDS[14], "liveAttempts");
        let counters = Level0Counters::default();
        assert_eq!(counters.snapshot(), [0; Level0Counters::COUNTS]);
        counters.dropped_by_epoch.fetch_add(2, Ordering::Relaxed);
        assert_eq!(
            counters.snapshot()[6],
            2,
            "droppedByEpoch is the seventh count"
        );
        assert_eq!(Level0Counters::FIELDS[7], "droppedByEpoch");
        assert_eq!(
            (
                mode_name(Level0Form::Off),
                mode_name(Level0Form::Restricted)
            ),
            ("disabled", "restricted")
        );
    }

    /// A process of pid 7, a shell of its slot 0 and its table, over a small heap.
    fn owner_and_shell() -> (Heap, Interpreter, Process, Process, Level0Table) {
        let heap = Heap::new(mt_heap::HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..mt_heap::HeapConfig::default()
        });
        let interp = Interpreter::new(&heap);
        let [owner, mut shell] = [(); 2].map(|()| {
            Process::new(
                7,
                Oop::NULL,
                mt_authority::AuthorityContext::new(
                    7,
                    mt_authority::RegionId(1),
                    mt_authority::SubdivisionId(3),
                ),
            )
        });
        shell.kind = mt_process::ProcessKind::Shell { owner: 7, slot: 0 };
        (heap, interp, owner, shell, Level0Table::new(7))
    }

    #[test]
    fn a_wait_beside_an_abandoned_attempt_that_still_runs_is_no_wait_beside_an_attempt() {
        // ADR-022 H.3 as amended (the slice's second review): a barrier goes on beside an
        // attempt that the owner has abandoned and a worker still runs. The operation behind it
        // waits as it asked; issued again, a host call would be submitted twice.
        let (mut heap, mut interp, mut owner, shell, table) = owner_and_shell();
        let reference = table.issue(0, Box::new(shell), |_| {});
        let running = table.claim(reference, false).expect("a worker claims it");
        let counters = interp.world.level0_counters().worker(interp.worker);
        counters.live_attempts.fetch_add(1, Ordering::Relaxed);
        owner.level0 = Some(Arc::new(table));
        let table = owner.level0.clone().expect("just set");
        let low_space = Step::Parked(WaitReason::LowSpace);
        assert_eq!(
            interp.level0_before_wait(&mut heap, &mut owner, low_space),
            Step::Parked(WaitReason::Level0(0)),
            "an attempt that is wanted is waited for first"
        );
        assert_eq!((table.live(), table.has_wanted()), (1, true));
        interp.level0_abandon(&mut heap, &table, 0, DropCause::Cancelled);
        assert_eq!(table.state(0), Level0State::Running);
        assert_eq!((table.live(), table.has_wanted()), (1, false));
        for reason in [
            WaitReason::LowSpace,
            WaitReason::Service(mt_core::ServiceId(1)),
            WaitReason::Sleep(mt_core::Deadline(1)),
            WaitReason::Lease(mt_core::LeaseIdx::new(0, 1)),
        ] {
            assert_eq!(
                interp.level0_before_wait(&mut heap, &mut owner, Step::Parked(reason)),
                Step::Parked(reason)
            );
        }
        // The shell comes back in the end.
        table.drop_attempt(reference, running, DropCause::Cancelled);
        interp.level0_settle_abandoned(&mut heap, &table, 0);
        assert_eq!(table.live(), 0);
    }

    #[test]
    fn an_abandoned_attempt_that_still_runs_keeps_no_rewind_point_alive() {
        // ADR-022 C.8 as amended (the slice's review, finding 1): the owner abandons an
        // attempt that a worker runs. The slot stays until the shell is back, and nothing sweeps
        // it while the replay after an error issues nothing; the owner's collections trace it.
        let (mut heap, mut interp, _, shell, table) = owner_and_shell();
        let kept = Oop::small_integer(41).expect("small");
        let reference = table.issue(0, Box::new(shell), |issue| {
            issue.temps.push(kept);
            issue.operands.push(kept);
        });
        let running = table.claim(reference, false).expect("a worker claims it");
        // The issue raised the live gauge.
        let counters = interp.world.level0_counters().worker(interp.worker);
        counters.live_attempts.fetch_add(1, Ordering::Relaxed);
        let traced = |table: &Level0Table| {
            let mut seen = 0;
            table.trace(mt_heap::Visit::Mark, &mut |_| seen += 1);
            seen
        };
        assert_eq!(traced(&table), 2, "the rewind point of a live attempt");
        interp.level0_abandon(&mut heap, &table, 0, DropCause::Cancelled);
        assert_eq!(table.state(0), Level0State::Running);
        assert_eq!(table.drop_requested(0), Some(DropCause::Cancelled));
        assert_eq!(traced(&table), 0, "nothing of an abandoned one");
        // Its shell is back: the owner's next look frees the slot.
        table.drop_attempt(reference, running, DropCause::Cancelled);
        interp.level0_settle_abandoned(&mut heap, &table, 0);
        assert_eq!(table.state(0), Level0State::Free);
        assert_eq!(
            interp.world.level0_counters().snapshot()[13],
            0,
            "liveAttempts"
        );
    }

    #[test]
    fn the_vocabulary_of_adr_028_is_declared_and_inert() {
        // ADR-028 A.2, B.4, B.5, B.7, R.1, R.2 (slice M9.0): the session's three forms and their
        // bytes, `#broad` the new mode's name; the three checkpoints of the chain after N.2's
        // seven; fifteen chain counters after N.1's (B.7's two cases apart since slice WS-K13,
        // ADR-029 K row 10), zero, each at its field; the chain's stream
        // defaults; `Mode::CHAIN` false on all four modes.
        use crate::transactions::{InAttempt, Level0 as Level0Mode, Mode, Speculative};
        assert_eq!(
            Level0Form::ALL.map(Level0Form::symbol),
            ["disabled", "restricted", "broad"]
        );
        for form in Level0Form::ALL {
            assert_eq!(Level0Form::from_u8(form as u8), form);
            assert_eq!(form.is_on(), form != Level0Form::Off);
            assert_eq!(mode_name(form), form.symbol());
        }
        assert_eq!(Level0Form::from_u8(3), Level0Form::Off);
        assert_eq!(Level0Form::default(), Level0Form::Off);
        assert_eq!(
            CHECKPOINTS[7..],
            ["level0Validated", "level0Published", "level0Recovered"]
        );
        assert_eq!(Level0Counters::FIELDS.len(), 30);
        assert_eq!(
            Level0Counters::FIELDS[15..],
            [
                "segments",
                "released",
                "recovered",
                "recoveredByInterference",
                "recoveredByDrop",
                "recoveredByEpoch",
                "recoveredByAuthority",
                "recoveredByCancellation",
                "recoveredByExhaustion",
                "storesLogged",
                "sharedReads",
                "sharedWrites",
                "writesReleased",
                "resolvedByStepBound",
                "resolvedAtPickEnd",
            ]
        );
        let counters = SessionCounters::default();
        counters
            .worker(WorkerId(3))
            .resolved_by_step_bound
            .fetch_add(5, Ordering::Relaxed);
        counters
            .worker(WorkerId(2))
            .resolved_at_pick_end
            .fetch_add(2, Ordering::Relaxed);
        counters
            .worker(WorkerId(1))
            .segments
            .fetch_add(1, Ordering::Relaxed);
        let sum = counters.snapshot();
        assert_eq!(
            sum[Level0Counters::COUNTS - 2],
            5,
            "resolvedByStepBound is the last but one"
        );
        assert_eq!(
            sum[Level0Counters::COUNTS - 1],
            2,
            "resolvedAtPickEnd is last"
        );
        assert_eq!(sum[14], 1, "segments is the fifteenth count");
        assert_eq!(sum.iter().sum::<u64>(), 8);
        assert_eq!(LEVEL0_CHAIN_ENTRIES, 4096);
        assert_eq!(
            LEVEL0_CHAIN_STEPS,
            64 * u64::from(mt_sched::DEFAULT_QUANTUM)
        );
        assert_eq!(
            [
                <mt_authority::Plain as Mode>::CHAIN,
                InAttempt::CHAIN,
                Level0Mode::CHAIN,
                Speculative::CHAIN,
            ],
            [false; 4],
            "the four modes log, record and buffer no segment"
        );
        use crate::transactions::Level0Chain;
        assert_eq!(
            [
                Level0Chain::CHAIN,
                Level0Chain::LEVEL0,
                Level0Chain::IN_ATTEMPT,
                Level0Chain::SPECULATIVE
            ],
            [true, true, false, false],
            "the fifth mode, broader Level 0's chain (slice WS-L2.1)"
        );
    }

    #[test]
    fn a_level0_park_delivers_a_due_cancellation_instead_of_parking() {
        // C.5, C.8 (slice WS-L1.2; the reference soak's seed 269 of F-34.3-192 leg (a)): a park
        // is a cancellation point. Nothing requested: the process parks. Requested and unmasked:
        // `Continue`, so that the pushed frame's step — its safepoint — delivers it. Masked, or a
        // sticky word this process accepted already: it parks, as the safepoint would not
        // deliver.
        let mut process = Process::new(
            7,
            Oop::NULL,
            mt_authority::AuthorityContext::unbound(SHELL_PRINCIPAL),
        );
        let wait = WaitReason::Level0(3);
        assert_eq!(park_or_deliver(&process, wait), Step::Parked(wait));
        process.cancel.request();
        assert_eq!(park_or_deliver(&process, wait), Step::Continue);
        process.cancel.mask_depth = 1;
        assert_eq!(park_or_deliver(&process, wait), Step::Parked(wait));
        process.cancel.mask_depth = 0;
        let word = Arc::new(std::sync::atomic::AtomicBool::new(true));
        process.cancel = mt_process::Cancellation::sticky(word);
        let held = WaitReason::Checkpoint(CheckpointId(2));
        assert_eq!(park_or_deliver(&process, held), Step::Continue);
        assert!(process.cancel.accept());
        assert_eq!(park_or_deliver(&process, held), Step::Parked(held));
    }

    #[test]
    fn the_session_counters_sum_the_workers_and_the_live_gauge_exactly() {
        // N.3 (slice WS-L1.1): one record per worker on its own line; the live gauge raised on
        // one worker and lowered on another sums exactly; a drop counts its cause beside the total.
        let session = SessionCounters::default();
        bump(&session.worker(WorkerId(0)).live_attempts);
        bump(&session.worker(WorkerId(0)).attempts);
        unbump(&session.worker(WorkerId(3)).live_attempts);
        session.worker(WorkerId(3)).count_drop(DropCause::Guard);
        session
            .worker(WorkerId(COUNTER_WORKERS as u32 + 3))
            .count_drop(DropCause::Cancelled);
        let sum = session.snapshot();
        assert_eq!(sum[1], 1, "attempts");
        assert_eq!(sum[3], 2, "dropped");
        assert_eq!(sum[4], 1, "droppedByGuard");
        assert_eq!(sum[7], 1, "droppedByCancellation");
        assert_eq!(
            sum[13], 0,
            "liveAttempts: one issued, one resolved elsewhere"
        );
        assert_eq!(std::mem::align_of::<PaddedCounters>(), 128);
    }

    #[test]
    fn a_reading_that_misses_an_attempts_issue_has_no_live_gauge_below_zero() {
        // N.3 (§31): the workers' parts are read one after the other. An attempt is issued on worker
        // 0 when that part has been read, and ends on worker 3 before its part is: the parts say -1,
        // which is no count to answer. Once nobody counts, both sums are exact.
        let session = SessionCounters::default();
        let parts = || {
            (0..COUNTER_WORKERS).map(|w| {
                let part = session.workers[w].0.snapshot();
                if w == 0 {
                    bump(&session.worker(WorkerId(0)).live_attempts);
                    unbump(&session.worker(WorkerId(3)).live_attempts);
                }
                part
            })
        };
        let live = Level0Counters::LIVE_ATTEMPTS;
        assert_eq!(Level0Counters::FIELDS[live + 1], "liveAttempts");
        assert_eq!(summed(parts())[live], u64::MAX, "an end without its issue");
        assert_eq!(reading_of(parts())[live], 0, "the same, answered");
        assert_eq!((session.snapshot()[live], session.reading()[live]), (0, 0));
        bump(&session.worker(WorkerId(5)).live_attempts);
        assert_eq!((session.snapshot()[live], session.reading()[live]), (1, 1));
    }

    #[test]
    fn an_attempts_overlap_is_credited_for_what_it_ran_while_its_owner_was_busy() {
        // H.2's policy (slice WS-L1.2), with times in µs from an issue at 1 ms.
        let us = |n: u64| n * 1_000;
        let issue = |helped, waited, shared, wait_ns| mt_process::Level0Issue {
            issued_ns: us(1_000),
            helped,
            waited,
            shared,
            wait_ns,
            ..mt_process::Level0Issue::default()
        };
        let done = us(1_000) + us(110);
        // Neither helped nor waited for: overlap.
        assert!(!zero_overlap(
            false,
            &issue(false, false, false, 0),
            us(1_010),
            done
        ));
        // Too short to repay a wake, whatever the owner did: zero overlap.
        let short = us(1_000) + LEVEL0_FLOOR_NS - 1;
        assert!(zero_overlap(
            false,
            &issue(false, false, false, 0),
            us(1_010),
            short
        ));
        // Observed at once, alone — the thrash workload's third row: zero overlap.
        assert!(zero_overlap(
            false,
            &issue(true, false, false, us(1_002)),
            us(1_002),
            done
        ));
        assert!(zero_overlap(
            false,
            &issue(false, true, false, us(1_015)),
            us(1_008),
            done
        ));
        // The kernel's first observation: waited for, a later attempt in flight beside it.
        assert!(!zero_overlap(
            false,
            &issue(false, true, true, us(1_015)),
            us(1_008),
            done
        ));
        assert!(!zero_overlap(
            false,
            &issue(true, false, true, us(1_004)),
            us(1_004),
            done
        ));
        // The kernel's last: waited for alone, after running long enough beside its owner.
        let busy = us(1_008) + LEVEL0_CREDIT_NS;
        assert!(!zero_overlap(
            false,
            &issue(false, true, false, busy),
            us(1_008),
            done
        ));
        assert!(zero_overlap(
            false,
            &issue(false, true, false, busy - 1),
            us(1_008),
            done
        ));
        // Slice WS-L1.5 (lever 4): an attempt whose wake took 50 µs is measured on its own run
        // against the run's floor — under it zero overlap, whatever the wake —, and from its issue
        // against the issue's floor when no start was recorded.
        let run = |ns: u64| {
            zero_overlap(
                false,
                &issue(false, false, false, 0),
                us(1_050),
                us(1_050) + ns,
            )
        };
        assert!(run(LEVEL0_RUN_FLOOR_NS - 1));
        assert!(!run(LEVEL0_RUN_FLOOR_NS));
        assert!(!run(LEVEL0_RUN_FLOOR_NS.max(LEVEL0_FLOOR_NS)));
        assert!(zero_overlap(
            false,
            &issue(false, false, false, 0),
            0,
            us(1_000) + LEVEL0_FLOOR_NS - 1
        ));
        assert!(!zero_overlap(
            false,
            &issue(false, false, false, 0),
            0,
            us(1_060)
        ));
        // The reference executor: helped or waited, nothing else (no clock).
        assert!(zero_overlap(true, &issue(true, false, true, 0), 0, 0));
        assert!(!zero_overlap(true, &issue(false, false, false, 0), 0, 0));
    }

    #[test]
    fn a_lesson_reaches_the_other_workers_and_the_reset_reaches_every_worker() {
        // ADR-028 J.4 item 3, R.1 (slice WS-L2.3): two workers over one world. A lasting lesson
        // one worker publishes reaches the other's record of the method when it classifies the
        // method (the merge), its sites' bit too; a lesson of another method does not. The reset
        // forgets the calling worker's records at once and moves the generation, which the
        // other worker's predictor then differs from — its next quantum under Level 0 forgets
        // its records (`run_level0`), as `level0_forget` does here.
        use crate::traits::{NullHost, StubBigIntegers, StubValues};
        let heap = Heap::new(mt_heap::HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..mt_heap::HeapConfig::default()
        });
        let mut one = Interpreter::new(&heap);
        let mut two = one.sibling(
            &heap,
            Box::new(StubValues),
            Box::new(StubBigIntegers),
            Box::new(NullHost::default()),
        );
        let (class, selector, method) = (3, 41, 100);
        let at = one
            .level0_predictor()
            .place(class, selector, method, 7)
            .expect("a way");
        for _ in 0..=LEVEL0_DROP_BACKOFF_MAX {
            one.level0.as_mut().expect("allocated").records[at].back_off(LEVEL0_DROP_BACKOFF_MAX);
        }
        one.level0.as_mut().expect("allocated").records[at].sites = true;
        one.level0_publish(at);
        let theirs = two
            .level0_predictor()
            .place(class, selector, method, 7)
            .expect("a way");
        let other = two
            .level0_predictor()
            .place(class, selector + 1, method + 1, 7)
            .expect("a way");
        two.level0_adopt(theirs);
        two.level0_adopt(other);
        let records = &two.level0.as_ref().expect("allocated").records;
        assert_eq!(
            records[theirs].suppression(),
            Some(true),
            "the lesson reached it"
        );
        assert!(records[theirs].sites, "and the sites' bit");
        assert_eq!(
            records[other].suppression(),
            None,
            "another method's record"
        );
        // The reset, run on the first worker.
        let generation = one.world.reset_level0_predictor();
        one.level0_forget(generation);
        assert!(
            one.level0
                .as_ref()
                .expect("kept")
                .records
                .iter()
                .all(|r| !one.level0.as_ref().expect("kept").is_live(r)),
            "forgotten at once"
        );
        assert_ne!(
            two.level0.as_ref().expect("allocated").generation,
            two.world.level0_lessons().generation(),
            "the other worker's predictor is of an older generation"
        );
        two.level0_forget(two.world.level0_lessons().generation());
        let theirs = two
            .level0_predictor()
            .place(class, selector, method, 7)
            .expect("a way");
        two.level0_adopt(theirs);
        assert_eq!(
            two.level0.as_ref().expect("allocated").records[theirs].suppression(),
            None,
            "the shared table's generation moved"
        );
    }

    /// An interpreter of a small heap and a process for the predictor's unit tests.
    fn predictor_bench(heap: &Heap) -> (Interpreter, Process) {
        let interp = Interpreter::new(heap);
        let process = Process::new(
            7,
            Oop::NULL,
            mt_authority::AuthorityContext::unbound(SHELL_PRINCIPAL),
        );
        (interp, process)
    }

    fn small_heap() -> Heap {
        Heap::new(mt_heap::HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..mt_heap::HeapConfig::default()
        })
    }

    /// Selectors whose sends to class index `class` meet `selector`'s in one set of the
    /// predictor of `interp`.
    fn same_set(interp: &mut Interpreter, class: u32, selector: u32, n: usize) -> Vec<u32> {
        let predictor = interp.level0_predictor();
        let set = predictor.set(class, selector);
        (0..1_000_000)
            .filter(|&s| s != selector && predictor.set(class, s) == set)
            .take(n)
            .collect()
    }

    fn records(interp: &mut Interpreter) -> &mut [PredictorRecord] {
        &mut interp.level0.as_mut().expect("kept").records
    }

    /// The byte of an eligible method's entry classified a candidate.
    const CANDIDATE_BYTE: u8 = SUMMARY_KNOWN | SUMMARY_CANDIDATE;

    #[test]
    fn a_countdown_on_a_slot_whose_record_went_to_another_method_leaves_that_record_alone() {
        // ADR-022 H.2 as slice WS-K69 amends it: a record with a history may give its way to a
        // new method (`Predictor::place_evicting`), while the cache slot that counts the evicted
        // method's back-off down still names the way. A countdown checks the record's class and
        // method: its own record counts down and, at the end, makes the slot a candidate again;
        // another method's record is left as it is and the slot is a candidate again at once,
        // its countdown gone with its record (its next candidacy places it afresh). A record
        // found lasting ends the slot's candidacy (the review's note 4: the slot stayed
        // suppressed for good before). Each is a suppressed candidacy.
        let heap = small_heap();
        let (mut interp, process) = predictor_bench(&heap);
        let (class, selector) = (3, 41);
        let same = same_set(&mut interp, class, selector, 2);
        let (other, third) = (same[0], same[1]);
        let at = interp
            .level0_predictor()
            .place(class, selector, 100, 7)
            .expect("a way");
        let b = interp
            .level0_predictor()
            .place(class, other, 200, 7)
            .expect("the other way");
        records(&mut interp)[at].back_off(LEVEL0_DROP_BACKOFF_MAX);
        let index = 7;
        assert_eq!(interp.cache.level0_byte(index), SUMMARY_UNKNOWN);
        let suppressed = SUMMARY_KNOWN | SUMMARY_SUPPRESSED;
        interp.cache.set_level0_byte(index, suppressed, at);
        interp.level0_countdown(&process, index, class, 100);
        assert_eq!(records(&mut interp)[at].skip, 1);
        assert_eq!(interp.cache.level0_byte(index), suppressed);
        interp.level0_countdown(&process, index, class, 100);
        assert_eq!(
            interp.cache.level0_byte(index),
            CANDIDATE_BYTE,
            "the countdown over"
        );
        // A second lesson (4 candidacies) and b's three (8): then a third method of the set evicts
        // the shorter countdown, the slot's, and learns a lesson of its own.
        records(&mut interp)[at].back_off(LEVEL0_DROP_BACKOFF_MAX);
        for _ in 0..3 {
            records(&mut interp)[b].back_off(LEVEL0_BACKOFF_MAX);
        }
        interp.cache.set_level0_byte(index, suppressed, at);
        let (c, evicted) = interp
            .level0_predictor()
            .place_evicting(class, third, 300, 7);
        assert_eq!(
            (c, evicted.is_some()),
            (at, true),
            "the slot's way, its countdown the shorter"
        );
        records(&mut interp)[c].back_off(LEVEL0_DROP_BACKOFF_MAX);
        let before = records(&mut interp)[c];
        interp.level0_countdown(&process, index, class, 100);
        assert_eq!(
            records(&mut interp)[c],
            before,
            "the other method's record unchanged"
        );
        assert_eq!(
            interp.cache.level0_byte(index),
            CANDIDATE_BYTE,
            "a candidate again, its countdown gone"
        );
        // The method placed again in that way with a lasting lesson, its slot suppressed still:
        // the countdown ends the slot's candidacy.
        let lasting = interp
            .level0_predictor()
            .place(class, selector, 100, 7)
            .map(|_| ());
        assert_eq!(lasting, None, "no free way: c and b keep histories");
        records(&mut interp)[c] = interp.level0_predictor().fresh(class, selector, 100, 7);
        records(&mut interp)[c].forever = true;
        interp.cache.set_level0_byte(index, suppressed, c);
        interp.level0_countdown(&process, index, class, 100);
        assert_eq!(
            interp.cache.level0_byte(index),
            SUMMARY_KNOWN,
            "neither bit: suppressed until the method changes"
        );
        let snapshot = interp.world.level0_counters().snapshot();
        assert_eq!(
            (snapshot[0], snapshot[12]),
            (4, 4),
            "four suppressed candidacies"
        );
    }

    #[test]
    fn a_countdown_finds_its_record_past_65_535_through_the_widened_slot() {
        // Slice WS-K82: the predictor's records, sized from the image, pass 65 536 from 262 145
        // methods on, so the method cache's slot names its record in a `u32` (a `u16` before,
        // which would cut the index to its low 16 bits and send the countdown to another way,
        // ending it at once). A predictor of an application's size, a record past 65 535 with a
        // countdown of 2: the slot names it, counts it down to the end, and the entry is a
        // candidate again. After the reset (the stamp moved) the slot's record is no longer its
        // method's: the countdown leaves it and the entry is a candidate.
        let heap = small_heap();
        let (mut interp, process) = predictor_bench(&heap);
        let generation = interp.world.level0_lessons().generation();
        interp.level0 = Some(Box::new(Predictor::new(
            generation,
            Level0Sizes::for_methods(300_000),
        )));
        let class = 3;
        let predictor = interp.level0_predictor();
        let selector = (0..u32::MAX)
            .find(|&s| predictor.set(class, s) > usize::from(u16::MAX))
            .expect("a set past 65 535");
        let at = predictor.place(class, selector, 100, 7).expect("a way");
        assert!(at > usize::from(u16::MAX), "{at}");
        records(&mut interp)[at].back_off(LEVEL0_DROP_BACKOFF_MAX);
        let index = 7;
        let _ = interp.cache.level0_byte(index);
        let suppressed = SUMMARY_KNOWN | SUMMARY_SUPPRESSED;
        interp.cache.set_level0_byte(index, suppressed, at);
        assert_eq!(interp.cache.level0_record(index), at, "the whole index");
        interp.level0_countdown(&process, index, class, 100);
        assert_eq!(
            records(&mut interp)[at].skip,
            1,
            "its own record counted down"
        );
        assert_eq!(interp.cache.level0_byte(index), suppressed);
        interp.level0_countdown(&process, index, class, 100);
        assert_eq!(
            interp.cache.level0_byte(index),
            CANDIDATE_BYTE,
            "the countdown over"
        );
        records(&mut interp)[at].back_off(LEVEL0_DROP_BACKOFF_MAX);
        interp.cache.set_level0_byte(index, suppressed, at);
        interp.level0_predictor().forget(generation + 1);
        interp.level0_countdown(&process, index, class, 100);
        assert_eq!(
            records(&mut interp)[at].skip,
            4,
            "a record of the old stamp left alone"
        );
        assert_eq!(interp.cache.level0_byte(index), CANDIDATE_BYTE);
    }

    #[test]
    fn three_zero_overlap_methods_whose_sends_meet_in_one_set_each_reach_a_lasting_suppression() {
        // The review of 69685983, finding 1b: three live methods whose sends meet in one
        // two-way set evict each other's records, and an evicted record's zero-overlap run was
        // lost with it, so none of them ever reached LEVEL0_ZERO_OVERLAP observations in a row:
        // never suppressed, an eviction at nearly every candidacy. Since slice WS-K69 the run
        // goes to the shared table with the evicted record's lesson (and with a lesson learnt
        // without a record), and a placement merges it back, so each method's own observations
        // add up: each reaches a lasting suppression after at most LEVEL0_ZERO_OVERLAP ×
        // (LEVEL0_BACKOFF_MAX + 1) = 44 zero-overlap attempts — the bound without evictions; an
        // eviction loses the countdown alone, so the attempts come sooner, not more of them —,
        // after which no candidacy of them evicts. Each round issues the three — the say of
        // `level0_consider` — before observing them, so an observation may find its record gone
        // (`level0_apply` without a record).
        let heap = small_heap();
        let (mut interp, _) = predictor_bench(&heap);
        let class = 3;
        let mut selectors = vec![41];
        selectors.extend(same_set(&mut interp, class, 41, 2));
        let methods: Vec<(u32, u32)> = selectors.iter().map(|&s| (s, s * 10)).collect();
        let bound = u32::from(LEVEL0_ZERO_OVERLAP) * (u32::from(LEVEL0_BACKOFF_MAX) + 1);
        let mut attempts = [0u32; 3];
        let mut evictions = [0u32; 3];
        let mut late_evictions = 0;
        for round in 0..6000 {
            let mut issued = Vec::new();
            for (m, &(selector, method)) in methods.iter().enumerate() {
                let (say, evicted) = interp.level0_say(class, selector, method, CANDIDATE_BYTE);
                evictions[m] += u32::from(evicted);
                if round >= 5000 {
                    late_evictions += u32::from(evicted);
                }
                if let Level0Say::Go { .. } = say {
                    attempts[m] += 1;
                    issued.push(m);
                }
            }
            for m in issued {
                let (selector, method) = methods[m];
                let at = interp.level0_predictor().find(class, selector, method);
                let _ = interp.level0_apply(at, class, selector, method, Some(true));
            }
        }
        let generation = interp.level0_predictor().generation;
        for (m, &(selector, method)) in methods.iter().enumerate() {
            let lesson = interp
                .world
                .level0_lessons()
                .lesson(LessonKey::method(class, selector, method), generation);
            assert!(
                lesson.lasting,
                "method {m}: a lasting suppression ({attempts:?} attempts)"
            );
            assert!(
                attempts[m] <= bound,
                "method {m}: {} attempts, at most {bound}",
                attempts[m]
            );
        }
        assert!(
            evictions.iter().sum::<u32>() > 0,
            "the three did evict each other"
        );
        assert_eq!(late_evictions, 0, "no eviction once all three last");
    }

    #[test]
    fn an_overlap_ends_the_shared_run_so_that_a_placement_does_not_bring_it_back() {
        // The re-review of ff2c0495, finding 1: a record that adopted a shared run of 3 sees an
        // overlap, which ends its run on this worker. A record without a history gives its way
        // without publishing, so the overlap publishes the end of the run too; else the method's
        // next placement adopted the run of 3 again, and its next zero-overlap observation
        // backed it off at once.
        let heap = small_heap();
        let (mut interp, _) = predictor_bench(&heap);
        let (class, selector, method) = (3, 41, 100);
        let generation = interp.level0_predictor().generation;
        let key = LessonKey::method(class, selector, method);
        let lessons = |interp: &Interpreter| interp.world.level0_lessons().lesson(key, generation);
        interp.world.level0_lessons().teach(
            key,
            Lesson {
                zero: 3,
                ..Lesson::default()
            },
            generation,
        );
        let summary = level0_summary_of_byte(CANDIDATE_BYTE);
        let (at, _) = interp.level0_place_keyed(class, selector, method, summary, true);
        let at = at.expect("an empty set");
        assert_eq!(records(&mut interp)[at].zero, 3, "the run adopted");
        let _ = interp.level0_apply(Some(at), class, selector, method, Some(false));
        assert_eq!(records(&mut interp)[at].zero, 0);
        assert_eq!(lessons(&interp).zero, 0, "the shared run ended as well");
        assert!(!records(&mut interp)[at].has_history(), "a free way now");
        // The way given to another method without a publication, then the method placed again.
        records(&mut interp)[at] = PredictorRecord::default();
        let (at, _) = interp.level0_place_keyed(class, selector, method, summary, true);
        let at = at.expect("an empty way");
        assert_eq!(records(&mut interp)[at].zero, 0, "no run comes back");
        let _ = interp.level0_apply(Some(at), class, selector, method, Some(true));
        let record = records(&mut interp)[at];
        assert_eq!(
            (record.k, record.zero),
            (0, 1),
            "one observation, no back-off"
        );
    }

    #[test]
    fn a_lasting_shared_lesson_and_an_observation_evict_no_record() {
        // The review of 69685983, finding 2: a placement reads the method's shared lesson first,
        // and a method whose lesson lasts takes a free way only — its byte shows neither bit
        // without a record, so an eviction would store nothing (after every collection, which
        // empties the method cache, it would recur). An observation evicts no record either: a
        // worker that keeps none of the method learns on the shared lesson alone.
        let heap = small_heap();
        let (mut interp, _) = predictor_bench(&heap);
        let class = 3;
        let same = same_set(&mut interp, class, 41, 2);
        let summary = level0_summary_of_byte(CANDIDATE_BYTE);
        assert!(level0_eligible(summary));
        for (selector, method) in [(same[0], 1), (same[1], 2)] {
            let (at, evicted) = interp.level0_place_keyed(class, selector, method, summary, true);
            assert!(!evicted);
            records(&mut interp)[at.expect("a free way")].back_off(LEVEL0_DROP_BACKOFF_MAX);
        }
        let full = records(&mut interp).to_vec();
        let generation = interp.level0_predictor().generation;
        let key = LessonKey::method(class, 41, 100);
        interp.world.level0_lessons().teach(
            key,
            Lesson {
                k: 3,
                lasting: true,
                ..Lesson::default()
            },
            generation,
        );
        assert_eq!(
            interp.level0_place_keyed(class, 41, 100, summary, true),
            (None, false),
            "no way, no eviction"
        );
        assert_eq!(
            interp.level0_say(class, 41, 100, CANDIDATE_BYTE),
            (Level0Say::Lasting, false)
        );
        // An observation of a method this worker keeps no record of, its set full.
        let fresh = LessonKey::method(class, 41, 101);
        let _ = interp.level0_apply(None, class, 41, 101, Some(true));
        let _ = interp.level0_apply(None, class, 41, 101, Some(true));
        assert_eq!(
            interp.world.level0_lessons().lesson(fresh, generation).zero,
            2,
            "the run on the shared lesson"
        );
        let _ = interp.level0_apply(None, class, 41, 101, None);
        let lesson = interp.world.level0_lessons().lesson(fresh, generation);
        assert_eq!(
            (lesson.k, lesson.zero),
            (1, 0),
            "a drop's lesson, the run ended"
        );
        assert_eq!(records(&mut interp).to_vec(), full, "no record evicted");
    }

    #[test]
    fn the_continuations_barrier_rows_and_the_speculative_guard_causes() {
        // E.1: the barrier rows of the continuation; B.2: what ends an attempt at a row.
        use crate::primitives::{PrimitiveEntry, not_implemented};
        use mt_bytecode::EffectCategory as E;
        let row = |name, effect| PrimitiveEntry::new(name, effect, not_implemented);
        assert!(!level0_barrier(&row("integerArithmetic", E::Pure)));
        assert!(level0_barrier(&row("objectId", E::ImmutableRead)), "row 15");
        assert!(
            !level0_barrier(&row("basicAt", E::ManagedReadWrite)),
            "a read"
        );
        assert!(
            level0_barrier(&row("basicAtPut", E::ManagedReadWrite)),
            "row 10"
        );
        assert!(!level0_barrier(&row("blockValue", E::Unclassified)));
        assert!(
            level0_barrier(&row("exceptionSignal", E::Unclassified)),
            "row 9"
        );
        assert!(
            level0_barrier(&row("childCreate", E::IndependentCreation)),
            "row 1"
        );
        assert!(
            level0_barrier(&row("level0Stats", E::Diagnostics)),
            "row 12"
        );
        assert_eq!(
            level0_guard_cause(&row("exceptionSignal", E::Unclassified)),
            DropCause::Exception
        );
        assert_eq!(
            level0_guard_cause(&row("childCreate", E::IndependentCreation)),
            DropCause::Guard
        );
    }
}
