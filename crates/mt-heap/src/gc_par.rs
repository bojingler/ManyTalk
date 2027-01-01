//! **The collector's copy** (ADR-032 A, B, C; slice WS-R1P.1, built from the prototype of slice
//! WS-P8.5): the stop-the-world semispace copy of `crate::gc`, run by the stopped workers and the
//! parked copy threads in the same stop. One collector: the same world stop, the same roots, the
//! same weak policy, ephemerons' fixpoint and symbol table, the same chunk partition of the
//! to-space; no barrier, no layout of its own, nothing on a mutator's path (A.1). Its one-thread
//! setting, the same code with no helpers, copies when the machine or the heap gives it no help,
//! saves the image and relocates it at load (A.2, C.4). `crate::copier::Copier`, the serial copy
//! this replaced, is compiled for the tests alone, the oracle this copy is checked against (A.2;
//! `HeapConfig::copy_threads` 0): since slice WS-R1P.2 this copy is the shipped one on every
//! platform, Windows' reservation arm — `cfg(all(windows, not(feature = "zeroed-semispaces")))` —
//! included (F item 4; see **Views** below).
//!
//! **Who copies** (B). A collection copies with k threads, `HeapConfig::copy_threads` (the
//! session's `--gc-threads`, ADR-032 D.6's default until the count-up of slice WS-R1P.4): the
//! leader and up to k − 1 helpers, who take the seats of the collection's `Job` through the
//! heap's [`JobSlot`]. The stopped workers take them first — a parked one from its safepoint's
//! spin (`Heap::park_if_requested`), a held idle one from its managed wait (`Heap::idle`), whose
//! thread the leader unparks so that it does not sleep out its idle slice (B.1) —, then the copy
//! threads ([`CopyThreads`], B.2): at most k − 1 threads of the heap's own, created lazily and
//! never inside a pause (B.4), parked between collections, woken by the leader when it opens a
//! collection's round — as many as the seats the stopped workers leave — so that the wake
//! overlaps the stop, joined when the heap is dropped. They touch no Smalltalk state and serve
//! both executors: under the reference executor they are the copy's only helpers (B.5). The copy
//! never waits for a seat to be taken (B.3).
//!
//! **Forwarding** (A.3). An object is copied once: a thread claims it by a compare-and-swap of its
//! from-space H0 to `BUSY`, copies it, then stores the forwarding header (release). A thread
//! that meets `BUSY` waits for the forwarding header and takes the winner's copy; one that meets
//! a forwarding header takes it at once. A key deferred ephemerons wait on is released by the
//! claim's winner alone, the index under a lock (ADR-023 D.1).
//!
//! **Space** (A.4). Committed objects go into copy chunks of the thread's own, carved off the
//! to-space's bump pointer by its compare-and-swap; a thread's chunk is the serial copy chunk over
//! the thread count, grown with the last live heap ([`lane_chunk_words`]). An object of an
//! attempt's label goes into that label's one open chunk, shared by the threads (`LabelSlot`):
//! its words are taken by a compare-and-swap of the chunk's top, a full chunk is replaced under the
//! label's mutex, so that a label's chunks and address ranges stay as few as the serial copy's
//! (A.1 item 4). At the end the threads' and the labels' chunks, each list ascending, are merged
//! into the chunk table (`merge_chunks`), so the to-space stays a partition of chunks.
//!
//! **Batch claims** (A.4 as amended by slice WS-R1P.10). One compare-and-swap of a label's word per
//! object made that word the copy's bottleneck once a label is large: with one attempt's graph of
//! 128 MiB open at the collection, the threads tried it 1.0, 2.9, 4.5 and 9.3 times per object at
//! 1, 4, 8 and 15 threads, and the claims took 94 % of the scan's thread time at 15 (the slice's
//! counting build). So with helpers the scan claims a label's objects in batches: the objects an
//! item's slots reference are claimed one by one (`BUSY`) and held, then placed back to back in
//! blocks, one compare-and-swap of the word for as many as fit in the open chunk
//! (`Job::label_block`), the block's range pushed once as scan work. A chunk's words below its top
//! stay whole objects, and a refill comes only where one object would have needed it, so the
//! label's chunks, ranges and tails are what they were. A thread that holds claims never waits for
//! one: a slot whose object is claimed waits until the batch is placed (`Job::flush`). One thread
//! places each object by itself, as the serial copy does, so its layout is unchanged, and a copy
//! without labels scans as before. `tests/copy_model.rs` model-checks the claims (G.4).
//!
//! **Work and termination** (A.3). Each thread keeps scan ranges — whole objects copied and not yet
//! scanned, or a piece of `PIECE` slots of a larger pointer object — on a private stack that
//! takes no lock, and the unscanned part of its open chunk (its frontier, Cheney's scan pointer).
//! When another thread is idle, a busy thread moves the older half of its stack into a donation
//! deque of its own, behind its own mutex (`Donation`); an idle thread steals from the others'
//! deques. A phase ends when no thread is busy: one word counts the busy threads, and a thief
//! counts itself busy before it looks inside a deque — refused once the count is zero —, so no
//! count can be fooled by a hand-in and a pop within one look (ADR-031 C.2's lesson); an owner
//! goes idle only once its own deque is empty, and only busy owners donate, so no busy count of
//! zero leaves work behind. A scan is one such phase; the serial steps between two scans run on the
//! leader alone while the others wait for the next phase (A.5). `tests/copy_model.rs` of
//! `mt-conformance` model-checks the job slot and the phases' end with seeded defects (G.4).
//!
//! **Exact counts** (C.3). The threads count the words they copy; their sum, the live words, is
//! what the threshold rule, the TLAB size and the diagnostics read (`SharedHeap::collect_world`),
//! never the to-space's top, which the chunks' tails move with the threads' interleaving. So a
//! collection falls at the same word of a program's run at any thread count; only the layout
//! differs, which nothing observable reads.
//!
//! **A panic aborts** (the review's finding M1; [`or_abort`]): a panic inside a copy with helpers
//! — a heap invariant's `expect`, an index's assertion, a to-space that cannot hold the copy —
//! aborts the process with a message naming it, on the leader and on every helper, since the
//! from-space is partly forwarded and the copy's other threads wait for the panicking one: an
//! unwinding would hang the collection instead of failing it. The copy threads' round ends on any
//! unwinding of the leader's round (`WokenRound`). A copy at one thread unwinds as before. Every
//! copy pays its chunks' tails from a budget, the reservation less the from-space's carved words,
//! so that no interleaving of threads and labels can carve past the to-space (finding m3).
//!
//! **The serial steps** stay serial (A.5) and are timed per collection in the measuring build
//! `gc-log` (`gc_log::ParLog`): the roots (traced on the leader, where the weak policy's
//! reports and the ephemeron roots' naming are thread-local), the weak policy's decisions, the
//! ephemerons' fixpoint, the weak pass, the chunks' merge, the `IdTable`'s rebuild from the pairs
//! the threads collected and the tag census from the tags they noted.
//!
//! **The symbol table's pass** (ADR-038 H (d); slice WS-S3) follows the fixpoint's last scan as one
//! more phase of the job, over a table large enough to be worth it: the threads share the array's
//! slots and copy no object. Why each of them then sees every survivor's forwarding, and why the
//! phase can begin no earlier and end no later, is written at [`crate::gc::SymbolPass`]. A small
//! table's pass, one thread's and a re-form's rebuild run on the leader, while the helpers, which
//! have nothing left to do, leave the job (`Leader::settle_alone`; slice WS-S3c).
//! Whoever settles them, the slots are read in from-space, and nothing copies them: the leader's
//! first step reserves the array's place and stores its headers (`Job::reserve`; slice WS-S3b).
//!
//! **Views** (ADR-032 F item 4, ADR-027 B.1 (ii) as amended; slice WS-R1P.2). On Windows'
//! reservation arm an operation reads a semispace through a `View`, the words below its bump
//! pointer borrowed once — every one of them committed —, and whoever carves views again to cover
//! its carve. The copy keeps that per thread: the from-space is viewed once per collection, since
//! nothing is carved off it while the world is stopped; each copying thread keeps its own view of
//! the to-space in its lane and views it again whenever an index it is about to use lies past it —
//! after each of its own carves, after taking words from a label's chunk another thread carved,
//! after taking a range from another thread's deque, for a deferred ephemeron another thread's
//! copy released —, and the leader after each scan phase, whose helpers carved. Each of those
//! indices reached the thread through a synchronisation that follows the carve — the carve's own
//! compare-and-swap of the bump pointer, the label's open word (acquire and release), a deque's
//! mutex, the ephemeron index's mutex, the phase's end and the helpers' `left` count —, so the
//! bump pointer the new view reads (acquire) covers it. Off the arm a view is the space itself and
//! viewing again is nothing: the copy's code there is the one it was.
//!
//! **The to-space committed ahead** (ADR-024 B.6, ADR-032 E.9): on the arm the copy commits its
//! to-space before anything moves up to `copy_bound` — the from-space's carved words, a committed
//! copy chunk for each copying thread and a chunk for each attempt label, whose chunk the threads
//! share (A.4) —, a refusal being the process's out-of-memory report; a carve past it commits on
//! demand.

use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicPtr, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use crate::handshake::Backoff;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The most copying threads a collection may have, the leader included (`HeapConfig::copy_threads`
/// is clamped to it): the copy threads' wake word and a phase's counts keep 16 bits each.
pub const MAX_COPY_THREADS: u32 = 4096;

/// The stack of a copy thread (B.4, a judgement: the copy is iterative).
const COPY_THREAD_STACK: usize = 256 << 10;

/// Runs `f`, the part of a parallel copy that `who` runs, and **aborts the process when it
/// panics** (ADR-032 A.3; slice WS-R1P.1 after its review's finding M1). A panic inside a copy with
/// helpers — a heap invariant's `expect`, an index's assertion — cannot be unwound: the
/// from-space is partly forwarded, so nothing can resume or undo the collection, and every other
/// thread of the job waits for a phase's end, a seat's return or the job's retraction that the
/// unwinding thread would never give, so the collection would hang instead of failing. The
/// message names the panic (the panic hook has printed its location already). A copy at one
/// thread has no helper, and its panic unwinds as the serial copy's always did.
pub(crate) fn or_abort<R>(who: &str, f: impl FnOnce() -> R) -> R {
    or_abort_job(COPY, who, f)
}

/// What a job of the heap's job slot is called in [`or_abort_job`]'s message: a parallel copy's,
/// the default of [`Helpable::what`].
const COPY: &str = "a parallel copy";

/// [`or_abort`] for the part `who` runs of the job `what` (slice WS-K88's review): a copy's
/// message as before; another job's — a verifier's parts, a re-form's mark, a compaction — names
/// it and that the job's other threads wait for it inside the stop.
pub(crate) fn or_abort_job<R>(what: &str, who: &str, f: impl FnOnce() -> R) -> R {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(payload) => {
            let message = payload
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
                .unwrap_or("a panic without a message");
            // A write that cannot panic (the re-check's m8): `eprintln!` panics on a closed
            // standard error, which would unwind out of here and bring the hang back.
            let _ = if what == COPY {
                writeln!(
                    std::io::stderr(),
                    "mt-heap: a parallel copy's {who} panicked: {message}; the from-space is \
                     partly forwarded and the copy's other threads wait for it, so the process \
                     aborts (ADR-032 A.3)"
                )
            } else {
                writeln!(
                    std::io::stderr(),
                    "mt-heap: {what}'s {who} panicked: {message}; the job's other threads wait \
                     for it inside the world stop, so the process aborts (ADR-032 A.3)"
                )
            };
            std::process::abort();
        }
    }
}

/// What a collection's job offers the threads that join it.
pub(crate) trait Helpable: Sync {
    /// Takes part in the collection's parallel scans until the job is finished; `false` when it
    /// was finished already.
    fn participate(&self) -> bool;

    /// What the job is, for a helper's abort ([`or_abort_job`]): a parallel copy unless named.
    fn what(&self) -> &'static str {
        COPY
    }
}

/// The heap's one place a collection's `Job` is offered to its helpers, on a cache line of its
/// own: the job's address while the leader's job runs, null otherwise, how a helper enters it (null
/// while no job holds the slot), the helpers inside it and the seats left. Its claim, publish,
/// seat-taking and retract are what `mt-conformance`'s `tests/copy_model.rs` checks (ADR-032 A.3,
/// G.4).
///
/// **The job and its entry** (slices WS-K98, WS-K99): the slot holds the job's own address and its
/// [`Entry`], `join::<H>` for a job of type `H`, as two atomic words; [`publish`](Self::publish)
/// claims the slot by storing the entry, then stores the seats and the address, and a helper loads
/// the address, then the entry, and calls the one with the other, so that it reads nothing of the
/// leader's frame but the job itself. The slot held the address of the leader's
/// `&'static dyn Helpable` before, a fat reference on the leader's stack whose two words the source
/// stored before the release store that published its address — no data race in the source. The
/// compiler moved one: in the heap verifier's build (`heap-verify`) AArch64's load/store pair
/// optimizer merged the vtable word's store with a later store of the frame (the guard that
/// retracts) into one store pair after the release store (`SharedHeap::verify_heap`'s inlined
/// `in_parts`; built without that pass, the store comes before it), and a helper that entered
/// between the two, the leader preempted there on a loaded machine, called through a vtable of 0
/// (batch BC's check, `compact_noregion`'s segmentation fault in `JobSlot::enter`). `publish` is
/// therefore never inlined: the job lives on the leader's frame too, written before the call, and
/// the call's own stores are the ordered ones alone, so no plain store is left on either side of
/// the release store for the pass to pair across it.
///
/// **The orderings** (every access sequentially consistent): a helper's load of the address reads
/// one publish's address store, whose entry store comes before it, so the helper's entry load,
/// after its address load, reads that entry or a later one; the entry is cleared, and the next
/// publish's entry stored, only after this job's `retract` saw `users` at zero, which it reaches
/// after this helper's decrement, itself after its entry load. So a helper calls the entry stored
/// with the address it loaded, even when a later job of another type sits at the same address; and
/// the job's own stores before its publish, the address store's release read by the helper's
/// acquire, are visible to it. **One job at a time**, enforced: the entry is the claim — `publish`
/// stores it by a compare-and-swap from null and `retract` clears it last — so two heaps that share
/// the copy threads ([`CopyPool::lend`]) never pair one job's address with another's entry; a job
/// that finds the slot claimed runs without helpers, as one whose seats nobody takes.
#[repr(align(128))]
pub(crate) struct JobSlot {
    /// The offered job, an `H` of [`publish`](Self::publish), null when none.
    job: AtomicPtr<()>,
    /// The claiming job's [`Entry`], [`join::<H>`](join): stored before `job`, read after it,
    /// cleared last by [`retract`](Self::retract); null while the slot is free.
    entry: AtomicPtr<()>,
    users: AtomicUsize,
    seats: AtomicIsize,
    /// The claims [`publish`](Self::publish) found the slot holding another job's, so that its job
    /// ran without helpers (RV-K99's nit; slice WS-LS2): counts only, written on that path alone.
    refused: AtomicU64,
}

/// How a helper takes part in a job published as an `H` (slices WS-K98, WS-K99): `join::<H>`,
/// kept in the slot as an address (a function pointer's size).
type Entry = unsafe fn(*const ()) -> bool;

