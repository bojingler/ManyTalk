//! The attempt table of restricted Level 0 (ADR-022 C.2, C.3, C.5, C.7, D.1, D.7, H10; §22.1,
//! §23.7.7, §25, §29.1; slice M8.0): one [`Level0Table`] per process that ever issued a
//! speculative attempt, with [`LEVEL0_SLOTS`] slots, each holding one attempt from its issue to
//! its resolution or drop — the rewind point of the issuing frame ([`Level0Issue`]), the
//! **shell** (an `mt_process::Process` without logical identity, [`crate::ProcessKind::Shell`],
//! whose frames and stack are reused across attempts), the helper's result and the slot
//! protocol's words. A deferred reference ([`mt_core::Oop::deferred`]) names a slot and the
//! generation it had, which only the owning process resolves.
//!
//! **The slot protocol (hand-over H10, ADR-015 §2 as amended)**: every movement of the shell
//! between threads is one release–acquire pair and never per access. A slot's state and its
//! generation are **one word** (`generation << 8 | state`), so that every transition is a single
//! compare-and-swap of both: a token whose generation the slot no longer has fails its claim
//! whatever happened to the slot meanwhile — H10 step 2's "a token whose CAS fails — the owner
//! claimed first, a stale generation — is dropped on the floor" holds without a window between a
//! generation check and the state's CAS (the owner may run a whole help-claim, completion,
//! resolution, free and re-issue of the slot inside such a window). The states are
//! [`Level0State`]: `Free → Issued` at the owner's issue ([`Level0Table::issue`], under a fresh
//! generation); `Issued → Running` or `Preempted → Running` at a claim ([`Level0Table::claim`]:
//! the token's taker, or the owner helping, C.5), `Held → Running` only for the token a released
//! hold re-offers (F.4; the owner parks on `Held` and never claims it); `Running → Preempted` or
//! `Running → Held` when the helper hands the shell back at a quantum's end or a held checkpoint
//! ([`Level0Table::hand_back`]); `Running → Done` or `Running → Dropped` at completion
//! ([`Level0Table::complete`], [`Level0Table::drop_attempt`]: the result or the cause stored
//! first, the shell back, the state last, then the owner woken when it waits); `Issued`,
//! `Preempted` or `Done → Dropped` when the owner abandons an attempt no worker runs
//! ([`Level0Table::abandon`]); `Done → Resolved` at the owner's acceptance
//! ([`Level0Table::resolve`]); and `Resolved → Free` or `Dropped → Free` when the issuing frame
//! returns or the send is rewound ([`Level0Table::free`]). The drop request is a sequentially
//! consistent pair ([`Level0Table::request_drop`], [`Level0Table::drop_requested`]), and the
//! owner's wait is the Dekker pair of C.5 ([`Level0Table::begin_wait`] sets `waiting` and re-reads
//! the state; the helper publishes its outcome and then reads `waiting`), so no wake is lost and
//! a wake the helper sends after the owner proceeded completes no other wait but a spurious one
//! (ADR-011 B.2). The shell is always rooted by exactly one party: a worker while it runs it, the
//! owner's table otherwise ([`Level0Table::trace`], D.7).
//!
//! Slice M8.0 declared the table and its protocol; since slice WS-L1.1 the interpreter's `Level0`
//! mode issues attempts at candidate sends, helper workers claim them and the continuation
//! resolves them — a process without the flag never has a table (`Process.level0` stays `None`)
//! —, and `mt-conformance`'s `level0_model.rs` model-checks the protocol (K.3).
//!
//! Since slice WS-L1.2 a script's hold at a helper checkpoint holds the attempt (F.4): its runner
//! hands the shell back `Running → Held` ([`Level0Table::hand_back`]) and the hold's entry, which
//! the scheduler listed in the hold list, is the attempt's one token — the only claim from `Held`
//! ([`Level0Table::claim`] with `from_hold`), made after the hold's release; an ordinary token of
//! a held attempt is dropped on the floor. The owner's abandonment leaves a held attempt to that
//! token (its drop request stored first), which honours the request once it runs. The slot also
//! records when its attempt first ran and completed ([`Level0Table::note_started`],
//! [`Level0Table::note_done`], [`Level0Table::timing`]; the parallel executor's clock) and the
//! issue record the overlap of the owner's wait ([`Level0Issue::shared`], `wait_ns`): the
//! predictor's policy (H.2).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};

use mt_core::Oop;
use mt_core::sync::lock;

use crate::{FrameRef, Process};

/// The slots of a process's attempt table (ADR-022 C.2): a stream default P2.2 sizes by its
/// numbers (open question 13); at most eight attempts of one process live at once (C.6), so the
/// roots a table adds are proportional to live attempts (§29.1).
pub const LEVEL0_SLOTS: usize = 8;

/// The generations a slot word and a deferred reference carry: the low 53 bits
/// ([`Oop::DEFERRED_GENERATION_BITS`], D.1), so that the generation of every slot word equals the
/// one its deferred oop answers.
const GENERATION_MASK: u64 = (1 << Oop::DEFERRED_GENERATION_BITS) - 1;

/// The state of one slot (ADR-022 C.2; the protocol in the module documentation).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Level0State {
    /// No attempt: the slot may be issued.
    Free = 0,
    /// Issued and offered to the scheduler; no worker runs it yet.
    Issued = 1,
    /// A worker — a helper, or the owner helping — runs the shell, which is out of the slot.
    Running = 2,
    /// Handed back at a quantum's end; the token is requeued and a claim resumes it.
    Preempted = 3,
    /// Handed back at a held checkpoint (F.4); only the released hold's token claims it.
    Held = 4,
    /// The result is published; the owner accepts it at observation (C.5).
    Done = 5,
    /// Dropped with its [`DropCause`]; the owner rewinds to the send (C.7).
    Dropped = 6,
    /// Accepted and substituted (D.4). Until slice WS-L1.5 the slot kept the result until the
    /// issuing frame returned; since then the owner frees it at the acceptance (D.5 amended), so a
    /// slot is `Resolved` only between [`Level0Table::resolve`] and [`Level0Table::free`].
    Resolved = 7,
}

impl Level0State {
    fn from_u8(v: u8) -> Level0State {
        match v {
            0 => Level0State::Free,
            1 => Level0State::Issued,
            2 => Level0State::Running,
            3 => Level0State::Preempted,
            4 => Level0State::Held,
            5 => Level0State::Done,
            6 => Level0State::Dropped,
            _ => Level0State::Resolved,
        }
    }

    /// Whether the slot counts among the table's live attempts: neither `Free` nor `Resolved`
    /// (D.6's one load).
    pub const fn is_live(self) -> bool {
        !matches!(self, Level0State::Free | Level0State::Resolved)
    }

    /// The Symbol `RuntimeDiagnostics attempts` lists a Level 0 attempt under (ADR-022 N.1):
    /// `#issued`, `#running`, `#done` or `#dropped`; a preempted or held attempt is `#issued`
    /// (it waits for a worker), a resolved one `#done`, a free slot `#free`.
    pub const fn name(self) -> &'static str {
        match self {
            Level0State::Free => "free",
            Level0State::Issued | Level0State::Preempted | Level0State::Held => "issued",
            Level0State::Running => "running",
            Level0State::Done | Level0State::Resolved => "done",
            Level0State::Dropped => "dropped",
        }
    }
}

/// Why an attempt was dropped (ADR-022 C.2, C.4, C.8, I), or what the owner requests of a running
/// one (H10 step 6).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DropCause {
    /// Not dropped, nothing requested.
    None = 0,
    /// A guard inside the attempt: an access outside immutable data and its own chunks, a
    /// primitive outside the three categories, `thisContext`, a non-local return out of it (B.2).
    Guard = 1,
    /// A signal inside the attempt, `doesNotUnderstand:` included (§25.4: no handler runs there).
    Exception = 2,
    /// The code-modification epoch moved since the issue (I; hook 8).
    Epoch = 3,
    /// The owner accepted a cancellation, or terminated, or rewound past the slot (C.8).
    Cancelled = 4,
    /// A resource refusal inside the attempt (an allocation the chunks could not serve).
    Pressure = 5,
}

impl DropCause {
    fn from_u8(v: u8) -> DropCause {
        match v {
            1 => DropCause::Guard,
            2 => DropCause::Exception,
            3 => DropCause::Epoch,
            4 => DropCause::Cancelled,
            5 => DropCause::Pressure,
            _ => DropCause::None,
        }
    }

    /// The counter the drop moves in `RuntimeDiagnostics levelZero` (ADR-022 N.1).
    pub const fn name(self) -> &'static str {
        match self {
            DropCause::None => "none",
            DropCause::Guard => "guard",
            DropCause::Exception => "exception",
            DropCause::Epoch => "epoch",
            DropCause::Cancelled => "cancellation",
            DropCause::Pressure => "pressure",
        }
    }
}

/// What a helper entry names (ADR-022 C.3; `mt_sched::SlotKind::Helper`): the slot of the
/// issuing process's table and the generation it had at the issue — the deferred reference's
/// payload (D.1) with the owner's pid. Plain data: a token whose generation the slot no longer
/// has is stale and claims nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Level0Ref {
    /// The owning process's pid.
    pub pid: u64,
    /// The slot's index in the owner's table.
    pub slot: u8,
    /// The slot's generation at the issue (its low 53 bits, D.1).
    pub generation: u64,
}

