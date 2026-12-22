//! The model check of the collector's copy (ADR-032 A.3, G.4; slice WS-R1P.1): "the job slot's
//! publish, seat-taking and retract (`users` and `seats`, sequentially consistent) and the phases'
//! end are model-checked with seeded defects". Its models, each over every interleaving of its
//! steps by stateright's breadth-first search, checked against the record and the protocol of
//! `mt_heap`'s `gc_par` module, not against the code, which `mt-heap`'s `copy_tests` test.
//!
//! # The job slot (`JobSlot`)
//!
//! A leader publishes each round's job — it claims the slot by storing the job's entry (how a
//! helper takes part in a job of its type, `join::<H>`; slices WS-K98, WS-K99), then stores the
//! seats, then the job's address —, runs it, and retracts it: the address cleared, then a wait
//! until no helper is inside, then the seats cleared, then the entry, the claim; then the job is
//! freed (its frame returns). Each round's job is of another type, its entry another. Helpers look
//! at the slot: a look that finds a job and a seat raises `users`, loads the address, takes a seat
//! (`seats` decremented while positive), loads the entry, takes part through it, and lowers
//! `users`. Each atomic operation is one step; the accesses are sequentially consistent.
//!
//! What the model leaves out: the job is built — every store of the leader's to it done — before
//! the publish's first step, as the source orders it; that the compiler keeps that order is not a
//! step of this model (WS-K98's defect was a store the code generator moved past the release
//! store), and the code keeps it by a call boundary, `publish` never inlined and storing nothing
//! but the slot's ordered words. One leader: its claim (a compare-and-swap of the entry from null)
//! always succeeds; a second heap's leader that finds the slot claimed stores nothing and runs its
//! job alone, which no step here needs.
//!
//! - **(U)** no helper takes part in a job that was freed: whenever a helper is inside a round's
//!   job, that job lives;
//! - **(S)** a round has at most its seats of helpers;
//! - **(P)** a helper takes part through its job's own entry: the entry it loads after the address
//!   is the one stored with that address, never none or an earlier job's;
//! - **(J)** no state is stuck: every terminal state has the leader done.
//!
//! # The phases' end (`Job::run_phase`, `Job::idle_wait`, `Job::scan`)
//!
//! The leader opens a phase with work and counts itself busy; helpers join by raising the busy
//! count while it is positive. A busy thread processes its private work (each item may create
//! more, within a budget), donates half of its private stack to its own deque while a thread is
//! idle and its deque is empty, takes its own deque back, steals from another's deque, and goes
//! idle — the busy count lowered — once its private stack and its own deque are empty. An idle
//! thread sees the phase end at a busy count of zero, or raises the count (refused at zero),
//! pops from a deque and is busy again, or lowers the count again when the pop found nothing.
//! A thread that saw the end leaves; the leader waits until every helper that joined has left.
//!
//! - **(E)** once the busy count reached zero no work is left anywhere — no private item, no
//!   deque item, no busy thread — and the count stays zero;
//! - **(D)** the leader goes on only once every helper that joined the phase has left it;
//! - **(W)** no work is lost and no state is stuck: every terminal state has the leader done and
//!   every item created processed.
//!
//! # Consecutive phases (`Job::scan`, `Job::participate`; the review's finding m1)
//!
//! The leader opens one phase after another — it resets `left`, publishes the phase's word
//! (generation, one registered, one busy), works, goes idle, waits for the busy count's zero and
//! then until every helper that registered has left — and at the end finishes the job and
//! retracts it, waiting until no helper is inside. A helper enters the job, reads the phase word,
//! registers by a compare-and-swap of the word it read when its generation is new and its busy
//! count positive (a phase that ended before it came is skipped), works and goes idle, sees the
//! end, hands in its weak objects, counts itself left and looks again; it leaves the job when it
//! is finished. The work inside a phase is abstracted (the model above checks it); two helpers,
//! two phases.
//!
//! - **(E2)** no thread registers in a phase whose busy count reached zero;
//! - **(D2)** the leader goes on from a phase only once every helper registered in it handed in;
//! - **(J2)** no state is stuck: every terminal state has the leader done and every helper out.
//!
//! # The symbol table's pass (`mt_heap`'s `gc::SymbolPass`; ADR-038 H (d); slice WS-S3)
//!
//! The same model: its first phase is the last that copies, its second the pass over the symbol
//! table, which reads by relaxed loads what was stored before it (and in its other form, below, the
//! pass is the leader's alone, once it has finished the job, slice WS-S3c):
//!
//! - the array as the mutators left it in from-space, whose slots the pass reads there, and its
//!   place in to-space, which the leader reserved (slice WS-S3b): both the leader's at the start;
//! - a survivor's forwarding header, or its bit, stored in the first phase by any thread;
//! - what the leader stores between the two phases: the survivors it copies there itself, for the
//!   weak policy or the ephemerons, and where the array's slots begin.
//!
//! So here, beside the steps' order, **what each thread has seen** is modelled: a mask of the
//! stores that happen before its next step, handed on by a release and an acquire of the phase word
//! and of `left`, and by nothing else. A thread stores its copy, and settles its pieces — their
//! slots in to-space — and adds their counts, while it is busy: in the step that lowers the busy
//! count, before it. A plain store of the phase word hands on its thread's mask alone, a
//! read-modify-write adds to the word's. After the job the leader ends the stop, which hands on
//! what it has seen to the mutators.
//!
//! - **(V)** whenever a thread settles a piece, no store the pass reads is still to come and it has
//!   seen every one;
//! - **(T)** the leader sums the pieces' counts, and later gives the job up, only when no thread is
//!   settling any more and it has seen every piece settled;
//! - **(M)** a mutator that runs after the stop, a stopped worker that did not help among them, sees
//!   every piece settled, and none is settled any more.
//!
//! **The leader's pass** (`Leader::settle_alone`; slice WS-S3c), for a table the threads do not
//! share: one phase, the last that copies; then the leader finishes the job, settles the whole table
//! as one step while the helpers leave, and retracts the job. The same properties, all but (T),
//! whose counts are the leader's own: (V) says that the last phase's end alone hands on what the
//! pass reads. What a helper touches as it leaves — its lane — the pass neither reads nor stores;
//! the model has no step for it.
//!
//! # Batch claims (`Job::gather`, `Job::place_batch`, `Job::label_block`; slice WS-R1P.10)
//!
//! With helpers, a thread scanning an item claims the unclaimed objects of a label its slots
//! reference (each claim a compare-and-swap of the object's header to `BUSY`), holds them in a
//! batch of at most a cap, and places the batch in blocks: it reads the label's open word and
//! takes as many of the batch's leading objects as fit in the open chunk by one compare-and-swap
//! of the word (a failure re-reads it); when not even the first fits, it takes the label's mutex,
//! reads the word again — another thread's refill or claims since its reading send it back to the
//! compare-and-swap — and carves a new chunk, installing it with as many objects as fit (the old
//! chunk's top fixed at the word's use), or a chunk of its own for an object larger than a chunk;
//! then it copies the block's objects one by one, each forwarded. A slot whose object is claimed
//! already (by another thread, or by itself in its batch) waits until the batch is placed; then
//! the thread waits for each such object's forwarding, holding no claim. Two threads, five
//! objects (one larger than a chunk), a chunk of three words, a cap of two.
//!
//! - **(K)** no state is stuck: every terminal state has every thread done and every object
//!   forwarded (no thread waits for a claim while it holds one);
//! - **(H)** a chunk holds whole objects back to back: none crosses its chunk's end or another
//!   object, and in a terminal state every chunk's objects fill it up to its top;
//! - **(R)** a label gets a new chunk only when an object does not fit its open one, so its
//!   ranges are as few as one thread's placing would make and its tails one chunk's.
//!
//! # The stop's sleepers (`WorkerSlot::sleep`, `Handshake::close`, `WorkerSlot::wake_for_seats`;
//! slice WS-PF7)
//!
//! Two stopped workers — one parked, waiting for `released`, one held, waiting to be handed back —
//! look at their wait's condition and at the job slot (taking a seat when one is left), then raise
//! `sleeping`, look at both again and park when neither holds; a park returns once the thread's
//! token is set, which the backstop's timeout would also do and the model leaves out. The leader
//! publishes a job of one seat and wakes each worker (a raised flag taken down and the thread's
//! token set; the held worker's thread unparked anyway), retracts the job, hands the held worker
//! back, stores `released`, wakes each worker again, and waits until the parked one left. Each step
//! is atomic and the accesses sequentially consistent, as the code's fences make them.
//!
//! What it cannot see: a missing fence (the model has no store buffers, so a raise or a release
//! store left in a buffer past the other side's look is outside it — RV-PF7 checked the code's
//! orderings with a model of its own that has them), more than one round (a held worker taken
//! again by the next one, the `woke` marks), and a claim that is not one atomic step (the code's
//! look, swap and unpark are three).
//!
//! - **(L)** no stopped worker sleeps through its release: every terminal state has the leader
//!   done and both workers out;
//! - **(O)** a seat offer wakes the workers that sleep: once the offer's wakes are done, no worker
//!   is parked without a token while a seat is left.
//!
//! # Seeded defects
//!
//! Each [`Defect`] switches one step to a plausible wrong form, and `every_seeded_defect_is_found`
//! finds the counterexample to the property it breaks: twenty-eight, three of them the sleepers' (a
//! park without the second look, the release's wakes before its store, a seat offer that unparks
//! the held worker alone), five of them the job slot's (the last two the entry stored after the
//! address, the order WS-K98 found the code generator to have made of the fat reference's two
//! words, and the entry cleared before the retract's wait), four the consecutive phases' (`left`
//! never reset, a hand-in after the count, no exit on finishing, a stale join), eight the symbol
//! table's pass's (opened beside the last copies, the phase published without a release or before
//! the leader's stores, joined without an acquire, left without a release, summed before its end, a
//! piece settled after its thread left, the stop ended without a release) and three the batch claims' (a wait for a claim while
//! holding one, a block taken without the fit, a refill that does not read the word again).

