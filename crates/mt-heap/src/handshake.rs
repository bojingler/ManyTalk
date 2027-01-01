//! The safepoint handshake of ADR-002 (quiescence) and ADR-011 A.2 step 6: one [`WorkerSlot`]
//! per worker on its own cache line, whose `attention` word the dispatch loop polls and whose
//! `state` word *is* the acknowledgement of a world stop (the protocol the spike
//! `spikes/multi-worker-heap` measured: request → all parked in 1.4 µs across 16 workers).
//!
//! # Protocol (one round)
//!
//! 1. A requester (a worker whose allocation found the space above the GC threshold, an
//!    authority quiescence, an image save) takes the `leader` word by CAS; a loser parks like
//!    every other worker and re-evaluates afterwards.
//! 2. The leader bumps `epoch`, sets `ATTN_SAFEPOINT` on every other attached slot and waits
//!    until each is `PARKED` (the worker published its roots and parks) or `HELD` (the slot was
//!    `IDLE`, a managed wait with its roots already published; the leader takes it so it cannot
//!    wake mid-round). Workers spin at the safepoint (Evidence of ADR-011: parking costs 30–100×
//!    and has a millisecond tail) — after [`Backoff::SPINS`] looks they yield their thread between
//!    looks (see [`Backoff`]).
//! 3. The leader does its work — the collector traces every lent root set —, clears the
//!    attention bits, restores `HELD` slots to `IDLE`, stores `released = epoch`, wakes the
//!    stopped workers that sleep (below), waits until nobody is `PARKED` any more and drops
//!    leadership.
//!
//! # Whose turn it is (ADR-011 A.2 as amended)
//!
//! Nobody leads a second round while a worker waits that waited in the first. Whoever closes a round runs
//! on and may want the next one at once; where the machine has one processor to give, the worker that
//! waits runs only while the other waits for it, which is inside a round, and so it would never find the
//! lead free. A worker that waits says so in its slot, with the number of the last round when it began
//! ([`WorkerSlot::wait_to_lead`]); one that has led that round or a later one leaves it the turn
//! (`Heap::try_lead`). So each of the others leads once more at most. Two workers never leave each other
//! the turn: each would have begun to wait no later than the other last led, and a worker begins to wait
//! after it last led, so both would have led the same round. Where nobody waits this is one look at
//! [`Handshake::waiting`].
//!
//! # Sleeping through a long stop (slice WS-PF7; ADR-011 A.2, ADR-032 B.1 as amended)
//!
//! A stopped worker — `PARKED` in its safepoint's wait, or `HELD` in its managed wait's — spins
//! and yields for [`Backoff::SPINS`] + [`Backoff::YIELDS`] looks, then sleeps
//! ([`WorkerSlot::sleep`]): a collection lasts milliseconds, and yielding through it kept every
//! waiting worker's core in the kernel (WS-PF3: 286 s of 303 s of system time). The sleep raises
//! the slot's `sleeping` flag, fences, looks at its wait's condition again — the release, and a
//! seat offered in the job slot — and parks only when neither holds. Whoever makes the condition
//! true wakes it: [`Handshake::close`] after its release, every seat offer
//! ([`WorkerSlot::wake_for_seats`]) after its publish; each stores first, fences, then looks at
//! `sleeping` and unparks the slot's thread when it was raised, taking the flag down itself (the
//! wake's claim). **No wake is lost:** both sides store, fence (sequentially consistent) and then
//! load the other's word, so in the fences' total order either the waker's look comes after the
//! raise and sees it, or the sleeper's look comes after the store and does not park; an unpark
//! between the sleeper's look and its park leaves the thread's token, and the park returns at
//! once. The other ends of a stop need no wake: a retracted job only narrows the condition (the
//! woken worker finds no seat and sleeps again), and a panic inside the stop aborts the process
//! ([`or_abort_in_stop`]). The park's timeout, [`Backoff::BACKSTOP`], is a backstop only. The
//! sleeper parks only on the thread it registered as the slot's (it registers itself when the
//! handle moved), since that is the thread the wakers unpark. Two lost wakes of the release are
//! counted ([`WorkerSlot::sleep_counts`]' `timeout_wakes`; 0 in a healthy run): the release marks
//! each slot it passed (`woke`), so a sleeper that wakes with its flag still raised after that
//! mark was passed over and counts it; and a waker that claims a flag compares the thread it
//! unparks with the one the sleeper recorded (`sleeper`), counting a wake sent elsewhere — that
//! sleeper sleeps out its backstop. A seat offer's lost wake is not counted: the release ends that
//! sleep anyway and the copy never waits for a seat; `copy_tests`' offer test and the model's (O)
//! cover it.
//!
//! # The copy's seats (ADR-032 B; slice WS-R1P.1)
//!
//! A collection's copy offers seats to helpers through the heap's job slot (`crate::gc_par`): in
//! step 2 the leader of a collection first wakes the heap's parked copy threads its seats need
//! beyond the stopped workers, so that their wake overlaps the stop; in step 3 every stopped worker
//! looks at the job slot between its looks at `released` — a `PARKED` one in its safepoint's spin
//! (`Heap::park_if_requested`), a `HELD` one in its managed wait's spin
//! ([`WorkerSlot::wake_helping`], its thread unparked by the leader so that it does not sleep out
//! its idle slice) — and takes a seat when one is left, copying with the leader until the copy
//! ends; the copy never waits for a seat to be taken. A look without a job costs two relaxed loads of the slot's line, inside a stop
//! only: nothing on a mutator's path (A.1).
//!
//! # Lending roots
//!
//! A parked or idle worker *lends* its roots: a raw pointer to a `dyn Roots` that stays valid
//! because the lender blocks inside the lending call (`Heap::safepoint`, `Heap::idle`) until the
//! round is over, or — for an idle worker — until it has taken the pointer back under the slot's
//! mutex after waking. This is the one place outside the byte views where this crate uses
//! `unsafe` (ADR-007), and it is what lets the leader rewrite another worker's interpreter and
//! process in place without copying them.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::Roots;
use crate::gc::Visit;

