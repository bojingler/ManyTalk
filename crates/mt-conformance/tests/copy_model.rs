//! The model check of the collector's copy (ADR-032 A.3, G.4; slice WS-R1P.1): "the job slot's
//! publish, seat-taking and retract (`users` and `seats`, sequentially consistent) and the phases'
//! end are model-checked with seeded defects". Two models, each over every interleaving of its
//! steps by stateright's breadth-first search, checked against the record and the protocol of
//! `mt_heap`'s `gc_par` module, not against the code, which `mt-heap`'s `copy_tests` test.
//!
//! # The job slot (`JobSlot`)
//!
//! A leader publishes each round's job — the seats first, then the job's address —, runs it, and
//! retracts it: the address cleared, then a wait until no helper is inside, then the seats
//! cleared; then the job is freed (its frame returns). Helpers look at the slot: a look that
//! finds a job and a seat raises `users`, loads the address, takes a seat (`seats` decremented
//! while positive), takes part, and lowers `users`. Each atomic operation is one step; the
//! accesses are sequentially consistent.
//!
//! - **(U)** no helper takes part in a job that was freed: whenever a helper is inside a round's
//!   job, that job lives;
//! - **(S)** a round has at most its seats of helpers;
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
//! # Seeded defects
//!
//! Each [`Defect`] switches one step to a plausible wrong form, and `every_seeded_defect_is_found`
//! finds the counterexample to the property it breaks.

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
}

const PROPERTY_U: &str = "(U) no helper takes part in a freed job";
const PROPERTY_S: &str = "(S) at most the seats of helpers take part";
const PROPERTY_J: &str = "(J) no job-slot state is stuck";
const PROPERTY_E: &str = "(E) a phase ends with no work left";
const PROPERTY_D: &str = "(D) the leader goes on after every helper left";
const PROPERTY_W: &str = "(W) no work is lost and no phase state is stuck";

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
    /// Inside this round's job (taking part).
    Inside(u8),
    /// It lowers `users`.
    Leave,
}

/// Where the leader of the job slot stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum LeaderPc {
    /// The round's job exists; the seats are stored next.
    Publish,
    /// The seats are stored; the address next.
    Address,
    /// The job runs; the retract clears the address next.
    Running,
    /// The address is cleared; the leader waits until no helper is inside.
    Wait,
    /// The seats are cleared; the job is freed next.
    Free,
    /// Every round is done.
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct SlotState {
    /// The published address: 0 or the round.
    job: u8,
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
                LeaderPc::Publish => {
                    s.seats = self.seats;
                    s.leader = LeaderPc::Address;
                }
                LeaderPc::Address => {
                    s.job = s.round;
                    s.leader = LeaderPc::Running;
                }
                LeaderPc::Running => {
                    s.job = 0;
                    s.leader = LeaderPc::Wait;
                }
                LeaderPc::Wait => {
                    s.seats = 0;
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
                        job if self.has(Defect::SeatsUnchecked) => Self::enter(&mut s, job, self),
                        job => HelperPc::Seat(job),
                    },
                    HelperPc::Seat(job) => {
                        let seat = s.seats;
                        s.seats -= 1;
                        if seat > 0 {
                            Self::enter(&mut s, job, self)
                        } else {
                            HelperPc::Leave
                        }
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
                        for d in 0..THREADS {
                            if d != t && s.threads[d].deque > 0 {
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
                    for d in 0..THREADS {
                        if d != t && s.threads[d].deque > 0 {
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
    (Defect::PopBeforeBusyUp, PROPERTY_E),
    (Defect::IdleWithOwnDeque, PROPERTY_E),
    (Defect::BusyUpUnconditional, PROPERTY_E),
    (Defect::JoinUnconditional, PROPERTY_E),
    (Defect::LeaderSkipsWait, PROPERTY_D),
];

#[test]
fn every_seeded_defect_is_found() {
    let mut missed = Vec::new();
    for &(defect, property) in SEEDED {
        let found = match defect {
            Defect::LoadBeforeUsers | Defect::RetractWithoutWait | Defect::SeatsUnchecked => {
                slot(Some(defect))
            }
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