use std::fmt;

use stateright::{Checker, Model, Property};

/// A seeded defect: one step of the protocol in a plausible wrong form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Defect {
    /// The helper loads the job's address before it raises `users`: the leader may retract and
    /// free the job between the two.
    LoadBeforeUsers,
    /// The leader frees the job without waiting until no helper is inside.
    RetractWithoutWait,
    /// The helper takes part without taking a seat.
    SeatsUnchecked,
    /// The leader stores the job's entry after its address (slices WS-K98, WS-K99): a helper that
    /// loads the address between the two calls no entry, or an earlier job's.
    EntryAfterAddress,
    /// The retract clears the entry with the address, before its wait (slice WS-K99): a helper
    /// that loaded the address calls no entry.
    EntryClearedBeforeWait,
    /// A thief pops from a deque before it raises the busy count.
    PopBeforeBusyUp,
    /// A thread goes idle without taking its own deque back.
    IdleWithOwnDeque,
    /// A thief raises the busy count even at zero, reviving an ended phase.
    BusyUpUnconditional,
    /// A helper joins a phase whose busy count is zero.
    JoinUnconditional,
    /// The leader goes on without waiting for the helpers to leave.
    LeaderSkipsWait,
    /// The leader opens the next phase without resetting `left`.
    LeftNeverReset,
    /// A helper counts itself left before it hands in its weak objects.
    HandInAfterLeft,
    /// A helper does not leave the job when it is finished.
    NoExitOnFinished,
    /// A helper registers by an add on a stale reading of the phase word, not by a
    /// compare-and-swap of the word it read.
    StaleJoin,
    /// The leader opens the symbol table's pass once its own copies are done, not the phase's.
    PassBesideTheCopies,
    /// The leader publishes a phase by a relaxed store.
    PublishRelaxed,
    /// A helper reads the phase word and registers relaxed.
    RegisterRelaxed,
    /// The leader sums the pass's counts once its own pieces are done, not the phase's.
    SumsBeforeTheEnd,
    /// The leader stores what the pass reads — where the array's slots begin — after it published
    /// the pass's phase (slice WS-S3b).
    StoresAfterPublish,
    /// A thread lowers the busy count and counts itself left relaxed. Either alone is made good by
    /// the other.
    LeavesRelaxed,
    /// A helper settles its last piece after it counted itself left (slice WS-S3b); before the
    /// leader's pass, it stores its last copy so (slice WS-S3c).
    SettlesAfterLeft,
    /// The leader ends the stop by a relaxed store (slice WS-S3b).
    StopEndsRelaxed,
    /// A thread that holds claims waits for another claim instead of leaving its slot waiting.
    WaitWhileHolding,
    /// A block takes the whole batch's words whether or not they fit in the open chunk.
    TakeWithoutFit,
    /// A refill does not read the label's word again under the mutex.
    RefillWithoutRecheck,
    /// A stopped worker parks right after it raised `sleeping`, without looking at its wait's
    /// condition again (slice WS-PF7): a release between its first look and the raise is lost.
    SleepWithoutRecheck,
    /// The release looks at the sleepers' flags before it stores `released` (slice WS-PF7): a
    /// parked worker that raises its flag between the two sleeps on.
    WakeBeforeRelease,
    /// A seat offer unparks the held worker alone, as before slice WS-PF7 (`unpark_if_held`): a
    /// parked worker asleep sleeps through the offer.
    OfferWakesHeldOnly,
}

const PROPERTY_U: &str = "(U) no helper takes part in a freed job";
const PROPERTY_S: &str = "(S) at most the seats of helpers take part";
const PROPERTY_P: &str = "(P) a helper takes part through its job's own entry";
const PROPERTY_J: &str = "(J) no job-slot state is stuck";
const PROPERTY_E: &str = "(E) a phase ends with no work left";
const PROPERTY_D: &str = "(D) the leader goes on after every helper left";
const PROPERTY_W: &str = "(W) no work is lost and no phase state is stuck";
const PROPERTY_E2: &str = "(E2) no thread registers in a phase that ended";
const PROPERTY_D2: &str = "(D2) the leader goes on after every helper of the phase handed in";
const PROPERTY_J2: &str = "(J2) no state of consecutive phases is stuck";
const PROPERTY_V: &str =
    "(V) the symbol table's pass sees every store it reads, none still to come";
const PROPERTY_T: &str = "(T) the pass's counts are summed when every piece is settled";
const PROPERTY_M: &str = "(M) after the stop a mutator sees every piece settled";
const PROPERTY_K: &str = "(K) no state of batch claims is stuck";
const PROPERTY_H: &str = "(H) a chunk holds whole objects back to back";
const PROPERTY_R: &str = "(R) a label gets a new chunk only when an object does not fit";
const PROPERTY_L: &str = "(L) no stopped worker sleeps through its release";
const PROPERTY_O: &str = "(O) a seat offer wakes the stopped workers that sleep";

// ---------------------------------------------------------------------------------------------
// The job slot.

/// The helpers of the job slot's model.
const HELPERS: usize = 3;

/// Where a helper of the job slot stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum HelperPc {
    /// Looking at the slot (its two relaxed loads).
    Look,
    /// Its look found a job and a seat: it raises `users`.
    Raise,
    /// `LoadBeforeUsers`: it loaded the address (this round's job) and raises `users` next.
    LoadedFirst(u8),
    /// It loads the address.
    Load,
    /// It loaded this round's job and takes a seat.
    Seat(u8),
    /// It took a seat in this round's job and loads the entry, to take part through it.
    Entry(u8),
    /// Inside this round's job (taking part).
    Inside(u8),
    /// It lowers `users`.
    Leave,
}

/// Where the leader of the job slot stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum LeaderPc {
    /// The round's job exists; the leader claims the slot next, storing the entry
    /// (`EntryAfterAddress`: storing the seats).
    Publish,
    /// The entry is stored; the seats next.
    Seats,
    /// The seats are stored; the address next.
    Address,
    /// `EntryAfterAddress`: the address is stored; the entry next.
    Entry,
    /// The job runs; the retract clears the address next (`EntryClearedBeforeWait`: and the
    /// entry).
    Running,
    /// The address is cleared; the leader waits until no helper is inside, then clears the seats.
    Wait,
    /// The seats are cleared; the entry, the claim, next.
    Clear,
    /// The entry is cleared; the job is freed next.
    Free,
    /// Every round is done.
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct SlotState {
    /// The published address: 0 or the round.
    job: u8,
    /// The published entry: 0 (none yet) or the round whose job's type it is.
    entry: u8,
    users: u8,
    seats: i8,
    /// The round whose job lives (0 none).
    alive: u8,
    round: u8,
    leader: LeaderPc,
    helpers: [HelperPc; HELPERS],
    /// The helpers that took part in the current round.
    took_part: u8,
    /// A helper took part without the round's job alive, or more than the seats took part.
    broke: u8,
}

const BROKE_U: u8 = 1;
const BROKE_S: u8 = 2;
const BROKE_P: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum SlotAction {
    Leader,
    Helper(usize),
}

struct SlotModel {
    seats: i8,
    rounds: u8,
    defect: Option<Defect>,
}

impl SlotModel {
    fn has(&self, d: Defect) -> bool {
        self.defect == Some(d)
    }

    fn leader_enabled(&self, s: &SlotState) -> bool {
        match s.leader {
            LeaderPc::Done => false,
            LeaderPc::Wait => s.users == 0 || self.has(Defect::RetractWithoutWait),
            _ => true,
        }
    }

    fn helper_enabled(&self, s: &SlotState, h: usize) -> bool {
        match s.helpers[h] {
            HelperPc::Look => s.job != 0 && s.seats > 0,
            _ => true,
        }
    }
}

impl Model for SlotModel {
    type State = SlotState;
    type Action = SlotAction;

    fn init_states(&self) -> Vec<SlotState> {
        vec![SlotState {
            job: 0,
            entry: 0,
            users: 0,
            seats: 0,
            alive: 1,
            round: 1,
            leader: LeaderPc::Publish,
            helpers: [HelperPc::Look; HELPERS],
            took_part: 0,
            broke: 0,
        }]
    }