/// Attention bit: a world stop is requested; the worker must reach a safepoint.
pub const ATTN_SAFEPOINT: u32 = 1;
/// Attention bit: the worker thread should leave its loop (set by the executor's shutdown; the
/// heap never sets it and never clears it).
pub const ATTN_STOP: u32 = 2;
/// Attention bit: a large stack of the running process has grown past the room that its quantum was
/// given (`mt_core::stack::growth_alarmed`; ADR-003's amendment "the bound of a process's stacks"). The
/// worker sets it for itself, the poll ends the quantum, and [`Heap::with_growth_alarm`] clears it.
///
/// [`Heap::with_growth_alarm`]: crate::Heap::with_growth_alarm
pub const ATTN_STACK: u32 = 4;
/// Attention bit: a worker waits for a stop in which no other is inside an operation
/// ([`Heap::stop_world_clean`]) and found one that was. The worker ends its quantum and stays at its
/// safepoint between two instructions ([`Heap::safepoint_between`]), which takes the bit down,
/// until that stop has come.
///
/// [`Heap::stop_world_clean`]: crate::Heap::stop_world_clean
/// [`Heap::safepoint_between`]: crate::Heap::safepoint_between
pub const ATTN_GATE: u32 = 8;

/// Running Smalltalk code (or anything else that may touch the heap): not acknowledged.
pub(crate) const RUNNING: u32 = 0;
/// At a safepoint with its roots lent, spinning until the round is released.
pub(crate) const PARKED: u32 = 1;
/// In a managed wait with its roots lent; a leader may take it to `HELD`.
pub(crate) const IDLE: u32 = 2;
/// Taken by the leader for the round; the worker spins before resuming from `IDLE`.
pub(crate) const HELD: u32 = 3;
/// No thread owns the slot (never attached, or its handle was dropped).
pub(crate) const DETACHED: u32 = 4;
/// The place at the gate of a worker that waits for a clean stop itself.
const ASKS: u64 = u64::MAX;

/// No requester holds leadership.
const NO_LEADER: u32 = u32::MAX;
/// The worker of a slot does not wait to lead.
pub(crate) const WAITS_NOT: u64 = u64::MAX;

/// The waits of a round (ADR-011 A.2): a round completes in about a microsecond (the spike's
/// 1.4 µs across 16 workers), so a waiter spins first — [`SPINS`](Backoff::SPINS) looks — and
/// then yields its thread between looks. On a machine with more runnable threads than cores the
/// thread a round waits for may be off its core, and every waiter spinning on its own keeps it
/// off: a test that stops the world for every claim timed out in an overloaded soak (M4's close,
/// 2026-10-19: over 10 s a seed, 0.05 s on a quiet machine). The idle loop and the versioned
/// cell's hold wait (`mt_authority`) yield the same way. A stopped worker's wait for the release,
/// which lasts the stop, sleeps after [`YIELDS`](Backoff::YIELDS) yields more
/// ([`snooze_or_sleep`](Backoff::snooze_or_sleep); slice WS-PF7, the module's documentation).
#[derive(Debug, Default)]
pub(crate) struct Backoff {
    looks: u32,
}

#[cfg(not(test))]
use std::thread::yield_now as give_the_processor_up;

#[cfg(test)]
thread_local! {
    /// What this thread does where it would yield, in a test that lets one thread run at a time.
    pub(crate) static YIELDS_TO: std::cell::RefCell<Option<Box<dyn Fn()>>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn lets_one_run_at_a_time() -> bool {
    YIELDS_TO.with(|to| to.borrow().is_some())
}

#[cfg(test)]
fn give_the_processor_up() {
    YIELDS_TO.with(|to| match &*to.borrow() {
        Some(to) => to(),
        None => std::thread::yield_now(),
    });
}

impl Backoff {
    /// Looks spent spinning before a waiter yields.
    pub(crate) const SPINS: u32 = 256;

    pub(crate) fn new() -> Backoff {
        Backoff { looks: 0 }
    }

    /// One more look: a spin hint while the budget lasts, a yield of the thread afterwards.
    pub(crate) fn snooze(&mut self) {
        if self.looks < Self::SPINS {
            self.looks += 1;
            std::hint::spin_loop();
        } else {
            give_the_processor_up();
        }
    }

    /// Yields of a stopped worker's wait after its spins, before it sleeps (slice WS-PF7; WS-PF3's
    /// prototype's count): 8 to 16 µs on macOS (RV-PF7), so a round's microsecond never sleeps,
    /// but a short stop does at times — 0.5 to 0.65 sleeps per quiescence round in the ordinary
    /// suite.
    pub(crate) const YIELDS: u32 = 64;

    /// The longest sleep of a stopped worker between two looks (slice WS-PF7): a backstop only,
    /// since the release and every seat offer wake a sleeper (the module's documentation). Long
    /// beside a stop's milliseconds, so that a long stop wakes its sleepers rarely; Windows rounds
    /// any timeout to its 15.6 ms tick (WS-AVW), which this exceeds anyway.
    pub(crate) const BACKSTOP: std::time::Duration = std::time::Duration::from_millis(50);

    /// One more look of a stopped worker's wait, which may last a whole stop (slice WS-PF7): a
    /// spin hint for [`SPINS`](Self::SPINS) looks, a yield for [`YIELDS`](Self::YIELDS) more,
    /// then `true` — the caller sleeps ([`WorkerSlot::sleep`]) — until [`reset`](Self::reset).
    pub(crate) fn snooze_or_sleep(&mut self) -> bool {
        if self.looks < Self::SPINS {
            self.looks += 1;
            std::hint::spin_loop();
            false
        } else if self.looks < Self::SPINS + Self::YIELDS {
            self.looks += 1;
            give_the_processor_up();
            false
        } else {
            true
        }
    }

    /// Back to spinning: the wait is over.
    pub(crate) fn reset(&mut self) {
        self.looks = 0;
    }
}

/// The stopped workers' sleeps through stops (slice WS-PF7; [`crate::SharedHeap::stop_sleeps`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StopSleeps {
    /// The sleeps of stopped workers so far, one per park: a worker that waited past its spins
    /// and yields for the release or a seat.
    pub sleeps: u64,
    /// The release's lost wakes, 0 in a healthy run, of two kinds: a sleep whose flag was still
    /// raised when it woke after the round's release had passed its slot (the release's look
    /// missed it), and a wake the release or a seat offer claimed but sent to a thread other than
    /// the sleeper's (the sleeper sleeps out the backstop). A seat offer that wakes no one is not
    /// counted (the release ends that sleep): 0 proves the release's wakes, not the offers'.
    pub timeout_wakes: u64,
}