impl Level0Ref {
    /// The deferred reference the continuation pushes as the send's result (D.1).
    pub const fn deferred(self) -> Oop {
        Oop::deferred(self.slot, self.generation)
    }
}

/// The rewind point of the issuing frame and the predictor's record (ADR-022 C.2, C.7, H.2),
/// written by the owner at the issue and read by it at a drop's rewind: the frame, its `pc` at
/// the send, the operand height below the send's receiver, the frame's temporaries and the
/// operands pending under the receiver at the send (a binding the prefix assigned is unassigned
/// again, an operand it consumed is back), the method sent and the issue's
/// nanosecond stamp. The temporaries' vector keeps its capacity across the slot's reuse
/// (`Vec`, not C.2's `SmallVec`: ADR-007 keeps the workspace on the standard library; a push past
/// the capacity is the spill C.2 names).
///
/// Slice WS-L1.1 adds what the owner needs beside C.2's fields: the send's receiver and
/// arguments ([`operands`](Self::operands)), which the rewind pushes back so that the send
/// executes inline from its beginning (C.7: the frame's region is rebuilt from the snapshot, and
/// the operands moved into the shell are gone from it); the attempt's id and code
/// epoch (the relabel or the discard, the validation at acceptance, C.5); and the owner's own
/// facts about the attempt — whether it abandoned it (a later slot of a rewind, a cancellation,
/// C.7, C.8), helped it or waited for it (the predictor's zero-overlap observations, H.2).
/// Slice WS-L1.2 replaces L1.1's index into the issuing worker's predictor by the predictor's
/// keys and the method cache's index of the send's entry (the lesson is learnt on the observing
/// worker; its set since slice WS-SC1, ADR-026 B.5), and adds the overlap of the owner's wait:
/// whether it was shared with a later attempt in flight, and when it began (H.2's policy).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Level0Issue {
    /// The issuing frame.
    pub frame: FrameRef,
    /// The `pc` of the send.
    pub pc: u32,
    /// The operand stack's height below the send's receiver.
    pub operand_height: u32,
    /// The issuing frame's slots below the send at its issue (slice WS-L1.1): its temporaries
    /// and the operands pending under the send's receiver (a cascade's receiver, an outer send's
    /// receiver and earlier arguments), from the frame's base to
    /// [`operand_height`](Self::operand_height). The rewind restores them all (C.7): after the
    /// issue the continuation may consume a pending operand — a cascade's last part takes the
    /// receiver its earlier parts duplicated — without observing a deferred reference.
    pub temps: Vec<Oop>,
    /// The method the candidate send resolved to (the predictor's key).
    pub method: Oop,
    /// When the attempt was issued, in nanoseconds of the scheduler's clock (0 under the
    /// reference executor, which reads no clock for Level 0: F.4's replay).
    pub issued_ns: u64,
    /// The send's receiver and arguments, receiver first (C.7's rewind pushes them back).
    pub operands: Vec<Oop>,
    /// The owner's step count at the issue (`Process.steps`), from which restricted Level 0's bound
    /// of a live attempt counts (ADR-022 H.3 as amended).
    pub steps: u64,
    /// The attempt's id (`Attempt.id.0` of the shell's record; 0 before the first issue).
    pub attempt: u64,
    /// The code-modification epoch at the issue (hook 8; C.5's validation).
    pub code_epoch: u64,
    /// The predictor's key of the send (H.2; slice WS-L1.2): the receiver's class index, as the
    /// method cache keys it — the lesson finds the method's record by it on whichever worker the
    /// owner observes, its record kept by the issuing worker otherwise unknown there.
    pub class_key: u32,
    /// The selector's identity hash, the predictor's other key (H.2; slice WS-L1.2).
    pub selector_hash: u32,
    /// The method cache's set of the send's entry (B.1; slice WS-L1.2, the set since slice
    /// WS-SC1, ADR-026 B.5): where the lesson that suppresses the method sets its entry's
    /// suppression bit, on the observing worker, in the way of the set that holds the method's
    /// entry there still — which need not be the way the issuing worker's cache gave it. A cache
    /// has at most 65 536 sets, so that a set fits; one resized since the issue (ADR-039 C.2,
    /// slice WS-M2) may have the send's entry in another set, and the lesson then finds none.
    pub cache_index: u16,
    /// The issuing code's identity hash — the `CompiledMethod` or `CompiledBlock` of the frame
    /// that sent (ADR-028 J.4 item 1; slice WS-L2.3): with [`pc`](Self::pc) and the callee, the
    /// site a recovery of the issue's segment teaches (J.4 item 2).
    pub code: u32,
    /// The owner abandoned the attempt (C.7's later slots, C.8): it frees the slot, without a
    /// rewind, once the shell is back.
    pub abandoned: bool,
    /// The owner ran the attempt itself (helping, C.5): a zero-overlap observation unless the
    /// help overlapped a later attempt (H.2 as slice WS-L1.2 built it).
    pub helped: bool,
    /// The owner parked for the attempt (C.5): a zero-overlap observation unless the wait
    /// overlapped a later attempt or the attempt had run long enough before it (H.2 as slice
    /// WS-L1.2 built it).
    pub waited: bool,
    /// Whether the owner's wait for, or help of, the attempt overlapped a later attempt of its
    /// own — issued after this one and claimable, running on another worker or already done
    /// beside it (H.2's credit, slice WS-L1.2): the speculation let the continuation issue it
    /// before this one's result, so the wait is not zero overlap. Read by the parallel executor
    /// only (with more than one worker); the reference executor's one worker overlaps nothing.
    pub shared: bool,
    /// When the owner first waited for or helped the attempt, in nanoseconds of the scheduler's
    /// clock; 0 when it never did, and under the reference executor (slice WS-L1.2).
    pub wait_ns: u64,
    /// The index of the issue's segment among the layers of the process's chain record (ADR-028
    /// B.2; declared by slice M9.0): under `--level0=broad` the issue pushes a layer of the
    /// `AttemptKind::Level0Chain` record, the segment that runs from this issue to the next —
    /// its owned stores, shared reads and buffered writes —, and this is that layer's index
    /// (slice WS-L2.1: set at the push, read by the release and the recovery). 0 and read by
    /// nothing under `restricted`.
    pub layer: u8,
}

/// One slot of the table (ADR-022 C.2): the protocol's words as atomics — the state and the
/// generation in one word —, the shell and the issue record under uncontended locks (the shell
/// moves at a claim and a hand-back, the issue record is the owner's).
#[derive(Debug)]
pub struct Level0Slot {
    /// `generation << 8 | state`: the slot's [`Level0State`] and the generation of its current
    /// (or last) attempt — the deferred oop's payload (D.1) —, compared and swapped together.
    word: AtomicU64,
    /// The issue order: resolution runs in it (C.6). The owner's alone.
    order: AtomicU32,
    /// The execution shell; `None` only while a worker runs it (and before the first issue).
    shell: Mutex<Option<Box<Process>>>,
    /// The owner parks on this slot (C.5's protocol).
    waiting: AtomicBool,
    /// The result's word, release-stored by the helper and acquire-loaded by the owner (C.5).
    result: AtomicU64,
    /// The drop's cause, or the owner's drop request while the attempt runs (H10 step 6).
    cause: AtomicU8,
    /// The rewind point and the predictor's record.
    issue: Mutex<Level0Issue>,
    /// The index of the issuing frame (owner-written at the issue, slice WS-L1.1): what a return
    /// of the `Level0` mode asks without the issue record's lock — whether the returning frame
    /// issued a live attempt (D.5).
    frame: AtomicU32,
    /// When the attempt's first run began — a helper's claim or the owner's help —, in
    /// nanoseconds of the scheduler's clock, 0 before it and under the reference executor (H.2's
    /// policy, slice WS-L1.2): written once by its first runner, read by the owner at acceptance
    /// after the state's sequentially consistent load.
    started: AtomicU64,
    /// When the attempt completed (its runner's publication), likewise (H.2: an attempt's
    /// duration is `issued_ns` to `Done`).
    done: AtomicU64,
}

const fn pack(generation: u64, state: Level0State) -> u64 {
    (generation << 8) | state as u64
}

const fn generation_of(word: u64) -> u64 {
    word >> 8
}

fn state_of(word: u64) -> Level0State {
    Level0State::from_u8((word & 0xFF) as u8)
}

impl Level0Slot {
    fn new() -> Level0Slot {
        let slot = Level0Slot {
            word: AtomicU64::new(pack(0, Level0State::Free)),
            order: AtomicU32::new(0),
            shell: Mutex::new(None),
            waiting: AtomicBool::new(false),
            result: AtomicU64::new(0),
            cause: AtomicU8::new(DropCause::None as u8),
            issue: Mutex::new(Level0Issue::default()),
            frame: AtomicU32::new(0),
            started: AtomicU64::new(0),
            done: AtomicU64::new(0),
        };
        // A std mutex initialises its lock lazily; the first lock is here, never on a settlement
        // or a claim (§27.6.8).
        drop(lock(&slot.shell));
        drop(lock(&slot.issue));
        slot
    }

    fn word(&self) -> u64 {
        self.word.load(Ordering::SeqCst)
    }