    fn actions(&self, s: &SlotState, out: &mut Vec<SlotAction>) {
        if self.leader_enabled(s) {
            out.push(SlotAction::Leader);
        }
        for h in 0..HELPERS {
            if self.helper_enabled(s, h) {
                out.push(SlotAction::Helper(h));
            }
        }
    }

    fn next_state(&self, last: &SlotState, action: SlotAction) -> Option<SlotState> {
        let mut s = last.clone();
        match action {
            SlotAction::Leader => match s.leader {
                LeaderPc::Publish if self.has(Defect::EntryAfterAddress) => {
                    s.seats = self.seats;
                    s.leader = LeaderPc::Address;
                }
                LeaderPc::Publish => {
                    // The claim: the entry stored where none is (one leader: always so).
                    s.entry = s.round;
                    s.leader = LeaderPc::Seats;
                }
                LeaderPc::Seats => {
                    s.seats = self.seats;
                    s.leader = LeaderPc::Address;
                }
                LeaderPc::Address => {
                    s.job = s.round;
                    s.leader = if self.has(Defect::EntryAfterAddress) {
                        LeaderPc::Entry
                    } else {
                        LeaderPc::Running
                    };
                }
                LeaderPc::Entry => {
                    s.entry = s.round;
                    s.leader = LeaderPc::Running;
                }
                LeaderPc::Running => {
                    s.job = 0;
                    if self.has(Defect::EntryClearedBeforeWait) {
                        s.entry = 0;
                    }
                    s.leader = LeaderPc::Wait;
                }
                LeaderPc::Wait => {
                    s.seats = 0;
                    s.leader = LeaderPc::Clear;
                }
                LeaderPc::Clear => {
                    s.entry = 0;
                    s.leader = LeaderPc::Free;
                }
                LeaderPc::Free => {
                    s.alive = 0;
                    if s.round < self.rounds {
                        s.round += 1;
                        s.alive = s.round;
                        s.took_part = 0;
                        s.leader = LeaderPc::Publish;
                    } else {
                        s.leader = LeaderPc::Done;
                    }
                }
                LeaderPc::Done => return None,
            },
            SlotAction::Helper(h) => {
                s.helpers[h] = match s.helpers[h] {
                    HelperPc::Look if self.has(Defect::LoadBeforeUsers) => {
                        HelperPc::LoadedFirst(s.job)
                    }
                    HelperPc::Look => HelperPc::Raise,
                    HelperPc::LoadedFirst(job) => {
                        s.users += 1;
                        if job == 0 {
                            HelperPc::Leave
                        } else {
                            HelperPc::Seat(job)
                        }
                    }
                    HelperPc::Raise => {
                        s.users += 1;
                        HelperPc::Load
                    }
                    HelperPc::Load => match s.job {
                        0 => HelperPc::Leave,
                        job if self.has(Defect::SeatsUnchecked) => HelperPc::Entry(job),
                        job => HelperPc::Seat(job),
                    },
                    HelperPc::Seat(job) => {
                        let seat = s.seats;
                        s.seats -= 1;
                        if seat > 0 {
                            HelperPc::Entry(job)
                        } else {
                            HelperPc::Leave
                        }
                    }
                    HelperPc::Entry(job) => {
                        // The entry the helper calls with the address it loaded: that job's own.
                        if s.entry != job {
                            s.broke |= BROKE_P;
                        }
                        Self::enter(&mut s, job, self)
                    }
                    HelperPc::Inside(job) => {
                        // Taking part reads the job: it must live.
                        if s.alive != job {
                            s.broke |= BROKE_U;
                        }
                        HelperPc::Leave
                    }
                    HelperPc::Leave => {
                        s.users -= 1;
                        HelperPc::Look
                    }
                };
            }
        }
        // A helper inside a job that was freed meanwhile.
        if s.helpers
            .iter()
            .any(|h| matches!(*h, HelperPc::Inside(job) if job != s.alive))
        {
            s.broke |= BROKE_U;
        }
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always(PROPERTY_U, |_, s: &SlotState| s.broke & BROKE_U == 0),
            Property::always(PROPERTY_S, |_, s: &SlotState| s.broke & BROKE_S == 0),
            Property::always(PROPERTY_P, |_, s: &SlotState| s.broke & BROKE_P == 0),
            Property::always(PROPERTY_J, |m: &SlotModel, s: &SlotState| {
                let mut out = Vec::new();
                m.actions(s, &mut out);
                !out.is_empty() || s.leader == LeaderPc::Done
            }),
        ]
    }
}

impl SlotModel {
    /// A helper enters round `job`'s job: one more of its participants.
    fn enter(s: &mut SlotState, job: u8, model: &SlotModel) -> HelperPc {
        if job == s.round {
            // Counted up to one past the seats, which is a break already: the search stays finite
            // when a defect lets helpers take part without end.
            let past = u8::try_from(model.seats).unwrap_or(0) + 1;
            s.took_part = (s.took_part + 1).min(past);
            if s.took_part == past {
                s.broke |= BROKE_S;
            }
        }
        HelperPc::Inside(job)
    }
}

// ---------------------------------------------------------------------------------------------
// The phases' end.

/// The threads of the phase's model, the leader first.
const THREADS: usize = 4;
/// The leader's work when the phase opens.
const INITIAL: u8 = 2;
/// The items processing may create in all.
const BUDGET: u8 = 4;