/// Where a worker parks (§28.3; slice WS-LY1, ADR-011 A.2 as amended). A stop that gives objects
/// another shape needs every other worker [`Between`](Place::Between): a worker that parks inside an
/// operation may hold a length, a slot number or the place of a word in a local of Rust's, which no
/// root visit reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// Between two instructions of the process it runs, in a managed wait, or itself waiting for a
    /// clean stop, whose asker checks inside it what it prepared.
    Between,
    /// Anywhere else: waiting to lead a collection or a stop, or at a primitive's own safepoint.
    Inside,
}

/// What a round does besides stopping the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RoundKind {
    /// Nothing moves: authority quiescence, a diagnostic snapshot.
    Quiesce,
    /// A collection: every worker's TLAB is invalid afterwards.
    Collect,
}

impl RoundKind {
    /// The round's name in the stop's abort message ([`or_abort_in_stop`]).
    pub(crate) fn name(self) -> &'static str {
        match self {
            RoundKind::Quiesce => "a quiescence round",
            RoundKind::Collect => "a collection's round",
        }
    }
}

/// Runs `f`, the part of a round its leader runs between the round's open and its close, and
/// **aborts the process when it panics while `stopped` other workers wait for the release**
/// (slice WS-K88; ADR-032 A.3's policy, which `gc_par::or_abort` and `compact::or_abort` hold over
/// a copy's and a compaction's helpers, made the whole stop's). A parked worker spins until the
/// round is released and a held one until it is handed back (step 3 above); an unwinding leader
/// gives neither, so its panic would leave every other worker spinning — the session's drop then
/// joins them for ever (WS-AVL: every seeded defect of the region verifier at 4, 15 and 127
/// workers named its fault and hung) — and a collection's half-made heap cannot be handed back
/// either. The message names the panic (the panic hook has printed it and its place already), by
/// a write that cannot panic. A leader alone (`stopped` 0: the reference executor, one worker, a
/// count-up's scratch heap) unwinds as before: nothing waits for it, and the heap's tests read
/// their checks' panics so (`copy_tests`, `compact_tests`, `slide_tests`).
///
/// It is not the JIT's `extern "C"` helpers that decide it any more: a panic unwinding into one
/// aborted the process with "panic in a function that cannot unwind" wherever the JIT compiles
/// (macOS on arm64, Windows and Linux on x86-64), the doit's collection being a helper's send, and unwound
/// into the hang elsewhere (`--jit off`); the leader's frame is inside the helper's, so this
/// abort comes first on every platform.
pub(crate) fn or_abort_in_stop<R>(
    leader: u32,
    kind: RoundKind,
    stopped: usize,
    f: impl FnOnce() -> R,
) -> R {
    if stopped == 0 {
        return f();
    }
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(payload) => {
            let message = payload
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
                .unwrap_or("a panic without a message");
            abort_in_stop(leader, kind.name(), stopped, Some(message))
        }
    }
}

