//! The actor table (ADR-017 A.2): one record per actor — lifecycle, mailbox, the active turn,
//! the senders waiting for capacity — beside the child records of its messages.
//!
//! Specification: §13.1 (at most one active turn), §15.1–15.3 (acceptance, linearization, FIFO
//! order), §15.6 (withdrawal before turn start), §15.7 (lifecycle), Companion §3 (capacity,
//! rejecting and waiting admission, hand-off), §27.6.6 (published capacities).
//!
//! # Shape
//!
//! - Every accepted message — the init message, a one-way send, a request — is a
//!   [`ChildRecord`](crate::ChildRecord) whose `actor` names the actor: its outcome,
//!   cancellation word, waiters, admission and fault injection are the M2 machinery unchanged.
//!   The actor record keeps the order: the FIFO [`ActorRecord::queue`] of [`Queued`] messages
//!   (record index, the pid fixed at acceptance, the runtime-protected message object) and the
//!   one [`ActorRecord::active`] turn.
//! - **Exclusion is structural.** `active` is set and cleared only under the actor's lock:
//!   [`Ledger::accept_message`] makes a message active when the actor is idle
//!   ([`Accepted::Start`]), [`Ledger::turn_ended`] clears it and makes the next queued message
//!   active ([`TurnEnd::Next`]). A queued message has a record and a pid but no process, so no
//!   scheduling decision, helping or inlining can start it early (§13.1, §15.9.1).
//! - **Capacity** counts queued messages only (Companion §3.1); the active turn is not counted.
//!   A sender to a full mailbox is refused ([`Refused::Full`]: `MailboxFull` or a park, by the
//!   mailbox's [`Admission`]). Waiting senders register in [`ActorRecord::pending`] under the
//!   lock ([`Ledger::register_pending`]); when a queued message leaves the queue (its turn
//!   starts, it is withdrawn) the freed slot is **handed off** to the oldest pending sender
//!   ([`ActorRecord::handed`]) and that sender is woken; a sender holding a hand-off is admitted
//!   past the others, so senders that did not wait cannot overtake it (Companion §3.6, FIFO
//!   among waiters; ADR-017 B.5). A sender that gives up returns its hand-off
//!   ([`Ledger::release_sender`]), which passes it to the next pending sender.
//! - **Closing** ([`Ledger::close_actor`]) linearizes `Closing` under the lock: the queue is
//!   drained for the caller to settle, every pending sender is woken to learn
//!   `ActorUnavailable`, and the actor is `Terminated` at once when no turn is active, otherwise
//!   by the turn end (§15.7 step 7).
//! - Records are never freed in M3 (open question 4), so an [`ActorId`] is the dense index of
//!   the table and needs no generation. The table has a published capacity
//!   ([`crate::Capacities::actors`], VM flag `--ledger-actors`).
//!
//! # Locks
//!
//! One mutex per actor record, reached through a read-locked table of `Arc`s. Order: actor lock
//! → child shard lock → endpoint lock, and actor lock → senders' index lock: the index follows
//! `pending` and `handed`, so it changes only under the lock of the actor it names (a peek
//! takes the index lock alone). Nothing here allocates on the heap; the queues and wait lists
//! grow only at acceptance and registration, never inside a settlement.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

use mt_core::{ActorId, ChildIdx, Oop, Pid, PoolId};

use crate::{AdmissionExhausted, ChildInit, Ledger, Reservation, WaitList};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The lifecycle of an actor (§15.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ActorState {
    /// Messages are accepted.
    Accepting = 0,
    /// An authorized termination request linearized here: no message is accepted, the active
    /// turn is being cancelled and settled.
    Closing = 1,
    /// Termination is established; the identity stays valid, sends fail before acceptance
    /// (§15.8).
    Terminated = 2,
}

impl ActorState {
    /// The Symbol `ActorReference >> state` answers.
    pub const fn symbol(self) -> &'static str {
        match self {
            ActorState::Accepting => "accepting",
            ActorState::Closing => "closing",
            ActorState::Terminated => "terminated",
        }
    }

    /// The state with numeric value `v` (the persisted actor table, ADR-017 H).
    pub const fn from_u8(v: u8) -> Option<ActorState> {
        match v {
            0 => Some(ActorState::Accepting),
            1 => Some(ActorState::Closing),
            2 => Some(ActorState::Terminated),
            _ => None,
        }
    }
}

/// What a full mailbox does to a send (Companion §3.1–3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Admission {
    /// Rejecting admission: `MailboxFull` before acceptance.
    Reject,
    /// Waiting admission: the sender parks until a slot is handed to it.
    Wait,
}

/// The kind of an accepted message (`actor_message.KIND`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MessageKind {
    /// The init message of `Actor spawn:` (its turn creates the behaviour).
    Init,
    /// A one-way send.
    Send,
    /// A request: its record has a `Future` and a `Task`.
    Request,
}

impl MessageKind {
    /// The Symbol of `actor_message.KIND`.
    pub const fn symbol(self) -> &'static str {
        match self {
            MessageKind::Init => "init",
            MessageKind::Send => "send",
            MessageKind::Request => "request",
        }
    }
}

/// What [`Ledger::accept_actor`] establishes.
#[derive(Clone, Copy, Debug)]
pub struct ActorInit {
    /// The `ActorReference` (a ledger root).
    pub reference: Oop,
    /// The name, or `nil`.
    pub name: Oop,
    /// The behaviour class until the init turn ends, then the behaviour (a ledger root).
    pub behaviour: Oop,
    /// The mailbox capacity; `None` for an unbounded mailbox (Companion §3.1).
    pub capacity: Option<u32>,
    /// What a full mailbox does.
    pub admission: Admission,
    /// The pool turns run in (§13.3).
    pub pool: PoolId,
    /// The base priority band of turns.
    pub band: u8,
    /// The reporter of one-way failures (C.6), or `nil`.
    pub reporter: Oop,
    /// The declared initialization environment (C.3), `nil` in M3.
    pub environment: Oop,
    /// The spawning process.
    pub spawner: Pid,
}