/// Where a thread of the phase stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Pc {
    /// A helper that has not joined yet.
    NotJoined,
    /// Counted busy: its own work, its deque, a steal or going idle.
    Busy,
    /// Idle, looking at the deques and the busy count.
    Looking,
    /// Idle, its look at deque `d`'s length found work: it raises the busy count next.
    Peeked(usize),
    /// Counted busy again, about to pop from deque `d`.
    Raised(usize),
    /// `PopBeforeBusyUp`: holding an item popped from a deque, about to raise the count.
    Holding,
    /// It saw the phase's end.
    Ended,
    /// A helper that left the phase (or never joined it); the leader that went on.
    Left,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Thread {
    pc: Pc,
    private: u8,
    deque: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct PhaseState {
    busy: u8,
    registered: u8,
    left: u8,
    /// The busy count reached zero.
    ended: bool,
    /// The idle threads (the hint the busy ones donate on).
    idle: u8,
    created: u8,
    processed: u8,
    threads: [Thread; THREADS],
    /// The busy count rose after the phase ended, or the leader went on early.
    broke: u8,
}

const BROKE_E: u8 = 1;
const BROKE_D: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum PhaseAction {
    Join(usize),
    Process(usize, u8),
    Donate(usize),
    TakeOwn(usize),
    Steal(usize, usize),
    GoIdle(usize),
    SeeEnd(usize),
    Peek(usize, usize),
    Raise(usize),
    Pop(usize),
    PopFirst(usize, usize),
    RaiseHolding(usize),
    Leave(usize),
}

struct PhaseModel {
    defect: Option<Defect>,
}

impl PhaseModel {
    fn has(&self, d: Defect) -> bool {
        self.defect == Some(d)
    }

    /// Lowers the busy count for thread `t`; at zero the phase has ended and `t` saw it.
    fn busy_down(s: &mut PhaseState, t: usize, otherwise: Pc) {
        s.busy -= 1;
        if s.busy == 0 {
            s.ended = true;
            s.threads[t].pc = Pc::Ended;
        } else {
            s.threads[t].pc = otherwise;
        }
    }

    fn no_work_left(s: &PhaseState) -> bool {
        s.busy == 0
            && s.threads
                .iter()
                .all(|t| t.private == 0 && t.deque == 0 && !matches!(t.pc, Pc::Busy | Pc::Holding))
    }
}

impl Model for PhaseModel {
    type State = PhaseState;
    type Action = PhaseAction;

    fn init_states(&self) -> Vec<PhaseState> {
        let helper = Thread {
            pc: Pc::NotJoined,
            private: 0,
            deque: 0,
        };
        let mut threads = [helper; THREADS];
        threads[0] = Thread {
            pc: Pc::Busy,
            private: INITIAL,
            deque: 0,
        };
        vec![PhaseState {
            busy: 1,
            registered: 1,
            left: 0,
            ended: false,
            idle: 0,
            created: 0,
            processed: 0,
            threads,
            broke: 0,
        }]
    }

    fn actions(&self, s: &PhaseState, out: &mut Vec<PhaseAction>) {
        for t in 0..THREADS {
            let me = s.threads[t];
            match me.pc {
                Pc::NotJoined => out.push(PhaseAction::Join(t)),
                Pc::Busy => {
                    if me.private > 0 {
                        for k in 0..=2u8 {
                            if s.created + k <= BUDGET {
                                out.push(PhaseAction::Process(t, k));
                            }
                        }
                        if s.idle > 0 && me.deque == 0 && me.private >= 2 {
                            out.push(PhaseAction::Donate(t));
                        }
                    } else if me.deque > 0 && !self.has(Defect::IdleWithOwnDeque) {
                        out.push(PhaseAction::TakeOwn(t));
                    } else {
                        for (d, other) in s.threads.iter().enumerate() {
                            if d != t && other.deque > 0 {
                                out.push(PhaseAction::Steal(t, d));
                            }
                        }
                        // The steal's scan may miss a donation made meanwhile: going idle is
                        // always a choice once the own stack and deque are empty.
                        out.push(PhaseAction::GoIdle(t));
                    }
                }
                Pc::Looking => {
                    if s.busy == 0 {
                        out.push(PhaseAction::SeeEnd(t));
                    }
                    for (d, other) in s.threads.iter().enumerate() {
                        if d != t && other.deque > 0 {
                            if self.has(Defect::PopBeforeBusyUp) {
                                out.push(PhaseAction::PopFirst(t, d));
                            } else {
                                out.push(PhaseAction::Peek(t, d));
                            }
                        }
                    }
                }
                Pc::Peeked(_) => out.push(PhaseAction::Raise(t)),
                Pc::Raised(_) => out.push(PhaseAction::Pop(t)),
                Pc::Holding => out.push(PhaseAction::RaiseHolding(t)),
                Pc::Ended => {
                    // A helper hands in and leaves; the leader waits for the helpers first.
                    let waited = s.left + 1 == s.registered || self.has(Defect::LeaderSkipsWait);
                    if t != 0 || waited {
                        out.push(PhaseAction::Leave(t));
                    }
                }
                Pc::Left => {}
            }
        }
    }

    fn next_state(&self, last: &PhaseState, action: PhaseAction) -> Option<PhaseState> {
        let mut s = last.clone();
        let ended_before = s.ended;
        match action {
            PhaseAction::Join(t) => {
                if s.busy > 0 || self.has(Defect::JoinUnconditional) {
                    s.busy += 1;
                    s.registered += 1;
                    s.threads[t].pc = Pc::Busy;
                } else {
                    s.threads[t].pc = Pc::Left;
                }
            }
            PhaseAction::Process(t, k) => {
                s.threads[t].private -= 1;
                s.processed += 1;
                s.threads[t].private += k;
                s.created += k;
            }
            PhaseAction::Donate(t) => {
                let half = s.threads[t].private / 2;
                s.threads[t].private -= half;
                s.threads[t].deque += half;
            }
            PhaseAction::TakeOwn(t) => {
                s.threads[t].private += s.threads[t].deque;
                s.threads[t].deque = 0;
            }
            PhaseAction::Steal(t, d) => {
                s.threads[d].deque -= 1;
                s.threads[t].private += 1;
            }
            PhaseAction::GoIdle(t) => {
                s.idle += 1;
                Self::busy_down(&mut s, t, Pc::Looking);
                if s.threads[t].pc == Pc::Ended {
                    s.idle -= 1;
                }
            }
            PhaseAction::SeeEnd(t) => {
                s.idle -= 1;
                s.threads[t].pc = Pc::Ended;
            }
            PhaseAction::Peek(t, d) => s.threads[t].pc = Pc::Peeked(d),
            PhaseAction::Raise(t) => {
                let Pc::Peeked(d) = s.threads[t].pc else {
                    return None;
                };
                if s.busy == 0 && !self.has(Defect::BusyUpUnconditional) {
                    s.idle -= 1;
                    s.threads[t].pc = Pc::Ended;
                } else {
                    s.busy += 1;
                    s.threads[t].pc = Pc::Raised(d);
                }
            }
            PhaseAction::Pop(t) => {
                let Pc::Raised(d) = s.threads[t].pc else {
                    return None;
                };
                if s.threads[d].deque > 0 {
                    s.threads[d].deque -= 1;
                    s.threads[t].private += 1;
                    s.idle -= 1;
                    s.threads[t].pc = Pc::Busy;
                } else {
                    Self::busy_down(&mut s, t, Pc::Looking);
                    if s.threads[t].pc == Pc::Ended {
                        s.idle -= 1;
                    }
                }
            }
            PhaseAction::PopFirst(t, d) => {
                s.threads[d].deque -= 1;
                s.threads[t].private += 1;
                s.threads[t].pc = Pc::Holding;
            }
            PhaseAction::RaiseHolding(t) => {
                if s.busy == 0 {
                    // The phase ended while it held the item: the item is lost.
                    s.idle -= 1;
                    s.threads[t].pc = Pc::Ended;
                } else {
                    s.busy += 1;
                    s.idle -= 1;
                    s.threads[t].pc = Pc::Busy;
                }
            }
            PhaseAction::Leave(t) => {
                if t != 0 {
                    s.left += 1;
                } else if s.threads[1..]
                    .iter()
                    .any(|h| !matches!(h.pc, Pc::Left | Pc::NotJoined))
                {
                    s.broke |= BROKE_D;
                }
                s.threads[t].pc = Pc::Left;
            }
        }
        if ended_before && s.busy > 0 {
            s.broke |= BROKE_E;
        }
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always(PROPERTY_E, |_, s: &PhaseState| {
                s.broke & BROKE_E == 0 && (!s.ended || Self::no_work_left(s))
            }),
            Property::always(PROPERTY_D, |_, s: &PhaseState| s.broke & BROKE_D == 0),
            Property::always(PROPERTY_W, |m: &PhaseModel, s: &PhaseState| {
                let mut out = Vec::new();
                m.actions(s, &mut out);
                !out.is_empty()
                    || (s.threads[0].pc == Pc::Left && s.processed == s.created + INITIAL)
            }),
        ]
    }
}

// ---------------------------------------------------------------------------------------------
// Consecutive phases (the review's finding m1).

/// The helpers of the consecutive phases' model.
const ROUND_HELPERS: usize = 2;
/// The phases the leader opens one after the other: a scan, then another, as the weak policy's
/// settlement and the ephemeron roots ask, or the symbol table's pass (slice WS-S3).
const PHASES: u8 = 2;
/// The last phase that copies, and the symbol table's pass after it.
const COPIES: u8 = 1;
const PASS: u8 = 2;

/// What thread `t` (the leader 0, helper `h` at `h + 1`) stored in phase `g`, in a mask: a copy's
/// forwarding, or its pieces' slots and counts.
const fn stored(g: u8, t: usize) -> u8 {
    1 << (t + if g == COPIES { 0 } else { ROUND_HELPERS + 1 })
}

/// The symbol table's array in from-space and its reserved place, stored before the first phase.
const LAID: u8 = 1 << 6;
/// What the leader stored between the two phases: its own copies there, where the slots begin.
const BETWEEN: u8 = 1 << 7;

/// Where the leader of consecutive phases stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum RoundLeader {
    /// Resets `left` for the next phase.
    Reset,
    /// Publishes the next phase's word: its generation, one registered, one busy.
    Publish,
    /// Busy in the phase (its own work is abstracted: it goes idle when it likes).
    Busy,
    /// Idle, waiting for the busy count to reach zero.
    WaitEnd,
    /// The phase ended with `registered` threads: waiting until every helper among them left.
    WaitLeft(u8),
    /// Every phase done: the job finishes (`finished`).
    Finish,
    /// The leader settles the table alone, the job finished and not yet retracted.
    Alone,
    /// The retract: waiting until no helper is inside the job (`users`).
    Retract,
    /// The stop's end: the leader lets the mutators run.
    Resume,
    Done,
}

/// Where a helper of consecutive phases stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum RoundHelper {
    /// Not inside the job yet.
    Out,
    /// Inside the job, waiting for a phase after `seen`.
    Look { seen: u8 },
    /// Its look read the phase word: generation, busy and registered.
    Read { seen: u8, word: (u8, u8, u8) },
    /// Registered in phase `g` and busy.
    Busy(u8),
    /// Idle in phase `g`, waiting for its end.
    Idle(u8),
    /// It saw phase `g` end: it hands in its weak objects, then counts itself left.
    Ended(u8),
    /// `HandInAfterLeft`, `SettlesAfterLeft`: it counted itself left and hands in, or settles its
    /// piece, next.
    LeftFirst(u8),
    /// It handed in and counts itself left next.
    HandedIn(u8),
    /// Left the job (`users` lowered).
    Gone,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct RoundsState {
    generation: u8,
    busy: u8,
    registered: u8,
    left: u8,
    finished: bool,
    users: u8,
    /// The leader's phase.
    phase: u8,
    leader: RoundLeader,
    helpers: [RoundHelper; ROUND_HELPERS],
    /// Per helper, the phase it registered in last and the phase it handed in last.
    registered_in: [u8; ROUND_HELPERS],
    handed_in: [u8; ROUND_HELPERS],
    /// The phases whose busy count reached zero.
    ended: u8,
    /// What was stored ([`stored`]), and what of it each thread has seen, the leader first.
    done: u8,
    seen: [u8; ROUND_HELPERS + 1],
    /// What an acquire of the phase word and of `left` hands on.
    word_view: u8,
    left_view: u8,
    /// What a mutator sees that runs after the stop, once it may.
    resumed: Option<u8>,
    broke: u8,
}

const BROKE_E2: u8 = 1;
const BROKE_D2: u8 = 2;
const BROKE_V: u8 = 4;
const BROKE_T: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum RoundsAction {
    Leader,
    Helper(usize),
}

struct RoundsModel {
    defect: Option<Defect>,
    /// The pass on the leader alone, in place of the second phase.
    alone: bool,
}

impl RoundsModel {
    fn has(&self, d: Defect) -> bool {
        self.defect == Some(d)
    }