/// The stop's abort ([`or_abort_in_stop`]; [`Heap::stop_world`](crate::Heap::stop_world)'s drop):
/// one line on standard error naming the leader, the stop, the workers it holds and the panic's
/// message where it is known, by a write that cannot panic (`eprintln!` panics on a closed
/// standard error, which would unwind into the hang again), then the abort.
pub(crate) fn abort_in_stop(leader: u32, what: &str, stopped: usize, message: Option<&str>) -> ! {
    use std::io::Write;
    let message = message.map_or_else(String::new, |m| format!(": {m}"));
    let _ = writeln!(
        std::io::stderr(),
        "mt-heap: worker {leader} panicked inside {what}, {stopped} other worker{} stopped{message}; \
         they wait for a release the unwinding would never give, so the process aborts (slice \
         WS-K88, ADR-032 A.3's policy)",
        if stopped == 1 { "" } else { "s" }
    );
    std::process::abort();
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The lent root set of a parked or idle worker (see the module documentation).
struct Lent(Option<*mut (dyn Roots + 'static)>);

// SAFETY: the pointer is only ever dereferenced by the leader of a round while the lending
// thread blocks inside the call that published it (the lender clears it before that call
// returns), so the referent is never accessed from two threads at once.
unsafe impl Send for Lent {}

/// Per-worker shared state on its own cache line: the word the dispatch loop polls, the
/// handshake state, the lent roots, the published hash-stream state.
#[repr(align(128))]
pub struct WorkerSlot {
    id: u32,
    attention: AtomicU32,
    state: AtomicU32,
    /// Whether the worker parked or waits [`Place::Between`]: stored before `state`, whose release
    /// publishes it to the leader that reads `state`.
    between: AtomicBool,
    /// Where the worker stands at the gate ([`ATTN_GATE`]): one more than the openings there were when
    /// it came ([`Handshake::openings`]); [`ASKS`] where it waits for a clean stop itself, else 0.
    at_gate: AtomicU64,
    /// The last round when the worker began to wait for the lead, or [`WAITS_NOT`].
    waits_since: AtomicU64,
    lent: Mutex<Lent>,
    hash_state: AtomicU64,
    attached: AtomicBool,
    /// The thread that waits in the slot's managed waits (ADR-032 A.1, B.1): registered when a
    /// handle attaches and again when it moves to another thread ([`WorkerSlot::register_thread`]),
    /// never per idle entry; a collection's leader unparks it while it holds the slot.
    idle_thread: Mutex<Option<std::thread::Thread>>,
    /// Raised while the slot's thread sleeps in a stopped worker's wait ([`WorkerSlot::sleep`];
    /// slice WS-PF7); a waker takes it down when it unparks the thread (its claim).
    sleeping: AtomicBool,
    /// The last round whose release looked at `sleeping` here ([`Handshake::close`]): a sleeper
    /// that wakes with its flag still raised after its round's mark was passed over.
    woke: AtomicU64,
    /// The slot's sleeps so far ([`WorkerSlot::sleep_counts`]), written by its thread alone.
    sleeps: AtomicU64,
    /// The slot's lost wakes ([`StopSleeps::timeout_wakes`]): counted by its thread for a flag
    /// still raised after the release passed, by a waker for a wake sent to another thread.
    timeout_wakes: AtomicU64,
    /// The thread that raised `sleeping` last, recorded before it raises it: a waker that claims
    /// the flag checks that the registered thread it unparks is this one.
    sleeper: Mutex<Option<std::thread::ThreadId>>,
    /// The tests' backstop in milliseconds, 0 for [`Backoff::BACKSTOP`] (slice WS-PF7: the offer
    /// test leaves its sleeper no timeout to fall back on).
    #[cfg(test)]
    pub(crate) backstop_ms: AtomicU64,
    /// The bypass test's log of this worker (ADR-033 B.4, B.8; the test build `barrier-verify`,
    /// never shipped): allocated at attach, appended by the slot's registered thread alone.
    #[cfg(feature = "barrier-verify")]
    pub(crate) verify: std::sync::OnceLock<crate::barrier_verify::Log>,
}

impl std::fmt::Debug for WorkerSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkerSlot")
            .field("id", &self.id)
            .field("attention", &self.attention.load(Ordering::Relaxed))
            .field("state", &self.state.load(Ordering::Relaxed))
            .finish()
    }
}

impl WorkerSlot {
    pub(crate) fn new(id: u32) -> WorkerSlot {
        let slot = WorkerSlot {
            id,
            attention: AtomicU32::new(0),
            state: AtomicU32::new(DETACHED),
            between: AtomicBool::new(false),
            at_gate: AtomicU64::new(0),
            waits_since: AtomicU64::new(WAITS_NOT),
            lent: Mutex::new(Lent(None)),
            hash_state: AtomicU64::new(0),
            attached: AtomicBool::new(false),
            idle_thread: Mutex::new(None),
            sleeping: AtomicBool::new(false),
            woke: AtomicU64::new(0),
            sleeps: AtomicU64::new(0),
            timeout_wakes: AtomicU64::new(0),
            sleeper: Mutex::new(None),
            #[cfg(test)]
            backstop_ms: AtomicU64::new(0),
            #[cfg(feature = "barrier-verify")]
            verify: std::sync::OnceLock::new(),
        };
        // A std mutex initialises lazily on first use; the first lock must not be inside a
        // settlement (which allocates nothing) or a world stop.
        drop(lock(&slot.lent));
        drop(lock(&slot.idle_thread));
        drop(lock(&slot.sleeper));
        slot
    }

    /// The worker index.
    pub fn id(&self) -> u32 {
        self.id
    }

    /// The slot's worker waits to lead, since the round `since`, until
    /// [`wait_no_more`](Self::wait_no_more). It tries again and again meanwhile and parks through the
    /// rounds of others, who leave it the turn.
    pub(crate) fn wait_to_lead(&self, handshake: &Handshake, since: u64) {
        self.waits_since.store(since, Ordering::Release);
        handshake.waiting.fetch_add(1, Ordering::AcqRel);
    }

    /// Takes [`wait_to_lead`](Self::wait_to_lead) back.
    pub(crate) fn wait_no_more(&self, handshake: &Handshake) {
        self.waits_since.store(WAITS_NOT, Ordering::Release);
        handshake.waiting.fetch_sub(1, Ordering::AcqRel);
    }

    /// Whether a worker has the slot and is at no safepoint and in no managed wait.
    pub(crate) fn is_running(&self) -> bool {
        self.is_attached() && self.state.load(Ordering::Acquire) == RUNNING
    }

    /// Since which round the slot's worker waits to lead, or [`WAITS_NOT`].
    pub(crate) fn waits_since(&self) -> u64 {
        self.waits_since.load(Ordering::Acquire)
    }

    /// The attention word (one relaxed load: the poll of the dispatch loop).
    #[inline]
    pub fn attention(&self) -> u32 {
        self.attention.load(Ordering::Relaxed)
    }

    /// The attention word itself, whose address the JIT's compiled code polls (ADR-036 B.3;
    /// [`crate::JitView`]).
    pub(crate) fn attention_word(&self) -> &AtomicU32 {
        &self.attention
    }

    /// Asks the worker thread to leave its loop (`ATTN_STOP`); the heap ignores the bit.
    pub fn request_stop(&self) {
        self.attention.fetch_or(ATTN_STOP, Ordering::Release);
    }

    /// Whether `ATTN_STOP` is set.
    pub fn stop_requested(&self) -> bool {
        self.attention.load(Ordering::Acquire) & ATTN_STOP != 0
    }

    /// Whether a thread owns the slot.
    pub fn is_attached(&self) -> bool {
        self.attached.load(Ordering::Acquire)
    }

    pub(crate) fn attach(&self) -> bool {
        if self
            .attached
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return false;
        }
        self.state.store(RUNNING, Ordering::Release);
        true
    }

    /// Leaves the running set for good: the slot no longer takes part in rounds.
    pub(crate) fn detach(&self, hash_state: u64) {
        self.hash_state.store(hash_state, Ordering::Release);
        self.state.store(DETACHED, Ordering::Release);
        self.attached.store(false, Ordering::Release);
    }

    #[cfg(test)]
    pub(crate) fn state(&self) -> u32 {
        self.state.load(Ordering::Acquire)
    }

    /// The hash-stream state the worker published at its last safepoint (image save reads
    /// every worker's while the world is stopped).
    pub(crate) fn published_hash_state(&self) -> u64 {
        self.hash_state.load(Ordering::Acquire)
    }

    /// Publishes roots and parks at `place`: state `PARKED` (the acknowledgement); the worker then
    /// spins on `released`.
    pub(crate) fn park(&self, roots: &mut dyn Roots, hash_state: u64, place: Place) {
        self.lend(roots);
        self.hash_state.store(hash_state, Ordering::Relaxed);
        self.between
            .store(place == Place::Between, Ordering::Relaxed);
        self.state.store(PARKED, Ordering::Release);
    }

    /// Publishes roots and enters a managed wait: state `IDLE`, [`Place::Between`].
    pub(crate) fn go_idle(&self, roots: &mut dyn Roots, hash_state: u64) {
        self.lend(roots);
        self.hash_state.store(hash_state, Ordering::Relaxed);
        self.between.store(true, Ordering::Relaxed);
        self.state.store(IDLE, Ordering::Release);
    }

    /// Whether the worker, parked or held, stands [`Place::Between`]; a slot without a worker does.
    pub(crate) fn is_between(&self) -> bool {
        self.state.load(Ordering::Acquire) == DETACHED || self.between.load(Ordering::Relaxed)
    }

    /// Asks the worker to stay at its next place between two instructions ([`ATTN_GATE`]). One in a
    /// managed wait stands at such a place already, and comes to the gate when it goes on.
    pub(crate) fn send_to_the_gate(&self) {
        if self.attention.load(Ordering::Relaxed) & ATTN_GATE == 0 {
            self.attention.fetch_or(ATTN_GATE, Ordering::Release);
        }
    }

    /// The worker stands between two instructions, and begins no other before an opening after the
    /// first `openings`.
    pub(crate) fn come_to_the_gate(&self, openings: u64) {
        self.at_gate.store(openings + 1, Ordering::Release);
    }

    /// The worker waits for a clean stop, and begins no instruction whatever is opened.
    pub(crate) fn asks_at_the_gate(&self) {
        self.at_gate.store(ASKS, Ordering::Release);
    }

    /// Goes on, or asks for a clean stop no more.
    pub(crate) fn leave_the_gate(&self) {
        self.at_gate.store(0, Ordering::Release);
        self.attention.fetch_and(!ATTN_GATE, Ordering::AcqRel);
    }

    /// Whether a round would find the worker between two instructions: at the gate, in a managed
    /// wait, or no worker at all. One that came before the last of `openings` is about to go on,
    /// whether it has noticed or not.
    pub(crate) fn is_at_the_gate(&self, openings: u64) -> bool {
        let at_gate = self.at_gate.load(Ordering::Acquire);
        at_gate == ASKS
            || at_gate == openings + 1
            || matches!(self.state.load(Ordering::Acquire), IDLE | HELD | DETACHED)
    }

    /// Leaves `PARKED` after the release: takes the roots back, state `RUNNING`.
    pub(crate) fn unpark(&self) {
        self.unlend();
        self.state.store(RUNNING, Ordering::Release);
    }

    /// Leaves `IDLE`: waits while a leader holds the slot (`HELD`), then `RUNNING` and the
    /// roots are taken back. The heap's managed wait calls
    /// [`wake_helping`](Self::wake_helping); this form is the tests'.
    #[cfg(test)]
    pub(crate) fn wake(&self, handshake: &Handshake) {
        self.wake_helping(handshake, || false, || false);
    }

    /// Leaves `IDLE` as `wake` does, calling `help` between its looks while a leader
    /// holds the slot (ADR-032 B.1: the held worker takes a seat of the round's copy); `help`
    /// answers whether it did anything, `offered` whether a seat is offered now (the sleep's
    /// second look; slice WS-PF7). A hold that lasts sleeps ([`sleep`](Self::sleep)) until the
    /// release or a seat offer wakes it.
    pub(crate) fn wake_helping(
        &self,
        handshake: &Handshake,
        mut help: impl FnMut() -> bool,
        offered: impl Fn() -> bool,
    ) {
        let mut backoff = Backoff::new();
        while self
            .state
            .compare_exchange(IDLE, RUNNING, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            if help() {
                backoff.reset();
            } else if backoff.snooze_or_sleep() {
                // The round that holds the slot is the epoch read after `HELD` (its open bumped the
                // epoch before its CAS took the slot) or a later one, never an earlier one.
                self.sleep(|| {
                    (self.state.load(Ordering::SeqCst) == HELD && !offered())
                        .then(|| handshake.epoch.load(Ordering::SeqCst))
                });
            }
        }
        self.unlend();
    }

    /// One sleep of a stopped worker's wait (slice WS-PF7; the module's documentation): raises
    /// `sleeping`, fences, and parks for at most [`Backoff::BACKSTOP`] when `wait` — the wait's
    /// condition looked at again — still answers the round it waits for; takes the flag down
    /// after. A wake that leaves the flag raised once the round's release passed the slot is
    /// counted as a timeout's (a lost wake); the sleeping thread is recorded first, so that a
    /// waker can count a wake it sends elsewhere. Inside a settlement zone it yields instead.
    pub(crate) fn sleep(&self, wait: impl Fn() -> Option<u64>) {
        // Whom it waits for could not run beside a thread that sleeps.
        #[cfg(test)]
        if lets_one_run_at_a_time() {
            give_the_processor_up();
            return;
        }
        // `thread::current` may allocate on a thread's first call, which a settlement refuses.
        if mt_core::no_alloc::is_active() {
            std::thread::yield_now();
            return;
        }
        {
            // The wakers unpark the registered thread; a handle that moved without registering
            // registers here, once per move.
            let me = std::thread::current();
            let mut registered = lock(&self.idle_thread);
            *lock(&self.sleeper) = Some(me.id());
            if registered.as_ref().map(std::thread::Thread::id) != Some(me.id()) {
                *registered = Some(me);
            }
        }
        #[cfg(test)]
        let backstop = match self.backstop_ms.load(Ordering::Relaxed) {
            0 => Backoff::BACKSTOP,
            ms => std::time::Duration::from_millis(ms),
        };
        #[cfg(not(test))]
        let backstop = Backoff::BACKSTOP;
        self.sleeping.store(true, Ordering::SeqCst);
        std::sync::atomic::fence(Ordering::SeqCst);
        if let Some(epoch) = wait() {
            self.sleeps.fetch_add(1, Ordering::Relaxed);
            std::thread::park_timeout(backstop);
            // The release marks `woke` after its look at `sleeping`: the mark read, a flag still
            // raised means the look found it down, which the fences above rule out — a lost wake.
            if self.woke.load(Ordering::Acquire) >= epoch && self.sleeping.load(Ordering::SeqCst) {
                self.timeout_wakes.fetch_add(1, Ordering::Relaxed);
            }
        }
        self.sleeping.store(false, Ordering::Release);
    }

    /// A waker's look at the slot, after it stored what the sleeper waits for and fenced: takes a
    /// raised `sleeping` down and unparks the slot's registered thread (slice WS-PF7), counting a
    /// lost wake when that is not the thread that raised the flag (its record came before the
    /// raise, which the claim's swap read).
    fn wake_if_sleeping(&self) {
        if self.sleeping.load(Ordering::SeqCst) && self.sleeping.swap(false, Ordering::SeqCst) {
            let sleeper = *lock(&self.sleeper);
            let registered = lock(&self.idle_thread);
            if registered.as_ref().map(std::thread::Thread::id) != sleeper || sleeper.is_none() {
                self.timeout_wakes.fetch_add(1, Ordering::Relaxed);
            }
            if let Some(thread) = registered.as_ref() {
                thread.unpark();
            }
        }
    }

    /// The slot's sleeps so far and its lost wakes ([`StopSleeps::timeout_wakes`]; slice WS-PF7):
    /// `(sleeps, timeout_wakes)`.
    pub(crate) fn sleep_counts(&self) -> (u64, u64) {
        (
            self.sleeps.load(Ordering::Relaxed),
            self.timeout_wakes.load(Ordering::Relaxed),
        )
    }

    /// Registers the calling thread as the one that waits in the slot's managed waits (ADR-032
    /// A.1: once per attach and per move of its handle, never per idle entry).
    pub(crate) fn register_thread(&self) {
        *lock(&self.idle_thread) = Some(std::thread::current());
    }

    /// A seat offer's wake, after the job's publish (ADR-032 B.1 as amended by slice WS-PF7): a
    /// stopped worker asleep in its wait ([`sleep`](Self::sleep)), parked or held, is unparked and
    /// its flag taken down; otherwise the slot's registered thread is unparked when the leader
    /// holds the slot, so that its managed wait's park returns early, as a timeout would, and comes
    /// back to [`wake_helping`](Self::wake_helping), which joins the copy. The fence orders the
    /// publish's stores before the look at `sleeping` (the module's documentation).
    pub(crate) fn wake_for_seats(&self) {
        std::sync::atomic::fence(Ordering::SeqCst);
        if self.sleeping.load(Ordering::SeqCst) {
            self.wake_if_sleeping();
        } else if self.state.load(Ordering::Acquire) == HELD
            && let Some(thread) = lock(&self.idle_thread).as_ref()
        {
            thread.unpark();
        }
    }

    fn lend(&self, roots: &mut dyn Roots) {
        let ptr: *mut dyn Roots = roots;
        // SAFETY: only the lifetime bound of the trait object changes; the fat pointer's layout
        // is identical. The lifetime is honoured by the protocol: the lender clears the pointer
        // (`unlend`) before the borrow it was made from ends (see the module documentation).
        let ptr: *mut (dyn Roots + 'static) = unsafe { std::mem::transmute(ptr) };
        lock(&self.lent).0 = Some(ptr);
    }

    fn unlend(&self) {
        lock(&self.lent).0 = None;
    }

    /// The leader traces the lent roots of a `PARKED` or `HELD` slot as `visit` (ADR-034 A.5: a
    /// compaction traces them twice in its stop, and its test builds a third time).
    pub(crate) fn trace_lent(&self, visit: Visit, visitor: &mut dyn FnMut(&mut mt_core::Oop)) {
        self.with_lent(&mut |roots| roots.trace(visit, visitor));
    }

    /// The leader of a stop looks at the lent roots of a `PARKED` or `HELD` slot.
    pub(crate) fn with_lent(&self, see: &mut dyn FnMut(&mut dyn Roots)) {
        let guard = lock(&self.lent);
        if let Some(ptr) = guard.0 {
            // SAFETY: the slot is `PARKED` or `HELD`, so the lending thread is blocked inside the
            // call that published `ptr` and the referent is reachable from no other thread;
            // the leader is the only one dereferencing it, and it does so while holding the
            // slot's lock, which `unlend` also takes.
            see(unsafe { &mut *ptr });
        }
    }
}

/// The three heap-level words of the protocol.
pub(crate) struct Handshake {
    leader: AtomicU32,
    /// How many workers wait to lead ([`WorkerSlot::wait_to_lead`]).
    waiting: AtomicU32,
    epoch: AtomicU64,
    released: AtomicU64,
    /// How many workers wait for a clean stop after a round in vain: what keeps others at the gate.
    asking: AtomicU32,
    /// How often the gate was opened for a step ([`Handshake::open_the_gate`]).
    openings: AtomicU64,
    kind: AtomicU32,
    /// The tests' lost wake (slice WS-PF7): the release looks at no `sleeping` flag.
    #[cfg(test)]
    pub(crate) skip_wakes: AtomicBool,
}

impl Handshake {
    pub(crate) fn new() -> Handshake {
        Handshake {
            leader: AtomicU32::new(NO_LEADER),
            waiting: AtomicU32::new(0),
            epoch: AtomicU64::new(0),
            released: AtomicU64::new(0),
            asking: AtomicU32::new(0),
            openings: AtomicU64::new(0),
            kind: AtomicU32::new(0),
            #[cfg(test)]
            skip_wakes: AtomicBool::new(false),
        }
    }

    /// Rounds requested so far.
    pub(crate) fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::Acquire)
    }

    /// [`Handshake::epoch`] read with `Relaxed`, for a running worker's check that no round opened
    /// since it read a place ([`crate::BytesAt`]; slice WS-T0). Objects move only while every
    /// other worker is parked or held, and a worker runs again only after it acquired the leader's
    /// stores of the round's close — `HELD` back to `IDLE`, or `released` —, which follow its
    /// bump of the epoch: the bump happens before the worker's next load, so the plain load sees
    /// it. A leader bumped it itself. A stale read while the worker runs is harmless: nothing has
    /// moved while it runs.
    #[inline(always)]
    pub(crate) fn epoch_relaxed(&self) -> u64 {
        self.epoch.load(Ordering::Relaxed)
    }

    /// The last round released, read with `Relaxed`: below [`Handshake::epoch_relaxed`] while a
    /// round is open — a worker may still run between the round's opening and its own park, and a
    /// place it reads then may move before it runs again, so it keeps none (slice WS-T0).
    #[inline(always)]
    pub(crate) fn released_relaxed(&self) -> u64 {
        self.released.load(Ordering::Relaxed)
    }

    /// Whether a round is open (requested and not yet released).
    pub(crate) fn in_progress(&self) -> bool {
        self.released.load(Ordering::Acquire) < self.epoch.load(Ordering::Acquire)
    }

    /// Who leads, if anybody does.
    pub(crate) fn leader(&self) -> Option<u32> {
        Some(self.leader.load(Ordering::Acquire)).filter(|&leader| leader != NO_LEADER)
    }

    /// Whether a worker waits to lead.
    #[inline]
    pub(crate) fn is_waited_for(&self) -> bool {
        self.waiting.load(Ordering::Acquire) > 0
    }

    /// Takes leadership for `me`; `false` when another requester leads. `Heap::try_lead` asks first
    /// whose turn it is.
    pub(crate) fn try_lead(&self, me: u32) -> bool {
        self.leader
            .compare_exchange(NO_LEADER, me, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    /// Opens the round: a new epoch, then the attention bit of every other attached slot.
    /// Answers the epoch and the slots the leader must wait for.
    pub(crate) fn open<'s>(
        &self,
        me: u32,
        kind: RoundKind,
        slots: &'s [std::sync::Arc<WorkerSlot>],
    ) -> (u64, Vec<&'s WorkerSlot>) {
        self.kind.store(kind as u32, Ordering::Release);
        let epoch = self.epoch.fetch_add(1, Ordering::AcqRel) + 1;
        let others: Vec<&WorkerSlot> = slots
            .iter()
            .map(|s| &**s)
            .filter(|s| s.id != me && s.is_attached())
            .collect();
        for s in &others {
            s.attention.fetch_or(ATTN_SAFEPOINT, Ordering::Release);
        }
        (epoch, others)
    }

    /// Waits until every slot in `others` is parked or held (an idle slot is taken by CAS).
    pub(crate) fn wait_parked(&self, others: &[&WorkerSlot]) {
        let mut backoff = Backoff::new();
        for s in others {
            loop {
                match s.state.load(Ordering::Acquire) {
                    PARKED | HELD | DETACHED => break,
                    IDLE => {
                        if s.state
                            .compare_exchange(IDLE, HELD, Ordering::AcqRel, Ordering::Acquire)
                            .is_ok()
                        {
                            break;
                        }
                    }
                    _ => backoff.snooze(),
                }
            }
        }
    }

    /// Closes the round: attention bits cleared, held slots back to idle, `released` stored,
    /// the sleepers woken one after another — a fence, then each slot's `sleeping` looked at and
    /// its `woke` marked (slice WS-PF7; the module's documentation) —, then waits until no slot
    /// is parked any more and drops leadership.
    pub(crate) fn close(&self, epoch: u64, others: &[&WorkerSlot]) {
        for s in others {
            s.attention.fetch_and(!ATTN_SAFEPOINT, Ordering::Release);
            let _ = s
                .state
                .compare_exchange(HELD, IDLE, Ordering::AcqRel, Ordering::Acquire);
        }
        self.released.store(epoch, Ordering::Release);
        std::sync::atomic::fence(Ordering::SeqCst);
        #[cfg(test)]
        let skip = self.skip_wakes.load(Ordering::Relaxed);
        #[cfg(not(test))]
        let skip = false;
        for s in others {
            if !skip {
                s.wake_if_sleeping();
            }
            s.woke.store(epoch, Ordering::Release);
        }
        let mut backoff = Backoff::new();
        for s in others {
            while s.state.load(Ordering::Acquire) == PARKED {
                backoff.snooze();
            }
        }
        self.leader.store(NO_LEADER, Ordering::Release);
    }

    /// One more worker waits for a clean stop; [`has_got`](Self::has_got) takes it back.
    pub(crate) fn asks(&self) {
        self.asking.fetch_add(1, Ordering::AcqRel);
    }

    /// The worker has its stop, or gave up by a panic.
    pub(crate) fn has_got(&self) {
        self.asking.fetch_sub(1, Ordering::AcqRel);
    }

    /// Lets every worker at the gate go on for a step.
    pub(crate) fn open_the_gate(&self) {
        self.openings.fetch_add(1, Ordering::AcqRel);
    }

    /// How often that was so far: a worker at the gate goes on when it changes.
    pub(crate) fn openings(&self) -> u64 {
        self.openings.load(Ordering::Acquire)
    }

    /// Whether a worker waits for a clean stop after a round in vain.
    pub(crate) fn is_asked(&self) -> bool {
        self.asking.load(Ordering::Acquire) > 0
    }

    /// Worker side: whether the round `epoch` has been released.
    pub(crate) fn released(&self, epoch: u64) -> bool {
        self.released.load(Ordering::Acquire) >= epoch
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RootSet;
    use mt_core::Oop;
    use std::sync::Arc;

    #[test]
    fn slot_states_follow_the_protocol() {
        let slot = WorkerSlot::new(3);
        assert_eq!(slot.id(), 3);
        assert!(!slot.is_attached() && slot.state() == DETACHED);
        assert!(slot.attach() && !slot.attach(), "attached once");
        assert_eq!(slot.state(), RUNNING);
        let mut roots = RootSet::new();
        roots.push(Oop::from_raw(0x1000));
        slot.park(&mut roots, 7, Place::Inside);
        assert_eq!(slot.state(), PARKED);
        assert_eq!(slot.published_hash_state(), 7);
        let mut seen = Vec::new();
        slot.trace_lent(Visit::Copy, &mut |o| seen.push(*o));
        assert_eq!(seen, vec![Oop::from_raw(0x1000)]);
        slot.unpark();
        assert_eq!(slot.state(), RUNNING);
        seen.clear();
        slot.trace_lent(Visit::Copy, &mut |o| seen.push(*o));
        assert!(seen.is_empty(), "nothing lent after unpark");
        slot.go_idle(&mut roots, 8);
        assert_eq!(slot.state(), IDLE);
        slot.wake(&Handshake::new());
        assert_eq!(slot.state(), RUNNING);
        slot.request_stop();
        assert!(slot.stop_requested() && slot.attention() & ATTN_STOP != 0);
        slot.detach(9);
        assert_eq!((slot.state(), slot.published_hash_state()), (DETACHED, 9));
        assert!(format!("{slot:?}").contains("WorkerSlot"));
    }

    #[test]
    fn a_round_waits_for_parked_and_takes_idle_slots() {
        let slots: Vec<Arc<WorkerSlot>> = (0..3).map(|i| Arc::new(WorkerSlot::new(i))).collect();
        for s in &slots {
            s.attach();
        }
        let hs = Handshake::new();
        assert!(hs.try_lead(0) && !hs.try_lead(1));
        let (epoch, others) = hs.open(0, RoundKind::Collect, &slots);
        assert_eq!((epoch, others.len()), (1, 2));
        assert!(hs.in_progress());
        assert!(others.iter().all(|s| s.attention() & ATTN_SAFEPOINT != 0));
        let mut r1 = RootSet::new();
        let mut r2 = RootSet::new();
        slots[1].park(&mut r1, 1, Place::Inside);
        slots[2].go_idle(&mut r2, 2);
        hs.wait_parked(&others);
        assert_eq!((slots[1].state(), slots[2].state()), (PARKED, HELD));
        assert!(!hs.released(epoch));
        // Release on another thread while worker 1 spins on `released`.
        let hs = Arc::new(hs);
        let waiter = {
            let (hs, slot) = (Arc::clone(&hs), Arc::clone(&slots[1]));
            std::thread::spawn(move || {
                while !hs.released(1) {
                    std::hint::spin_loop();
                }
                slot.unpark();
            })
        };
        hs.close(epoch, &others);
        waiter.join().unwrap();
        assert_eq!((slots[1].state(), slots[2].state()), (RUNNING, IDLE));
        assert!(!hs.in_progress() && hs.try_lead(2));
        assert_eq!(hs.epoch(), 1);
        slots[2].wake(&hs);
        assert_eq!(slots[2].state(), RUNNING);
    }
}