    fn state(&self) -> Level0State {
        state_of(self.word())
    }

    /// The CAS of one transition at `generation`: fails when the slot is in another state or
    /// has another generation.
    fn transition(&self, generation: u64, from: Level0State, to: Level0State) -> bool {
        self.word
            .compare_exchange(
                pack(generation, from),
                pack(generation, to),
                Ordering::SeqCst,
                Ordering::SeqCst,
            )
            .is_ok()
    }

    /// The owner's transition of the slot's current attempt (the owner alone moves the
    /// generation, so it reads it first).
    fn transition_current(&self, from: Level0State, to: Level0State) -> bool {
        self.transition(generation_of(self.word()), from, to)
    }
}

/// A process's attempt table (ADR-022 C.2): allocated at the process's first candidate send
/// (natively, slice WS-L1.1; a failed allocation makes the send inline), shared between the
/// owner and the helpers through `Process.level0`'s `Arc` and freed when the last of them lets
/// go (C.8: "after the last helper's hand-back"; C.2's `Box` became an `Arc` for that, slice
/// M8.0).
#[derive(Debug)]
pub struct Level0Table {
    /// The owner's pid (the token's, [`Level0Ref::pid`]).
    pid: u64,
    slots: [Level0Slot; LEVEL0_SLOTS],
    /// The last generation issued; the next issue takes the next one.
    generation: AtomicU64,
    /// The slots neither `Free` nor `Resolved` (D.6's one load). The owner's alone.
    live: AtomicU8,
    /// The next issue order (C.6). The owner's alone.
    next_order: AtomicU32,
    /// The send a rewind left its frame at (C.7; slice WS-L1.1), which then executes inline once
    /// and is never issued again (H.3: no attempt is re-issued after a drop): the frame and the
    /// send's `pc`. The owner's alone.
    inline_next: Mutex<Option<(FrameRef, u32)>>,
    /// The chain's frontier under broader Level 0 (ADR-028 D.5, F.1; §23.7.3, §23.7.7's
    /// publication frontier; declared by slice M9.0): during a resolution the slot of the first
    /// segment not yet released — every segment issued before it published, the end of the
    /// process's irrevocable ordinary prefix —, reset when the chain closes; a recovery never
    /// selects a checkpoint before it. The owner's alone; set by slice WS-L2.1's resolution to the
    /// earliest live slot after each release; 0 at rest and under `restricted`.
    frontier: AtomicU8,
    /// The progress-capable path of an exhaustion after a release under broader Level 0 (ADR-028
    /// F.2, J.3; slice WS-L2.4): the issuing frame of the earliest segment the exhaustion
    /// recovered, whose return ends the candidacy suppression the path imposed for the inline
    /// re-execution's extent (a count of `Process.level0_off`): its index and its generation, the
    /// generation 0 when none is imposed (no frame has it, [`FrameRef`]). Two relaxed words, so that
    /// a candidacy inside `withoutLevelZeroDo:` pays two loads for the test. The owner's alone. An
    /// error the continuation met beside a live attempt takes the same path under either form, its
    /// frame the issuer of the earliest one (ADR-022 C.8 as amended).
    exhausted_index: AtomicU32,
    exhausted_generation: AtomicU64,
    /// Whether the process's next application allocation consults the fault-injection governor
    /// at `afterLevel0EffectPublished` (ADR-028 F.2's application class; slice WS-L2.4): armed by
    /// a release while a governor is installed, taken by that allocation; candidacy is suppressed
    /// while it is armed (a count of `Process.level0_off`), so that the allocation is the
    /// continuation's own, in ordinary execution. Never armed in a build without the
    /// fault-injection feature. The owner's alone.
    application_check: AtomicBool,
}

impl Level0Table {
    /// An empty table for the process `pid`.
    pub fn new(pid: u64) -> Level0Table {
        Level0Table {
            pid,
            slots: std::array::from_fn(|_| Level0Slot::new()),
            generation: AtomicU64::new(0),
            live: AtomicU8::new(0),
            next_order: AtomicU32::new(0),
            inline_next: Mutex::new(None),
            frontier: AtomicU8::new(0),
            exhausted_index: AtomicU32::new(0),
            exhausted_generation: AtomicU64::new(0),
            application_check: AtomicBool::new(false),
        }
    }

    /// The owning process's pid.
    pub fn pid(&self) -> u64 {
        self.pid
    }

    /// How many attempts live — neither `Free` nor `Resolved` — (D.6: the one load every barrier
    /// and send of the `Level0` mode pays while no attempt lives). An attempt that its owner has
    /// abandoned is among them until the worker that runs it has given its shell back; whoever
    /// means one that the owner still wants asks [`has_wanted`](Self::has_wanted).
    pub fn live(&self) -> u8 {
        self.live.load(Ordering::Relaxed)
    }

    /// Whether an attempt lives that its owner has not abandoned. The owner's alone.
    pub fn has_wanted(&self) -> bool {
        self.live() != 0 && self.earliest().is_some()
    }

    fn slot(&self, slot: u8) -> &Level0Slot {
        &self.slots[usize::from(slot)]
    }

    /// The state of `slot`.
    pub fn state(&self, slot: u8) -> Level0State {
        self.slot(slot).state()
    }

    /// The generation `slot` has (the one a deferred oop must carry to resolve to it).
    pub fn generation(&self, slot: u8) -> u64 {
        generation_of(self.slot(slot).word())
    }

    /// The issue order of `slot` (C.6).
    pub fn order(&self, slot: u8) -> u32 {
        self.slot(slot).order.load(Ordering::Relaxed)
    }

    /// The drop's cause, or the pending drop request (`None` for neither).
    pub fn cause(&self, slot: u8) -> DropCause {
        DropCause::from_u8(self.slot(slot).cause.load(Ordering::SeqCst))
    }

    /// Whether `reference` still names a live attempt of this table: its generation current and
    /// its slot not yet `Free` again — one load of the slot's word. A stale reference resolves to
    /// nothing (D.1).
    pub fn is_current(&self, reference: Level0Ref) -> bool {
        if reference.pid != self.pid || usize::from(reference.slot) >= LEVEL0_SLOTS {
            return false;
        }
        let word = self.slot(reference.slot).word();
        generation_of(word) == reference.generation && state_of(word) != Level0State::Free
    }

    /// The attempt the deferred oop `deferred` names in this table (D.1, D.3: what an
    /// observation resolves), when it is a deferred reference of a slot this table has and its
    /// generation is current; `None` otherwise — a stale reference, which the debug build of the
    /// resolving mode reports as a defect.
    pub fn reference_of(&self, deferred: Oop) -> Option<Level0Ref> {
        let reference = Level0Ref {
            pid: self.pid,
            slot: deferred.deferred_slot()?,
            generation: deferred.deferred_generation()?,
        };
        self.is_current(reference).then_some(reference)
    }

    /// A free slot, lowest first, or `None` when every slot is taken — then the send runs inline,
    /// never a failure and never a wait (C.2: §23.7.7's mandatory resource).
    pub fn free_slot(&self) -> Option<u8> {
        (0..LEVEL0_SLOTS as u8).find(|&s| self.state(s) == Level0State::Free)
    }

    /// C.3 step (a): takes the free `slot` for an attempt — a fresh generation, the next issue
    /// order, the live count up —, lets `fill` write the rewind point into the slot's issue
    /// record (its `temps` cleared first, capacity kept), puts the prepared `shell` into the slot
    /// and publishes the slot `Issued` under the new generation in one store of its word. Answers
    /// the token's [`Level0Ref`], whose deferred oop the continuation pushes as the send's
    /// result. The owner alone issues (`free_slot` and `issue` are its own check and act).
    ///
    /// # Panics
    ///
    /// Debug builds panic when `slot` is not `Free`.
    pub fn issue(
        &self,
        slot: u8,
        shell: Box<Process>,
        fill: impl FnOnce(&mut Level0Issue),
    ) -> Level0Ref {
        let s = self.slot(slot);
        let before = s.word();
        debug_assert_eq!(
            state_of(before),
            Level0State::Free,
            "an issue takes a free slot"
        );
        let generation = (self.generation.fetch_add(1, Ordering::Relaxed) + 1) & GENERATION_MASK;
        let order = self.next_order.fetch_add(1, Ordering::Relaxed);
        s.order.store(order, Ordering::Relaxed);
        s.result.store(Oop::NULL.raw(), Ordering::Release);
        s.cause.store(DropCause::None as u8, Ordering::SeqCst);
        s.waiting.store(false, Ordering::SeqCst);
        s.started.store(0, Ordering::Relaxed);
        s.done.store(0, Ordering::Relaxed);
        {
            let mut issue = lock(&s.issue);
            issue.temps.clear();
            issue.operands.clear();
            issue.abandoned = false;
            issue.helped = false;
            issue.waited = false;
            issue.shared = false;
            issue.wait_ns = 0;
            fill(&mut issue);
            s.frame.store(issue.frame.index, Ordering::Relaxed);
        }
        *lock(&s.shell) = Some(shell);
        self.live.fetch_add(1, Ordering::Relaxed);
        let published = s
            .word
            .compare_exchange(
                before,
                pack(generation, Level0State::Issued),
                Ordering::SeqCst,
                Ordering::SeqCst,
            )
            .is_ok();
        debug_assert!(published, "a free slot becomes Issued");
        Level0Ref {
            pid: self.pid,
            slot,
            generation,
        }
    }