    /// Lowers the busy count; at zero the current phase has ended. Saturating: a seeded defect's
    /// search goes on past the state that breaks a property.
    fn busy_down(s: &mut RoundsState) {
        s.busy = s.busy.saturating_sub(1);
        if s.busy == 0 {
            s.ended = s.ended.max(s.generation);
        }
    }

    /// Raises the busy count: a revival when the current phase has ended.
    fn busy_up(s: &mut RoundsState) {
        if s.ended >= s.generation && s.generation != 0 {
            s.broke |= BROKE_E2;
        }
        s.busy += 1;
    }

    /// The last phase, in which `SettlesAfterLeft` stores too late.
    fn last_phase(&self) -> u8 {
        if self.alone { COPIES } else { PHASES }
    }

    /// Thread `t` settles: no store the pass reads is still to come, and it has seen every one.
    fn reads(&self, s: &mut RoundsState, t: usize) {
        let copying = s.leader == RoundLeader::Busy && s.phase == COPIES
            || s.helpers.contains(&RoundHelper::Busy(COPIES))
            || self.has(Defect::SettlesAfterLeft)
                && s.helpers.contains(&RoundHelper::LeftFirst(COPIES))
            || s.done & BETWEEN == 0;
        let copies = stored(PASS, 0) - 1;
        let read = s.done & (copies | LAID | BETWEEN);
        if copying || s.seen[t] & read != read {
            s.broke |= BROKE_V;
        }
    }

    /// Thread `t`'s work in phase `g` and its last step in it: the copy stored, or the pieces
    /// settled by what the thread has seen, then the busy count lowered, which hands on what it
    /// has seen and shows it the word's.
    fn work(&self, s: &mut RoundsState, t: usize, g: u8) {
        if g == PASS {
            self.reads(s, t);
        }
        if !(self.has(Defect::SettlesAfterLeft) && g == self.last_phase() && t != 0) {
            Self::store(s, t, stored(g, t));
        }
        Self::busy_down(s);
        if !self.has(Defect::LeavesRelaxed) {
            s.word_view |= s.seen[t];
            s.seen[t] = s.word_view;
        }
    }

    /// Thread `t` makes the stores `what`.
    fn store(s: &mut RoundsState, t: usize, what: u8) {
        s.done |= what;
        s.seen[t] |= what;
    }

    /// The leader goes on without waiting for the phase's other threads: two of the defects.
    fn hurried(&self, s: &RoundsState) -> bool {
        self.has(Defect::PassBesideTheCopies) && s.phase == COPIES
            || self.has(Defect::SumsBeforeTheEnd) && s.phase == PASS
    }

    fn leader_enabled(&self, s: &RoundsState) -> bool {
        match s.leader {
            RoundLeader::WaitEnd => s.busy == 0 || self.hurried(s),
            RoundLeader::WaitLeft(r) => s.left + 1 >= r || self.hurried(s),
            RoundLeader::Retract => s.users == 0,
            RoundLeader::Done => false,
            _ => true,
        }
    }

    fn helper_enabled(&self, s: &RoundsState, h: usize) -> bool {
        match s.helpers[h] {
            RoundHelper::Look { seen } => {
                (s.finished && !self.has(Defect::NoExitOnFinished))
                    || (s.generation != seen && !s.finished)
            }
            RoundHelper::Idle(_) => s.busy == 0,
            RoundHelper::Out => !s.finished,
            RoundHelper::Gone => false,
            _ => true,
        }
    }
}

impl Model for RoundsModel {
    type State = RoundsState;
    type Action = RoundsAction;

    fn init_states(&self) -> Vec<RoundsState> {
        vec![RoundsState {
            generation: 0,
            busy: 0,
            registered: 0,
            left: 0,
            finished: false,
            users: 0,
            phase: 1,
            leader: RoundLeader::Reset,
            helpers: [RoundHelper::Out; ROUND_HELPERS],
            registered_in: [0; ROUND_HELPERS],
            handed_in: [0; ROUND_HELPERS],
            ended: 0,
            done: LAID,
            seen: [LAID, 0, 0],
            word_view: 0,
            left_view: 0,
            resumed: None,
            broke: 0,
        }]
    }

    fn actions(&self, s: &RoundsState, out: &mut Vec<RoundsAction>) {
        if self.leader_enabled(s) {
            out.push(RoundsAction::Leader);
        }
        for h in 0..ROUND_HELPERS {
            if self.helper_enabled(s, h) {
                out.push(RoundsAction::Helper(h));
            }
        }
    }

    fn next_state(&self, last: &RoundsState, action: RoundsAction) -> Option<RoundsState> {
        let mut s = last.clone();
        match action {
            RoundsAction::Leader => match s.leader {
                RoundLeader::Reset => {
                    if !self.has(Defect::LeftNeverReset) {
                        s.left = 0;
                        s.left_view = 0;
                    }
                    if s.phase == PASS && !self.has(Defect::StoresAfterPublish) {
                        Self::store(&mut s, 0, BETWEEN);
                    }
                    s.leader = RoundLeader::Publish;
                }
                RoundLeader::Publish => {
                    s.generation = s.phase;
                    s.busy = 1;
                    s.registered = 1;
                    s.word_view = if self.has(Defect::PublishRelaxed) {
                        0
                    } else {
                        s.seen[0]
                    };
                    s.leader = RoundLeader::Busy;
                }
                RoundLeader::Busy => {
                    let g = s.phase;
                    if g == PASS {
                        // Stored already, but for `StoresAfterPublish`.
                        Self::store(&mut s, 0, BETWEEN);
                    }
                    self.work(&mut s, 0, g);
                    s.leader = RoundLeader::WaitEnd;
                }
                RoundLeader::WaitEnd => {
                    s.seen[0] |= s.word_view;
                    s.leader = RoundLeader::WaitLeft(s.registered);
                }
                RoundLeader::WaitLeft(_) => {
                    s.seen[0] |= s.left_view;
                    // The pass's counts summed: whole, and seen.
                    if s.phase == PASS
                        && (s.helpers.contains(&RoundHelper::Busy(PASS))
                            || self.has(Defect::SettlesAfterLeft)
                                && s.helpers.contains(&RoundHelper::LeftFirst(PASS))
                            || s.seen[0] & s.done != s.done)
                    {
                        s.broke |= BROKE_T;
                    }
                    // Every helper registered in this phase has handed in its weak objects.
                    for h in 0..ROUND_HELPERS {
                        if s.registered_in[h] == s.phase && s.handed_in[h] != s.phase {
                            s.broke |= BROKE_D2;
                        }
                    }
                    if s.phase < self.last_phase() {
                        s.phase += 1;
                        s.leader = RoundLeader::Reset;
                    } else {
                        s.leader = RoundLeader::Finish;
                    }
                }
                RoundLeader::Finish => {
                    s.finished = true;
                    s.leader = if self.alone {
                        RoundLeader::Alone
                    } else {
                        RoundLeader::Retract
                    };
                }
                RoundLeader::Alone => {
                    // Its own copies between the last scan and the pass, then every slot.
                    Self::store(&mut s, 0, BETWEEN);
                    self.reads(&mut s, 0);
                    Self::store(&mut s, 0, stored(PASS, 0));
                    s.leader = RoundLeader::Retract;
                }
                RoundLeader::Retract => {
                    if s.helpers.contains(&RoundHelper::Busy(PASS)) {
                        s.broke |= BROKE_T;
                    }
                    s.leader = RoundLeader::Resume;
                }
                RoundLeader::Resume => {
                    s.resumed = Some(if self.has(Defect::StopEndsRelaxed) {
                        0
                    } else {
                        s.seen[0]
                    });
                    s.leader = RoundLeader::Done;
                }
                RoundLeader::Done => return None,
            },
            RoundsAction::Helper(h) => {
                s.helpers[h] = match s.helpers[h] {
                    RoundHelper::Out => {
                        s.users += 1;
                        RoundHelper::Look { seen: 0 }
                    }
                    RoundHelper::Look { seen } => {
                        if s.finished && !self.has(Defect::NoExitOnFinished) {
                            s.users = s.users.saturating_sub(1);
                            RoundHelper::Gone
                        } else {
                            if !self.has(Defect::RegisterRelaxed) {
                                s.seen[h + 1] |= s.word_view;
                            }
                            RoundHelper::Read {
                                seen,
                                word: (s.generation, s.busy, s.registered),
                            }
                        }
                    }
                    RoundHelper::Read { seen, word } => {
                        let (g, b, _) = word;
                        if g == seen {
                            RoundHelper::Look { seen }
                        } else if b == 0 {
                            // A phase that ended before this thread came.
                            RoundHelper::Look { seen: g }
                        } else if self.has(Defect::StaleJoin) {
                            // Registered by an add on the stale reading, not a compare-and-swap.
                            Self::busy_up(&mut s);
                            s.registered += 1;
                            s.registered_in[h] = s.generation;
                            RoundHelper::Busy(s.generation)
                        } else if (s.generation, s.busy, s.registered) == word {
                            Self::busy_up(&mut s);
                            s.registered += 1;
                            s.registered_in[h] = g;
                            if !self.has(Defect::RegisterRelaxed) {
                                s.word_view |= s.seen[h + 1];
                                s.seen[h + 1] = s.word_view;
                            }
                            RoundHelper::Busy(g)
                        } else {
                            RoundHelper::Look { seen }
                        }
                    }
                    RoundHelper::Busy(g) => {
                        self.work(&mut s, h + 1, g);
                        RoundHelper::Idle(g)
                    }
                    RoundHelper::Idle(g) => {
                        s.seen[h + 1] |= s.word_view;
                        RoundHelper::Ended(g)
                    }
                    RoundHelper::Ended(g) => {
                        if self.has(Defect::HandInAfterLeft) {
                            s.left += 1;
                            s.left_view |= s.seen[h + 1];
                            RoundHelper::LeftFirst(g)
                        } else {
                            s.handed_in[h] = g;
                            RoundHelper::HandedIn(g)
                        }
                    }
                    RoundHelper::LeftFirst(g) => {
                        s.handed_in[h] = g;
                        if self.has(Defect::SettlesAfterLeft) {
                            Self::store(&mut s, h + 1, stored(g, h + 1));
                        }
                        RoundHelper::Look { seen: g }
                    }
                    RoundHelper::HandedIn(g) => {
                        s.left += 1;
                        if !self.has(Defect::LeavesRelaxed) {
                            s.left_view |= s.seen[h + 1];
                        }
                        if self.has(Defect::SettlesAfterLeft) && g == self.last_phase() {
                            RoundHelper::LeftFirst(g)
                        } else {
                            RoundHelper::Look { seen: g }
                        }
                    }
                    RoundHelper::Gone => return None,
                };
            }
        }
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always(PROPERTY_E2, |_, s: &RoundsState| s.broke & BROKE_E2 == 0),
            Property::always(PROPERTY_D2, |_, s: &RoundsState| s.broke & BROKE_D2 == 0),
            Property::always(PROPERTY_V, |_, s: &RoundsState| s.broke & BROKE_V == 0),
            Property::always(PROPERTY_T, |_, s: &RoundsState| s.broke & BROKE_T == 0),
            Property::always(PROPERTY_M, |_, s: &RoundsState| {
                s.resumed.is_none_or(|sees| {
                    sees & s.done == s.done && !s.helpers.contains(&RoundHelper::Busy(PASS))
                })
            }),
            Property::always(PROPERTY_J2, |m: &RoundsModel, s: &RoundsState| {
                let mut out = Vec::new();
                m.actions(s, &mut out);
                !out.is_empty()
                    || (s.leader == RoundLeader::Done
                        && s.helpers
                            .iter()
                            .all(|h| matches!(h, RoundHelper::Gone | RoundHelper::Out)))
            }),
        ]
    }
}