/// A message accepted and not yet started: its record, the pid fixed at acceptance (Companion
/// §2.2) and its runtime-protected message object (a ledger root while queued or active).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Queued {
    /// The message's child record.
    pub idx: ChildIdx,
    /// The pid of the turn process the message starts.
    pub pid: Pid,
    /// The `actor_message` object.
    pub message: Oop,
    /// Init, send or request.
    pub kind: MessageKind,
}

/// The record of one actor (ADR-017 A.2).
#[derive(Debug)]
pub struct ActorRecord {
    /// The lifecycle state.
    pub state: ActorState,
    /// The `ActorReference`.
    pub reference: Oop,
    /// The name, or `nil`.
    pub name: Oop,
    /// The behaviour class until the init turn ended, then the behaviour.
    pub behaviour: Oop,
    /// Whether the init turn completed and `behaviour` is the behaviour object.
    pub initialized: bool,
    /// The actor's regions (raw `RegionId`s), home first (A.3); every one is
    /// `Domain::Actor(aid)`.
    pub regions: Vec<u32>,
    /// The mailbox capacity, `None` unbounded.
    pub capacity: Option<u32>,
    /// What a full mailbox does.
    pub admission: Admission,
    /// The pool of the turns.
    pub pool: PoolId,
    /// The band of the turns.
    pub band: u8,
    /// The reporter (C.6), or `nil`.
    pub reporter: Oop,
    /// The declared initialization environment (C.3), `nil` in M3.
    pub environment: Oop,
    /// The spawning process (the principal of the spawner's control, E.2).
    pub spawner: Pid,
    /// Accepted messages whose turns have not started, in acceptance order (§15.3).
    pub queue: VecDeque<Queued>,
    /// The one active turn (§13.1): its message, kept a root until the turn ends.
    pub active: Option<Queued>,
    /// Senders waiting for capacity, oldest first (Companion §3.3).
    pub pending: WaitList,
    /// Senders woken with a handed-off slot that have not yet used or returned it (B.5).
    pub handed: Vec<Pid>,
    /// Turns that ended.
    pub turns: u64,
    /// Turns that ended in an unhandled failure.
    pub failures: u64,
    /// One-way messages discarded by closing.
    pub discarded: u64,
    /// Failure and discard reports that could not be delivered (C.6).
    pub reports_dropped: u64,
}

impl ActorRecord {
    /// The slots held for senders that were woken with a hand-off.
    pub fn handed_off(&self) -> usize {
        self.handed.len()
    }

    /// Whether the actor is idle: no active turn, an empty queue, no pending sender (ADR-017 H:
    /// the quiescence an image save needs).
    pub fn is_idle(&self) -> bool {
        self.active.is_none()
            && self.queue.is_empty()
            && self.pending.is_empty()
            && self.handed.is_empty()
    }

    /// Whether `sender` may be admitted now: the mailbox is unbounded, or the queue plus the
    /// slots held for other woken senders leave room, a slot held for `sender` itself counting
    /// as room.
    fn has_room_for(&self, sender: Pid) -> bool {
        let Some(capacity) = self.capacity else {
            return true;
        };
        let own = usize::from(self.handed.contains(&sender));
        self.queue.len() + self.handed.len() - own < capacity as usize
    }

    /// Hands slots to the oldest pending sender while the mailbox has room that nobody holds
    /// (B.5): after an acceptance that took no queue slot. Answers the pid to wake.
    fn hand_off_if_room(&mut self) -> Option<Pid> {
        let capacity = self.capacity? as usize;
        if self.queue.len() + self.handed.len() >= capacity {
            return None;
        }
        self.hand_off()
    }

    /// Hands the slot a message just freed to the oldest pending sender, if any: answers the
    /// pid to wake.
    fn hand_off(&mut self) -> Option<Pid> {
        if self.capacity.is_none() || self.pending.is_empty() {
            return None;
        }
        let pid = self.pending.remove_first()?;
        self.handed.push(pid);
        Some(pid)
    }

    /// Visits the record's oops (the ledger is a GC root).
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        visitor(&mut self.reference);
        visitor(&mut self.name);
        visitor(&mut self.behaviour);
        visitor(&mut self.reporter);
        visitor(&mut self.environment);
        for queued in self.queue.iter_mut() {
            visitor(&mut queued.message);
        }
        if let Some(active) = self.active.as_mut() {
            visitor(&mut active.message);
        }
    }
}

/// How [`Ledger::accept_message`] accepted a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accepted {
    /// The actor was idle: the message is now its active turn, which the caller starts
    /// (ADR-017 C.1). A message that started at once took no queue slot, so a slot handed to
    /// its sender is free again: it is handed on to the next waiting sender, whose pid the
    /// caller wakes.
    Start(Queued, Option<Pid>),
    /// The message is queued behind the active turn or earlier messages.
    Queued,
}

/// Why [`Ledger::accept_message`] accepted nothing (the reservation stays with the caller).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The mailbox is full (Companion §3.2): `MailboxFull` or a wait, by the admission.
    Full,
    /// The actor is closing or terminated, or the id names no actor (Companion §3.7, §15.8):
    /// `ActorUnavailable`.
    Unavailable,
}

/// What [`Ledger::register_pending`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PendingAdmission {
    /// The sender is registered (or was already): it parks on `WaitReason::Mailbox` and is
    /// woken by a hand-off or by closing.
    Registered,
    /// There is room now: the caller retries the acceptance at once.
    Room,
    /// The actor no longer accepts messages.
    Unavailable,
}

/// What [`Ledger::turn_ended`] established (ADR-017 C.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnEnd {
    /// The next queued message is now the active turn; the caller starts it and wakes `wake`,
    /// the pending sender the freed queue slot was handed to.
    Next {
        /// The new active turn's message.
        next: Queued,
        /// The sender to wake, if a slot was handed off.
        wake: Option<Pid>,
    },
    /// Nothing is queued: the actor is idle.
    Idle,
    /// The actor was closing and nothing remains: termination is established (§15.7 step 7).
    Terminated,
    /// The index was not the active turn (already ended): nothing changed.
    Stale,
}