/// A helper's part in the job `job`, an `H` (slices WS-K98, WS-K99): [`Helpable::participate`]
/// under [`or_abort_job`].
///
/// # Safety
///
/// `job` must point at a live `H`: the slot's job between its publish and its retract.
unsafe fn join<H: Helpable>(job: *const ()) -> bool {
    // SAFETY: the caller's.
    let job = unsafe { &*job.cast::<H>() };
    or_abort_job(job.what(), "helper", || job.participate())
}

impl JobSlot {
    pub(crate) fn new() -> JobSlot {
        JobSlot {
            job: AtomicPtr::new(std::ptr::null_mut()),
            entry: AtomicPtr::new(std::ptr::null_mut()),
            users: AtomicUsize::new(0),
            seats: AtomicIsize::new(0),
            refused: AtomicU64::new(0),
        }
    }

    /// The claims refused so far: jobs that found the slot holding another's and ran without
    /// helpers (a second heap sharing the copy threads, [`CopyPool::lend`]).
    pub(crate) fn refused(&self) -> u64 {
        self.refused.load(Ordering::Relaxed)
    }

    /// A helper's look (a stopped worker's safepoint spin or held wait, a woken copy thread):
    /// joins the offered job when a seat is left and answers `true` once it has taken part;
    /// `false` at once otherwise. The first two loads are relaxed, so a look without a job costs
    /// two loads of one cache line (ADR-032 A.1: only inside a stop).
    #[inline]
    pub(crate) fn help(&self) -> bool {
        if self.job.load(Ordering::Relaxed).is_null() || self.seats.load(Ordering::Relaxed) <= 0 {
            return false;
        }
        self.enter()
    }

    /// Whether a job offers a seat now: a stopped worker's second look before it sleeps
    /// (`WorkerSlot::sleep`; slice WS-PF7), sequentially consistent, after its flag's fence.
    pub(crate) fn offered(&self) -> bool {
        !self.job.load(Ordering::SeqCst).is_null() && self.seats.load(Ordering::SeqCst) > 0
    }

    #[cold]
    fn enter(&self) -> bool {
        // A thread inside a settlement zone (§27.6.8) does not join: taking part allocates its
        // lane's vectors, which the debug allocator refuses there.
        if mt_core::no_alloc::is_active() {
            return false;
        }
        self.users.fetch_add(1, Ordering::SeqCst);
        let job = self.job.load(Ordering::SeqCst);
        let mut helped = false;
        if !job.is_null() && self.seats.fetch_sub(1, Ordering::SeqCst) > 0 {
            // The entry stored with the address just loaded (the slot's orderings, above): stored
            // before it, cleared only after this thread leaves, so never null here.
            let entry = self.entry.load(Ordering::SeqCst);
            debug_assert!(
                !entry.is_null(),
                "a job's entry is stored before its address and cleared after its helpers left"
            );
            // SAFETY: `entry` is the `join::<H>` that `publish` stored with `job`, an `H`'s
            // address, as an address of a function pointer's size.
            let entry = unsafe { std::mem::transmute::<*mut (), Entry>(entry) };
            // SAFETY: `job` points at the leader's job, an `H`, which lives until the leader's
            // `retract`; `retract` clears the address and then waits until `users` is zero, and
            // this thread raised `users` before it loaded the address (both sequentially
            // consistent), so either it read null or the leader waits for it to leave.
            helped = unsafe { entry(job) };
        }
        self.users.fetch_sub(1, Ordering::SeqCst);
        helped
    }

    /// Offers `job` to `seats` helpers until [`retract`](Self::retract) (slices WS-K98, WS-K99):
    /// claims the slot by storing the job's entry `join::<H>` where none is (a compare-and-swap
    /// from null), then stores the seats and the job's address, the store that publishes it.
    /// `false`, with nothing stored, when another job holds the slot (a second heap sharing the
    /// copy threads, [`CopyPool::lend`]): the caller runs its job without helpers and does not
    /// retract. Never inlined, so that every store of the caller's to the job comes before the call
    /// and the call stores nothing but the slot's ordered words (the slot's rustdoc).
    ///
    /// # Safety
    ///
    /// `job` must stay valid until `retract` returns, when `publish` answered `true`.
    #[inline(never)]
    #[must_use = "a published job is retracted, one not published is not"]
    pub(crate) unsafe fn publish<H: Helpable>(&self, job: &H, seats: usize) -> bool {
        let entry: Entry = join::<H>;
        if self
            .entry
            .compare_exchange(
                std::ptr::null_mut(),
                entry as *mut (),
                Ordering::SeqCst,
                Ordering::SeqCst,
            )
            .is_err()
        {
            self.refused.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        self.seats.store(
            isize::try_from(seats).unwrap_or(isize::MAX),
            Ordering::SeqCst,
        );
        self.job.store(
            std::ptr::from_ref(job).cast::<()>().cast_mut(),
            Ordering::SeqCst,
        );
        true
    }

    /// Withdraws the job a [`publish`](Self::publish) that answered `true` offered, waits until no
    /// helper is inside it, and frees the slot: the address cleared, the wait, the seats cleared,
    /// then the entry, the claim, cleared last.
    pub(crate) fn retract(&self) {
        self.job.store(std::ptr::null_mut(), Ordering::SeqCst);
        let mut backoff = Backoff::new();
        while self.users.load(Ordering::SeqCst) != 0 {
            backoff.snooze();
        }
        self.seats.store(0, Ordering::SeqCst);
        self.entry.store(std::ptr::null_mut(), Ordering::SeqCst);
    }
}

#[cfg(test)]
mod job_slot_tests {
    use super::{Helpable, JobSlot};
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A job that counts the helpers that took part in it.
    struct Counted(AtomicUsize);

    impl Helpable for Counted {
        fn participate(&self) -> bool {
            self.0.fetch_add(1, Ordering::Relaxed);
            true
        }
    }

    /// One job at a time (slice WS-K99, RV-K99's finding 2): a claimed slot refuses a second job,
    /// which stores nothing, so a helper enters the first job through its own entry; the retract
    /// frees the slot for the next.
    #[test]
    fn the_job_slot_holds_one_job_at_a_time() {
        let slot = JobSlot::new();
        let (x, y) = (Counted(AtomicUsize::new(0)), Counted(AtomicUsize::new(0)));
        // SAFETY: `x` and `y` outlive every retract below.
        assert!(unsafe { slot.publish(&x, 2) });
        // SAFETY: as above.
        assert!(
            !unsafe { slot.publish(&y, 2) },
            "a claimed slot refuses a second job"
        );
        assert!(slot.help());
        assert_eq!(
            (x.0.load(Ordering::Relaxed), y.0.load(Ordering::Relaxed)),
            (1, 0)
        );
        slot.retract();
        assert!(!slot.help(), "nothing offered after the retract");
        // SAFETY: as above.
        assert!(unsafe { slot.publish(&y, 1) }, "the retract frees the slot");
        assert!(slot.help());
        assert!(!slot.help(), "one seat");
        slot.retract();
        assert_eq!(
            (x.0.load(Ordering::Relaxed), y.0.load(Ordering::Relaxed)),
            (1, 1)
        );
    }
}

/// What the heap and its copy threads share: the job slot, the leader's last wake and the end of
/// its copy, and the threads' shutdown and retirement.
struct Shared {
    slot: JobSlot,
    /// `round << 16 | woken`: the leader's last wake — the copy threads numbered below `woken`
    /// take part in round `round`.
    wake: AtomicU64,
    /// The last round whose copy ended (its job retracted): a woken thread parks again.
    ended: AtomicU64,
    shutdown: AtomicBool,
    /// The work between rounds, which copy thread 0 runs (ADR-032 E.3, F item 3; slice WS-R1P.3).
    background: crate::background::Background,
    /// The first copy thread to end ([`CopyThreads::retire_from`]; ADR-032 D.4: the count-up keeps
    /// the threads of the count it chooses): `usize::MAX` but while threads are retired.
    retired: AtomicUsize,
}

/// The heap's copy threads (ADR-032 B.2, B.4): created lazily, never inside a pause and never per
/// collection; parked between collections — no processor time, a 256 KiB stack —; woken by the
/// leader of a collection's round, as many as its seats the stopped workers leave
/// ([`CopyThreads::wake`]), before it waits for the workers to park; joined when the heap is
/// dropped. A thread takes a seat of the job through the slot as a stopped worker does, and parks
/// again once the round's copy ended.
///
/// The copy threads are the process's as much as a heap's (ADR-032 D.4; slice WS-R1P.4): the
/// count-up creates and places them on its scratch heap, and the session's heap takes them over
/// ([`CopyPool`]), so a heap holds them shared (`Arc`). One heap at a time collects with them:
/// the scratch heap is dropped before the session's heap exists.
pub(crate) struct CopyThreads {
    shared: Arc<Shared>,
    threads: Mutex<Vec<std::thread::JoinHandle<()>>>,
    /// How many threads exist (`threads.len()` without the lock).
    created: AtomicUsize,
    /// The leader's rounds (only a round's leader counts it).
    rounds: AtomicU64,
    /// Where each copy thread goes (ADR-032 D.3): placed at its start, and on Windows through its
    /// handle once created; `None` leaves every thread where the system puts it.
    placement: Option<Arc<mt_platform::ThreadPlacement>>,
    /// The count-up's result when one ran with these threads (ADR-032 D.4, D.5): what the
    /// observer compares each collection with and the diagnostics report.
    count_up: OnceLock<crate::count_up::CountUp>,
}

impl CopyThreads {
    pub(crate) fn new() -> CopyThreads {
        CopyThreads::placed(None)
    }

    /// Copy threads placed as `placement` says (ADR-032 D.3).
    pub(crate) fn placed(placement: Option<mt_platform::ThreadPlacement>) -> CopyThreads {
        let threads = CopyThreads {
            shared: Arc::new(Shared {
                slot: JobSlot::new(),
                wake: AtomicU64::new(0),
                ended: AtomicU64::new(0),
                shutdown: AtomicBool::new(false),
                background: crate::background::Background::new(),
                retired: AtomicUsize::new(usize::MAX),
            }),
            threads: Mutex::new(Vec::new()),
            created: AtomicUsize::new(0),
            rounds: AtomicU64::new(0),
            placement: placement.map(Arc::new),
            count_up: OnceLock::new(),
        };
        drop(lock(&threads.threads));
        threads
    }

    /// The threads' placement, if any.
    pub(crate) fn placement(&self) -> Option<&mt_platform::ThreadPlacement> {
        self.placement.as_deref()
    }

    /// The count-up's result, once one ran with these threads.
    pub(crate) fn count_up(&self) -> Option<&crate::count_up::CountUp> {
        self.count_up.get()
    }

    /// Records the count-up's result (the first one kept).
    pub(crate) fn set_count_up(&self, result: crate::count_up::CountUp) {
        let _ = self.count_up.set(result);
    }

    /// The heap's job slot.
    #[inline]
    pub(crate) fn slot(&self) -> &JobSlot {
        &self.shared.slot
    }

    /// The copy threads that exist.
    pub(crate) fn created(&self) -> usize {
        self.created.load(Ordering::Acquire)
    }

    /// The work between rounds (ADR-032 E.3, F item 3; `crate::background`).
    pub(crate) fn background(&self) -> &crate::background::Background {
        &self.shared.background
    }

    /// Has copy thread 0 run the posted work between rounds: created now when none exists — after
    /// the round, never inside one (B.4) —, then unparked. A thread the system refuses leaves the
    /// work posted, for the next leader to cancel.
    pub(crate) fn start_background(&self) {
        self.ensure(1);
        if let Some(thread) = lock(&self.threads).first() {
            thread.thread().unpark();
        }
    }

    /// Wakes the first `n` copy threads (at most those that exist) for a collection's round and
    /// answers the round, which ends — its woken threads parking again — when the answer is
    /// dropped, after the copy, or by a panic's unwinding (the review's finding M1: no woken thread
    /// spins on). The leader calls it when it opens the round (B.4).
    pub(crate) fn wake(&self, n: usize) -> WokenRound<'_> {
        let n = n.min(self.created());
        if n == 0 {
            return WokenRound {
                threads: self,
                round: 0,
                woken: 0,
            };
        }
        let round = self.rounds.fetch_add(1, Ordering::Relaxed) + 1;
        self.shared
            .wake
            .store(round << 16 | n as u64, Ordering::Release);
        for thread in lock(&self.threads).iter().take(n) {
            thread.thread().unpark();
        }
        WokenRound {
            threads: self,
            round,
            woken: n,
        }
    }
}

/// A collection's round of the copy threads ([`CopyThreads::wake`]): ended when dropped.
pub(crate) struct WokenRound<'a> {
    threads: &'a CopyThreads,
    round: u64,
    /// The copy threads woken.
    pub(crate) woken: usize,
}

impl Drop for WokenRound<'_> {
    fn drop(&mut self) {
        if self.round != 0 {
            self.threads
                .shared
                .ended
                .store(self.round, Ordering::Release);
        }
    }
}

impl CopyThreads {
    /// Creates copy threads until `n` exist (B.4: after a round, never inside one). A thread the
    /// system refuses is not created: the copy never waits for a seat.
    pub(crate) fn ensure(&self, n: usize) {
        let n = n.min(MAX_COPY_THREADS as usize - 1);
        if self.created() >= n {
            return;
        }
        let mut threads = lock(&self.threads);
        while threads.len() < n {
            let index = threads.len();
            let shared = Arc::clone(&self.shared);
            let placement = self.placement.clone();
            match std::thread::Builder::new()
                .name(format!("mt-copy-{index}"))
                .stack_size(COPY_THREAD_STACK)
                .spawn(move || {
                    // ADR-032 D.3: macOS's QoS class, Linux's affinity, before the first wait.
                    if let Some(placement) = placement {
                        placement.on_thread(index);
                    }
                    copy_thread(&shared, index)
                }) {
                Ok(handle) => {
                    // Windows' group affinity, through the thread's handle.
                    if let Some(placement) = &self.placement {
                        placement.on_spawn(index, &handle);
                    }
                    threads.push(handle)
                }
                Err(_) => break,
            }
        }
        self.created.store(threads.len(), Ordering::Release);
    }

    /// Ends the copy threads numbered `n` and above and joins them (ADR-032 D.4: the count-up
    /// keeps the threads of the count it chooses). Between rounds only, as [`ensure`](Self::ensure)
    /// runs: a retired thread is parked, and ends when unparked.
    pub(crate) fn retire_from(&self, n: usize) {
        let mut threads = lock(&self.threads);
        if threads.len() <= n {
            return;
        }
        self.shared.retired.store(n, Ordering::Release);
        let gone: Vec<_> = threads.drain(n..).collect();
        for thread in &gone {
            thread.thread().unpark();
        }
        for thread in gone {
            let _ = thread.join();
        }
        self.shared.retired.store(usize::MAX, Ordering::Release);
        self.created.store(threads.len(), Ordering::Release);
    }
}

thread_local! {
    /// The copy threads a [`CopyPool`] lends to the heaps this thread makes while
    /// [`CopyPool::lend`] runs.
    static LENT: std::cell::RefCell<Option<Arc<CopyThreads>>> =
        const { std::cell::RefCell::new(None) };
}