// ---------------------------------------------------------------------------------------------
// Batch claims (A.4 as amended by slice WS-R1P.10).

/// The threads of the batch claims' model.
const CLAIMERS: usize = 2;
/// The objects of the label, each one's words: the last is larger than a chunk.
const SIZES: [u8; 5] = [2, 1, 1, 2, 4];
/// A label chunk's words.
const CHUNK: u8 = 3;
/// The objects a batch holds before it is placed.
const CAP: usize = 2;
/// Each thread's scan item: the objects its slots reference, in order (shared, so that claims
/// contend and a slot waits for another thread's claim; the first thread's second slot repeats
/// the object it holds).
const SCANS: [[u8; 4]; CLAIMERS] = [[0, 0, 2, 4], [2, 0, 3, 1]];

/// An object of the label.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Obj {
    Unclaimed,
    /// Claimed by a thread (its header `BUSY`).
    Busy(u8),
    /// Copied and forwarded.
    Forwarded,
}

/// The label's open word: its open chunk, if any, and the words used in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Word {
    chunk: Option<u8>,
    used: u8,
}

/// A chunk of the label: its words, its top once it is no longer open (or a chunk of its own),
/// and the words its objects occupy, as a mask.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct LabelChunk {
    words: u8,
    top: Option<u8>,
    occupied: u32,
}

/// Where a thread of the batch claims stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ClaimPc {
    /// Gathering: the next slot of its scan item.
    Gather,
    /// `WaitWhileHolding`: waiting for this object's forwarding while it holds claims.
    WaitHere(u8),
    /// About to read the label's word for the batch's next block.
    Read,
    /// About to take the block's words by a compare-and-swap of the word it read.
    Cas,
    /// Taking the label's mutex.
    Lock,
    /// Holding the mutex: reading the word again, then refilling.
    Recheck,
    /// Copying the block's objects: chunk, offset, objects left.
    Copy(u8, u8, u8),
    /// Waiting for the slots left waiting, holding no claim.
    Wait,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Claimer {
    pc: ClaimPc,
    next: u8,
    batch: Vec<u8>,
    waiting: Vec<u8>,
    seen: Word,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ClaimsState {
    objects: [Obj; SIZES.len()],
    word: Word,
    chunks: Vec<LabelChunk>,
    mutex: Option<u8>,
    threads: [Claimer; CLAIMERS],
    broke: u8,
}

const BROKE_H: u8 = 1;
const BROKE_R: u8 = 2;

struct ClaimsModel {
    defect: Option<Defect>,
}

impl ClaimsModel {
    fn has(&self, d: Defect) -> bool {
        self.defect == Some(d)
    }

    /// The batch's leading objects that fit in `room` words: their number and words.
    fn fit(&self, batch: &[u8], room: u8) -> (u8, u8) {
        let (mut k, mut total) = (0, 0);
        for &o in batch {
            let n = SIZES[o as usize];
            if total + n > room && !self.has(Defect::TakeWithoutFit) {
                break;
            }
            total += n;
            k += 1;
        }
        (k, total)
    }

    /// Where a thread goes once a block is placed or a slot is done.
    fn route(t: &Claimer) -> ClaimPc {
        if !t.batch.is_empty() && (t.batch.len() >= CAP || t.next as usize == SCANS[0].len()) {
            ClaimPc::Read
        } else if (t.next as usize) < SCANS[0].len() {
            ClaimPc::Gather
        } else if !t.waiting.is_empty() {
            ClaimPc::Wait
        } else {
            ClaimPc::Done
        }
    }

    fn whole(s: &ClaimsState) -> bool {
        s.chunks.iter().enumerate().all(|(c, chunk)| {
            let top = match chunk.top {
                Some(top) => top,
                None if s.word.chunk == Some(c as u8) => s.word.used,
                None => return false,
            };
            chunk.occupied == (1u32 << top) - 1
        })
    }
}

impl Model for ClaimsModel {
    type State = ClaimsState;
    type Action = usize;

    fn init_states(&self) -> Vec<ClaimsState> {
        let thread = Claimer {
            pc: ClaimPc::Gather,
            next: 0,
            batch: Vec::new(),
            waiting: Vec::new(),
            seen: Word {
                chunk: None,
                used: 0,
            },
        };
        vec![ClaimsState {
            objects: [Obj::Unclaimed; SIZES.len()],
            word: Word {
                chunk: None,
                used: 0,
            },
            chunks: Vec::new(),
            mutex: None,
            threads: [thread.clone(), thread],
            broke: 0,
        }]
    }

    fn actions(&self, s: &ClaimsState, out: &mut Vec<usize>) {
        for (t, me) in s.threads.iter().enumerate() {
            let enabled = match me.pc {
                ClaimPc::WaitHere(o) => s.objects[o as usize] == Obj::Forwarded,
                ClaimPc::Lock => s.mutex.is_none(),
                ClaimPc::Wait => me
                    .waiting
                    .last()
                    .is_some_and(|&o| s.objects[o as usize] == Obj::Forwarded),
                ClaimPc::Done => false,
                _ => true,
            };
            if enabled {
                out.push(t);
            }
        }
    }

    fn next_state(&self, last: &ClaimsState, t: usize) -> Option<ClaimsState> {
        let mut s = last.clone();
        let me = t as u8;
        let mut th = s.threads[t].clone();
        match th.pc {
            ClaimPc::Gather => {
                let o = SCANS[t][th.next as usize];
                match s.objects[o as usize] {
                    Obj::Forwarded => th.next += 1,
                    Obj::Busy(_) if self.has(Defect::WaitWhileHolding) && !th.batch.is_empty() => {
                        th.pc = ClaimPc::WaitHere(o);
                    }
                    Obj::Busy(_) => {
                        th.waiting.push(o);
                        th.next += 1;
                    }
                    Obj::Unclaimed => {
                        s.objects[o as usize] = Obj::Busy(me);
                        th.batch.push(o);
                        th.next += 1;
                    }
                }
                if th.pc == ClaimPc::Gather {
                    th.pc = Self::route(&th);
                }
            }
            ClaimPc::WaitHere(_) => {
                th.next += 1;
                th.pc = Self::route(&th);
            }
            ClaimPc::Read => {
                th.seen = s.word;
                th.pc = ClaimPc::Cas;
            }
            ClaimPc::Cas => {
                let fits = th
                    .seen
                    .chunk
                    .map(|c| (c, self.fit(&th.batch, CHUNK.saturating_sub(th.seen.used))));
                match fits {
                    Some((c, (k, total))) if k > 0 => {
                        if s.word == th.seen {
                            s.word.used += total;
                            th.pc = ClaimPc::Copy(c, th.seen.used, k);
                        } else {
                            // The compare-and-swap failed: it read the word as it is.
                            th.seen = s.word;
                        }
                    }
                    _ => th.pc = ClaimPc::Lock,
                }
            }
            ClaimPc::Lock => {
                s.mutex = Some(me);
                th.pc = ClaimPc::Recheck;
            }
            ClaimPc::Recheck => {
                let now = s.word;
                if now != th.seen && !self.has(Defect::RefillWithoutRecheck) {
                    s.mutex = None;
                    th.seen = now;
                    th.pc = ClaimPc::Cas;
                } else {
                    let first = SIZES[th.batch[0] as usize];
                    let c = s.chunks.len() as u8;
                    if first > CHUNK {
                        s.chunks.push(LabelChunk {
                            words: first,
                            top: Some(first),
                            occupied: 0,
                        });
                        th.pc = ClaimPc::Copy(c, 0, 1);
                    } else {
                        if now.chunk.is_some() && first <= CHUNK.saturating_sub(now.used) {
                            s.broke |= BROKE_R;
                        }
                        let (k, total) = self.fit(&th.batch, CHUNK);
                        s.chunks.push(LabelChunk {
                            words: CHUNK,
                            top: None,
                            occupied: 0,
                        });
                        if let Some(old) = now.chunk {
                            s.chunks[old as usize].top = Some(now.used);
                        }
                        s.word = Word {
                            chunk: Some(c),
                            used: total,
                        };
                        th.pc = ClaimPc::Copy(c, 0, k);
                    }
                    s.mutex = None;
                }
            }
            ClaimPc::Copy(c, at, left) => {
                let o = th.batch.remove(0);
                let n = SIZES[o as usize];
                let chunk = &mut s.chunks[c as usize];
                let mask = ((1u32 << n) - 1) << at;
                if at + n > chunk.words || chunk.occupied & mask != 0 {
                    s.broke |= BROKE_H;
                }
                chunk.occupied |= mask;
                s.objects[o as usize] = Obj::Forwarded;
                th.pc = if left > 1 {
                    ClaimPc::Copy(c, at + n, left - 1)
                } else {
                    Self::route(&th)
                };
            }
            ClaimPc::Wait => {
                th.waiting.pop();
                th.pc = Self::route(&th);
            }
            ClaimPc::Done => return None,
        }
        s.threads[t] = th;
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always(PROPERTY_K, |m: &ClaimsModel, s: &ClaimsState| {
                let mut out = Vec::new();
                m.actions(s, &mut out);
                !out.is_empty()
                    || (s.threads.iter().all(|t| t.pc == ClaimPc::Done)
                        && s.objects.iter().all(|&o| o == Obj::Forwarded))
            }),
            Property::always(PROPERTY_H, |_, s: &ClaimsState| {
                s.broke & BROKE_H == 0
                    && (!s.threads.iter().all(|t| t.pc == ClaimPc::Done) || Self::whole(s))
            }),
            Property::always(PROPERTY_R, |_, s: &ClaimsState| s.broke & BROKE_R == 0),
        ]
    }
}