/// What [`Ledger::close_actor`] linearized (§15.7).
#[derive(Debug, Default)]
pub struct Close {
    /// The active turn's pid, whose cancellation the caller requests (step 3).
    pub active: Option<(ChildIdx, Pid)>,
    /// The pending senders to wake: their re-executed sends fail `ActorUnavailable` (step 1).
    pub wake: Vec<Pid>,
    /// Whether termination was established at once (no active turn).
    pub terminated: bool,
    /// Whether this call made the transition (an actor already closing or terminated is left
    /// as it is).
    pub transitioned: bool,
}

/// An actor reservation (§27.6.3): one record of the actor table's capacity, released when
/// dropped unaccepted.
#[derive(Debug)]
pub struct ActorReservation<'l> {
    ledger: &'l Ledger,
    held: bool,
}

impl Drop for ActorReservation<'_> {
    fn drop(&mut self) {
        if self.held {
            self.ledger.actors.committed.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

/// The actor records and their capacity (see the module documentation).
#[derive(Debug)]
pub(crate) struct ActorTable {
    records: RwLock<Vec<Arc<Mutex<ActorRecord>>>>,
    /// Actors live or reserved (records are never freed in M3).
    committed: AtomicU32,
    capacity: u32,
    /// The actor each waiting or handed sender is registered with (one at a time), so that a
    /// sender that settles returns what it holds without a scan.
    senders: Mutex<HashMap<u32, ActorId>>,
    /// Entries of `senders`: settlement asks with one atomic load.
    sender_count: AtomicUsize,
}

impl ActorTable {
    pub(crate) fn new(capacity: u32) -> ActorTable {
        let table = ActorTable {
            records: RwLock::new(Vec::new()),
            committed: AtomicU32::new(0),
            capacity,
            senders: Mutex::new(HashMap::new()),
            sender_count: AtomicUsize::new(0),
        };
        // Lazily initialised std locks are touched once here, never first inside a settlement.
        drop(table.records.read().unwrap_or_else(PoisonError::into_inner));
        drop(lock(&table.senders));
        table
    }

    fn record(&self, aid: ActorId) -> Option<Arc<Mutex<ActorRecord>>> {
        self.records
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(aid.0 as usize)
            .cloned()
    }

    fn note_sender(&self, pid: Pid, aid: ActorId) {
        if lock(&self.senders).insert(pid.0, aid).is_none() {
            self.sender_count.fetch_add(1, Ordering::AcqRel);
        }
    }

    /// The actor `pid` waits at or holds a hand-off from, if any (a peek: the entry may change
    /// until that actor's lock is taken).
    fn sender_actor(&self, pid: Pid) -> Option<ActorId> {
        if self.sender_count.load(Ordering::Acquire) == 0 {
            return None;
        }
        lock(&self.senders).get(&pid.0).copied()
    }

    fn forget_sender(&self, pid: Pid) -> Option<ActorId> {
        if self.sender_count.load(Ordering::Acquire) == 0 {
            return None;
        }
        let removed = lock(&self.senders).remove(&pid.0);
        if removed.is_some() {
            self.sender_count.fetch_sub(1, Ordering::AcqRel);
        }
        removed
    }

    pub(crate) fn trace(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        let records = self.records.read().unwrap_or_else(PoisonError::into_inner);
        for record in records.iter() {
            lock(record).trace(visitor);
        }
    }
}

impl Ledger {
    /// Reserves one actor record against the published capacity (§27.6.3); exhaustion is a
    /// pre-acceptance failure (`ResourceExhausted`).
    pub fn reserve_actor(&self) -> Result<ActorReservation<'_>, AdmissionExhausted> {
        let table = &self.actors;
        Ledger::commit(&table.committed, 1, table.capacity).map_err(|available| {
            AdmissionExhausted {
                kind: "actors",
                requested: 1,
                available,
            }
        })?;
        Ok(ActorReservation {
            ledger: self,
            held: true,
        })
    }

    /// Accepts the reserved actor: answers its id, the next index of the table. The record
    /// starts `Accepting` with no region; the caller creates the home region for the id and
    /// records it ([`Ledger::add_actor_region`]) before anybody else can know the actor.
    pub fn accept_actor(&self, mut reservation: ActorReservation<'_>, init: ActorInit) -> ActorId {
        reservation.held = false;
        let record = Arc::new(Mutex::new(ActorRecord {
            state: ActorState::Accepting,
            reference: init.reference,
            name: init.name,
            behaviour: init.behaviour,
            initialized: false,
            regions: Vec::new(),
            capacity: init.capacity,
            admission: init.admission,
            pool: init.pool,
            band: init.band,
            reporter: init.reporter,
            environment: init.environment,
            spawner: init.spawner,
            queue: VecDeque::new(),
            active: None,
            pending: WaitList::new(),
            handed: Vec::new(),
            turns: 0,
            failures: 0,
            discarded: 0,
            reports_dropped: 0,
        }));
        // The lock is first taken here, outside any settlement (see `ActorTable::new`).
        drop(lock(&record));
        let mut records = self
            .actors
            .records
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        let aid = ActorId(records.len() as u32);
        records.push(record);
        aid
    }

    /// Restores an actor of a saved image (ADR-017 H; persisted root 1) under the next id: an
    /// idle record in `state` — `Accepting` with its behaviour object, or `Terminated` — with
    /// `regions` (the raw `RegionId`s the caller restored, home first). The spawning process no
    /// longer exists: the record names `Pid(0)`, which no process ever has, so after a restore
    /// only the actor's own turns may close it (an `ActorControl` saved in the image names its
    /// spawner's old pid and authorizes nothing). Fails like a spawn when the actor capacity is
    /// exhausted.
    pub fn restore_actor(
        &self,
        init: ActorInit,
        state: ActorState,
        regions: Vec<u32>,
    ) -> Result<ActorId, AdmissionExhausted> {
        let reservation = self.reserve_actor()?;
        let aid = self.accept_actor(
            reservation,
            ActorInit {
                spawner: Pid(0),
                ..init
            },
        );
        self.with_actor(aid, |r| {
            r.state = state;
            r.initialized = state == ActorState::Accepting;
            r.regions = regions;
        });
        Ok(aid)
    }

    /// The spawning process of actor `aid` (`Pid(0)` after a restore, ADR-017 H): the principal
    /// an `ActorControl` must name to close the actor from outside its turns.
    pub fn actor_spawner(&self, aid: ActorId) -> Option<Pid> {
        self.with_actor(aid, |r| r.spawner)
    }

    /// Records `region` (a raw `RegionId` of `Domain::Actor(aid)`) as one of the actor's
    /// regions (A.3; the home region first).
    pub fn add_actor_region(&self, aid: ActorId, region: u32) {
        self.with_actor(aid, |r| {
            if !r.regions.contains(&region) {
                r.regions.push(region);
            }
        });
    }

    /// Runs `f` on actor `aid` under its lock; `None` for an id the table does not hold.
    pub fn with_actor<R>(&self, aid: ActorId, f: impl FnOnce(&mut ActorRecord) -> R) -> Option<R> {
        let record = self.actors.record(aid)?;
        let mut guard = lock(&record);
        Some(f(&mut guard))
    }

    /// Number of actors (live or terminated: records are never freed in M3).
    pub fn actor_count(&self) -> usize {
        self.actors
            .records
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// The published actor capacity.
    pub fn actor_capacity(&self) -> u32 {
        self.actors.capacity
    }

    /// The acceptance of §15.2 in one critical section under the actor's lock (ADR-017 B.4):
    /// eligibility and capacity revalidated, the message's child record accepted from
    /// `reservation` (`init.actor` is set here), the message made active when the actor is idle
    /// ([`Accepted::Start`]) or queued behind the others. A sender holding a hand-off consumes
    /// it. A refusal leaves the reservation untouched for the caller to release.
    pub fn accept_message(
        &self,
        aid: ActorId,
        reservation: &mut Reservation<'_>,
        init: ChildInit,
        message: Oop,
        kind: MessageKind,
        sender: Pid,
    ) -> Result<(ChildIdx, Accepted), Refused> {
        self.accept_message_with(aid, reservation, init, message, kind, sender, |_| {})
    }

    /// [`accept_message`](Self::accept_message) with `bind` run in the same critical section,
    /// once the message's record exists and before the actor's lock is released — so before any
    /// worker can start, withdraw, drain or settle the message: a request binds its handles to
    /// the record there, and a transfer reply's endpoint to its producer (ADR-017 B.2 step 8;
    /// the A4.7 review). `bind` allocates nothing on the heap; it may take the child and
    /// endpoint locks, which come after the actor's.
    #[allow(clippy::too_many_arguments)]
    pub fn accept_message_with(
        &self,
        aid: ActorId,
        reservation: &mut Reservation<'_>,
        mut init: ChildInit,
        message: Oop,
        kind: MessageKind,
        sender: Pid,
        bind: impl FnOnce(ChildIdx),
    ) -> Result<(ChildIdx, Accepted), Refused> {
        let Some(record) = self.actors.record(aid) else {
            return Err(Refused::Unavailable);
        };
        let mut actor = lock(&record);
        if actor.state != ActorState::Accepting {
            return Err(Refused::Unavailable);
        }
        if kind != MessageKind::Init && !actor.has_room_for(sender) {
            return Err(Refused::Full);
        }
        let held = actor.handed.iter().position(|p| *p == sender);
        if let Some(i) = held {
            actor.handed.swap_remove(i);
        }
        // A sender still registered as pending that found room is accepted all the same; it
        // leaves the pending list, so no slot is ever handed to a sender that no longer waits.
        let was_pending = actor.pending.remove(sender);
        let pid = init.pid;
        init.actor = Some(aid);
        let idx = self.accept_child(reservation, init);
        bind(idx);
        let queued = Queued {
            idx,
            pid,
            message,
            kind,
        };
        let accepted = if actor.active.is_none() && actor.queue.is_empty() {
            actor.active = Some(queued);
            Accepted::Start(queued, actor.hand_off_if_room())
        } else {
            actor.queue.push_back(queued);
            Accepted::Queued
        };
        // The senders' index follows `pending` and `handed`, under the same lock.
        if held.is_some() || was_pending {
            self.actors.forget_sender(sender);
        }
        if let Accepted::Start(_, Some(woken)) = accepted {
            self.actors.note_sender(woken, aid);
        }
        drop(actor);
        Ok((idx, accepted))
    }

    /// Whether the mailbox of `aid` has room for `sender` now (Companion §3.1; a slot handed to
    /// the sender counts as room): the capacity step of `actorSend` for a rejecting mailbox.
    /// `false` for an id the table does not hold.
    pub fn has_room(&self, aid: ActorId, sender: Pid) -> bool {
        self.with_actor(aid, |r| r.has_room_for(sender))
            .unwrap_or(false)
    }

    /// Registers `sender` as waiting for capacity of a `Wait` mailbox (Companion §3.3; ADR-017
    /// B.5), under the lock that frees slots, so no hand-off is lost: [`PendingAdmission::Room`]
    /// when a slot is free now (the caller retries), [`PendingAdmission::Unavailable`] when
    /// the actor no longer accepts. A sender already registered keeps its place.
    pub fn register_pending(&self, aid: ActorId, sender: Pid) -> PendingAdmission {
        let Some(record) = self.actors.record(aid) else {
            return PendingAdmission::Unavailable;
        };
        let mut actor = lock(&record);
        if actor.state != ActorState::Accepting {
            return PendingAdmission::Unavailable;
        }
        if actor.has_room_for(sender) {
            return PendingAdmission::Room;
        }
        if !actor.pending.as_slice().contains(&sender) {
            actor.pending.push(sender);
        }
        self.actors.note_sender(sender, aid);
        drop(actor);
        PendingAdmission::Registered
    }

    /// A sender gives up admission (refused, no longer eligible, cancelled, settled): it leaves
    /// the pending list and returns a hand-off it holds, which passes to the next pending sender
    /// (ADR-017 B.5). Answers the sender to wake. Cheap when no sender waits anywhere (one
    /// atomic load), so every settlement may call it.
    pub fn release_sender(&self, sender: Pid) -> Option<Pid> {
        loop {
            let aid = self.actors.sender_actor(sender)?;
            let record = self.actors.record(aid)?;
            let mut actor = lock(&record);
            // The entry changes only under the lock of the actor it names: confirm it here.
            if self.actors.sender_actor(sender) != Some(aid) {
                continue;
            }
            self.actors.forget_sender(sender);
            actor.pending.remove(sender);
            let held = actor.handed.iter().position(|p| *p == sender)?;
            actor.handed.swap_remove(held);
            if actor.state != ActorState::Accepting {
                return None;
            }
            let woken = actor.hand_off();
            if let Some(pid) = woken {
                self.actors.note_sender(pid, aid);
            }
            return woken;
        }
    }

    /// After a turn's settlement (ADR-017 C.4): clears `active`, makes the next queued message
    /// active ([`TurnEnd::Next`], handing the freed queue slot to a pending sender), leaves the
    /// actor idle, or — when it is closing and nothing remains — establishes `Terminated`.
    pub fn turn_ended(&self, aid: ActorId, idx: ChildIdx) -> TurnEnd {
        let Some(record) = self.actors.record(aid) else {
            return TurnEnd::Stale;
        };
        let mut actor = lock(&record);
        if actor.active.is_none_or(|a| a.idx != idx) {
            return TurnEnd::Stale;
        }
        actor.active = None;
        actor.turns += 1;
        if let Some(next) = actor.queue.pop_front() {
            actor.active = Some(next);
            let wake = actor.hand_off();
            if let Some(pid) = wake {
                self.actors.note_sender(pid, aid);
            }
            drop(actor);
            return TurnEnd::Next { next, wake };
        }
        if actor.state == ActorState::Closing {
            actor.state = ActorState::Terminated;
            return TurnEnd::Terminated;
        }
        TurnEnd::Idle
    }

    /// Cancellation before turn start (§15.6; ADR-017 D.2): removes the queued message of
    /// record `idx` from the FIFO and hands its slot to a pending sender. Answers the message
    /// and the sender to wake, or `None` when the message is not queued (its turn started, or
    /// it settled).
    pub fn withdraw(&self, aid: ActorId, idx: ChildIdx) -> Option<(Queued, Option<Pid>)> {
        let record = self.actors.record(aid)?;
        let mut actor = lock(&record);
        let at = actor.queue.iter().position(|q| q.idx == idx)?;
        let queued = actor.queue.remove(at)?;
        let wake = actor.hand_off();
        if let Some(pid) = wake {
            self.actors.note_sender(pid, aid);
        }
        drop(actor);
        Some((queued, wake))
    }

    /// Linearizes `Closing` (§15.7; ADR-017 E.2): queued messages are moved into `drained` for
    /// the caller to settle (they never start), the pending senders are answered for the caller
    /// to wake, and the active turn is answered for the caller to cancel; with no active turn
    /// termination is established at once. An actor already closing or terminated is left as it
    /// is ([`Close::transitioned`] false).
    pub fn close_actor(&self, aid: ActorId, drained: &mut Vec<Queued>) -> Close {
        let Some(record) = self.actors.record(aid) else {
            return Close::default();
        };
        let mut actor = lock(&record);
        if actor.state != ActorState::Accepting {
            return Close {
                active: actor.active.map(|a| (a.idx, a.pid)),
                terminated: actor.state == ActorState::Terminated,
                ..Close::default()
            };
        }
        actor.state = ActorState::Closing;
        drained.extend(actor.queue.drain(..));
        let mut wake: Vec<Pid> = actor.pending.drain().collect();
        wake.append(&mut actor.handed);
        let active = actor.active.map(|a| (a.idx, a.pid));
        let terminated = active.is_none();
        if terminated {
            actor.state = ActorState::Terminated;
        }
        for pid in &wake {
            self.actors.forget_sender(*pid);
        }
        drop(actor);
        Close {
            active,
            wake,
            terminated,
            transitioned: true,
        }
    }

    /// The actor a child record serves, if it is a message (the wait chains of ADR-017 F.2).
    pub fn actor_of(&self, idx: ChildIdx) -> Option<ActorId> {
        self.with_child(idx, |r| r.actor).flatten()
    }

    /// Whether every actor is idle (ADR-017 H): the quiescence an image save needs.
    pub fn idle_actors(&self) -> Result<(), ActorId> {
        let records = self
            .actors
            .records
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        for (i, record) in records.iter().enumerate() {
            let actor = lock(record);
            if actor.state != ActorState::Terminated && !actor.is_idle() {
                return Err(ActorId(i as u32));
            }
        }
        Ok(())
    }

    /// Visits every oop the actor table holds.
    pub(crate) fn trace_actors(&self, visitor: &mut dyn FnMut(&mut Oop)) {
        self.actors.trace(visitor);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    use super::*;
    use crate::{Capacities, Plan, ResultMode, Settled};

    fn ledger() -> Ledger {
        Ledger::new(Capacities {
            actors: 4,
            ..Capacities::default()
        })
    }

    fn spawn(ledger: &Ledger, capacity: Option<u32>, admission: Admission) -> ActorId {
        let reservation = ledger.reserve_actor().unwrap();
        let aid = ledger.accept_actor(
            reservation,
            ActorInit {
                reference: Oop::small_integer(1).unwrap(),
                name: Oop::NULL,
                behaviour: Oop::NULL,
                capacity,
                admission,
                pool: PoolId::DEFAULT,
                band: 1,
                reporter: Oop::NULL,
                environment: Oop::NULL,
                spawner: Pid(1),
            },
        );
        ledger.add_actor_region(aid, 7);
        aid
    }

    fn init(pid: u32) -> ChildInit {
        ChildInit {
            pid: Pid(pid),
            handle: Oop::NULL,
            requested: Arc::new(AtomicBool::new(false)),
            hash: 0,
            id: None,
            pool: PoolId::DEFAULT,
            base_priority: 1,
            control_principal: Pid(1),
            result_mode: ResultMode::Repeated,
            parent: None,
            actor: None,
        }
    }

    fn send(
        ledger: &Ledger,
        aid: ActorId,
        pid: u32,
        sender: u32,
    ) -> Result<(ChildIdx, Accepted), Refused> {
        let mut reservation = ledger.reserve(Plan::ONE_CHILD).unwrap();
        ledger.accept_message(
            aid,
            &mut reservation,
            init(pid),
            Oop::small_integer(i64::from(pid)).unwrap(),
            MessageKind::Send,
            Pid(sender),
        )
    }

    fn settle(ledger: &Ledger, idx: ChildIdx) {
        assert!(ledger.settle_child(idx, Settled::Succeeded(Oop::NULL), |_, _| {}, |_| {}));
    }

    #[test]
    fn actors_have_dense_ids_and_a_capacity() {
        let ledger = ledger();
        let a = spawn(&ledger, None, Admission::Reject);
        let b = spawn(&ledger, None, Admission::Reject);
        assert_eq!((a, b), (ActorId(0), ActorId(1)));
        assert_eq!(ledger.actor_count(), 2);
        assert_eq!(ledger.with_actor(a, |r| r.regions.clone()), Some(vec![7]));
        let held = ledger.reserve_actor().unwrap();
        let _second = ledger.reserve_actor().unwrap();
        let err = ledger.reserve_actor().unwrap_err();
        assert_eq!((err.kind, err.available), ("actors", 0));
        drop(held);
        assert!(
            ledger.reserve_actor().is_ok(),
            "a dropped reservation frees its record"
        );
        assert_eq!(ledger.with_actor(ActorId(9), |_| ()), None);
    }

    #[test]
    fn messages_queue_in_acceptance_order_behind_one_active_turn() {
        let ledger = ledger();
        let aid = spawn(&ledger, None, Admission::Reject);
        let (first, accepted) = send(&ledger, aid, 10, 2).unwrap();
        let Accepted::Start(start, None) = accepted else {
            panic!("an idle actor starts the first message at once");
        };
        assert_eq!((start.idx, start.pid), (first, Pid(10)));
        assert_eq!(ledger.actor_of(first), Some(aid));
        let (second, a2) = send(&ledger, aid, 11, 3).unwrap();
        let (third, a3) = send(&ledger, aid, 12, 2).unwrap();
        assert_eq!((a2, a3), (Accepted::Queued, Accepted::Queued));
        assert_eq!(ledger.with_actor(aid, |r| r.queue.len()), Some(2));
        // The active turn is not counted, and a stale index changes nothing.
        assert_eq!(ledger.turn_ended(aid, second), TurnEnd::Stale);
        settle(&ledger, first);
        let TurnEnd::Next { next, wake } = ledger.turn_ended(aid, first) else {
            panic!("the next queued message becomes active");
        };
        assert_eq!((next.idx, next.pid, wake), (second, Pid(11), None));
        settle(&ledger, second);
        let TurnEnd::Next { next, .. } = ledger.turn_ended(aid, second) else {
            panic!("FIFO");
        };
        assert_eq!(next.idx, third);
        settle(&ledger, third);
        assert_eq!(ledger.turn_ended(aid, third), TurnEnd::Idle);
        assert_eq!(ledger.with_actor(aid, |r| r.turns), Some(3));
        assert_eq!(ledger.idle_actors(), Ok(()));
    }

    #[test]
    fn rejecting_mailbox_refuses_beyond_its_capacity() {
        let ledger = ledger();
        let aid = spawn(&ledger, Some(1), Admission::Reject);
        let (active, _) = send(&ledger, aid, 10, 2).unwrap();
        let (_, queued) = send(&ledger, aid, 11, 2).unwrap();
        assert_eq!(queued, Accepted::Queued);
        let before = ledger.counts();
        assert_eq!(send(&ledger, aid, 12, 2), Err(Refused::Full));
        assert_eq!(
            ledger.counts().children,
            before.children,
            "a refused message creates no record"
        );
        settle(&ledger, active);
        assert!(matches!(
            ledger.turn_ended(aid, active),
            TurnEnd::Next { .. }
        ));
        assert!(
            send(&ledger, aid, 13, 2).is_ok(),
            "the started turn freed its slot"
        );
    }

    #[test]
    fn freed_slots_are_handed_off_to_waiting_senders_in_order() {
        let ledger = ledger();
        let aid = spawn(&ledger, Some(1), Admission::Wait);
        let (active, _) = send(&ledger, aid, 10, 2).unwrap();
        send(&ledger, aid, 11, 2).unwrap();
        assert_eq!(send(&ledger, aid, 12, 3), Err(Refused::Full));
        assert_eq!(
            ledger.register_pending(aid, Pid(3)),
            PendingAdmission::Registered
        );
        assert_eq!(
            ledger.register_pending(aid, Pid(4)),
            PendingAdmission::Registered
        );
        assert_eq!(
            ledger.register_pending(aid, Pid(3)),
            PendingAdmission::Registered,
            "a registered sender keeps its place"
        );
        assert_eq!(ledger.with_actor(aid, |r| r.pending.len()), Some(2));
        settle(&ledger, active);
        let TurnEnd::Next { wake, .. } = ledger.turn_ended(aid, active) else {
            panic!("next");
        };
        assert_eq!(
            wake,
            Some(Pid(3)),
            "the oldest pending sender gets the slot"
        );
        // A sender that did not wait cannot overtake the woken one ...
        assert_eq!(send(&ledger, aid, 13, 5), Err(Refused::Full));
        // ... and the woken sender is admitted with the slot held for it.
        assert!(send(&ledger, aid, 14, 3).is_ok());
        assert_eq!(ledger.with_actor(aid, |r| r.handed_off()), Some(0));
        // A sender that gives up returns its hand-off to the next one.
        let queued = ledger.with_actor(aid, |r| r.active.unwrap().idx).unwrap();
        settle(&ledger, queued);
        let TurnEnd::Next { wake, .. } = ledger.turn_ended(aid, queued) else {
            panic!("next");
        };
        assert_eq!(wake, Some(Pid(4)));
        assert_eq!(
            ledger.register_pending(aid, Pid(6)),
            PendingAdmission::Registered
        );
        assert_eq!(ledger.release_sender(Pid(4)), Some(Pid(6)));
        assert_eq!(
            ledger.with_actor(aid, |r| r.handed.clone()),
            Some(vec![Pid(6)])
        );
        assert_eq!(ledger.release_sender(Pid(99)), None);
    }

    #[test]
    fn a_handed_sender_that_starts_at_once_hands_its_slot_on() {
        // Capacity 1: the slot freed when the queued message started goes to the first waiting
        // sender; when that sender's message finds the actor idle it takes no queue slot, so
        // the slot is handed on to the second (no sender waits beside an empty mailbox).
        let ledger = ledger();
        let aid = spawn(&ledger, Some(1), Admission::Wait);
        let (active, _) = send(&ledger, aid, 10, 2).unwrap();
        let (queued, _) = send(&ledger, aid, 11, 2).unwrap();
        assert_eq!(
            ledger.register_pending(aid, Pid(3)),
            PendingAdmission::Registered
        );
        assert_eq!(
            ledger.register_pending(aid, Pid(4)),
            PendingAdmission::Registered
        );
        settle(&ledger, active);
        let TurnEnd::Next { wake, .. } = ledger.turn_ended(aid, active) else {
            panic!("next");
        };
        assert_eq!(wake, Some(Pid(3)));
        settle(&ledger, queued);
        assert_eq!(ledger.turn_ended(aid, queued), TurnEnd::Idle);
        let (_, accepted) = send(&ledger, aid, 12, 3).unwrap();
        let Accepted::Start(_, woken) = accepted else {
            panic!("the idle actor starts the handed sender's message");
        };
        assert_eq!(woken, Some(Pid(4)));
        assert_eq!(
            ledger.with_actor(aid, |r| r.handed.clone()),
            Some(vec![Pid(4)])
        );
    }

    #[test]
    fn withdrawal_removes_a_queued_message_and_frees_its_slot() {
        let ledger = ledger();
        let aid = spawn(&ledger, Some(2), Admission::Wait);
        let (active, _) = send(&ledger, aid, 10, 2).unwrap();
        let (a, _) = send(&ledger, aid, 11, 2).unwrap();
        let (b, _) = send(&ledger, aid, 12, 2).unwrap();
        assert_eq!(
            ledger.register_pending(aid, Pid(3)),
            PendingAdmission::Registered
        );
        assert_eq!(
            ledger.withdraw(aid, active),
            None,
            "an active turn is not withdrawn"
        );
        let (withdrawn, wake) = ledger.withdraw(aid, a).unwrap();
        assert_eq!((withdrawn.idx, wake), (a, Some(Pid(3))));
        assert_eq!(ledger.withdraw(aid, a), None);
        settle(&ledger, a);
        settle(&ledger, active);
        let TurnEnd::Next { next, .. } = ledger.turn_ended(aid, active) else {
            panic!("b runs next");
        };
        assert_eq!(next.idx, b, "the others keep acceptance order (§15.3)");
    }

    #[test]
    fn closing_drains_the_queue_and_terminates_after_the_active_turn() {
        let ledger = ledger();
        let aid = spawn(&ledger, Some(1), Admission::Wait);
        let (active, _) = send(&ledger, aid, 10, 2).unwrap();
        let (queued, _) = send(&ledger, aid, 11, 2).unwrap();
        assert_eq!(
            ledger.register_pending(aid, Pid(3)),
            PendingAdmission::Registered
        );
        let mut drained = Vec::new();
        let close = ledger.close_actor(aid, &mut drained);
        assert!(close.transitioned && !close.terminated);
        assert_eq!(close.active, Some((active, Pid(10))));
        assert_eq!(close.wake, vec![Pid(3)]);
        assert_eq!(
            drained.iter().map(|q| q.idx).collect::<Vec<_>>(),
            vec![queued]
        );
        assert_eq!(send(&ledger, aid, 12, 2), Err(Refused::Unavailable));
        assert_eq!(
            ledger.register_pending(aid, Pid(4)),
            PendingAdmission::Unavailable
        );
        let again = ledger.close_actor(aid, &mut drained);
        assert!(!again.transitioned, "closing is linearized once");
        settle(&ledger, queued);
        settle(&ledger, active);
        assert_eq!(ledger.turn_ended(aid, active), TurnEnd::Terminated);
        assert_eq!(
            ledger.with_actor(aid, |r| r.state),
            Some(ActorState::Terminated)
        );
        // An idle actor terminates at once.
        let idle = spawn(&ledger, None, Admission::Reject);
        let close = ledger.close_actor(idle, &mut drained);
        assert!(close.terminated && close.active.is_none());
    }

    #[test]
    fn terminating_settlement_of_drained_messages_allocates_nothing() {
        let ledger = ledger();
        let aid = spawn(&ledger, None, Admission::Reject);
        let (active, _) = send(&ledger, aid, 10, 2).unwrap();
        let mut drained = Vec::with_capacity(4);
        for pid in 11..14 {
            send(&ledger, aid, pid, 2).unwrap();
        }
        ledger.close_actor(aid, &mut drained);
        assert_eq!(drained.len(), 3);
        // The drained records settle inside the ledger's `NoAllocZone` (debug builds panic on an
        // allocation there, `mt_heap::guard`; here the zone flag itself is checked).
        for queued in &drained {
            assert!(ledger.settle_child(
                queued.idx,
                Settled::Failed(Oop::NULL, crate::MinimalFailure::default()),
                |_, _| assert!(mt_core::no_alloc::is_active()),
                |_| {},
            ));
        }
        settle(&ledger, active);
        assert_eq!(ledger.turn_ended(aid, active), TurnEnd::Terminated);
    }

    #[test]
    fn the_senders_index_follows_the_actor_a_sender_waits_at() {
        // The A4.7 review's interleaving, made sequential: a sender handed a slot at A takes it,
        // then waits at B; releasing it (a cancellation) must leave B's pending list, whatever
        // A did meanwhile, so B's capacity never shrinks for good.
        let ledger = ledger();
        let a = spawn(&ledger, Some(1), Admission::Wait);
        let b = spawn(&ledger, Some(1), Admission::Wait);
        let (busy_a, _) = send(&ledger, a, 10, 2).unwrap();
        send(&ledger, a, 11, 2).unwrap();
        assert_eq!(
            ledger.register_pending(a, Pid(7)),
            PendingAdmission::Registered
        );
        // A's busy turn ends: the queued message starts, its slot is handed to sender 7.
        settle(&ledger, busy_a);
        assert!(matches!(
            ledger.turn_ended(a, busy_a),
            TurnEnd::Next {
                wake: Some(Pid(7)),
                ..
            }
        ));
        assert_eq!(ledger.actors.sender_actor(Pid(7)), Some(a));
        // Sender 7 uses the hand-off at A, then waits at B.
        send(&ledger, a, 12, 7).unwrap();
        assert_eq!(ledger.actors.sender_actor(Pid(7)), None);
        send(&ledger, b, 20, 3).unwrap();
        send(&ledger, b, 21, 3).unwrap();
        assert_eq!(
            ledger.register_pending(b, Pid(7)),
            PendingAdmission::Registered
        );
        assert_eq!(ledger.actors.sender_actor(Pid(7)), Some(b));
        // Cancelled: it leaves B's list, and B's next free slot goes to nobody stale.
        assert_eq!(ledger.release_sender(Pid(7)), None);
        assert_eq!(ledger.with_actor(b, |r| r.pending.len()), Some(0));
        assert_eq!(ledger.actors.sender_actor(Pid(7)), None);
    }

    #[test]
    fn bind_runs_inside_the_acceptance() {
        // ADR-017 B.2 step 8 (the A4.7 review): the record exists when `bind` runs, before the
        // acceptance answers, so a handle or a producer is bound before any turn can start.
        let ledger = ledger();
        let aid = spawn(&ledger, None, Admission::Reject);
        let mut reservation = ledger.reserve(Plan::ONE_CHILD).unwrap();
        let mut seen = None;
        let (idx, accepted) = ledger
            .accept_message_with(
                aid,
                &mut reservation,
                init(30),
                Oop::small_integer(30).unwrap(),
                MessageKind::Request,
                Pid(2),
                |idx| seen = ledger.with_child(idx, |r| r.actor),
            )
            .unwrap();
        assert_eq!(seen, Some(Some(aid)));
        assert!(matches!(accepted, Accepted::Start(q, _) if q.idx == idx));
    }

    #[test]
    fn restored_actors_are_idle_and_have_no_spawner() {
        // ADR-017 H: a restored record takes the next id, its state, behaviour and regions, and
        // names no spawning process.
        let ledger = ledger();
        let init = ActorInit {
            reference: Oop::small_integer(1).unwrap(),
            name: Oop::NULL,
            behaviour: Oop::small_integer(2).unwrap(),
            capacity: Some(3),
            admission: Admission::Wait,
            pool: PoolId::DEFAULT,
            band: 1,
            reporter: Oop::NULL,
            environment: Oop::NULL,
            spawner: Pid(9),
        };
        let first = ledger
            .restore_actor(init, ActorState::Accepting, vec![4, 5])
            .unwrap();
        let second = ledger
            .restore_actor(init, ActorState::Terminated, Vec::new())
            .unwrap();
        assert_eq!((first, second), (ActorId(0), ActorId(1)));
        assert_eq!(
            ledger.with_actor(first, |r| (
                r.state,
                r.initialized,
                r.regions.clone(),
                r.capacity,
                r.is_idle()
            )),
            Some((ActorState::Accepting, true, vec![4, 5], Some(3), true))
        );
        assert_eq!(ledger.actor_spawner(first), Some(Pid(0)));
        assert_eq!(
            ledger.with_actor(second, |r| (r.state, r.initialized)),
            Some((ActorState::Terminated, false))
        );
        assert_eq!(ledger.idle_actors(), Ok(()));
        // The restored actor accepts messages; the capacity counts restored records.
        assert!(matches!(
            send(&ledger, first, 10, 2),
            Ok((_, Accepted::Start(..)))
        ));
        ledger
            .restore_actor(init, ActorState::Accepting, Vec::new())
            .unwrap();
        ledger
            .restore_actor(init, ActorState::Accepting, Vec::new())
            .unwrap();
        assert!(
            ledger
                .restore_actor(init, ActorState::Accepting, Vec::new())
                .is_err()
        );
    }

    #[test]
    fn the_actor_table_is_traced() {
        let ledger = ledger();
        let aid = spawn(&ledger, None, Admission::Reject);
        send(&ledger, aid, 10, 2).unwrap();
        send(&ledger, aid, 11, 2).unwrap();
        let mut seen = Vec::new();
        ledger.trace_roots(&mut |o| seen.push(*o));
        // The reference, the queued message and the active message are roots.
        assert!(seen.contains(&Oop::small_integer(1).unwrap()));
        assert!(seen.contains(&Oop::small_integer(10).unwrap()));
        assert!(seen.contains(&Oop::small_integer(11).unwrap()));
    }
}