    /// Whether a token for `reference` may claim now (the picks' `Helper` arm): the generation
    /// current and the slot `Issued` or `Preempted`. A stale token is dropped on the floor; a
    /// `Held` slot's ordinary token never claims (only the released hold's re-offer does, F.4).
    pub fn claimable(&self, reference: Level0Ref) -> bool {
        self.is_current(reference)
            && matches!(
                self.state(reference.slot),
                Level0State::Issued | Level0State::Preempted
            )
    }

    /// H10 step 2 (and step 5, the owner's claim without a token): CAS `Issued → Running` or
    /// `Preempted → Running` — or `Held → Running` when `from_hold`, the released hold's token
    /// (F.4) — on the slot `reference` names, at `reference`'s generation, and the shell out of
    /// the slot under that CAS. `None` when the CAS fails — the token stale, the owner or another
    /// worker first —: the caller drops the token on the floor.
    pub fn claim(&self, reference: Level0Ref, from_hold: bool) -> Option<Box<Process>> {
        if reference.pid != self.pid || usize::from(reference.slot) >= LEVEL0_SLOTS {
            return None;
        }
        let s = self.slot(reference.slot);
        let g = reference.generation;
        let claimed = s.transition(g, Level0State::Issued, Level0State::Running)
            || s.transition(g, Level0State::Preempted, Level0State::Running)
            || (from_hold && s.transition(g, Level0State::Held, Level0State::Running));
        if !claimed {
            return None;
        }
        let shell = lock(&s.shell).take();
        debug_assert!(shell.is_some(), "a claimable slot holds its shell");
        shell
    }

    /// H10 step 3: the helper hands the shell back at a quantum's end (`Preempted`) or at a held
    /// checkpoint (`Held`), after it detached the attempt's label; the token is requeued (or goes
    /// to the checkpoint's hold list) by the caller.
    ///
    /// # Panics
    ///
    /// Debug builds panic when `state` is neither `Preempted` nor `Held`, or the slot is not
    /// `Running` under `reference`'s generation.
    pub fn hand_back(&self, reference: Level0Ref, shell: Box<Process>, state: Level0State) {
        debug_assert!(matches!(state, Level0State::Preempted | Level0State::Held));
        let s = self.slot(reference.slot);
        *lock(&s.shell) = Some(shell);
        let moved = s.transition(reference.generation, Level0State::Running, state);
        debug_assert!(moved, "only a running attempt is handed back");
    }

    /// H10 step 4, a normal return: the result release-stored, the shell back, CAS `Running →
    /// Done`; answers whether the owner waits on the slot (C.5), in which case the caller wakes it
    /// (`mt_sched::Scheduler::wake_level0`). `waiting` is read after the state's CAS — the Dekker
    /// pair of the owner's [`begin_wait`](Self::begin_wait), both sequentially consistent.
    pub fn complete(&self, reference: Level0Ref, shell: Box<Process>, result: Oop) -> bool {
        let s = self.slot(reference.slot);
        s.result.store(result.raw(), Ordering::Release);
        *lock(&s.shell) = Some(shell);
        let done = s.transition(
            reference.generation,
            Level0State::Running,
            Level0State::Done,
        );
        debug_assert!(done, "only a running attempt completes");
        s.waiting.load(Ordering::SeqCst)
    }

    /// H10 step 4, a drop: `cause` recorded, the shell back, CAS `Running → Dropped`; answers
    /// whether the owner waits (as [`complete`](Self::complete) does).
    pub fn drop_attempt(
        &self,
        reference: Level0Ref,
        shell: Box<Process>,
        cause: DropCause,
    ) -> bool {
        debug_assert_ne!(cause, DropCause::None, "a drop has a cause");
        let s = self.slot(reference.slot);
        s.cause.store(cause as u8, Ordering::SeqCst);
        *lock(&s.shell) = Some(shell);
        let dropped = s.transition(
            reference.generation,
            Level0State::Running,
            Level0State::Dropped,
        );
        debug_assert!(dropped, "only a running attempt is dropped by its helper");
        s.waiting.load(Ordering::SeqCst)
    }

    /// The owner drops an attempt no worker runs (C.7's rewind of the later slots, C.8's
    /// cancellation): `Issued`, `Preempted`, `Done` or `Held` → `Dropped` with `cause`, the shell
    /// still in the slot; a token still queued fails its claim — a held attempt's one token, its
    /// hold's (F.4), included. `false` when the slot is in another state — `Running`, where the
    /// helper honours the drop request, which the owner stores **before** this call
    /// ([`request_drop`](Self::request_drop); C.8's order, the Dekker pair of the helper's
    /// `Running → Done` or `Running → Held` and its second look), and the generation protects
    /// the shell until its hand-back. `Held` since slice WS-L1.2: a held shell lies in its slot,
    /// which only the owner's process traces, so a held attempt may not outlive its owner. The
    /// owner's alone: it moves the slot's current attempt, the generation read first; a runner's
    /// second look takes [`abandon_at`](Self::abandon_at), bound to its own attempt's generation.
    pub fn abandon(&self, slot: u8, cause: DropCause) -> bool {
        debug_assert_ne!(cause, DropCause::None, "a drop has a cause");
        let s = self.slot(slot);
        for from in [
            Level0State::Issued,
            Level0State::Preempted,
            Level0State::Done,
            Level0State::Held,
        ] {
            if s.transition_current(from, Level0State::Dropped) {
                s.cause.store(cause as u8, Ordering::SeqCst);
                // A done attempt's result lies in the chunks its dropper discards next: no root
                // may keep it (the collector would clear it, ADR-019 B.7's check).
                s.result.store(Oop::NULL.raw(), Ordering::Release);
                return true;
            }
        }
        false
    }

    /// A runner's second look (H10 step 4 after its publication, F.4 after its hold's hand-back;
    /// C.8's Dekker pair with the owner's [`request_drop`](Self::request_drop) and
    /// [`abandon`](Self::abandon)): drops the attempt `reference` names, by the CAS at
    /// `reference.generation` from `Issued`, `Preempted`, `Done` or `Held` to `Dropped`, with
    /// `abandon`'s effects — `cause` stored, the result cleared. `false` when the slot is in
    /// another state or has another generation, or for another table's reference.
    ///
    /// The look must be bound to the runner's own generation, as H10 step 4 words it (`(g, Done)
    /// → (g, Dropped)`). Once its attempt is published the owner may accept it and free the slot
    /// at the acceptance (D.5 as slice WS-L1.5 amends it; before, at the issuing frame's return),
    /// issue the slot again and request the new attempt's drop, all before the look. A look at
    /// the slot's current generation would then drop the new attempt and discard only the
    /// runner's own chunks, decided already, leaving the new attempt's undecided for good — the
    /// slot protocol's model (`level0_model`) has it as the seeded defect
    /// `SecondLookAtCurrentGeneration`, the second looks' form from slices WS-L1.1 and WS-L1.2
    /// until slice WS-L1.5.
    ///
    /// The look's own effects — the cause, the result cleared, the shell emptied — come after its
    /// CAS, and from the CAS on the owner may free the slot and issue it again. So the look holds
    /// the shell's lock over the CAS and its effects, and [`free`](Self::free), which every reuse
    /// of the slot goes through, takes that lock before it returns: the next attempt begins after
    /// the look's last store. Without that the stores fell into the next attempt: its result was
    /// cleared after it was done, and its owner accepted the null word (the model's
    /// `LookClearsAfterTheFree`).
    pub fn abandon_at(&self, reference: Level0Ref, cause: DropCause) -> bool {
        debug_assert_ne!(cause, DropCause::None, "a drop has a cause");
        if reference.pid != self.pid || usize::from(reference.slot) >= LEVEL0_SLOTS {
            return false;
        }
        let s = self.slot(reference.slot);
        let mut shell = lock(&s.shell);
        for from in [
            Level0State::Issued,
            Level0State::Preempted,
            Level0State::Done,
            Level0State::Held,
        ] {
            if s.transition(reference.generation, from, Level0State::Dropped) {
                #[cfg(test)]
                tests::after_the_looks_drop();
                s.cause.store(cause as u8, Ordering::SeqCst);
                // As `abandon`: the result lies in the chunks the dropper discards next.
                s.result.store(Oop::NULL.raw(), Ordering::Release);
                if let Some(shell) = shell.as_mut() {
                    shell.frames.clear();
                    shell.stack.clear();
                }
                return true;
            }
        }
        false
    }

    /// H10 step 6, the owner's side: asks the helper running `slot` to stop with `cause`
    /// (sequentially consistent with the helper's poll at its safepoints).
    pub fn request_drop(&self, slot: u8, cause: DropCause) {
        debug_assert_ne!(cause, DropCause::None);
        self.slot(slot).cause.store(cause as u8, Ordering::SeqCst);
    }

    /// H10 step 6, the helper's side: the pending drop request of `slot`, if any — one load with
    /// its attention poll at every safepoint of the shell's loop.
    pub fn drop_requested(&self, slot: u8) -> Option<DropCause> {
        match self.cause(slot) {
            DropCause::None => None,
            cause => Some(cause),
        }
    }