// ---------------------------------------------------------------------------------------------
// The stop's sleepers (slice WS-PF7).

/// Where a stopped worker of the sleepers' model stands: worker 0 parked at its safepoint, waiting
/// for `released`; worker 1 held in its managed wait, waiting until the leader hands it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum SleeperPc {
    /// It looks at its wait's condition, then at the job slot (a seat taken, it looks again).
    Look,
    /// Its spins and yields spent, it raises `sleeping` and fences.
    Raise,
    /// It looks at the condition and the offer again, and parks when neither holds.
    Recheck,
    /// Parked: it runs again once its thread's token is set (the backstop's timeout left out).
    Park,
    /// Its wait is over.
    Out,
}

/// Where the leader of the sleepers' model stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum WakerPc {
    /// It publishes the copy's job with one seat.
    Publish,
    /// It wakes worker `i` for the seat (`WorkerSlot::wake_for_seats`).
    OfferWake(u8),
    /// It retracts the job.
    Retract,
    /// It hands the held worker back (`HELD` to `IDLE`).
    HandBack,
    /// It stores `released` (and fences).
    Release,
    /// It wakes worker `i` after the release (`Handshake::close`).
    ReleaseWake(u8),
    /// It waits until the parked worker left `PARKED`.
    WaitParked,
    /// The round is closed.
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct SleepState {
    leader: WakerPc,
    job: bool,
    seats: u8,
    released: bool,
    /// Worker 1 is `HELD`.
    held: bool,
    sleepers: [SleeperPc; 2],
    sleeping: [bool; 2],
    /// The threads' park tokens.
    token: [bool; 2],
}

struct SleepModel {
    defect: Option<Defect>,
}

impl SleepModel {
    fn has(&self, d: Defect) -> bool {
        self.defect == Some(d)
    }

    /// Whether worker `w`'s wait is over.
    fn over(s: &SleepState, w: usize) -> bool {
        if w == 0 { s.released } else { !s.held }
    }

    /// A waker's look at worker `w`'s flag: a raised one taken down, the thread unparked.
    fn wake(s: &mut SleepState, w: usize) {
        if s.sleeping[w] {
            s.sleeping[w] = false;
            s.token[w] = true;
        }
    }

    /// The leader's next step after waking worker `w` in the release, or after the release.
    fn after_release_wake(&self, w: u8) -> WakerPc {
        match (w, self.has(Defect::WakeBeforeRelease)) {
            (0, _) => WakerPc::ReleaseWake(1),
            (_, false) => WakerPc::WaitParked,
            (_, true) => WakerPc::Release,
        }
    }
}

impl Model for SleepModel {
    type State = SleepState;
    type Action = usize;

    fn init_states(&self) -> Vec<SleepState> {
        vec![SleepState {
            leader: WakerPc::Publish,
            job: false,
            seats: 0,
            released: false,
            held: true,
            sleepers: [SleeperPc::Look; 2],
            sleeping: [false; 2],
            token: [false; 2],
        }]
    }

    /// Action 0 is the leader's step, 1 and 2 the workers'.
    fn actions(&self, s: &SleepState, out: &mut Vec<usize>) {
        let leader = match s.leader {
            WakerPc::Done => false,
            WakerPc::WaitParked => s.sleepers[0] == SleeperPc::Out,
            _ => true,
        };
        if leader {
            out.push(0);
        }
        for w in 0..2 {
            match s.sleepers[w] {
                SleeperPc::Out => {}
                SleeperPc::Park if !s.token[w] => {}
                _ => out.push(w + 1),
            }
        }
    }

    fn next_state(&self, last: &SleepState, action: usize) -> Option<SleepState> {
        let mut s = last.clone();
        if action == 0 {
            s.leader = match s.leader {
                WakerPc::Publish => {
                    s.job = true;
                    s.seats = 1;
                    WakerPc::OfferWake(0)
                }
                WakerPc::OfferWake(w) => {
                    let w = usize::from(w);
                    if self.has(Defect::OfferWakesHeldOnly) {
                        // `unpark_if_held`: the held worker's thread unparked, no flag looked at.
                        if w == 1 && s.held {
                            s.token[1] = true;
                        }
                    } else if s.sleeping[w] {
                        Self::wake(&mut s, w);
                    } else if w == 1 && s.held {
                        s.token[1] = true;
                    }
                    if w == 0 {
                        WakerPc::OfferWake(1)
                    } else {
                        WakerPc::Retract
                    }
                }
                WakerPc::Retract => {
                    s.job = false;
                    s.seats = 0;
                    WakerPc::HandBack
                }
                WakerPc::HandBack => {
                    s.held = false;
                    if self.has(Defect::WakeBeforeRelease) {
                        WakerPc::ReleaseWake(0)
                    } else {
                        WakerPc::Release
                    }
                }
                WakerPc::Release => {
                    s.released = true;
                    if self.has(Defect::WakeBeforeRelease) {
                        WakerPc::WaitParked
                    } else {
                        WakerPc::ReleaseWake(0)
                    }
                }
                WakerPc::ReleaseWake(w) => {
                    Self::wake(&mut s, usize::from(w));
                    self.after_release_wake(w)
                }
                WakerPc::WaitParked => WakerPc::Done,
                WakerPc::Done => return None,
            };
        } else {
            let w = action - 1;
            s.sleepers[w] = match s.sleepers[w] {
                SleeperPc::Look => {
                    if Self::over(&s, w) {
                        SleeperPc::Out
                    } else if s.job && s.seats > 0 {
                        s.seats -= 1;
                        SleeperPc::Look
                    } else {
                        SleeperPc::Raise
                    }
                }
                SleeperPc::Raise => {
                    s.sleeping[w] = true;
                    if self.has(Defect::SleepWithoutRecheck) {
                        SleeperPc::Park
                    } else {
                        SleeperPc::Recheck
                    }
                }
                SleeperPc::Recheck => {
                    if Self::over(&s, w) || (s.job && s.seats > 0) {
                        s.sleeping[w] = false;
                        SleeperPc::Look
                    } else {
                        SleeperPc::Park
                    }
                }
                SleeperPc::Park => {
                    s.token[w] = false;
                    s.sleeping[w] = false;
                    SleeperPc::Look
                }
                SleeperPc::Out => return None,
            };
        }
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always(PROPERTY_L, |m: &SleepModel, s: &SleepState| {
                let mut out = Vec::new();
                m.actions(s, &mut out);
                !out.is_empty()
                    || (s.leader == WakerPc::Done
                        && s.sleepers.iter().all(|&p| p == SleeperPc::Out))
            }),
            Property::always(PROPERTY_O, |_, s: &SleepState| {
                !(s.leader == WakerPc::Retract
                    && s.job
                    && s.seats > 0
                    && (0..2).any(|w| s.sleepers[w] == SleeperPc::Park && !s.token[w]))
            }),
        ]
    }
}