/// The copy threads a new heap takes: those a [`CopyPool`] lends on this thread, else fresh ones.
pub(crate) fn lent_or_new() -> Arc<CopyThreads> {
    LENT.with(|lent| lent.borrow().clone())
        .unwrap_or_else(|| Arc::new(CopyThreads::new()))
}

/// The process's copy threads as the count-up leaves them (ADR-032 B.4, D.3, D.4; slice
/// WS-R1P.4): created and placed step by step on the count-up's scratch heap, those of the count
/// it chose kept, then lent to the session's heap ([`CopyPool::lend`]), whose collections take
/// their seats beside the stopped workers. Parked between collections; joined when the last heap
/// that holds them is dropped, with the pool.
pub struct CopyPool {
    threads: Arc<CopyThreads>,
}

impl std::fmt::Debug for CopyPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CopyPool")
            .field("threads", &self.threads.created())
            .finish()
    }
}

impl CopyPool {
    /// A pool with no thread yet, whose threads go where `placement` says (none: where the system
    /// puts them).
    pub fn new(placement: Option<mt_platform::ThreadPlacement>) -> CopyPool {
        CopyPool {
            threads: Arc::new(CopyThreads::placed(placement)),
        }
    }

    /// The copy threads that exist.
    pub fn threads(&self) -> usize {
        self.threads.created()
    }

    /// The threads' placement, if any: its placement and the threads placed and refused.
    pub fn placement(&self) -> Option<&mt_platform::ThreadPlacement> {
        self.threads.placement()
    }

    /// The count-up's result, once [`crate::count_up::count_up`] ran with this pool or
    /// [`record_count_up`](Self::record_count_up) kept one.
    pub fn count_up(&self) -> Option<&crate::count_up::CountUp> {
        self.threads.count_up()
    }

    /// Keeps `result`, a count-up run with another pool, as this pool's (the first kept wins): the
    /// session's pool of D.6's count, placed `spread` where the count-up
    /// [`falls_back`](crate::count_up::CountUp::falls_back), reports why (the review's n1,
    /// 2026-11-13).
    pub fn record_count_up(&self, result: crate::count_up::CountUp) {
        self.threads.set_count_up(result);
    }

    /// Runs `f`, every heap this thread makes meanwhile taking this pool's threads instead of
    /// fresh ones — the session's heap, made by its image's load (`Heap::load_configured`) —, so
    /// that the threads the count-up created and placed copy its collections.
    ///
    /// **One heap at a time** (the review's n5, 2026-11-13): the pool's threads take the seats of
    /// one collection's round at a time, so `f` makes one heap that collects with them — the
    /// session's, after the count-up's scratch heap is dropped. Nothing enforces it: two heaps
    /// made meanwhile stay memory-safe, since the job slot they share holds one job at a time (its
    /// claim, `JobSlot::publish`'s compare-and-swap; slice WS-K99) and a job that finds it
    /// claimed runs without helpers, but they would share the threads and the slot, so their
    /// pauses would be coupled; `manytalk` makes one.
    pub fn lend<R>(&self, f: impl FnOnce() -> R) -> R {
        struct Restore(Option<Arc<CopyThreads>>);
        impl Drop for Restore {
            fn drop(&mut self) {
                LENT.with(|lent| *lent.borrow_mut() = self.0.take());
            }
        }
        let _restore = Restore(LENT.with(|lent| lent.replace(Some(Arc::clone(&self.threads)))));
        f()
    }

    /// The pool's shared threads, for a heap made with them.
    pub(crate) fn shared(&self) -> &Arc<CopyThreads> {
        &self.threads
    }
}

impl Drop for CopyThreads {
    fn drop(&mut self) {
        self.shared.shutdown.store(true, Ordering::Release);
        let threads = std::mem::take(&mut *lock(&self.threads));
        for thread in &threads {
            thread.thread().unpark();
        }
        for thread in threads {
            let _ = thread.join();
        }
    }
}

/// A copy thread's life: parked until a round wakes it, then looking at the job slot until the
/// round's copy has ended.
fn copy_thread(shared: &Shared, index: usize) {
    let mut seen = 0;
    loop {
        let round = loop {
            if shared.shutdown.load(Ordering::Acquire)
                || index >= shared.retired.load(Ordering::Acquire)
            {
                return;
            }
            let wake = shared.wake.load(Ordering::Acquire);
            let (round, woken) = (wake >> 16, (wake & 0xFFFF) as usize);
            if round != seen && index < woken {
                break round;
            }
            // ADR-032 E.3, F item 3: copy thread 0 runs the work between rounds.
            if index == 0 && shared.background.run_posted() {
                continue;
            }
            std::thread::park();
        };
        seen = round;
        let mut backoff = Backoff::new();
        loop {
            if shared.slot.help() {
                backoff.reset();
                continue;
            }
            if shared.ended.load(Ordering::Acquire) >= round
                || shared.shutdown.load(Ordering::Acquire)
            {
                break;
            }
            backoff.snooze();
        }
    }
}

// ADR-034 B.2 on Windows' reservation arm (slice WS-RC3): the leader's test commits the copy's
// to-space ahead up to the bound the copy itself commits (`SharedHeap::copy_fits`).
#[cfg(all(windows, not(feature = "zeroed-semispaces")))]
pub(crate) use imp::copy_bound;

/// The words of a thread's committed copy chunk for a collection copied by `threads` threads, the
/// serial copy chunk being `serial` words and the last collection's live words `live` (ADR-032
/// A.4): the serial chunk over the threads, grown with the live heap — a sixteen-thousandth of it
/// —, so that the chunk table stays near 16 384 chunks per thread's share however large the heap,
/// and never more than the serial chunk nor less than 64 words. One thread copies with the serial
/// chunk, so the image's save and its load lay their objects out alike.
pub(crate) fn lane_chunk_words(serial: usize, threads: usize, live: usize) -> usize {
    (serial / threads.max(1))
        .max(live / 16_384)
        .min(serial)
        .max(64)
}

mod imp {
    use std::collections::BinaryHeap;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

    use mt_core::reshape::SlotMap;
    use mt_core::{AttemptId, Format, Header0, ObjectId, Oop};

    use super::{Helpable, lock};
    use crate::SharedHeap;
    use crate::census::{FIRST_CENSUSED_TAG, TagCensus};
    use crate::ephemeron::{self, EphemeronIndex, EphemeronRootTable, Waiter};
    use crate::gc::{
        Collected, KeyState, Roots, SymbolPass, SymbolTable, Visit, WeakPolicySource, key_state,
        process_weak, settle_slots, settle_symbols, store_table_counts,
    };
    use crate::handshake::{Backoff, WorkerSlot};
    use crate::ids::IdTable;
    use crate::reshape::{NewShape, Reshaping};
    use crate::space::{Chunk, HEADER_WORDS, Shape, Space, View, body_words, chunk_of};
    use crate::weak::{self, DefaultWeakPolicy, LoadPolicy, WeakPolicy, WeakTreatment};

    /// A from-space H0 a copying thread has claimed and not yet forwarded: the GC mark and
    /// FORWARDED with address 0, which no other header carries during a copy (a discarded chunk's
    /// object is FORWARDED alone, a key deferred ephemerons wait on carries the mark alone).
    pub(crate) const BUSY: u64 = Header0::GC_MARK | Header0::FORWARDED;

    /// Slots of a pointer object scanned as one piece; a larger body is cut into such pieces, so
    /// that a wide object's slots spread over the threads (A.3).
    pub(crate) const PIECE: usize = 256;

    /// Words below which a range is not split in two for an idle thread.
    const SPLIT_MIN: usize = 128;

    /// A phase word's busy count, its low 16 bits.
    const BUSY_MASK: u64 = 0xFFFF;
    /// One more registered thread in a phase word (bits 16 to 31).
    const REGISTERED_ONE: u64 = 1 << 16;