    /// C.5's park protocol, the owner's first half: sets `waiting` and re-reads the state (both
    /// sequentially consistent, the Dekker pair of the helper's publication). The caller parks
    /// only when the state answered is still `Running` or `Held`; a slot that moved on meanwhile
    /// is handled as `Done` or `Dropped` after [`end_wait`](Self::end_wait), without parking
    /// (`mt_sched::Scheduler::park_level0` is both halves).
    pub fn begin_wait(&self, slot: u8) -> Level0State {
        let s = self.slot(slot);
        s.waiting.store(true, Ordering::SeqCst);
        s.state()
    }

    /// Clears `waiting`: the owner proceeds without parking (C.5), so a wake the helper still
    /// sends is stale — a spurious wake at worst, which the re-executed primitive of whatever the
    /// owner waits on next tolerates (ADR-011 B.2).
    pub fn end_wait(&self, slot: u8) {
        self.slot(slot).waiting.store(false, Ordering::SeqCst);
    }

    /// Whether the owner waits on `slot` (the helper's read after its publication).
    pub fn waiting(&self, slot: u8) -> bool {
        self.slot(slot).waiting.load(Ordering::SeqCst)
    }

    /// C.5's acceptance: a `Done` slot becomes `Resolved` and answers its result, acquire-loaded,
    /// which the continuation substitutes (D.4) before it frees the slot (since slice WS-L1.5, D.5
    /// amended: no longer kept until the frame returns); `None` for a slot in any other state (the
    /// epoch check and the relabel are the caller's, before this step).
    pub fn resolve(&self, slot: u8) -> Option<Oop> {
        let s = self.slot(slot);
        if !s.transition_current(Level0State::Done, Level0State::Resolved) {
            return None;
        }
        self.live.fetch_sub(1, Ordering::Relaxed);
        Some(Oop::from_raw(s.result.load(Ordering::Acquire)))
    }

    /// Frees a `Resolved` or `Dropped` slot (the acceptance, D.5 as slice WS-L1.5 amends it; a
    /// rewind, C.7): the result, the cause and `waiting` reset, the temporaries cleared (capacity
    /// kept), the shell kept for reuse with its frames and stack emptied (capacity kept), so that
    /// a free slot's shell holds no oop, the live count down for a dropped slot (a resolved one
    /// left it at its resolution). `false` for a slot in another state. It waits for a second look
    /// that has just dropped the slot and is at its effects ([`abandon_at`](Self::abandon_at)): the
    /// shell's lock is taken here in any case, and a slot is issued again only after its `free`.
    pub fn free(&self, slot: u8) -> bool {
        let s = self.slot(slot);
        let was_dropped = s.transition_current(Level0State::Dropped, Level0State::Free);
        if !was_dropped && !s.transition_current(Level0State::Resolved, Level0State::Free) {
            return false;
        }
        if was_dropped {
            self.live.fetch_sub(1, Ordering::Relaxed);
        }
        s.result.store(Oop::NULL.raw(), Ordering::Release);
        s.cause.store(DropCause::None as u8, Ordering::SeqCst);
        s.waiting.store(false, Ordering::SeqCst);
        if let Some(shell) = lock(&s.shell).as_mut() {
            shell.frames.clear();
            shell.stack.clear();
        }
        let mut issue = lock(&s.issue);
        issue.temps.clear();
        issue.operands.clear();
        issue.method = Oop::NULL;
        issue.abandoned = false;
        true
    }