// ---------------------------------------------------------------------------------------------
// The checks.

/// What a search found: the properties broken, with their counterexamples' lengths.
struct Found {
    states: usize,
    broken: Vec<(&'static str, usize)>,
}

impl fmt::Display for Found {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} states, broken: {:?}", self.states, self.broken)
    }
}

fn slot(defect: Option<Defect>) -> Found {
    let checker = SlotModel {
        seats: 2,
        rounds: 2,
        defect,
    }
    .checker()
    .spawn_bfs()
    .join();
    let broken = checker
        .discoveries()
        .into_iter()
        .map(|(name, path)| (name, path.into_actions().len()))
        .collect();
    Found {
        states: checker.unique_state_count(),
        broken,
    }
}

fn phase(defect: Option<Defect>) -> Found {
    let checker = PhaseModel { defect }.checker().spawn_bfs().join();
    let broken = checker
        .discoveries()
        .into_iter()
        .map(|(name, path)| (name, path.into_actions().len()))
        .collect();
    Found {
        states: checker.unique_state_count(),
        broken,
    }
}

fn rounds(defect: Option<Defect>, alone: bool) -> Found {
    let checker = RoundsModel { defect, alone }.checker().spawn_bfs().join();
    let broken = checker
        .discoveries()
        .into_iter()
        .map(|(name, path)| (name, path.into_actions().len()))
        .collect();
    Found {
        states: checker.unique_state_count(),
        broken,
    }
}

fn claims(defect: Option<Defect>) -> Found {
    let checker = ClaimsModel { defect }.checker().spawn_bfs().join();
    let broken = checker
        .discoveries()
        .into_iter()
        .map(|(name, path)| (name, path.into_actions().len()))
        .collect();
    Found {
        states: checker.unique_state_count(),
        broken,
    }
}

fn sleepers(defect: Option<Defect>) -> Found {
    let checker = SleepModel { defect }.checker().spawn_bfs().join();
    let broken = checker
        .discoveries()
        .into_iter()
        .map(|(name, path)| (name, path.into_actions().len()))
        .collect();
    Found {
        states: checker.unique_state_count(),
        broken,
    }
}

#[test]
fn the_stops_sleepers_are_woken() {
    let found = sleepers(None);
    eprintln!("copy_model, the stop's sleepers: {found}");
    assert!(found.broken.is_empty(), "{found}");
    assert!(
        found.states > 100,
        "the search explored the sleepers: {found}"
    );
}

#[test]
fn batch_claims_hold() {
    let found = claims(None);
    eprintln!("copy_model, batch claims: {found}");
    assert!(found.broken.is_empty(), "{found}");
    assert!(
        found.states > 100,
        "the search explored the claims: {found}"
    );
}

#[test]
fn consecutive_phases_hold() {
    for alone in [false, true] {
        let found = rounds(None, alone);
        eprintln!("copy_model, consecutive phases, the pass the leader's {alone}: {found}");
        assert!(found.broken.is_empty(), "{found}");
        assert!(
            found.states > 100,
            "the search explored the phases: {found}"
        );
    }
}

#[test]
fn the_job_slot_holds() {
    let found = slot(None);
    eprintln!("copy_model, the job slot: {found}");
    assert!(found.broken.is_empty(), "{found}");
    assert!(found.states > 100, "the search explored the slot: {found}");
}

#[test]
fn the_phases_end_holds() {
    let found = phase(None);
    eprintln!("copy_model, the phases' end: {found}");
    assert!(found.broken.is_empty(), "{found}");
    assert!(found.states > 100, "the search explored the phase: {found}");
}

/// Each seeded defect and the property its counterexample must break.
const SEEDED: &[(Defect, &str)] = &[
    (Defect::LoadBeforeUsers, PROPERTY_U),
    (Defect::RetractWithoutWait, PROPERTY_U),
    (Defect::SeatsUnchecked, PROPERTY_S),
    // The job's entry (slices WS-K98, WS-K99): stored after the address.
    (Defect::EntryAfterAddress, PROPERTY_P),
    (Defect::EntryClearedBeforeWait, PROPERTY_P),
    (Defect::PopBeforeBusyUp, PROPERTY_E),
    (Defect::IdleWithOwnDeque, PROPERTY_E),
    (Defect::BusyUpUnconditional, PROPERTY_E),
    (Defect::JoinUnconditional, PROPERTY_E),
    (Defect::LeaderSkipsWait, PROPERTY_D),
    // Consecutive phases (the review's finding m1): stale helpers, `left` and the exit.
    (Defect::LeftNeverReset, PROPERTY_D2),
    (Defect::HandInAfterLeft, PROPERTY_D2),
    (Defect::NoExitOnFinished, PROPERTY_J2),
    (Defect::StaleJoin, PROPERTY_E2),
    // The symbol table's pass (slice WS-S3): its beginning, what it sees and its end.
    (Defect::PassBesideTheCopies, PROPERTY_V),
    (Defect::PublishRelaxed, PROPERTY_V),
    (Defect::RegisterRelaxed, PROPERTY_V),
    (Defect::SumsBeforeTheEnd, PROPERTY_T),
    // What the pass reads and who reads its slots after it (slice WS-S3b).
    (Defect::StoresAfterPublish, PROPERTY_V),
    (Defect::LeavesRelaxed, PROPERTY_V),
    (Defect::SettlesAfterLeft, PROPERTY_T),
    (Defect::StopEndsRelaxed, PROPERTY_M),
    // Batch claims (slice WS-R1P.10): the wait, the fit and the refill's second reading.
    (Defect::WaitWhileHolding, PROPERTY_K),
    (Defect::TakeWithoutFit, PROPERTY_H),
    (Defect::RefillWithoutRecheck, PROPERTY_R),
    // The stop's sleepers (slice WS-PF7): the lost wakes.
    (Defect::SleepWithoutRecheck, PROPERTY_L),
    (Defect::WakeBeforeRelease, PROPERTY_L),
    (Defect::OfferWakesHeldOnly, PROPERTY_O),
];

/// The seeded defects of the pass on the leader alone (slice WS-S3c), all of what it sees.
const SEEDED_ALONE: &[(Defect, &str)] = &[
    (Defect::PassBesideTheCopies, PROPERTY_V),
    (Defect::LeavesRelaxed, PROPERTY_V),
    (Defect::SettlesAfterLeft, PROPERTY_V),
    (Defect::NoExitOnFinished, PROPERTY_J2),
];

#[test]
fn every_seeded_defect_is_found() {
    let mut missed = Vec::new();
    for &(defect, property) in SEEDED_ALONE {
        let found = rounds(Some(defect), true);
        eprintln!("seeded {defect:?}, the pass the leader's: {found}");
        if !found.broken.iter().any(|(name, _)| *name == property) {
            missed.push(format!("{defect:?}, alone ({property}): {found}"));
        }
    }
    for &(defect, property) in SEEDED {
        let found = match defect {
            Defect::LoadBeforeUsers
            | Defect::RetractWithoutWait
            | Defect::SeatsUnchecked
            | Defect::EntryAfterAddress
            | Defect::EntryClearedBeforeWait => slot(Some(defect)),
            Defect::LeftNeverReset
            | Defect::HandInAfterLeft
            | Defect::NoExitOnFinished
            | Defect::StaleJoin
            | Defect::PassBesideTheCopies
            | Defect::PublishRelaxed
            | Defect::RegisterRelaxed
            | Defect::SumsBeforeTheEnd
            | Defect::StoresAfterPublish
            | Defect::LeavesRelaxed
            | Defect::SettlesAfterLeft
            | Defect::StopEndsRelaxed => rounds(Some(defect), false),
            Defect::WaitWhileHolding | Defect::TakeWithoutFit | Defect::RefillWithoutRecheck => {
                claims(Some(defect))
            }
            Defect::SleepWithoutRecheck
            | Defect::WakeBeforeRelease
            | Defect::OfferWakesHeldOnly => sleepers(Some(defect)),
            _ => phase(Some(defect)),
        };
        eprintln!("seeded {defect:?}: {found}");
        if !found.broken.iter().any(|(name, _)| *name == property) {
            missed.push(format!("{defect:?} ({property}): {found}"));
        }
    }
    assert!(
        missed.is_empty(),
        "seeded defects not found:\n{}",
        missed.join("\n")
    );
}