    /// A scan range in to-space.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Work {
        /// Whole objects back to back, `start..end`, copied and not yet scanned.
        Objects(usize, usize),
        /// Oop slots `start..end` of one object's body.
        Slots(usize, usize),
        /// The slots `start..end` of the symbol table's array, to settle ([`SymbolPass`]; ADR-038
        /// H (d), slice WS-S3): the work of a phase of its own, after the fixpoint's last.
        Symbols(usize, usize),
    }

    impl Work {
        /// One past the range's last word: what a view must cover to process it (on the
        /// reservation arm, [`Job::cover`]; unused off it).
        #[inline(always)]
        fn end(self) -> usize {
            match self {
                Work::Objects(_, end) | Work::Slots(_, end) | Work::Symbols(_, end) => end,
            }
        }
    }

    /// A thread's open committed chunk: its index in the thread's chunks and the first word not
    /// yet taken as work (Cheney's scan pointer).
    #[derive(Clone, Copy, Debug)]
    struct Open {
        chunk: usize,
        taken: usize,
        /// The words of its first object, which opened it ([`Job::fill_up`]).
        first: usize,
    }

    /// One copying thread's own state: its committed chunks and open chunk, its scan ranges — a
    /// private stack, no lock —, and what it collects for the serial steps: the weak objects it
    /// copied, the `IdTable` pairs, the tags, the words it copied. On Windows' reservation arm also
    /// its view of the to-space (see **Views** in the module documentation).
    pub(crate) struct Lane<'a> {
        /// Its donation deque's index in the job.
        me: usize,
        /// Its view of the to-space, viewed again whenever an index it is about to use lies past
        /// it ([`Job::cover`]; ADR-032 F item 4).
        #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
        to: View<'a>,
        #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
        to: std::marker::PhantomData<&'a Space>,
        open: Option<Open>,
        chunks: Vec<Chunk>,
        work: Vec<Work>,
        released: Vec<Waiter>,
        weak: Vec<usize>,
        ids: Vec<(Oop, ObjectId)>,
        tags: Vec<u32>,
        last_tag: u32,
        objects: u64,
        /// Of them those that got another shape, by the plan's maps.
        reshaped: Vec<u64>,
        words: u64,
        /// The words of space 3's objects it copied (ADR-037 E.3 (a); the System view's words
        /// copied out by global stops, slice WS-Y4).
        local_words: u64,
        discarded_cleared: u64,
        #[cfg(feature = "gc-census")]
        census_moves: Vec<(u64, u64, u64)>,
        /// The labelled objects this thread claimed in a scan item and has not placed yet, all of
        /// label `batch_label` (A.4's batch claims, slice WS-R1P.10; [`Job::gather`]).
        batch: Vec<Pending>,
        batch_label: u32,
        batch_words: usize,
        /// The batch's sizes, for [`Job::label_block`] (a buffer kept for reuse).
        batch_sizes: Vec<usize>,
        /// Slots of the scan item whose object another thread — or this one, in its batch — had
        /// claimed: forwarded once the batch is placed, when this thread holds no claim.
        waiting: Vec<usize>,
    }

    /// A labelled object a thread claimed (its from-space H0 `BUSY`) and holds in its batch: the
    /// to-space slot that referenced it, its from-space reference and index, and its shape.
    #[derive(Clone, Copy, Debug)]
    struct Pending {
        slot: usize,
        w: Oop,
        i: usize,
        shape: Shape,
    }

    /// At most this many objects, or [`BATCH_WORDS`] words, are held in a batch before it is
    /// placed (A.4's batch claims): a scan piece's objects at most, so that a thread that meets
    /// one of them waits for no more than one piece's copy.
    const BATCH_OBJECTS: usize = PIECE;
    /// See [`BATCH_OBJECTS`]: an eighth of the serial copy chunk, so that a block takes at most
    /// that much of a label's open chunk at once.
    const BATCH_WORDS: usize = 8192;

    /// What the next step of a thread's scan is.
    enum Item {
        Waiter(Waiter),
        Work(Work),
    }

    impl<'a> Lane<'a> {
        /// The lane of the thread at deque `me`, copying into `to` (on the reservation arm its
        /// view taken now; off it nothing is kept).
        fn new(me: usize, to: &'a Space) -> Lane<'a> {
            #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
            let _ = to;
            Lane {
                me,
                #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
                to: to.view(),
                #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
                to: std::marker::PhantomData,
                open: None,
                chunks: Vec::new(),
                work: Vec::new(),
                released: Vec::new(),
                weak: Vec::new(),
                ids: Vec::new(),
                tags: Vec::new(),
                last_tag: 0,
                objects: 0,
                reshaped: Vec::new(),
                words: 0,
                local_words: 0,
                discarded_cleared: 0,
                #[cfg(feature = "gc-census")]
                census_moves: Vec::new(),
                batch: Vec::new(),
                batch_label: u32::MAX,
                batch_words: 0,
                batch_sizes: Vec::new(),
                waiting: Vec::new(),
            }
        }

        /// Its frontier — the unscanned part of its open chunk — as work.
        fn flush_frontier(&mut self) {
            if let Some(open) = &mut self.open {
                let top = self.chunks[open.chunk].top;
                if open.taken < top {
                    self.work.push(Work::Objects(open.taken, top));
                    open.taken = top;
                }
            }
        }

        fn has_work(&self) -> bool {
            !self.released.is_empty()
                || !self.work.is_empty()
                || self
                    .open
                    .is_some_and(|open| open.taken < self.chunks[open.chunk].top)
        }

        /// The next step: a released waiter first (as the serial copy's scan), then the newest
        /// range, then the frontier.
        fn next(&mut self) -> Option<Item> {
            if let Some(w) = self.released.pop() {
                return Some(Item::Waiter(w));
            }
            if let Some(w) = self.work.pop() {
                return Some(Item::Work(w));
            }
            self.flush_frontier();
            self.work.pop().map(Item::Work)
        }

        /// Notes a copied object's tag for the census, as `TagCensus::note` filters it.
        #[inline]
        fn note(&mut self, tag: u32, span: u32) {
            if tag.wrapping_sub(FIRST_CENSUSED_TAG) < span && tag != self.last_tag {
                self.last_tag = tag;
                self.tags.push(tag);
            }
        }

        fn touched(&self) -> bool {
            !self.chunks.is_empty() || self.objects > 0 || self.discarded_cleared > 0
        }
    }

    /// A thread's donation deque (A.3): the older half of its stack, moved there while another
    /// thread is idle, behind its own mutex; `len` a hint the idle threads read without it.
    #[repr(align(128))]
    struct Donation {
        work: Mutex<Vec<Work>>,
        len: AtomicUsize,
    }

    impl Donation {
        fn new() -> Donation {
            let d = Donation {
                work: Mutex::new(Vec::new()),
                len: AtomicUsize::new(0),
            };
            drop(lock(&d.work));
            d
        }

        /// One range, the newest donated.
        fn pop(&self) -> Option<Work> {
            if self.len.load(Ordering::Relaxed) == 0 {
                return None;
            }
            let mut work = lock(&self.work);
            let w = work.pop();
            self.len.store(work.len(), Ordering::Relaxed);
            w
        }

        /// Everything left, for its owner.
        fn take(&self, into: &mut Vec<Work>) -> bool {
            if self.len.load(Ordering::Relaxed) == 0 {
                return false;
            }
            let mut work = lock(&self.work);
            let any = !work.is_empty();
            into.append(&mut work);
            self.len.store(0, Ordering::Relaxed);
            any
        }

        fn give(&self, give: impl IntoIterator<Item = Work>) {
            let mut work = lock(&self.work);
            work.extend(give);
            self.len.store(work.len(), Ordering::Relaxed);
        }
    }

    /// An attempt label's chunks in one copy (A.4): its open chunk, shared by the threads, as one
    /// word — `(start + 1) << 20 | used`, 0 before the label's first object —, whose `used` a
    /// thread raises by a compare-and-swap to take the words of a block of objects (one object
    /// at one thread, a batch with helpers: [`Job::label_block`]), and every chunk the label got,
    /// in carve order, under the label's mutex, which only a refill takes. A cache line of its
    /// own (128 bytes, the release machine's line), so that threads placing objects of different
    /// labels do not share one (slice WS-R1P.10).
    #[repr(align(128))]
    struct LabelSlot {
        attempt: AttemptId,
        open: AtomicU64,
        chunks: Mutex<LabelChunks>,
    }

    /// A label's chunks: every one, ascending, and which of them is open (its top in the open
    /// word until it is replaced).
    #[derive(Default)]
    struct LabelChunks {
        list: Vec<Chunk>,
        open_at: Option<usize>,
        /// The words of the open chunk's first object, as [`Open::first`].
        first: usize,
    }

    /// The open word's `start + 1` sits above its `used`.
    const USED_BITS: u32 = 20;

    fn unpack(word: u64) -> (usize, usize) {
        (
            ((word >> USED_BITS) - 1) as usize,
            (word & ((1 << USED_BITS) - 1)) as usize,
        )
    }

    fn pack(start: usize, used: usize) -> u64 {
        ((start as u64 + 1) << USED_BITS) | used as u64
    }

    /// One collection's copy, shared by its copying threads. `RESHAPES` tells the copy that gives
    /// instances another shape (§28.3; slice WS-LY1; `crate::reshape`) from every other, whose code
    /// is as it was.
    pub(crate) struct Job<'a, const RESHAPES: bool> {
        /// The from-space, viewed once for the collection (off the reservation arm the space).
        from: View<'a>,
        /// Space 3 under `--low-latency` (ADR-037 E.3 (a); slice WS-Y3), viewed once: every global
        /// stop takes the local spaces, its copy treating space 3 as one more from-space whose
        /// objects are never labelled. `None` in a heap without the switch.
        local: Option<View<'a>>,
        /// The to-space, which the threads carve and view (see **Views**).
        to: &'a Space,
        from_chunks: &'a [Chunk],
        /// Per chunk of `from_chunks`, its label's index in `labels`; empty when no chunk is
        /// labelled.
        chunk_labels: Vec<u32>,
        labels: Vec<LabelSlot>,
        /// A thread's committed copy chunk ([`super::lane_chunk_words`]).
        lane_chunk_words: usize,
        /// A label's chunk: the serial copy chunk.
        label_chunk_words: usize,
        /// The slots a pointer object is scanned in at a time: [`PIECE`] with helpers; with none,
        /// the whole body, so that the one-thread setting scans as the serial copy scans — each
        /// object's slots in place, in copy order — and lays the heap out as it did (the image's
        /// save and load; the reference executor below the copy threads' mark).
        piece: usize,
        /// Whether the scan claims labelled objects in batches ([`Job::gather`]): with helpers
        /// and a label (A.4 as amended by slice WS-R1P.10). Off at one thread, which places each
        /// object as the serial copy does, and in a copy without labels, whose scan is as it was.
        batched: bool,
        /// The chunk tails the copy may still leave (`Copier::chunk_for`), shared by the threads
        /// (A.4): under a heap limit as the serial copy's (ADR-031 J.2), and since the review's
        /// finding m3 in every copy, so that the to-space's reservation bounds every interleaving.
        tail_budget: Option<AtomicUsize>,
        old_ids: &'a IdTable,
        /// A re-form's map through the region's slide (ADR-033 G.7; slice WS-FC3), `None` in
        /// every other copy: a reference into the region is mapped through it, else left as it
        /// is (the address test).
        region_map: Option<&'a crate::reform::RegionMap>,
        /// The plan of a copy that reshapes, and `nil` as the from-space names it, which an added
        /// slot holds until the scan forwards it as every other.
        reshaping: Option<Reshaping<'a>>,
        old_nil: u64,
        /// The heap's symbol table as the copy found it, and its pass where the threads share it
        /// (ADR-038 H (d); slice WS-S3).
        symbols: Option<SymbolTable>,
        pass: SymbolPass,
        nil: AtomicU64,
        census_span: u32,
        deferred: Mutex<EphemeronIndex>,
        roots: Mutex<EphemeronRootTable>,
        /// One donation deque per thread: the leader's first, then one per seat.
        deques: Box<[Donation]>,
        next_seat: AtomicUsize,
        /// The phase: `generation << 32 | registered << 16 | busy`.
        phase: AtomicU64,
        /// The helpers that left the current phase.
        left: AtomicUsize,
        /// The threads idle in the current phase (a hint the busy ones donate on).
        idle: AtomicUsize,
        /// The weak objects the helpers copied in a phase.
        weak_in: Mutex<Vec<usize>>,
        finished: AtomicBool,
        lanes: Mutex<Vec<Lane<'a>>>,
    }

    /// The to-space words a copy expects to carve, which the reservation arm commits before
    /// anything moves (ADR-024 B.6; ADR-032 E.9, F item 4): the from-space's carved words
    /// `from_top`, which hold the live data, the tail of a committed copy chunk of
    /// `lane_chunk_words` for each of the `threads` copying threads, and the tail of a chunk of
    /// `label_chunk_words` for each of the `labels` attempt labels, whose chunk the threads share
    /// (A.4). An expectation, not a bound: a chunk's tail left by an object that did not fit, more
    /// than one a thread, is committed on demand by the carve that passes the bound.
    #[cfg(any(test, all(windows, not(feature = "zeroed-semispaces"))))]
    pub(crate) fn copy_bound(
        from_top: usize,
        threads: usize,
        lane_chunk_words: usize,
        labels: usize,
        label_chunk_words: usize,
    ) -> usize {
        from_top
            .saturating_add(threads.saturating_mul(lane_chunk_words))
            .saturating_add(labels.saturating_mul(label_chunk_words))
    }

    /// The shape of the object at from-space word `i` whose H0 — claimed, so no longer in memory —
    /// is `header`.
    fn shape_of(space: View<'_>, i: usize, header: Header0) -> Shape {
        let format = header
            .live_format()
            .expect("heap invariant: every object has a valid header");
        let (body_offset, len) = if header.overflow_length() {
            (HEADER_WORDS + 1, space.load(i + HEADER_WORDS) as usize)
        } else {
            (HEADER_WORDS, header.size() as usize)
        };
        Shape {
            header,
            format,
            body_offset,
            len,
            body_words: body_words(format, len),
        }
    }

    impl<'a, const RESHAPES: bool> Job<'a, RESHAPES> {
        fn nil(&self) -> Oop {
            Oop::from_raw(self.nil.load(Ordering::Relaxed))
        }

        /// The to-space as the thread of `lane` reads it: its view on the reservation arm, the
        /// space itself off it (see **Views**).
        #[inline(always)]
        fn view(&self, lane: &Lane<'a>) -> View<'a> {
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            return lane.to;
            #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
            {
                let _ = lane;
                self.to
            }
        }

        /// Makes the view of `lane` cover the to-space's words below `end`, viewing it again when
        /// they lie past it (on the reservation arm; nothing off it). The caller reached `end`
        /// through a synchronisation that follows the carve of those words (see **Views**), so the
        /// new view covers them; an index past it is a broken argument, and the view's own check
        /// fails on it.
        #[inline(always)]
        fn cover(&self, lane: &mut Lane<'a>, end: usize) {
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            if end > lane.to.top() {
                lane.to = self.to.view();
            }
            #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
            let _ = (lane, end);
        }

        /// Views the to-space again for `lane` (on the reservation arm; nothing off it): the leader
        /// after a scan phase, whose helpers carved; a thread given a deferred ephemeron another
        /// thread's copy released.
        #[inline]
        fn view_again(&self, lane: &mut Lane<'a>) {
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            {
                lane.to = self.to.view();
            }
            #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
            let _ = lane;
        }

        /// `Copier::chunk_for` for a chunk of `chunk` words: the words of the chunk opened for an
        /// object of `words` words, its tail paid from the budget under a heap limit.
        fn chunk_for(&self, words: usize, chunk: usize) -> usize {
            if words >= chunk {
                return words;
            }
            let Some(budget) = &self.tail_budget else {
                return chunk;
            };
            let tail = chunk - words;
            match budget.try_update(Ordering::Relaxed, Ordering::Relaxed, |b| {
                b.checked_sub(tail)
            }) {
                Ok(_) => chunk,
                Err(_) => words,
            }
        }

        /// A full chunk is left: what the objects after its first one took is given to the budget
        /// of a copy that reshapes. [`chunk_for`](Self::chunk_for) pays a chunk whole but for that
        /// first object, which is right for an ordinary copy, whose budget is at least what it
        /// copies. This one's is small, and each carve has to lie within the room that was tested
        /// (`WorldStop::room_for`): what is carved and what is left to copy never pass it together.
        fn fill_up(&self, used: usize, first: usize) {
            if RESHAPES && let Some(budget) = &self.tail_budget {
                budget.fetch_add(used - first, Ordering::Relaxed);
            }
        }

        /// A copy chunk's carve (`Space::carve_for_copy`): on the reservation's arm past the
        /// commit ahead, capped at the room under the ceiling, it commits on demand, a refusal the
        /// process's out-of-memory report (ADR-034 C.6; D125, slice WS-RC4).
        fn carve(&self, words: usize) -> usize {
            self.to.carve_for_copy(words)
        }

        fn open(&self, lane: &mut Lane, words: usize) -> usize {
            let start = self.carve(words);
            lane.chunks.push(Chunk {
                start,
                end: start + words,
                top: start,
                attempt: None,
                discarded: false,
            });
            lane.chunks.len() - 1
        }

        /// To-space words for a committed object: the thread's open chunk, a fresh one — the full
        /// one's frontier becoming work —, or a chunk of its own for an object larger than the
        /// thread's chunk, which becomes work at once (it is written before the thread looks at
        /// its work again). Inlined into [`Job::fwd`], as it was before [`Job::claimed`] called it
        /// too, so that the copy without labels compiles as it did (slice WS-R1P.10).
        #[inline(always)]
        fn lane_target(&self, lane: &mut Lane, words: usize) -> usize {
            if let Some(Open { chunk, .. }) = lane.open {
                let c = &mut lane.chunks[chunk];
                if c.top + words <= c.end {
                    c.top += words;
                    return c.top - words;
                }
            }
            if words > self.lane_chunk_words {
                let ci = self.open(lane, words);
                let c = &mut lane.chunks[ci];
                c.top = c.end;
                let (start, end) = (c.start, c.end);
                lane.work.push(Work::Objects(start, end));
                return start;
            }
            if let Some(Open {
                chunk,
                taken,
                first,
            }) = lane.open
            {
                let top = lane.chunks[chunk].top;
                if taken < top {
                    lane.work.push(Work::Objects(taken, top));
                }
                self.fill_up(top - lane.chunks[chunk].start, first);
            }
            let size = self.chunk_for(words, self.lane_chunk_words);
            let ci = self.open(lane, size);
            let start = lane.chunks[ci].start;
            lane.open = Some(Open {
                chunk: ci,
                taken: start,
                first: words,
            });
            lane.chunks[ci].top += words;
            start
        }

        /// To-space words for an object of `words` words of label `li` (A.4): the block of one
        /// object, [`Job::label_block`]. The caller pushes the object's range as work once it is
        /// written.
        #[inline(always)]
        fn label_target(&self, li: usize, words: usize) -> usize {
            self.label_block(li, &[words]).0
        }

        /// To-space words for a block of objects of label `li`, `sizes` their words in order
        /// (A.4; batch claims since slice WS-R1P.10): its first word and how many of the objects,
        /// at least one, it holds back to back. As many as fit in the label's open chunk are taken
        /// by one compare-and-swap of its top; when not even the first fits, the first thread at
        /// the label's mutex carves a new chunk, sized as the serial copy sizes a label's, records
        /// it and installs it in place of the full one — whose top the replacing compare-and-swap
        /// fixes —, taking as many of the objects as fit in it at once. So a chunk's words below
        /// its top are objects back to back, and a label gets a new chunk only where the serial
        /// copy would, when an object does not fit: its ranges stay as few, its tails one chunk's
        /// (A.1 item 4). An object larger than the chunk, or one whose tail the budget cannot
        /// pay, gets a chunk of its own, as in the serial copy, and is the block alone. The caller
        /// pushes the block's range as work once its objects are written.
        fn label_block(&self, li: usize, sizes: &[usize]) -> (usize, usize) {
            debug_assert!(!sizes.is_empty());
            let slot = &self.labels[li];
            let size = self.label_chunk_words;
            // The leading objects that fit in `room` words: their number and words.
            let fit = |room: usize| {
                let (mut k, mut total) = (0, 0);
                for &n in sizes {
                    if total + n > room {
                        break;
                    }
                    total += n;
                    k += 1;
                }
                (k, total)
            };
            let mut seen = slot.open.load(Ordering::Acquire);
            loop {
                if seen != 0 {
                    let (start, used) = unpack(seen);
                    let (k, total) = fit(size - used);
                    if k > 0 {
                        match slot.open.compare_exchange_weak(
                            seen,
                            seen + total as u64,
                            Ordering::AcqRel,
                            Ordering::Acquire,
                        ) {
                            Ok(_) => return (start + used, k),
                            Err(now) => {
                                seen = now;
                                continue;
                            }
                        }
                    }
                }
                let mut chunks = lock(&slot.chunks);
                let now = slot.open.load(Ordering::Acquire);
                if now != seen {
                    seen = now;
                    continue;
                }
                let words = sizes[0];
                let chunk = if words > size {
                    words
                } else {
                    self.chunk_for(words, size)
                };
                let start = self.carve(chunk);
                let record = Chunk {
                    start,
                    end: start + chunk,
                    top: start + chunk,
                    attempt: Some(slot.attempt),
                    discarded: false,
                };
                if chunk != size || words == size {
                    // A chunk of its own; the open chunk stays as it is.
                    chunks.list.push(record);
                    return (start, 1);
                }
                // Replace the open chunk: only claims race this (they raise `used`, never past
                // the chunk), so the compare-and-swap that wins fixes the old chunk's top.
                let (k, total) = fit(size);
                let mut old = now;
                loop {
                    match slot.open.compare_exchange(
                        old,
                        pack(start, total),
                        Ordering::AcqRel,
                        Ordering::Acquire,
                    ) {
                        Ok(_) => break,
                        Err(now) => old = now,
                    }
                }
                if old != 0
                    && let Some(at) = chunks.open_at
                {
                    let (s, used) = unpack(old);
                    debug_assert_eq!(chunks.list[at].start, s);
                    chunks.list[at].top = s + used;
                    self.fill_up(used, chunks.first);
                }
                chunks.first = words;
                chunks.open_at = Some(chunks.list.len());
                chunks.list.push(Chunk {
                    top: start + total,
                    ..record
                });
                return (start, k);
            }
        }

        /// `Copier::fwd` by any thread: the to-space reference of `w`, copying the object when
        /// this thread wins its claim (see the module documentation).
        pub(crate) fn fwd(&self, lane: &mut Lane<'a>, w: Oop) -> Oop {
            if !w.is_reference() {
                return w;
            }
            // ADR-033 stage C (G.2): a reference into the frozen region, which no collection
            // copies, is left as it is — the address test —, but in a re-form's copy, which maps
            // it through the region's slide (G.7; slice WS-FC3).
            if crate::space::in_region_range(self.from.base, w.raw()) {
                return self.region_map.map_or(w, |m| m.map(w));
            }
            // ADR-037 E.3 (a): or space 3's, copied as the from-space's are (slice WS-Y3).
            let (src, i, is_local) = crate::gc::source(self.from, self.local, w);
            let cell = &src.words[i];
            // Acquire (the review's finding m4): a forwarding header read here is the winner's
            // release store, so the copy it names is written before this thread can use the
            // address — but for the symbol table's array, whose slots are not written before the
            // pass (`Job::reserve`) and which nothing reads. Today no thread reads a copy through
            // an address it loaded during a phase (each object is scanned by the thread that copied
            // it or got its range through a deque's mutex), so a relaxed load would do; acquire
            // keeps that true if it changes.
            let mut raw = cell.load(Ordering::Acquire);
            let mut backoff = Backoff::new();
            loop {
                if raw == BUSY {
                    backoff.snooze();
                    raw = cell.load(Ordering::Acquire);
                    continue;
                }
                if let Some(addr) = Header0::from_raw(raw).forwarding_address() {
                    if addr == 0 {
                        lane.discarded_cleared += 1;
                        return self.nil();
                    }
                    return Oop::from_address(addr);
                }
                match cell.compare_exchange_weak(raw, BUSY, Ordering::Acquire, Ordering::Relaxed) {
                    Ok(_) => break,
                    Err(seen) => raw = seen,
                }
            }
            let h0 = Header0::from_raw(raw);
            let shape = shape_of(src, i, h0);
            if RESHAPES
                && let Some((reshaping, (at, map))) =
                    self.reshaping.and_then(|r| Some((r, r.map(h0)?)))
            {
                reshaping.count(&mut lane.reshaped, at);
                return self.reshape(lane, w, (src, i, is_local), &shape, map);
            }
            let n = shape.total_words();
            // ADR-037 E.3 (a): space 3's objects are counted (slice WS-Y4) and never labelled.
            let label = if is_local {
                lane.local_words += n as u64;
                u32::MAX
            } else if self.chunk_labels.is_empty() {
                u32::MAX
            } else {
                self.chunk_labels
                    [chunk_of(self.from_chunks, i).expect("every object lies in a chunk")]
            };
            let dst = if label == u32::MAX {
                self.lane_target(lane, n)
            } else {
                self.label_target(label as usize, n)
            };
            // ADR-032 F item 4: the words just taken — this thread's own carve, or a label's chunk
            // another thread carved and installed (the open word's acquire) — under its view.
            // Each use reads the lane's view (off the arm `self.to`, as it always did, so that the
            // compiled code there stays the one it was).
            self.cover(lane, dst + n);
            // ADR-023 D.1: a key deferred ephemerons wait on — only the claim's winner releases
            // them, and the index is shared.
            let h1 = if h0.gc_mark() {
                lock(&self.deferred).release(src.load(i + 1), &mut lane.released)
            } else {
                src.load(i + 1)
            };
            self.view(lane).store(dst + 1, h1);
            lane.note((h1 >> 32) as u32, self.census_span);
            #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
            for k in 2..n {
                self.view(lane).store(dst + k, src.load(i + k));
            }
            // ADR-027 B.1 (ii): on the reservation's arm the object's words one subslice of each
            // view, checked once, so that the copy indexes nothing (as `Copier::fwd`).
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            for (t, f) in self.view(lane).words[dst + 2..dst + n]
                .iter()
                .zip(&src.words[i + 2..i + n])
            {
                t.store(f.load(Ordering::Relaxed), Ordering::Relaxed);
            }
            self.view(lane).store(dst, h0.without_gc_bits().raw());
            let nref = self.view(lane).address(dst);
            cell.store(Header0::forwarding(nref.raw()).raw(), Ordering::Release);
            if label != u32::MAX {
                lane.work.push(Work::Objects(dst, dst + n));
            }
            lane.objects += 1;
            lane.words += n as u64;
            #[cfg(feature = "gc-census")]
            lane.census_moves.push((w.raw(), nref.raw(), n as u64));
            if h0.has_id() {
                lane.ids
                    .push((nref, ObjectId::from_raw(self.old_ids.raw(w))));
            }
            if matches!(shape.format, Format::Weak | Format::Ephemeron) {
                lane.weak.push(dst);
            }
            nref
        }

        /// The instance `w` at from-space index `i`, which this thread claimed, copied in the shape
        /// that `map` gives it (§28.3; `crate::reshape`): what [`Job::fwd`] does after its claim. A
        /// labelled one takes a block of its own, also under batch claims, and waits for no claim.
        #[inline(never)]
        fn reshape(
            &self,
            lane: &mut Lane<'a>,
            w: Oop,
            (src, i, is_local): (View<'a>, usize, bool),
            shape: &Shape,
            map: &SlotMap,
        ) -> Oop {
            let h0 = shape.header;
            let new = NewShape::of(h0, shape.len, map);
            let n = new.total_words();
            let label = if is_local {
                lane.local_words += shape.total_words() as u64;
                u32::MAX
            } else if self.chunk_labels.is_empty() {
                u32::MAX
            } else {
                self.chunk_labels
                    [chunk_of(self.from_chunks, i).expect("every object lies in a chunk")]
            };
            let dst = if label == u32::MAX {
                self.lane_target(lane, n)
            } else {
                self.label_target(label as usize, n)
            };
            self.cover(lane, dst + n);
            let h1 = if h0.gc_mark() {
                lock(&self.deferred).release(src.load(i + 1), &mut lane.released)
            } else {
                src.load(i + 1)
            };
            let to = self.view(lane);
            to.store(dst + 1, h1);
            if new.body_offset > HEADER_WORDS {
                to.store(dst + HEADER_WORDS, new.len as u64);
            }
            let (from, body) = (i + shape.body_offset, dst + new.body_offset);
            crate::reshape::fill(
                map,
                shape.len,
                h0.resized(),
                self.old_nil,
                |k| src.load(from + k),
                |k, word| to.store(body + k, word),
            );
            to.store(dst, new.header.raw());
            let nref = to.address(dst);
            lane.note((h1 >> 32) as u32, self.census_span);
            src.words[i].store(Header0::forwarding(nref.raw()).raw(), Ordering::Release);
            if label != u32::MAX {
                lane.work.push(Work::Objects(dst, dst + n));
            }
            lane.objects += 1;
            lane.words += n as u64;
            #[cfg(feature = "gc-census")]
            lane.census_moves.push((w.raw(), nref.raw(), n as u64));
            if h0.has_id() {
                lane.ids
                    .push((nref, ObjectId::from_raw(self.old_ids.raw(w))));
            }
            if matches!(shape.format, Format::Weak | Format::Ephemeron) {
                lane.weak.push(dst);
            }
            nref
        }

        /// Forwards the oop slots `start..end` in place (each slot through the lane's view as it
        /// stands, since a copy in between may view the to-space again).
        fn forward(&self, lane: &mut Lane<'a>, start: usize, end: usize) {
            for s in start..end {
                let f = self.fwd(lane, Oop::from_raw(self.view(lane).load(s)));
                self.view(lane).store(s, f.raw());
            }
        }

        /// The slots `start..end` of a scan item: forwarded one by one ([`Job::forward`]), or
        /// gathered for a batch ([`Job::gather`]) when the copy claims in batches.
        #[inline(always)]
        fn forward_item(&self, lane: &mut Lane<'a>, start: usize, end: usize) {
            if self.batched {
                self.gather(lane, start, end);
            } else {
                self.forward(lane, start, end);
            }
        }

        fn process(&self, lane: &mut Lane<'a>, work: Work) {
            match work {
                Work::Objects(mut at, end) => {
                    while at < end {
                        let shape = self
                            .view(lane)
                            .shape_at(at)
                            .expect("copied objects have valid headers");
                        let total = shape.total_words();
                        if matches!(shape.format, Format::Pointers | Format::CompiledCode) {
                            let (b, e) = (at + shape.body_offset, at + total);
                            if e - b > self.piece {
                                lane.work.push(Work::Slots(b, e));
                            } else {
                                self.forward_item(lane, b, e);
                            }
                        }
                        at += total;
                    }
                }
                Work::Slots(b, e) => {
                    if e - b > self.piece {
                        lane.work.push(Work::Slots(b + self.piece, e));
                        self.forward_item(lane, b, b + self.piece);
                    } else {
                        self.forward_item(lane, b, e);
                    }
                }
                Work::Symbols(b, e) => {
                    let end = self.pass.piece(b, e);
                    if end < e {
                        lane.work.push(Work::Symbols(end, e));
                    }
                    let table = self.symbols.as_ref().expect("its slots are the work");
                    let to = self.view(lane);
                    let body = self.pass.first();
                    let settled = settle_slots(self.from, to, self.nil(), table, body, b..end);
                    self.pass.add(lane.me, settled);
                }
            }
            if self.batched {
                self.flush(lane);
            }
        }

        /// Batch claims (A.4 as amended by slice WS-R1P.10): the oop slots `start..end` of a scan
        /// item, each reference forwarded at once where it can be — copied already, in a discarded
        /// chunk, or a committed object, which this thread claims and copies into its own chunk as
        /// [`Job::fwd`] does —, an unclaimed object of a label claimed (its H0 `BUSY`) and held in
        /// the lane's batch for [`Job::place_batch`], which places the batch with one
        /// compare-and-swap of the label's open word for many objects. A slot whose object is
        /// claimed already — by another thread, or by this one earlier in its batch — is left in
        /// `waiting` for [`Job::flush`]: a thread that holds claims never waits for one, so no
        /// two threads can wait for each other's (each claim's holder copies and forwards it
        /// without waiting for any claim; `tests/copy_model.rs`'s claims model).
        fn gather(&self, lane: &mut Lane<'a>, start: usize, end: usize) {
            for s in start..end {
                let w = Oop::from_raw(self.view(lane).load(s));
                if !w.is_reference() {
                    continue;
                }
                // ADR-033 stage C: the frozen region's references stay (G.2), mapped through
                // the slide in a re-form's copy (G.7; slice WS-FC3).
                if crate::space::in_region_range(self.from.base, w.raw()) {
                    if let Some(m) = self.region_map {
                        self.view(lane).store(s, m.map(w).raw());
                    }
                    continue;
                }
                // ADR-037 E.3 (a): or space 3's (slice WS-Y3).
                let (src, i, is_local) = crate::gc::source(self.from, self.local, w);
                let cell = &src.words[i];
                let mut raw = cell.load(Ordering::Acquire);
                loop {
                    if raw == BUSY {
                        lane.waiting.push(s);
                        break;
                    }
                    if let Some(addr) = Header0::from_raw(raw).forwarding_address() {
                        let f = if addr == 0 {
                            lane.discarded_cleared += 1;
                            self.nil()
                        } else {
                            Oop::from_address(addr)
                        };
                        self.view(lane).store(s, f.raw());
                        break;
                    }
                    match cell.compare_exchange_weak(
                        raw,
                        BUSY,
                        Ordering::Acquire,
                        Ordering::Relaxed,
                    ) {
                        Ok(_) => {
                            self.claimed(lane, s, w, (src, i, is_local), Header0::from_raw(raw));
                            break;
                        }
                        Err(seen) => raw = seen,
                    }
                }
            }
        }

        /// An object this thread claimed in [`Job::gather`], referenced by to-space slot `s`: a
        /// committed one copied into the thread's own chunk at once, a labelled one added to the
        /// batch, which is placed first when it holds another label's objects and afterwards when
        /// it is full.
        fn claimed(
            &self,
            lane: &mut Lane<'a>,
            s: usize,
            w: Oop,
            (src, i, is_local): (View<'a>, usize, bool),
            h0: Header0,
        ) {
            let shape = shape_of(src, i, h0);
            if RESHAPES
                && let Some((reshaping, (at, map))) =
                    self.reshaping.and_then(|r| Some((r, r.map(h0)?)))
            {
                reshaping.count(&mut lane.reshaped, at);
                let f = self.reshape(lane, w, (src, i, is_local), &shape, map);
                self.view(lane).store(s, f.raw());
                return;
            }
            let n = shape.total_words();
            // ADR-037 E.3 (a): space 3's objects are counted (slice WS-Y4) and never labelled
            // (slice WS-Y3).
            let label = if is_local {
                lane.local_words += n as u64;
                u32::MAX
            } else {
                self.chunk_labels
                    [chunk_of(self.from_chunks, i).expect("every object lies in a chunk")]
            };
            if label == u32::MAX {
                let dst = self.lane_target(lane, n);
                let f = self.place::<true>(lane, w, src, i, &shape, dst);
                self.view(lane).store(s, f.raw());
                return;
            }
            if !lane.batch.is_empty() && lane.batch_label != label {
                self.place_batch(lane);
            }
            lane.batch_label = label;
            lane.batch.push(Pending {
                slot: s,
                w,
                i,
                shape,
            });
            lane.batch_words += n;
            if lane.batch.len() >= BATCH_OBJECTS || lane.batch_words >= BATCH_WORDS {
                self.place_batch(lane);
            }
        }

        /// Places the lane's batch (A.4's batch claims): blocks of its objects back to back in its
        /// label's chunks ([`Job::label_block`], one compare-and-swap a block), each object copied
        /// as [`Job::fwd`] copies it and its slot set, each block's range pushed as scan work once
        /// its objects are written.
        fn place_batch(&self, lane: &mut Lane<'a>) {
            if lane.batch.is_empty() {
                return;
            }
            let batch = std::mem::take(&mut lane.batch);
            let mut sizes = std::mem::take(&mut lane.batch_sizes);
            sizes.clear();
            sizes.extend(batch.iter().map(|p| p.shape.total_words()));
            let li = lane.batch_label as usize;
            let mut j = 0;
            while j < batch.len() {
                let (start, k) = self.label_block(li, &sizes[j..]);
                let mut dst = start;
                for p in &batch[j..j + k] {
                    let f = self.place::<true>(lane, p.w, self.from, p.i, &p.shape, dst);
                    self.view(lane).store(p.slot, f.raw());
                    dst += p.shape.total_words();
                }
                lane.work.push(Work::Objects(start, dst));
                j += k;
            }
            lane.batch = batch;
            lane.batch.clear();
            lane.batch_sizes = sizes;
            lane.batch_words = 0;
        }

        /// The end of a scan item under batch claims: the batch placed, then the slots left
        /// waiting forwarded by [`Job::fwd`], which waits for a claimed object's forwarding header
        /// — this thread now holds no claim.
        fn flush(&self, lane: &mut Lane<'a>) {
            self.place_batch(lane);
            while let Some(s) = lane.waiting.pop() {
                let f = self.fwd(lane, Oop::from_raw(self.view(lane).load(s)));
                self.view(lane).store(s, f.raw());
            }
        }

        /// The steps of [`Job::fwd`] after its claim and its target, for the object at from-space
        /// index `i` (reference `w`) that this thread claimed, of shape `shape`, copied to `dst`:
        /// its words, the ephemerons waiting on it released, its forwarding header stored
        /// (release), and what the serial steps collect noted. Answers its to-space reference.
        /// `fwd` keeps its own text of these steps, so that the copy without labels compiles as
        /// it did. Without `BODY` the words past the headers and the length are left as `dst` holds
        /// them ([`Job::reserve`]).
        #[inline]
        fn place<const BODY: bool>(
            &self,
            lane: &mut Lane<'a>,
            w: Oop,
            src: View<'a>,
            i: usize,
            shape: &Shape,
            dst: usize,
        ) -> Oop {
            let n = shape.total_words();
            let h0 = shape.header;
            // ADR-032 F item 4: the words just taken under the lane's view.
            self.cover(lane, dst + n);
            // ADR-023 D.1: only the claim's winner releases the ephemerons waiting on a key.
            let h1 = if h0.gc_mark() {
                lock(&self.deferred).release(src.load(i + 1), &mut lane.released)
            } else {
                src.load(i + 1)
            };
            self.view(lane).store(dst + 1, h1);
            lane.note((h1 >> 32) as u32, self.census_span);
            let end = if BODY { n } else { shape.body_offset };
            #[cfg(any(not(windows), feature = "zeroed-semispaces"))]
            for k in 2..end {
                self.view(lane).store(dst + k, src.load(i + k));
            }
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            for (t, f) in self.view(lane).words[dst + 2..dst + end]
                .iter()
                .zip(&src.words[i + 2..i + end])
            {
                t.store(f.load(Ordering::Relaxed), Ordering::Relaxed);
            }
            self.view(lane).store(dst, h0.without_gc_bits().raw());
            let nref = self.view(lane).address(dst);
            src.words[i].store(Header0::forwarding(nref.raw()).raw(), Ordering::Release);
            lane.objects += 1;
            lane.words += n as u64;
            #[cfg(feature = "gc-census")]
            lane.census_moves.push((w.raw(), nref.raw(), n as u64));
            if h0.has_id() {
                lane.ids
                    .push((nref, ObjectId::from_raw(self.old_ids.raw(w))));
            }
            if matches!(shape.format, Format::Weak | Format::Ephemeron) {
                lane.weak.push(dst);
            }
            nref
        }

        /// **The symbol table's array `w` given its place, its slots not copied** (ADR-038 H (d);
        /// slice WS-S3b): its headers and its length stored in to-space, its forwarding header in
        /// from-space, what the serial steps collect noted, as for a copied object. Its slots are
        /// the pass's to write, all of them ([`settle_slots`]), from the words they hold in
        /// from-space; until then nothing reads them ([`SymbolPass`]). Answers its to-space index.
        /// For the leader, before anything else is copied: no thread has work yet, so none can
        /// reach the array beside it, and it takes no claim.
        fn reserve(&self, lane: &mut Lane<'a>, w: Oop) -> usize {
            let i = self.from.index(w);
            let shape = shape_of(self.from, i, Header0::from_raw(self.from.load(i)));
            let n = shape.total_words();
            let label = if self.chunk_labels.is_empty() {
                u32::MAX
            } else {
                self.chunk_labels
                    [chunk_of(self.from_chunks, i).expect("every object lies in a chunk")]
            };
            let dst = if label == u32::MAX {
                self.lane_target(lane, n)
            } else {
                self.label_target(label as usize, n)
            };
            self.place::<false>(lane, w, self.from, i, &shape, dst);
            #[cfg(any(test, feature = "heap-verify"))]
            for k in shape.body_offset..n {
                self.view(lane).store(dst + k, crate::gc::UNSETTLED);
            }
            dst
        }

        /// A deferred ephemeron or ephemeron root whose key this thread copied (ADR-023 D.1, D.4).
        /// The ephemeron may be another thread's copy, deferred by the leader between phases and
        /// handed here through the index's mutex: on the reservation arm the lane views the
        /// to-space again first (see **Views**).
        fn release(&self, lane: &mut Lane<'a>, waiter: Waiter) {
            match waiter {
                Waiter::Heap(at) => {
                    self.view_again(lane);
                    let shape = self
                        .view(lane)
                        .shape_at(at)
                        .expect("copied objects have valid headers");
                    lane.work.push(Work::Slots(
                        at + shape.body_offset,
                        at + shape.total_words(),
                    ));
                }
                Waiter::Root(k) => self.reach_root(lane, k as usize),
            }
        }

        /// `Copier::reach_root`, the table shared.
        fn reach_root(&self, lane: &mut Lane<'a>, k: usize) {
            let (key, values, range) = {
                let t = lock(&self.roots);
                let range = t.value_range(k);
                (
                    t.keys[k],
                    range.clone().map(|v| t.values[v]).collect::<Vec<Oop>>(),
                    range,
                )
            };
            let key = self.fwd(lane, key);
            let values: Vec<Oop> = values.into_iter().map(|v| self.fwd(lane, v)).collect();
            let mut t = lock(&self.roots);
            t.reached[k] = true;
            t.keys[k] = key;
            for (v, o) in range.zip(values) {
                t.values[v] = o;
            }
        }

        /// Half of `w`, for an idle thread, at an object boundary or a slot; `to` the to-space as
        /// the thread that holds `w` views it.
        fn split(to: View<'_>, w: Work) -> Option<(Work, Work)> {
            match w {
                Work::Slots(b, e) if e - b >= SPLIT_MIN => {
                    let mid = b + (e - b) / 2;
                    Some((Work::Slots(b, mid), Work::Slots(mid, e)))
                }
                Work::Symbols(b, e) if e - b >= SPLIT_MIN => {
                    let mid = b + (e - b) / 2;
                    Some((Work::Symbols(b, mid), Work::Symbols(mid, e)))
                }
                Work::Objects(b, e) if e - b >= SPLIT_MIN => {
                    let half = b + (e - b) / 2;
                    let mut at = b;
                    while at < half {
                        at += to
                            .shape_at(at)
                            .expect("copied objects have valid headers")
                            .total_words();
                    }
                    (at > b && at < e).then_some((Work::Objects(b, at), Work::Objects(at, e)))
                }
                _ => None,
            }
        }

        /// While another thread is idle and this thread's deque is empty: the older half of its
        /// ranges, or half of its one range, into its deque.
        fn donate(&self, lane: &mut Lane<'a>) {
            let deque = &self.deques[lane.me];
            if deque.len.load(Ordering::Relaxed) > 0 {
                return;
            }
            lane.flush_frontier();
            if lane.work.len() >= 2 {
                let n = lane.work.len() / 2;
                deque.give(lane.work.drain(..n));
            } else if let Some(w) = lane.work.pop() {
                match Self::split(self.view(lane), w) {
                    Some((keep, give)) => {
                        lane.work.push(keep);
                        deque.give([give]);
                    }
                    None => lane.work.push(w),
                }
            }
        }

        /// One range from another thread's deque, while this thread is counted busy; its view
        /// covers it (the deque's mutex follows the range's carve; see **Views**).
        fn steal(&self, lane: &mut Lane<'a>) -> bool {
            let n = self.deques.len();
            for k in 1..n {
                let d = &self.deques[(lane.me + k) % n];
                if let Some(w) = d.pop() {
                    self.cover(lane, w.end());
                    lane.work.push(w);
                    return true;
                }
            }
            false
        }

        /// Counts this thread busy again in the current phase, unless the phase is over (its
        /// busy count zero, which nothing raises again).
        fn busy_up(&self) -> bool {
            self.phase
                .try_update(Ordering::AcqRel, Ordering::Acquire, |w| {
                    (w & BUSY_MASK != 0).then_some(w + 1)
                })
                .is_ok()
        }

        /// Counts this thread idle; `true` when it was the last busy one: the phase is over.
        fn busy_down(&self) -> bool {
            self.phase.fetch_sub(1, Ordering::AcqRel) & BUSY_MASK == 1
        }

        /// An idle thread: a range from another thread's deque (`true`), or the phase's end
        /// (`false`). It counts itself busy before it pops, so the phase cannot end while it holds
        /// a range, and idle again when the pop found nothing; its view covers the range taken.
        fn idle_wait(&self, lane: &mut Lane<'a>) -> bool {
            self.idle.fetch_add(1, Ordering::Relaxed);
            let found = 'wait: {
                if self.busy_down() {
                    break 'wait false;
                }
                let n = self.deques.len();
                let mut backoff = Backoff::new();
                loop {
                    if self.phase.load(Ordering::Acquire) & BUSY_MASK == 0 {
                        break 'wait false;
                    }
                    for k in 1..n {
                        let d = &self.deques[(lane.me + k) % n];
                        if d.len.load(Ordering::Relaxed) == 0 {
                            continue;
                        }
                        if !self.busy_up() {
                            break 'wait false;
                        }
                        if let Some(w) = d.pop() {
                            self.cover(lane, w.end());
                            lane.work.push(w);
                            break 'wait true;
                        }
                        if self.busy_down() {
                            break 'wait false;
                        }
                    }
                    backoff.snooze();
                }
            };
            self.idle.fetch_sub(1, Ordering::Relaxed);
            found
        }

        /// One thread's part of a scan phase: its own work, its own donations back, a steal, and
        /// the idle wait, until no thread is busy. Its own deque holds only ranges it gave, which
        /// its view covers already.
        fn run_phase(&self, lane: &mut Lane<'a>) {
            loop {
                while let Some(item) = lane.next() {
                    match item {
                        Item::Waiter(w) => self.release(lane, w),
                        Item::Work(w) => self.process(lane, w),
                    }
                    if self.idle.load(Ordering::Relaxed) > 0 {
                        self.donate(lane);
                    }
                }
                if self.deques[lane.me].take(&mut lane.work) || self.steal(lane) {
                    continue;
                }
                if !self.idle_wait(lane) {
                    return;
                }
            }
        }

        /// The leader's scan (`Copier::scan_all`): a phase every thread of the job may join, once
        /// the leader has work; it returns when no thread is busy and every helper that joined
        /// has left, the weak objects they copied added to `weak`.
        fn scan(&self, lane: &mut Lane<'a>, weak: &mut Vec<usize>) {
            weak.append(&mut lane.weak);
            if !lane.has_work() {
                return;
            }
            lane.flush_frontier();
            self.left.store(0, Ordering::Relaxed);
            let generation = (self.phase.load(Ordering::Relaxed) >> 32) + 1;
            self.phase
                .store(generation << 32 | REGISTERED_ONE | 1, Ordering::Release);
            if self.deques.len() > 1 && lane.work.len() >= 2 {
                let n = lane.work.len() / 2;
                self.deques[lane.me].give(lane.work.drain(..n));
            }
            self.run_phase(lane);
            let registered = ((self.phase.load(Ordering::Acquire) >> 16) & BUSY_MASK) as usize;
            let mut backoff = Backoff::new();
            while self.left.load(Ordering::Acquire) + 1 < registered {
                backoff.snooze();
            }
            weak.append(&mut lock(&self.weak_in));
            weak.append(&mut lane.weak);
        }

        /// The job's end: no phase opens any more and the helpers leave.
        fn finish(&self) {
            self.finished.store(true, Ordering::Release);
        }
    }

    /// Ends the job when the leader's part of the copy ends — normally, or by a panic, so that no
    /// helper waits for a phase that will not come — and withdraws it from the heap's job slot.
    struct Finish<'j, 'a, const RESHAPES: bool> {
        job: &'j Job<'a, RESHAPES>,
        slot: Option<&'j super::JobSlot>,
    }

    impl<const RESHAPES: bool> Drop for Finish<'_, '_, RESHAPES> {
        fn drop(&mut self) {
            self.job.finish();
            if let Some(slot) = self.slot {
                slot.retract();
            }
        }
    }

    impl<const RESHAPES: bool> Helpable for Job<'_, RESHAPES> {
        fn participate(&self) -> bool {
            if self.finished.load(Ordering::Acquire) {
                return false;
            }
            let me = self.next_seat.fetch_add(1, Ordering::Relaxed);
            if me >= self.deques.len() {
                return false;
            }
            let mut lane = Lane::new(me, self.to);
            let mut seen = 0;
            loop {
                let mut backoff = Backoff::new();
                loop {
                    if self.finished.load(Ordering::Acquire) {
                        #[cfg(test)]
                        self.pass.hold();
                        if lane.touched() {
                            lock(&self.lanes).push(lane);
                        }
                        return true;
                    }
                    let w = self.phase.load(Ordering::Acquire);
                    let generation = w >> 32;
                    if generation != seen {
                        if w & BUSY_MASK == 0 {
                            // A phase that ended before this thread came.
                            seen = generation;
                        } else if self
                            .phase
                            .compare_exchange_weak(
                                w,
                                w + REGISTERED_ONE + 1,
                                Ordering::AcqRel,
                                Ordering::Acquire,
                            )
                            .is_ok()
                        {
                            seen = generation;
                            break;
                        } else {
                            continue;
                        }
                    }
                    backoff.snooze();
                }
                self.run_phase(&mut lane);
                lock(&self.weak_in).append(&mut lane.weak);
                self.left.fetch_add(1, Ordering::Release);
            }
        }
    }

    /// The phases' clock (measuring build `gc-log`): each lap the time since the last.
    #[cfg(feature = "gc-log")]
    struct Laps {
        last: std::time::Instant,
        pending: u64,
        log: crate::gc_log::ParLog,
    }

    #[cfg(feature = "gc-log")]
    impl Laps {
        fn lap(&mut self) -> u64 {
            let now = std::time::Instant::now();
            let ns = now.saturating_duration_since(self.last).as_nanos() as u64;
            self.last = now;
            ns
        }

        /// The time since the last lap and the serial time a scan interrupted, for one step.
        fn close(&mut self) -> u64 {
            self.lap() + std::mem::take(&mut self.pending)
        }

        /// A scan begins: the serial step it interrupts keeps its time so far.
        fn scan_begin(&mut self) {
            let ns = self.lap();
            self.pending += ns;
        }

        fn scan_end(&mut self) {
            let ns = self.lap();
            self.log.scan_ns += ns;
        }
    }

    /// Adds the time since the last lap to a step of the log (nothing without `gc-log`).
    macro_rules! lap {
        ($laps:expr, $field:ident) => {
            #[cfg(feature = "gc-log")]
            {
                let ns = $laps.close();
                $laps.log.$field += ns;
            }
        };
    }

    /// The leader's side of a collection: its own lane and the serial steps, those of
    /// `crate::copier::Copier` with every copy through [`Job::fwd`]. On the reservation arm its
    /// lane's view is taken again after every scan phase, whose helpers carved (see **Views**).
    struct Leader<'j, 'a, const RESHAPES: bool> {
        job: &'j Job<'a, RESHAPES>,
        lane: Lane<'a>,
        weak: Vec<usize>,
        settled: usize,
        weak_pass: Vec<usize>,
        roots_taken: bool,
        /// Every ephemeron strong: an image's relocation (ADR-023 D.6).
        ephemerons_strong: bool,
        weak_strong: u64,
        weak_values: u64,
        ephemerons_cleared: u64,
        ephemerons_deferred: u64,
        #[cfg(feature = "gc-log")]
        laps: Laps,
    }

    impl<'a, const RESHAPES: bool> Leader<'_, 'a, RESHAPES> {
        fn fwd(&mut self, w: Oop) -> Oop {
            self.job.fwd(&mut self.lane, w)
        }

        /// The to-space as the leader views it (see **Views**).
        #[inline(always)]
        fn to(&self) -> View<'a> {
            self.job.view(&self.lane)
        }

        /// A scan phase, after which the leader views the to-space again: the helpers that left
        /// it carved, and their `left` count and the weak objects they handed in follow their
        /// carves (on the reservation arm; nothing off it).
        fn scan(&mut self) {
            #[cfg(feature = "gc-log")]
            self.laps.scan_begin();
            self.job.scan(&mut self.lane, &mut self.weak);
            self.job.view_again(&mut self.lane);
            #[cfg(feature = "gc-log")]
            self.laps.scan_end();
        }

        fn forward_slots(&mut self, at: usize) {
            let shape = self
                .to()
                .shape_at(at)
                .expect("copied objects have valid headers");
            self.job.forward(
                &mut self.lane,
                at + shape.body_offset,
                at + shape.total_words(),
            );
        }

        fn defer(&mut self, ki: usize, waiter: Waiter) {
            lock(&self.job.deferred).defer(self.job.from, self.job.local, ki, waiter);
            self.ephemerons_deferred += 1;
        }

        fn clear_ephemeron(&mut self, at: usize, shape: &Shape) {
            let nil = self.job.nil();
            for s in at + shape.body_offset..at + shape.total_words() {
                self.to().store(s, nil.raw());
            }
            self.ephemerons_cleared += 1;
        }

        fn decide_ephemeron(&mut self, at: usize, shape: &Shape) {
            if shape.len == 0 {
                return;
            }
            let key = Oop::from_raw(self.to().load(at + shape.body_offset));
            match key_state(self.job.from, self.job.local, key) {
                KeyState::Reached => self.forward_slots(at),
                KeyState::Discarded => self.clear_ephemeron(at, shape),
                KeyState::Pending(ki) => self.defer(ki, Waiter::Heap(at)),
            }
        }

        fn take_roots(&mut self, roots: EphemeronRootTable) {
            let keys: Vec<Oop> = roots.keys[..roots.len()].to_vec();
            *lock(&self.job.roots) = roots;
            self.roots_taken = true;
            for (k, key) in keys.into_iter().enumerate() {
                match key_state(self.job.from, self.job.local, key) {
                    KeyState::Reached => self.job.reach_root(&mut self.lane, k),
                    KeyState::Discarded => {}
                    KeyState::Pending(ki) => self.defer(ki, Waiter::Root(k as u32)),
                }
            }
        }

        fn finish_ephemerons(&mut self) {
            let left = {
                let mut deferred = lock(&self.job.deferred);
                if deferred.is_empty() {
                    return;
                }
                deferred.drain(self.job.from, self.job.local)
            };
            for waiter in left {
                if let Waiter::Heap(at) = waiter {
                    let shape = self
                        .to()
                        .shape_at(at)
                        .expect("copied objects have valid headers");
                    self.clear_ephemeron(at, &shape);
                }
            }
        }

        /// `Copier::settle_weak`, its scans parallel.
        fn settle_weak(&mut self, policy: &mut dyn WeakPolicy) {
            let mut last: Option<(u32, WeakTreatment)> = None;
            let ephemerons_strong = self.ephemerons_strong;
            while self.settled < self.weak.len() {
                while self.settled < self.weak.len() {
                    let at = self.weak[self.settled];
                    self.settled += 1;
                    let tag = (self.to().load(at + 1) >> 32) as u32;
                    let treatment = match last {
                        Some((seen, treatment)) if seen == tag => treatment,
                        _ => {
                            let treatment = policy.treatment(tag);
                            last = Some((tag, treatment));
                            treatment
                        }
                    };
                    let shape = self
                        .to()
                        .shape_at(at)
                        .expect("copied objects have valid headers");
                    if shape.format == Format::Ephemeron {
                        if ephemerons_strong || treatment == WeakTreatment::Strong {
                            self.weak_strong += 1;
                            self.forward_slots(at);
                        } else {
                            self.decide_ephemeron(at, &shape);
                        }
                        continue;
                    }
                    let slots = at + shape.body_offset..at + shape.total_words();
                    match treatment {
                        WeakTreatment::Strong => {
                            self.weak_strong += 1;
                            self.job.forward(&mut self.lane, slots.start, slots.end);
                        }
                        WeakTreatment::Application => {
                            for s in slots {
                                let w = Oop::from_raw(self.to().load(s));
                                if !w.is_reference() {
                                    continue;
                                }
                                // ADR-033 stage C: a referent in the frozen region is always
                                // reached; the weak pass keeps it.
                                if crate::space::in_region_range(self.job.from.base, w.raw()) {
                                    continue;
                                }
                                // A referent already copied, or in a discarded chunk, is the weak
                                // pass's; an uncopied value is kept here. ADR-037 E.3 (a): space
                                // 3's referents alike (slice WS-Y3).
                                let (space, i, _) =
                                    crate::gc::source(self.job.from, self.job.local, w);
                                let h0 = Header0::from_raw(space.load(i));
                                if h0.forwarding_address().is_none()
                                    && h0.branch() == mt_core::Branch::Value
                                {
                                    self.weak_values += 1;
                                    self.fwd(w);
                                }
                            }
                            self.weak_pass.push(at);
                        }
                        WeakTreatment::Allocation => self.weak_pass.push(at),
                    }
                }
                self.scan();
            }
        }

        /// The symbol table's array, the copy's first object: its place reserved
        /// ([`Job::reserve`]), its slots never taken as work, whoever settles them — this thread
        /// alone and a re-form's rebuild read them in from-space as the shared pass does, so there
        /// is one form for all three. `Copier::copy_unscanned` copies the whole array.
        fn reserve_symbols(&mut self, w: Oop) -> usize {
            let at = self.job.reserve(&mut self.lane, w);
            let end = at
                + self
                    .to()
                    .shape_at(at)
                    .expect("copied objects have valid headers")
                    .total_words();
            if let Some(open) = &mut self.lane.open
                && open.taken == at
            {
                open.taken = end;
            }
            self.lane.work.retain(|w| *w != Work::Objects(at, end));
            at
        }

        /// The symbol table's pass shared by the job's threads ([`SymbolPass`]; ADR-038 H (d),
        /// slice WS-S3), its array's place at `at`: a phase of the job after the fixpoint's last,
        /// then the counts. `None` when the pass stays the leader's
        /// ([`settle_alone`](Self::settle_alone)).
        fn share_symbols(&mut self, at: usize) -> Option<crate::gc::SymbolsSettled> {
            let job = self.job;
            let table = job.symbols.as_ref()?;
            if job.region_map.is_some() {
                return None;
            }
            let to = self.to();
            let body = at
                + to.shape_at(at)
                    .expect("copied objects have valid headers")
                    .body_offset;
            let slots = body..body + table.slots;
            let ranges = job.pass.ranges(slots, job.deques.len())?;
            debug_assert!(
                !self.lane.has_work(),
                "nothing is left to copy before the symbol table's pass"
            );
            let ranges = ranges.rev().map(|(b, e)| Work::Symbols(b, e));
            self.lane.work.extend(ranges);
            // Not `Leader::scan`: nothing is carved in this phase, and its time is the pass's.
            job.scan(&mut self.lane, &mut self.weak);
            let settled = job.pass.total(table.slots);
            let tombstones = table.tombstones + settled.dropped;
            store_table_counts(job.from, to, table, settled.kept, tombstones);
            Some(crate::gc::SymbolsSettled {
                dropped: settled.dropped as u64,
                slots: settled.slots as u64,
            })
        }

        /// The symbol table's pass on the leader alone ([`settle_symbols`]; slice WS-S3c), its
        /// array's place at `at` and the frozen region `region` for a re-form's rebuild. No phase
        /// follows, so the job is finished first: the helpers leave it while the leader settles, and
        /// their end (`Finish`'s drop) overlaps the pass instead of coming before it.
        ///
        /// **What the pass reads is there without that end.** Every word a helper stores for the
        /// copy, forwarding headers and to-space alike, it stores in a phase, before it counts
        /// itself out of it: `left.fetch_add(1, Release)` in `Job::participate`. The leader left
        /// that phase, the last scan's too, by `left.load(Acquire)` in `Job::scan`, once every
        /// helper registered in it was counted; none registers in a phase that ended. So each of
        /// those stores happens before the pass (`copy_model.rs`, its form with the leader's pass).
        ///
        /// **What a helper still touches** once it was counted out of the last phase: the phase
        /// word and `finished`, by loads; its own lane — its open chunk's bounds, its counters,
        /// pairs, tags and censuses' records —, which it moves to `Job::lanes` under that mutex, or
        /// drops when it copied nothing; and the job slot's words. One that comes late takes a seat
        /// at most, reads the to-space's top for its lane's view and leaves. The pass reads and
        /// stores none of these; the leader merges the lanes after the retract has seen every
        /// helper out.
        fn settle_alone(&self, at: usize, region: &Space) -> crate::gc::SymbolsSettled {
            let job = self.job;
            let Some(table) = job.symbols.as_ref() else {
                return crate::gc::SymbolsSettled::default();
            };
            job.finish();
            #[cfg(test)]
            job.pass
                .await_held(job.next_seat.load(Ordering::SeqCst).min(job.deques.len()) - 1);
            let reform = job.region_map.map(|map| (map, region.view()));
            let settled = settle_symbols(job.from, self.to(), job.nil(), table, at, reform);
            #[cfg(test)]
            job.pass.let_go();
            settled
        }
    }

    /// Merges ascending lists of chunks into one ascending table (A.4: a k-way merge where the
    /// prototype sorted).
    fn merge_chunks(lists: Vec<Vec<Chunk>>) -> Vec<Chunk> {
        let total = lists.iter().map(Vec::len).sum();
        let mut out = Vec::with_capacity(total);
        let mut heads: BinaryHeap<std::cmp::Reverse<(usize, usize, usize)>> = lists
            .iter()
            .enumerate()
            .filter_map(|(l, list)| list.first().map(|c| std::cmp::Reverse((c.start, l, 0))))
            .collect();
        while let Some(std::cmp::Reverse((_, l, p))) = heads.pop() {
            out.push(lists[l][p]);
            if let Some(next) = lists[l].get(p + 1) {
                heads.push(std::cmp::Reverse((next.start, l, p + 1)));
            }
        }
        debug_assert!(
            out.windows(2).all(|w| w[0].end <= w[1].start),
            "the merged chunks are ascending and disjoint"
        );
        out
    }

    impl SharedHeap {
        /// The collection's copy with `threads` copying threads, the leader included (see the
        /// module documentation): the same roots, the same weak policy, ephemerons and symbol
        /// table, the same answer as `Copier`'s, at any thread count. Offers `threads − 1` seats
        /// through the heap's job slot and unparks the held idle workers among `lent`, so that
        /// they join; with one thread it publishes nothing. `live` is the last collection's live
        /// words, which size the threads' chunks; `started` is the collection's start (the steps'
        /// clock, `gc-log`).
        #[allow(clippy::too_many_arguments)]
        pub(crate) fn copy_parallel(
            &self,
            from: &Space,
            to: &Space,
            from_chunks: &[Chunk],
            old_ids: &IdTable,
            roots: &mut [&mut dyn Roots],
            lent: &[&WorkerSlot],
            census: &mut TagCensus,
            weak_policy: WeakPolicySource<'_>,
            threads: usize,
            live: usize,
            reshaping: Option<Reshaping<'_>>,
            #[cfg(feature = "gc-log")] started: std::time::Instant,
        ) -> Collected {
            // Two copies of the code, so that a collection that reshapes nothing asks nothing.
            let copy = if reshaping.is_some() {
                Self::copy_as::<true>
            } else {
                Self::copy_as::<false>
            };
            copy(
                self,
                from,
                to,
                from_chunks,
                old_ids,
                roots,
                lent,
                census,
                weak_policy,
                threads,
                live,
                reshaping,
                #[cfg(feature = "gc-log")]
                started,
            )
        }

        /// [`copy_parallel`](Self::copy_parallel) in its two forms.
        #[allow(clippy::too_many_arguments)]
        fn copy_as<const RESHAPES: bool>(
            &self,
            from: &Space,
            to: &Space,
            from_chunks: &[Chunk],
            old_ids: &IdTable,
            roots: &mut [&mut dyn Roots],
            lent: &[&WorkerSlot],
            census: &mut TagCensus,
            weak_policy: WeakPolicySource<'_>,
            threads: usize,
            live: usize,
            reshaping: Option<Reshaping<'_>>,
            #[cfg(feature = "gc-log")] started: std::time::Instant,
        ) -> Collected {
            let threads = threads.clamp(1, super::MAX_COPY_THREADS as usize);
            to.reset();
            let serial_chunk = crate::space::copy_chunk_words_for(self.config.max_words);
            // The chunks' tails are paid from a budget in every copy (ADR-031 J.2's form, K15's,
            // since the review's finding m3 with or without a heap limit): the reservation less
            // the from-space's carved words, so that the objects — at most those words — and the
            // tails never pass the to-space's reservation, however many threads and labels open
            // chunks (`chunk_for` answers a chunk of the object's size once it is spent).
            // ADR-037 E.3 (a) (slice WS-Y3): space 3's carved words are the copy's to hold too.
            let local_top = if self.low_latency() {
                self.local_space().top()
            } else {
                0
            };
            // A copy that reshapes has the room that was tested for it (`Job::fill_up`).
            let tail_budget = Some(AtomicUsize::new(
                reshaping.map_or(
                    self.config
                        .max_words
                        .saturating_sub(from.top())
                        .saturating_sub(local_top),
                    |reshaping| reshaping.tails,
                ),
            ));
            // ADR-027 B.1 (ii), ADR-032 F item 4: on the reservation's arm the from-space viewed
            // once for the collection — nothing is carved off it while the world is stopped —, the
            // to-space by each copying thread (see **Views**).
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            let from = from.view();
            for c in from_chunks.iter().filter(|c| c.discarded) {
                let mut i = c.start;
                while i < c.top {
                    let n = from
                        .shape_at(i)
                        .expect("heap invariant: valid header")
                        .total_words();
                    from.store(i, Header0::FORWARDED);
                    i += n;
                }
            }
            let symbols = SymbolTable::find(from, self.image_root(), self.nil());
            debug_assert!(
                symbols.is_none()
                    || !matches!(
                        self.symbols.try_lock(),
                        Err(std::sync::TryLockError::WouldBlock)
                    ),
                "the symbol lock is never held across a safepoint (ADR-023 D.3)"
            );
            let mut new_ids =
                std::mem::take(&mut *self.spare_ids.lock().unwrap_or_else(|e| e.into_inner()));
            new_ids.clear_for(old_ids.len());
            // The labels of the chunks not discarded, each with its slot (A.4).
            let mut label_ids: Vec<AttemptId> = from_chunks
                .iter()
                .filter(|c| !c.discarded)
                .filter_map(|c| c.attempt)
                .collect();
            label_ids.sort_unstable_by_key(|a| a.0);
            label_ids.dedup();
            let chunk_labels: Vec<u32> = if label_ids.is_empty() {
                Vec::new()
            } else {
                from_chunks
                    .iter()
                    .map(|c| match c.attempt {
                        Some(a) if !c.discarded => label_ids
                            .binary_search_by_key(&a.0, |l| l.0)
                            .map_or(u32::MAX, |i| i as u32),
                        _ => u32::MAX,
                    })
                    .collect()
            };
            // The review's finding m5: a label's open word holds `used` in `USED_BITS` and the
            // chunk's `start + 1` above it.
            assert!(
                serial_chunk < 1 << USED_BITS
                    && (to.max_words() as u64) < (1 << (64 - USED_BITS)) - 1,
                "a label's open word holds its chunk's start and use"
            );
            let labels: Vec<LabelSlot> = label_ids
                .iter()
                .map(|&attempt| LabelSlot {
                    attempt,
                    open: AtomicU64::new(0),
                    chunks: Mutex::new(LabelChunks::default()),
                })
                .collect();
            let lane_chunk_words = super::lane_chunk_words(serial_chunk, threads, live);
            // ADR-024 B.6, ADR-032 E.9, F item 4: on the reservation's arm the to-space committed
            // before anything is copied, up to the from-space's carved words and a chunk's tail
            // for each copying thread and each label, a refusal being the process's out-of-memory
            // report; a carve past it commits on demand (`copy_bound`).
            // ADR-034 C.6 (D125, "Cap it"; slice WS-RC4): within the room its collection's start
            // left under the ceiling (`SharedHeap::fit_copy_commit`); past it the carves commit on
            // demand (`Space::carve_for_copy`).
            // A copy that reshapes has its words committed since its room was tested.
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            if !RESHAPES {
                to.commit_for_copy(
                    copy_bound(
                        from.top() + local_top,
                        threads,
                        lane_chunk_words,
                        labels.len(),
                        serial_chunk,
                    )
                    .min(self.rule.copy_cap()),
                );
            }
            // ADR-033 G.7 (slice WS-FC3): a re-form's map, held for this copy alone.
            let region_map = lock(&self.region_state().map);
            // ADR-038 H (b) (slice WS-S1): a re-form's table laid out at the rehash rule's length.
            if let (Some(table), Some(map)) = (&symbols, region_map.as_ref()) {
                table.shorten(from, map.symbol_slots.unwrap_or(table.slots));
            }
            // ADR-037 E.3 (a) (slice WS-Y3): space 3, viewed once, under `--low-latency` alone.
            let local = self.low_latency().then(|| self.local_space().view());
            let job = Job::<RESHAPES> {
                reshaping,
                old_nil: self.nil().raw(),
                region_map: region_map.as_ref(),
                symbols,
                pass: SymbolPass::new(),
                from,
                local,
                to,
                from_chunks,
                chunk_labels,
                labels,
                lane_chunk_words,
                label_chunk_words: serial_chunk,
                piece: if threads > 1 { PIECE } else { usize::MAX },
                batched: threads > 1 && !label_ids.is_empty(),
                tail_budget,
                old_ids,
                nil: AtomicU64::new(0),
                census_span: census.span(),
                deferred: Mutex::new(EphemeronIndex::default()),
                roots: Mutex::new(EphemeronRootTable::default()),
                deques: (0..threads).map(|_| Donation::new()).collect(),
                next_seat: AtomicUsize::new(1),
                phase: AtomicU64::new(0),
                left: AtomicUsize::new(0),
                idle: AtomicUsize::new(0),
                weak_in: Mutex::new(Vec::new()),
                finished: AtomicBool::new(false),
                lanes: Mutex::new(Vec::new()),
            };
            let mut leader = Leader {
                job: &job,
                lane: Lane::new(0, to),
                weak: Vec::new(),
                settled: 0,
                weak_pass: Vec::new(),
                roots_taken: false,
                ephemerons_strong: matches!(weak_policy, WeakPolicySource::Load),
                weak_strong: 0,
                weak_values: 0,
                ephemerons_cleared: 0,
                ephemerons_deferred: 0,
                #[cfg(feature = "gc-log")]
                laps: Laps {
                    last: started,
                    pending: 0,
                    log: crate::gc_log::ParLog::default(),
                },
            };
            let mut visited: u64 = 0;
            let mut settled = crate::gc::SymbolsSettled::default();
            let mut body = |leader: &mut Leader<'_, '_, RESHAPES>| {
                lap!(leader.laps, prep_ns);
                // ADR-023 D.3: the symbol table's array first, its slots never traced — nor
                // copied (slice WS-S3b).
                #[cfg(feature = "gc-log")]
                let array_start = std::time::Instant::now();
                let symbol_array = job
                    .symbols
                    .as_ref()
                    .map(|table| leader.reserve_symbols(table.array));
                #[cfg(feature = "gc-log")]
                {
                    leader.laps.log.symbol_array_ns = array_start.elapsed().as_nanos() as u64;
                }
                // ADR-023 C.3, D.4: the processes traced from here on report themselves, and the
                // holders of ephemeron roots name their pairs, on this thread.
                weak::begin_reports();
                ephemeron::begin_naming();
                let nil = leader.fwd(self.nil());
                self.nil.store(nil.raw(), Ordering::Relaxed);
                job.nil.store(nil.raw(), Ordering::Relaxed);
                let root = leader.fwd(self.image_root());
                self.image_root.store(root.raw(), Ordering::Relaxed);
                visited = 2;
                self.classes.trace(&mut |o| {
                    visited += 1;
                    *o = leader.fwd(*o);
                });
                // ADR-033 stage C (G.3): the frozen region's outward list, the remembered set's
                // place, forwarded and stored back into the region.
                self.trace_outward(Visit::Copy, &mut |o| {
                    visited += 1;
                    *o = leader.fwd(*o);
                });
                for r in roots.iter_mut() {
                    r.trace(Visit::Copy, &mut |o| {
                        visited += 1;
                        *o = leader.fwd(*o);
                    });
                }
                for slot in lent {
                    slot.trace_lent(Visit::Copy, &mut |o| {
                        visited += 1;
                        *o = leader.fwd(*o);
                    });
                }
                let inside_attempts = weak::end_reports();
                let named = ephemeron::end_naming();
                lap!(leader.laps, roots_ns);
                leader.scan();
                if !named.is_empty() {
                    leader.take_roots(EphemeronRootTable::from_groups(named));
                    lap!(leader.laps, eph_ns);
                    leader.scan();
                }
                if !leader.weak.is_empty() {
                    match weak_policy {
                        WeakPolicySource::Collection(Some(hooks)) => {
                            let mut policy = hooks.weak_policy(&inside_attempts);
                            leader.settle_weak(&mut *policy);
                        }
                        WeakPolicySource::Collection(None) => {
                            leader.settle_weak(&mut DefaultWeakPolicy)
                        }
                        WeakPolicySource::Load => leader.settle_weak(&mut LoadPolicy),
                    }
                }
                lap!(leader.laps, weak_ns);
                leader.finish_ephemerons();
                lap!(leader.laps, eph_ns);
                // ADR-023 D.3: the strong edges are closed and the fixpoint done — nothing copies
                // a Symbol from here on (ADR-038 H (d)).
                if let Some(at) = symbol_array {
                    settled = leader
                        .share_symbols(at)
                        .unwrap_or_else(|| leader.settle_alone(at, self.region_space()));
                }
                lap!(leader.laps, symbols_ns);
            };
            if threads > 1 {
                let slot = self.copiers.slot();
                // SAFETY: the job, once published to the heap's job slot, is withdrawn by
                // `retract` (`Finish`'s drop) below, which waits until no helper is inside it,
                // before `job` goes out of scope. A slot another heap's job holds leaves the copy
                // to the leader (`JobSlot::publish`).
                let published = unsafe { slot.publish(&job, threads - 1) };
                let _finish = Finish {
                    job: &job,
                    slot: published.then_some(slot),
                };
                if published {
                    for slot in lent {
                        slot.wake_for_seats();
                    }
                }
                super::or_abort("leader", || body(&mut leader));
            } else {
                let _finish = Finish {
                    job: &job,
                    slot: None,
                };
                body(&mut leader);
            }
            lap!(leader.laps, join_ns);
            // The helpers are gone: on the reservation's arm the to-space viewed once more (the
            // job's retraction waited for every helper, after their carves).
            #[cfg(all(windows, not(feature = "zeroed-semispaces")))]
            let to = to.view();
            let weak_cleared = process_weak(
                from,
                job.local,
                to,
                job.nil(),
                &leader.weak_pass,
                job.region_map,
            );
            lap!(leader.laps, weakpass_ns);
            let mut lanes = std::mem::take(&mut *lock(&job.lanes));
            let Leader {
                lane,
                roots_taken,
                weak_strong,
                weak_values,
                ephemerons_cleared,
                ephemerons_deferred,
                #[cfg(feature = "gc-log")]
                mut laps,
                ..
            } = leader;
            lanes.push(lane);
            let (mut objects, mut discarded_cleared, mut live_words) = (0, 0, 0);
            let reshaped = lanes.iter().fold(Vec::new(), |sum: Vec<u64>, lane| {
                if sum.is_empty() {
                    return lane.reshaped.clone();
                }
                let mine = lane.reshaped.iter().copied().chain(std::iter::repeat(0));
                sum.iter().zip(mine).map(|(a, b)| a + b).collect()
            });
            let mut local_words = 0u64;
            #[cfg(feature = "gc-census")]
            let mut census_moves = Vec::new();
            #[cfg(feature = "gc-log")]
            let (mut lane_min, mut lane_max) = (u64::MAX, 0u64);
            let mut lists: Vec<Vec<Chunk>> = Vec::with_capacity(lanes.len() + job.labels.len());
            for lane in &mut lanes {
                lists.push(std::mem::take(&mut lane.chunks));
                objects += lane.objects;
                discarded_cleared += lane.discarded_cleared;
                live_words += lane.words;
                local_words += lane.local_words;
                #[cfg(feature = "gc-log")]
                {
                    lane_min = lane_min.min(lane.words);
                    lane_max = lane_max.max(lane.words);
                }
                #[cfg(feature = "gc-census")]
                census_moves.append(&mut lane.census_moves);
            }
            for slot in &job.labels {
                let mut chunks = lock(&slot.chunks);
                if let Some(at) = chunks.open_at {
                    let (start, used) = unpack(slot.open.load(Ordering::Acquire));
                    debug_assert_eq!(chunks.list[at].start, start);
                    chunks.list[at].top = start + used;
                }
                lists.push(std::mem::take(&mut chunks.list));
            }
            // The review's finding m6: the threads that copied something, the leader among them
            // when it did; a seat taken too late copies nothing.
            let copied_threads = lanes.iter().filter(|l| l.objects > 0).count().max(1);
            let chunks = merge_chunks(lists);
            lap!(laps, join_ns);
            for lane in &lanes {
                for &(oop, id) in &lane.ids {
                    new_ids.insert(oop, id);
                }
            }
            lap!(laps, ids_ns);
            for lane in &lanes {
                for &tag in &lane.tags {
                    census.note(tag);
                }
            }
            lap!(laps, census_ns);
            // ADR-037 E.3 (a) (slice WS-Y4): the live words the stop took from space 3.
            self.local_note_stop_words(usize::try_from(local_words).unwrap_or(usize::MAX));
            let ephemeron_roots = if roots_taken {
                std::mem::take(&mut *lock(&job.roots))
            } else {
                EphemeronRootTable::default()
            };
            Collected {
                chunks,
                ids: new_ids,
                objects,
                reshaped,
                live_words,
                threads: copied_threads,
                #[cfg(feature = "gc-census")]
                census_moves,
                weak_cleared,
                weak_strong,
                weak_values,
                ephemerons_cleared,
                ephemerons_deferred,
                discarded_cleared,
                symbols_dropped: settled.dropped,
                roots: visited,
                ephemeron_roots,
                #[cfg(feature = "gc-log")]
                par: Some({
                    let mut log = laps.log;
                    log.threads = copied_threads as u32;
                    log.symbol_slots = settled.slots;
                    log.lane_words_min = if lanes.len() < threads { 0 } else { lane_min };
                    log.lane_words_max = lane_max;
                    log.last = Some(laps.last);
                    log
                }),
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_open_word_packs_a_start_and_the_words_used() {
            for (start, used) in [(0, 0), (0, 65_536), (1 << 33, 17), ((1 << 40) - 1, 4096)] {
                assert_eq!(unpack(pack(start, used)), (start, used));
            }
            assert_ne!(pack(0, 0), 0, "a label's first chunk differs from none");
        }

        #[test]
        fn the_merge_of_ascending_lists_is_the_sorted_table() {
            let chunk = |start, end| Chunk {
                start,
                end,
                top: end,
                attempt: None,
                discarded: false,
            };
            let lists = vec![
                vec![chunk(0, 4), chunk(10, 12), chunk(20, 30)],
                vec![],
                vec![chunk(4, 10), chunk(30, 31)],
                vec![chunk(12, 20)],
            ];
            let merged = merge_chunks(lists);
            assert_eq!(
                merged.iter().map(|c| c.start).collect::<Vec<_>>(),
                [0, 4, 10, 12, 20, 30]
            );
        }

        /// ADR-032 A.4, E.9, F item 4: the reservation arm's commit ahead counts a committed
        /// chunk's tail once for each copying thread and a label's once, whatever the threads —
        /// the label's chunk is theirs to share —, beside the from-space's carved words; one
        /// thread with no label is the serial copy's bound for committed state.
        #[test]
        fn the_commit_ahead_counts_a_tail_per_thread_and_per_label() {
            let serial = 65_536;
            assert_eq!(copy_bound(1000, 1, serial, 0, serial), 1000 + serial);
            let lane = super::super::lane_chunk_words(serial, 15, 0);
            assert_eq!(copy_bound(1000, 15, lane, 0, serial), 1000 + 15 * lane);
            assert_eq!(
                copy_bound(1000, 15, lane, 3, serial),
                1000 + 15 * lane + 3 * serial,
                "a label's tail once, not once a thread"
            );
            let wide = super::super::lane_chunk_words(serial, 127, 0);
            assert_eq!(copy_bound(0, 127, wide, 1, serial), 127 * wide + serial);
            assert_eq!(
                copy_bound(usize::MAX - 1, 4096, serial, 9, serial),
                usize::MAX
            );
        }

        #[test]
        fn a_threads_chunk_grows_with_the_live_heap_up_to_the_serial_chunk() {
            assert_eq!(super::super::lane_chunk_words(65_536, 1, 0), 65_536);
            assert_eq!(super::super::lane_chunk_words(65_536, 15, 0), 4369);
            assert_eq!(
                super::super::lane_chunk_words(65_536, 15, 143_335_098),
                8748
            );
            assert_eq!(super::super::lane_chunk_words(65_536, 15, 1 << 31), 65_536);
            assert_eq!(super::super::lane_chunk_words(1024, 64, 0), 64);
        }
    }
}