    /// The slots that a rewind or a recovery can go back to: those of the live attempts, and of the accepted ones
    /// whose segment hasn't been released (ADR-028 D.1).
    fn rewind_points(&self) -> impl Iterator<Item = u8> + '_ {
        (0..LEVEL0_SLOTS as u8).filter(|&slot| self.state(slot) != Level0State::Free)
    }

    /// Hands `see` what the sends of these attempts would find again (C.7): the temporaries and operands of their
    /// frames.
    pub(crate) fn each_rewind_point(&self, see: &mut dyn FnMut(Oop)) {
        for slot in self.rewind_points() {
            self.with_issue(slot, |issue| {
                issue
                    .temps
                    .iter()
                    .chain(&issue.operands)
                    .for_each(|&oop| see(oop));
            });
        }
    }

    /// Has every one of them rewound when its owner asks for the outcome, as after a change of code: `epoch` is none
    /// that the session ever has.
    pub(crate) fn rewind_all(&self, epoch: u64) {
        for slot in self.rewind_points() {
            self.with_issue(slot, |issue| issue.code_epoch = epoch);
        }
    }

    /// Reads or rewrites the issue record of `slot` — the rewind point (C.7) and the predictor's
    /// record (H.2) — under its lock.
    pub fn with_issue<R>(&self, slot: u8, f: impl FnOnce(&mut Level0Issue) -> R) -> R {
        f(&mut lock(&self.slot(slot).issue))
    }

    /// Records when the attempt `reference` names began its first run (H.2's policy; slice
    /// WS-L1.2): the runner's clock reading `ns`, kept by the first runner only — a helper's
    /// claim or the owner's help —, while the slot still has `reference`'s generation. The
    /// parallel executor's; the reference executor reads no clock (F.4).
    pub fn note_started(&self, reference: Level0Ref, ns: u64) {
        let s = self.slot(reference.slot);
        if generation_of(s.word()) == reference.generation {
            let _ = s
                .started
                .compare_exchange(0, ns, Ordering::Relaxed, Ordering::Relaxed);
        }
    }

    /// Records when the attempt `reference` names completed (H.2; slice WS-L1.2), before its
    /// runner publishes the outcome — the publication's compare-and-swap orders it before the
    /// owner's read.
    pub fn note_done(&self, reference: Level0Ref, ns: u64) {
        let s = self.slot(reference.slot);
        if generation_of(s.word()) == reference.generation {
            s.done.store(ns, Ordering::Relaxed);
        }
    }

    /// When `slot`'s attempt began its first run and when it completed, in nanoseconds of the
    /// scheduler's clock, 0 for what is unknown (H.2; slice WS-L1.2): the owner's read at
    /// acceptance.
    pub fn timing(&self, slot: u8) -> (u64, u64) {
        let s = self.slot(slot);
        (
            s.started.load(Ordering::Relaxed),
            s.done.load(Ordering::Relaxed),
        )
    }

    /// The live slots in issue order (C.6: resolution runs in it), written into `out`; answers
    /// how many. Allocates nothing.
    pub fn live_slots_in_order(&self, out: &mut [u8; LEVEL0_SLOTS]) -> usize {
        let mut n = 0;
        for slot in 0..LEVEL0_SLOTS as u8 {
            if self.state(slot).is_live() {
                out[n] = slot;
                n += 1;
            }
        }
        out[..n].sort_unstable_by_key(|&slot| self.order(slot));
        n
    }

    /// The earliest live slot its owner has not abandoned, if any: the one an accepted cancellation
    /// and an error go back to (ADR-022 C.8). The owner's alone.
    pub fn earliest(&self) -> Option<u8> {
        let mut order = [0u8; LEVEL0_SLOTS];
        let n = self.live_slots_in_order(&mut order);
        order[..n]
            .iter()
            .copied()
            .find(|&slot| !self.with_issue(slot, |issue| issue.abandoned))
    }

    /// Whether the shell of `slot` is in the slot (a worker runs it otherwise).
    pub fn holds_shell(&self, slot: u8) -> bool {
        lock(&self.slot(slot).shell).is_some()
    }

    /// The reference of `slot`'s current (or last) attempt: the slot and its generation now (the
    /// owner's own claim when it helps, H10 step 5).
    pub fn reference(&self, slot: u8) -> Level0Ref {
        Level0Ref {
            pid: self.pid,
            slot,
            generation: self.generation(slot),
        }
    }

    /// The shell a free slot keeps for reuse (C.2: frames and stack reused across attempts),
    /// taken out for the next issue to prepare; `None` for a slot that never ran an attempt or
    /// is not free. The owner's.
    pub fn take_kept_shell(&self, slot: u8) -> Option<Box<Process>> {
        let s = self.slot(slot);
        if s.state() != Level0State::Free {
            return None;
        }
        lock(&s.shell).take()
    }

    /// Puts `shell` back into the free `slot` for reuse (an issue that did not go ahead). The
    /// owner's.
    pub fn keep_shell(&self, slot: u8, shell: Box<Process>) {
        let s = self.slot(slot);
        debug_assert_eq!(
            s.state(),
            Level0State::Free,
            "a kept shell goes into a free slot"
        );
        *lock(&s.shell) = Some(shell);
    }

    /// Empties the frames and the stack of the shell in `slot` (capacity kept), so that it holds
    /// no oop: before its attempt's chunks are discarded — a collection must find no reference
    /// into them (ADR-019 B.7's check) — and when the slot is freed.
    pub fn empty_shell(&self, slot: u8) {
        if let Some(shell) = lock(&self.slot(slot).shell).as_mut() {
            shell.frames.clear();
            shell.stack.clear();
            shell.authority.forget_suspended();
        }
    }

    /// The index of the frame that issued `slot`'s attempt.
    pub fn issuer(&self, slot: u8) -> u32 {
        self.slot(slot).frame.load(Ordering::Relaxed)
    }

    /// Whether a live slot was issued by a frame at `index` or above (D.5: what a return of the
    /// `Level0` mode resolves first; one load per slot, without the issue records' locks).
    pub fn has_live_issuer_from(&self, index: u32) -> bool {
        self.slots
            .iter()
            .any(|s| s.state().is_live() && s.frame.load(Ordering::Relaxed) >= index)
    }

    /// Whether any slot is `Resolved` — between an acceptance and its free since slice WS-L1.5
    /// (D.5 amended), so never at an owner's candidacy —: one load per slot.
    pub fn has_resolved(&self) -> bool {
        self.slots
            .iter()
            .any(|s| s.state() == Level0State::Resolved)
    }

    /// Records that the send at `pc` of `frame` was rewound to (C.7): its next execution is
    /// inline (H.3).
    pub fn mark_inline(&self, frame: FrameRef, pc: u32) {
        *lock(&self.inline_next) = Some((frame, pc));
    }

    /// Whether the send at `pc` of `frame` is the one a rewind left its frame at, clearing the
    /// mark when it is (the send then executes inline, once).
    pub fn take_inline(&self, frame: FrameRef, pc: u32) -> bool {
        let mut mark = lock(&self.inline_next);
        if *mark == Some((frame, pc)) {
            *mark = None;
            return true;
        }
        false
    }

    /// The chain's frontier (ADR-028 D.5; declared by slice M9.0): the slot of the first segment
    /// not yet released during a resolution under `--level0=broad`, 0 otherwise. One relaxed
    /// load: the owner's alone.
    pub fn frontier(&self) -> u8 {
        self.frontier.load(Ordering::Relaxed)
    }

    /// Sets the chain's frontier to `slot` (ADR-028 D.5): the owner's, as a resolution releases
    /// segments, and back to 0 when the chain closes (slice WS-L2.1).
    pub fn set_frontier(&self, slot: u8) {
        self.frontier.store(slot, Ordering::Relaxed);
    }

    /// Makes room in slot `slot`'s rewind point for `temps` temporaries and `operands` pending
    /// operands, growing with `try_reserve` (ADR-028 F.1; ADR-022 C.2; slice WS-L2.4): the
    /// continuation that preserves a segment's effects is secured before the slot is issued, and
    /// a snapshot that cannot be had makes the send inline. The slot is `Free`, the owner's.
    pub fn reserve_snapshot(&self, slot: u8, temps: usize, operands: usize) -> bool {
        let mut issue = lock(&self.slot(slot).issue);
        let need = |v: &Vec<Oop>, n: usize| n.saturating_sub(v.len());
        let (t, o) = (need(&issue.temps, temps), need(&issue.operands, operands));
        issue.temps.try_reserve(t).is_ok() && issue.operands.try_reserve(o).is_ok()
    }

    /// The issuing frame whose return ends the candidacy suppression of an exhaustion (ADR-028 F.2)
    /// or of an error (ADR-022 C.8 as amended), if one is imposed.
    pub fn exhaustion_frame(&self) -> Option<FrameRef> {
        match self.exhausted_generation.load(Ordering::Relaxed) {
            0 => None,
            generation => Some(FrameRef {
                index: self.exhausted_index.load(Ordering::Relaxed),
                generation,
            }),
        }
    }

    /// Imposes, moves or (with `None`) ends the exhaustion's suppression (ADR-028 F.2): answers
    /// the frame it replaced, so that the caller keeps `Process.level0_off`'s count — one for a
    /// suppression whatever its frame.
    pub fn set_exhaustion_frame(&self, frame: Option<FrameRef>) -> Option<FrameRef> {
        let before = self.exhaustion_frame();
        let FrameRef { index, generation } = frame.unwrap_or_default();
        self.exhausted_index.store(index, Ordering::Relaxed);
        self.exhausted_generation
            .store(generation, Ordering::Relaxed);
        before
    }

    /// Arms the application check of F.2 (ADR-028; the fault-injection build): answers whether it
    /// was disarmed before, so that the caller raises `Process.level0_off` once.
    pub fn arm_application_check(&self) -> bool {
        !self.application_check.swap(true, Ordering::Relaxed)
    }

    /// Whether the application check is armed (one relaxed load).
    pub fn application_check_armed(&self) -> bool {
        self.application_check.load(Ordering::Relaxed)
    }

    /// Takes the application check: answers whether it was armed, disarming it.
    pub fn take_application_check(&self) -> bool {
        self.application_check.swap(false, Ordering::Relaxed)
    }

    /// The owner's roots (D.7, I; §29.1): every slot's temporaries and method, a slot's result
    /// while it holds one (`Done`, `Resolved`), and the shells in their slots — `Issued`,
    /// `Preempted`, `Held`, `Done`, `Dropped`, and a free slot's kept shell, which holds no oop —;
    /// a shell a worker runs is that worker's running process, lent to the handshake with its
    /// frames and stack. Traced with the owner (`Process`'s `Roots`); once the owner has ended no
    /// slot of its table is claimable (C.8: it drops them), so a running helper's shell is the
    /// only root left, its worker's.
    pub fn trace(&self, visit: mt_heap::Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        for s in &self.slots {
            {
                let mut issue = lock(&s.issue);
                issue.temps.iter_mut().for_each(&mut *visitor);
                issue.operands.iter_mut().for_each(&mut *visitor);
                if !issue.method.is_null() {
                    visitor(&mut issue.method);
                }
            }
            let mut result = Oop::from_raw(s.result.load(Ordering::Acquire));
            if !result.is_null() {
                visitor(&mut result);
                s.result.store(result.raw(), Ordering::Release);
            }
            if let Some(shell) = lock(&s.shell).as_mut() {
                mt_heap::Roots::trace(&mut **shell, visit, visitor);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::Arc;

    use super::*;
    use mt_authority::{AuthorityContext, RegionId, SubdivisionId};

    fn shell(owner: u64, held: Oop) -> Box<Process> {
        let mut p = Process::new(
            owner,
            Oop::NULL,
            AuthorityContext::new(1, RegionId(1), SubdivisionId(3)),
        );
        p.kind = crate::ProcessKind::Shell { owner, slot: 0 };
        p.stack.push(held);
        Box::new(p)
    }

    fn int(v: i64) -> Oop {
        Oop::small_integer(v).unwrap()
    }

    fn issued(table: &Level0Table, slot: u8, held: Oop) -> Level0Ref {
        table.issue(slot, shell(table.pid(), held), |issue| {
            issue.frame = FrameRef {
                index: 2,
                generation: 9,
            };
            issue.pc = 17;
            issue.operand_height = 3;
            issue.temps.extend_from_slice(&[int(1), int(2)]);
            issue.method = int(99);
            issue.issued_ns = 1_000;
        })
    }

    #[test]
    fn an_attempt_is_issued_claimed_completed_resolved_and_freed() {
        // ADR-022 C.2, C.3, C.5, H10 steps 1, 2, 4 and the owner's resolution.
        let table = Level0Table::new(7);
        assert_eq!((table.pid(), table.live()), (7, 0));
        assert_eq!(table.free_slot(), Some(0));
        let r = issued(&table, 0, int(5));
        assert_eq!((r.pid, r.slot, r.generation, table.live()), (7, 0, 1, 1));
        assert_eq!(table.state(0), Level0State::Issued);
        assert_eq!((table.generation(0), table.order(0)), (1, 0));
        assert!(table.is_current(r) && table.claimable(r));
        assert_eq!(table.free_slot(), Some(1), "the next free slot");
        assert_eq!(
            r.deferred(),
            Oop::deferred(0, 1),
            "the token's deferred oop (D.1)"
        );
        assert_eq!(table.reference_of(r.deferred()), Some(r));
        assert_eq!(table.reference_of(int(1)), None, "not a deferred word");
        assert_eq!(
            table.reference_of(Oop::deferred(0, 2)),
            None,
            "another generation"
        );
        table.with_issue(0, |issue| {
            assert_eq!((issue.pc, issue.operand_height), (17, 3));
            assert_eq!(issue.temps, vec![int(1), int(2)]);
        });
        // A claim takes the shell out; a second claim fails (the token is dropped on the floor).
        let shell = table.claim(r, false).expect("the first claim");
        assert_eq!(shell.stack, vec![int(5)]);
        assert!(matches!(
            shell.kind,
            crate::ProcessKind::Shell { owner: 7, .. }
        ));
        assert_eq!(table.state(0), Level0State::Running);
        assert!(!table.holds_shell(0) && !table.claimable(r));
        assert!(
            table.claim(r, false).is_none(),
            "a running attempt is claimed once"
        );
        // Completion publishes the result and hands the shell back; nobody waits.
        assert!(!table.complete(r, shell, int(42)));
        assert_eq!(table.state(0), Level0State::Done);
        assert!(table.holds_shell(0) && table.is_current(r) && !table.claimable(r));
        assert_eq!(table.live(), 1, "Done is live until the owner resolves it");
        // The owner resolves: the result, the slot Resolved and no longer live, then freed.
        assert_eq!(table.resolve(0), Some(int(42)));
        assert_eq!((table.state(0), table.live()), (Level0State::Resolved, 0));
        assert_eq!(table.resolve(0), None, "resolved once");
        assert!(
            table.is_current(r),
            "the slot keeps its generation until it is freed"
        );
        assert!(table.free(0));
        assert_eq!(table.state(0), Level0State::Free);
        assert!(!table.is_current(r) && !table.free(0));
        assert_eq!(
            table.reference_of(r.deferred()),
            None,
            "a freed slot resolves nothing"
        );
        assert!(table.holds_shell(0), "the shell is kept for reuse");
        table.with_issue(0, |issue| {
            assert!(issue.temps.is_empty() && issue.method.is_null());
            assert!(issue.temps.capacity() >= 2, "the capacity is kept");
        });
        assert_eq!(table.state(0).name(), "free");
    }

    #[test]
    fn a_stale_token_never_claims_and_held_claims_only_from_the_hold() {
        // H10 step 2 with N2's rule: a reissued slot has a new generation, which the claim's one
        // CAS compares with the state; `Held → Running` is the released hold's token's alone (F.4).
        let table = Level0Table::new(3);
        let first = issued(&table, 2, int(1));
        let shell = table.claim(first, false).unwrap();
        assert!(!table.drop_attempt(first, shell, DropCause::Guard));
        assert_eq!(
            (table.state(2), table.cause(2)),
            (Level0State::Dropped, DropCause::Guard)
        );
        assert_eq!(table.state(2).name(), "dropped");
        assert!(table.free(2));
        assert_eq!(table.live(), 0);
        let second = issued(&table, 2, int(2));
        assert_eq!(second.generation, 2);
        assert!(!table.is_current(first) && !table.claimable(first));
        // The slot is Issued again, the very state the stale token's claim expects: only the
        // generation in the compared word refuses it.
        assert_eq!(table.state(2), Level0State::Issued);
        assert!(table.claim(first, false).is_none(), "the stale token");
        assert!(table.claim(first, true).is_none());
        assert_eq!(
            table.state(2),
            Level0State::Issued,
            "untouched by the stale claim"
        );
        // Preemption: back into the slot, claimable again; a hold: only from the hold.
        let shell = table.claim(second, false).unwrap();
        table.hand_back(second, shell, Level0State::Preempted);
        assert_eq!(table.state(2), Level0State::Preempted);
        assert!(table.claimable(second) && table.state(2).name() == "issued");
        let shell = table.claim(second, false).unwrap();
        table.hand_back(second, shell, Level0State::Held);
        assert_eq!(table.state(2), Level0State::Held);
        assert!(
            !table.claimable(second),
            "the owner parks on Held and never claims it"
        );
        assert!(
            table.claim(second, false).is_none(),
            "an ordinary token never claims Held"
        );
        let shell = table
            .claim(second, true)
            .expect("the released hold's token");
        assert_eq!(table.state(2), Level0State::Running);
        assert!(!table.complete(second, shell, int(8)));
        assert_eq!(table.resolve(2), Some(int(8)));
        // A reference of another process's pid or past the slots is never current.
        assert!(!table.is_current(Level0Ref { pid: 4, ..second }));
        assert!(table.claim(Level0Ref { pid: 4, ..second }, false).is_none());
        assert!(!table.is_current(Level0Ref {
            slot: LEVEL0_SLOTS as u8,
            ..second
        }));
        assert!(
            table
                .claim(
                    Level0Ref {
                        slot: LEVEL0_SLOTS as u8,
                        ..second
                    },
                    false
                )
                .is_none()
        );
    }

    #[test]
    fn the_park_protocol_loses_no_wake() {
        // C.5: the owner sets `waiting` and re-reads the state; the helper publishes and then
        // reads `waiting`. Whichever comes second sees the other.
        let table = Level0Table::new(1);
        let r = issued(&table, 0, int(0));
        let shell = table.claim(r, false).unwrap();
        // The owner looks first: the attempt still runs, so it parks; the helper then sees
        // `waiting` and wakes it.
        assert_eq!(table.begin_wait(0), Level0State::Running);
        assert!(table.waiting(0));
        assert!(
            table.complete(r, shell, int(1)),
            "the helper wakes the owner"
        );
        // The helper published first: the owner's re-read answers Dropped, it clears `waiting`
        // and proceeds without parking.
        let r2 = issued(&table, 1, int(0));
        let shell = table.claim(r2, false).unwrap();
        assert!(!table.drop_attempt(r2, shell, DropCause::Epoch));
        assert_eq!(table.begin_wait(1), Level0State::Dropped);
        table.end_wait(1);
        assert!(!table.waiting(1));
        assert_eq!(table.cause(1), DropCause::Epoch);
        // `waiting` is reset at the slot's reuse.
        assert!(table.waiting(0));
        assert_eq!(table.resolve(0), Some(int(1)));
        assert!(table.free(0));
        assert!(!table.waiting(0));
    }

    #[test]
    fn the_park_protocol_holds_between_threads() {
        // C.5 under real concurrency: an owner thread that sets `waiting` and re-reads the state
        // against a helper thread that completes and then reads `waiting` — in every round either
        // the owner sees the outcome or the helper sees the waiter (never neither: a lost wake).
        let table = std::sync::Arc::new(Level0Table::new(1));
        for round in 0..2_000u64 {
            let r = issued(&table, 0, int(0));
            let shell = table.claim(r, false).unwrap();
            let helper = {
                let table = std::sync::Arc::clone(&table);
                std::thread::spawn(move || table.complete(r, shell, int(round as i64)))
            };
            let seen = table.begin_wait(0);
            let woken = helper.join().unwrap();
            assert!(
                seen == Level0State::Done || woken,
                "round {round}: the owner saw {seen:?} and the helper no waiter"
            );
            table.end_wait(0);
            assert_eq!(table.resolve(0), Some(int(round as i64)));
            assert!(table.free(0));
        }
        assert_eq!(table.generation(0), 2_000);
    }

    #[test]
    fn drop_requests_reach_the_helper_and_the_owner_abandons_unstarted_attempts() {
        // H10 step 6 and C.7's rewind of the later slots.
        let table = Level0Table::new(2);
        let running = issued(&table, 0, int(0));
        let unstarted = issued(&table, 1, int(0));
        let shell = table.claim(running, false).unwrap();
        assert_eq!(table.drop_requested(0), None);
        table.request_drop(0, DropCause::Cancelled);
        assert_eq!(table.drop_requested(0), Some(DropCause::Cancelled));
        assert!(
            !table.abandon(0, DropCause::Cancelled),
            "a running attempt is requested, not abandoned"
        );
        assert!(
            table.abandon(1, DropCause::Cancelled),
            "an unstarted one is dropped at once"
        );
        assert_eq!(
            (table.state(1), table.cause(1)),
            (Level0State::Dropped, DropCause::Cancelled)
        );
        assert!(!table.claimable(unstarted) && table.claim(unstarted, false).is_none());
        assert!(!table.drop_attempt(running, shell, DropCause::Cancelled));
        assert_eq!(table.live(), 2);
        assert!(table.free(0) && table.free(1));
        assert_eq!(table.live(), 0);
        assert_eq!(DropCause::Cancelled.name(), "cancellation");
        assert_eq!(DropCause::Pressure.name(), "pressure");
        // A completed attempt the owner no longer wants (a later slot behind a rewound one).
        let done = issued(&table, 3, int(0));
        let shell = table.claim(done, false).unwrap();
        table.complete(done, shell, int(1));
        assert!(table.abandon(3, DropCause::Cancelled));
        assert_eq!(table.resolve(3), None, "a dropped slot is never accepted");
        assert!(table.free(3));
    }

    #[test]
    fn a_second_look_is_bound_to_its_own_generation() {
        // H10 step 4, C.8, D.5 as slice WS-L1.5 amends it: a helper published its attempt and
        // has still to take its second look when the owner accepts it, frees the slot at the
        // acceptance, issues the slot again and requests the new attempt's drop. The late look
        // must not drop the new attempt (`level0_model`'s `SecondLookAtCurrentGeneration`).
        let table = Level0Table::new(4);
        let old = issued(&table, 0, int(0));
        let shell = table.claim(old, false).expect("claimed");
        assert!(!table.complete(old, shell, int(7)));
        assert_eq!(table.resolve(0), Some(int(7)));
        assert!(table.free(0));
        let new = issued(&table, 0, int(0));
        assert_eq!((new.slot, new.generation), (0, old.generation + 1));
        table.request_drop(0, DropCause::Cancelled);
        assert_eq!(table.drop_requested(0), Some(DropCause::Cancelled));
        assert!(
            !table.abandon_at(old, DropCause::Cancelled),
            "the late look at the old generation drops nothing"
        );
        assert_eq!(table.state(0), Level0State::Issued);
        assert!(table.claimable(new), "the new attempt is untouched");
        assert!(table.abandon_at(new, DropCause::Cancelled));
        assert_eq!(
            (table.state(0), table.cause(0)),
            (Level0State::Dropped, DropCause::Cancelled)
        );
        assert!(!table.abandon_at(new, DropCause::Cancelled), "dropped once");
        let elsewhere = Level0Ref { pid: 5, ..new };
        assert!(
            !table.abandon_at(elsewhere, DropCause::Cancelled),
            "another table's"
        );
        assert!(table.free(0));
    }

    thread_local! {
        /// What the next second look on this thread does between its CAS and its effects.
        static AFTER_THE_LOOKS_DROP: Cell<Option<Box<dyn FnOnce()>>> = const { Cell::new(None) };
    }

    /// [`Level0Table::abandon_at`]'s hook of the test below: nothing where no step is set.
    pub(super) fn after_the_looks_drop() {
        if let Some(step) = AFTER_THE_LOOKS_DROP.take() {
            step();
        }
    }

    #[test]
    fn a_slot_is_issued_again_only_after_a_late_look_has_ended() {
        // H10 step 4, C.8: the owner requested the drop while the attempt ran, the helper published
        // it and its second look won `Done -> Dropped`. The owner sees the dropped slot, frees it,
        // issues it again, and the new attempt is done, all while the look has still to store its
        // effects: they must not reach the new attempt (`level0_model`'s
        // `LookClearsAfterTheFree`). The look waits here for an owner that comes past `free` too
        // early; one that waits for the look, as it must, lets the time pass.
        let table = Arc::new(Level0Table::new(4));
        let old = issued(&table, 0, int(0));
        let shell = table.claim(old, false).expect("claimed");
        table.request_drop(0, DropCause::Cancelled);
        assert!(!table.abandon(0, DropCause::Cancelled), "it still runs");
        table.complete(old, shell, int(7));
        let (dropped, seen) = std::sync::mpsc::channel();
        let (reused, by_then) = std::sync::mpsc::channel();
        let look = std::thread::spawn({
            let table = Arc::clone(&table);
            move || {
                AFTER_THE_LOOKS_DROP.set(Some(Box::new(move || {
                    dropped.send(()).unwrap();
                    let _ = by_then.recv_timeout(std::time::Duration::from_millis(200));
                })));
                table.abandon_at(old, DropCause::Cancelled)
            }
        });
        seen.recv().expect("the look won its drop");
        assert_eq!(table.state(0), Level0State::Dropped);
        assert!(table.free(0));
        let new = issued(&table, 0, int(0));
        let mut shell = table.claim(new, false).expect("claimed");
        shell.stack.push(int(9));
        table.complete(new, shell, int(8));
        let _ = reused.send(());
        assert!(look.join().expect("the look ended"));
        assert_eq!(table.drop_requested(0), None, "no drop of the new attempt");
        assert!(
            !lock(&table.slot(0).shell)
                .as_ref()
                .unwrap()
                .stack
                .is_empty(),
            "the new attempt's shell as its runner left it"
        );
        assert_eq!(table.resolve(0), Some(int(8)), "the new attempt's result");
        assert!(table.free(0));
    }

    #[test]
    fn a_full_table_has_no_free_slot_and_lists_its_live_slots_in_issue_order() {
        // C.2: a full table makes the send inline; C.6: resolution runs in issue order.
        let table = Level0Table::new(5);
        let refs: Vec<Level0Ref> = (0..LEVEL0_SLOTS as u8)
            .rev()
            .map(|slot| issued(&table, slot, int(0)))
            .collect();
        assert_eq!(table.free_slot(), None);
        assert_eq!(table.live(), LEVEL0_SLOTS as u8);
        let mut out = [0u8; LEVEL0_SLOTS];
        assert_eq!(table.live_slots_in_order(&mut out), LEVEL0_SLOTS);
        assert_eq!(out, [7, 6, 5, 4, 3, 2, 1, 0], "issue order, not slot order");
        // Resolve the attempt issued third (slot 5): it leaves the live list.
        let third = refs[2];
        let shell = table.claim(third, false).unwrap();
        table.complete(third, shell, int(3));
        assert_eq!(table.resolve(third.slot), Some(int(3)));
        assert_eq!(table.live_slots_in_order(&mut out), LEVEL0_SLOTS - 1);
        assert_eq!(out[..7], [7, 6, 4, 3, 2, 1, 0]);
        assert!(table.free(third.slot));
        assert_eq!(table.free_slot(), Some(5));
    }

    #[test]
    fn the_chain_vocabulary_is_declared_and_inert() {
        // ADR-028 B.2, D.5 (slice M9.0): an issue's segment layer and the table's frontier are
        // declared, 0 on a fresh table and a fresh issue, and nothing of the slot protocol reads
        // them: an issue, its claim, completion, resolution and free leave both as they were.
        let table = Level0Table::new(4);
        assert_eq!(table.frontier(), 0);
        assert_eq!(Level0Issue::default().layer, 0);
        let reference = issued(&table, 0, int(1));
        table.with_issue(0, |issue| assert_eq!(issue.layer, 0));
        let shell = table.claim(reference, false).unwrap();
        table.complete(reference, shell, int(2));
        assert_eq!(table.resolve(0), Some(int(2)));
        assert!(table.free(0));
        assert_eq!(table.frontier(), 0);
        table.set_frontier(3);
        assert_eq!(table.frontier(), 3);
        table.set_frontier(0);
        assert_eq!(table.frontier(), 0);
    }

    #[test]
    fn tracing_visits_the_temps_the_results_the_methods_and_the_shells() {
        // D.7: the owner's roots are the snapshots, the results and the shells in their slots.
        let table = Level0Table::new(9);
        let done = issued(&table, 0, int(10));
        let _issued = issued(&table, 1, int(11));
        let shell = table.claim(done, false).unwrap();
        table.complete(done, shell, int(12));
        let running = issued(&table, 2, int(13));
        let out_shell = table.claim(running, false).unwrap();
        // A shell's `Process` roots visit its `object` slot whatever it holds (`Oop::NULL` for a
        // shell, C.2); the collector passes a null word through, and so do these visitors.
        let mut visited = Vec::new();
        table.trace(mt_heap::Visit::Copy, &mut |oop: &mut Oop| {
            if oop.is_null() {
                return;
            }
            visited.push(*oop);
            // The collector forwards: every root is rewritten.
            *oop = Oop::small_integer(oop.small_integer_value().unwrap() + 100).unwrap();
        });
        // Three slots' temps (1, 2 each) and methods (99), one result (12), two shells' stacks
        // (10 and 11; the running shell's 13 is its worker's root, not the table's).
        let mut expected = vec![int(1), int(2), int(99), int(12), int(10)];
        expected.extend([int(1), int(2), int(99), int(11)]);
        expected.extend([int(1), int(2), int(99)]);
        assert_eq!(visited, expected);
        assert_eq!(table.resolve(0), Some(int(112)), "the result was forwarded");
        table.with_issue(1, |issue| {
            assert_eq!(issue.temps, vec![int(101), int(102)]);
            assert_eq!(issue.method, int(199));
        });
        assert_eq!(
            out_shell.stack,
            vec![int(13)],
            "untouched: a worker roots it"
        );
        table.hand_back(running, out_shell, Level0State::Preempted);
        let count = |table: &Level0Table| {
            let mut n = 0;
            table.trace(mt_heap::Visit::Read, &mut |oop: &mut Oop| {
                if !oop.is_null() {
                    n += 1;
                }
            });
            n
        };
        assert_eq!(
            count(&table),
            5 + 4 + 4,
            "slot 0's snapshot, result and shell, slot 1's and the handed-back slot 2's snapshot \
             and shell"
        );
        // A freed slot's kept shell holds no oop, and neither does its record.
        assert!(table.free(0));
        assert_eq!(count(&table), 4 + 4, "slot 0 traces nothing once free");
    }

    #[test]
    fn an_exhaustions_resources_and_marks_are_the_owners_per_table() {
        // ADR-028 F.1, F.2 (slice WS-L2.4): a free slot's rewind point is reserved before its
        // issue, so that the issue's snapshot fills reserved room; a refused reservation (past
        // the address space) leaves the slot as it was. The exhaustion's suppression names one
        // frame at a time — a second one replaces the first, so that the owner keeps one count of
        // `Process.level0_off` for it —, and the application check is armed once and taken once.
        let table = Level0Table::new(7);
        assert!(table.reserve_snapshot(0, 2, 3));
        table.with_issue(0, |issue| {
            assert!(issue.temps.capacity() >= 2 && issue.operands.capacity() >= 3);
        });
        let r = issued(&table, 0, int(5));
        table.with_issue(0, |issue| assert_eq!(issue.temps, vec![int(1), int(2)]));
        assert!(
            !table.reserve_snapshot(1, usize::MAX, 0),
            "no room past the address space"
        );
        assert_eq!(table.state(1), Level0State::Free);
        let (first, second) = (
            FrameRef {
                index: 2,
                generation: 9,
            },
            FrameRef {
                index: 3,
                generation: 11,
            },
        );
        assert_eq!(table.exhaustion_frame(), None);
        assert_eq!(
            table.set_exhaustion_frame(Some(first)),
            None,
            "imposed: one count"
        );
        assert_eq!(
            table.set_exhaustion_frame(Some(second)),
            Some(first),
            "moved: no count"
        );
        assert_eq!(table.exhaustion_frame(), Some(second));
        assert_eq!(
            table.set_exhaustion_frame(None),
            Some(second),
            "ended: its count lowered"
        );
        assert!(!table.application_check_armed());
        assert!(table.arm_application_check(), "armed: one count");
        assert!(!table.arm_application_check(), "armed already: no count");
        assert!(table.application_check_armed());
        assert!(table.take_application_check());
        assert!(!table.take_application_check(), "taken once");
        assert_eq!(r.slot, 0);
    }
}
