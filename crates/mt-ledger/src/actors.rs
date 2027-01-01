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
//! - **Freeing records** (ADR-017 amendment "M4 slice 0", D17). A record is reclaimed once its
//!   actor is `Terminated` — so no turn is active, nothing is queued and no sender waits or
//!   holds a hand-off, closing having drained them — and nothing in the runtime refers to it any
//!   more: [`ActorRecord::holds`] counts the accepted messages not yet done with (a message is
//!   done once its child record has settled and, when its turn ran, the turn's process is gone)
//!   and the endpoints whose recipient is the actor. Whoever releases the last hold of a
//!   terminated actor reclaims it ([`Ledger::release_actor`]); the transitions themselves
//!   (`close_actor`, `turn_ended`) never do, so the code that drives them may still read the
//!   record. A reclaimed record's slot is reused under the next generation, so an [`ActorId`] —
//!   slot and generation — that a reference, a control or a region's domain still carries names
//!   nobody: every lookup compares the generation ([`Ledger::with_actor`] answers `None`), and
//!   the actor that reuses the slot is never reached through it. A slot whose generations are
//!   spent is retired, never reused. The published capacity ([`crate::Capacities::actors`], VM
//!   flag `--ledger-actors`) bounds the records that exist at once.
//! - **Collecting idle actors** (ADR-023 D.4; slice WS-W2.3). A record whose actor is accepting,
//!   past its init turn, idle and unheld ([`ActorRecord::is_collectable`]) is traced as an
//!   ephemeron root — its reference the key, its behaviour, name, reporter and environment the
//!   value part ([`ActorEphemerons`], [`Ledger::trace_roots_with`]) —, so that a collection that
//!   finds nothing but the actor's own state reaching the reference reclaims the record: after
//!   the fixpoint, the world still stopped, [`Ledger::settle_actor_ephemerons`] passes it to
//!   `Terminated` with nothing to drain, wake, report or cancel and frees its slot as above.
//!   Every other record is traced strongly. A spawn that finds the table full collects once and
//!   tries again when [`Ledger::collectable_actors`] counts such a record (`mt_interp`'s
//!   `actorSpawn`). This ended `manytalk test`'s close of each test's idle actors (D47,
//!   question 6), the clean-up ADR-017's amendment had made the runner's while weak references
//!   were missing (D17, D18).
//! - **Saving and restoring** (ADR-017 H, as amended): [`Ledger::actor_slot_marks`] answers, per
//!   slot, the generation its next actor takes — every id the session issued for the slot has a
//!   smaller one — and [`Ledger::restore_actors`] rebuilds a table with the saved actors at
//!   their ids and every other slot at its mark, so an id a saved object carries never names a
//!   later actor.
//!
//! # Locks
//!
//! One mutex per actor record, reached through a read-locked table of slots. Order: table lock
//! → actor lock (the trace and the snapshots hold the read lock while they lock each record),
//! actor lock → child shard lock → endpoint lock, and actor lock → senders' index lock: the
//! index follows `pending` and `handed`, so it changes only under the lock of the actor it names
//! (a peek takes the index lock alone). No actor lock is held while the table's write lock is
//! taken: a reclamation decides under the actor's lock, releases it, then frees the slot under
//! the write lock if the slot still holds that record. Nothing here allocates on the heap inside
//! a settlement; the queues and wait lists grow only at acceptance and registration, and the
//! free list's capacity grows with the slots, so a reclamation never allocates.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use mt_core::{ActorId, ChildIdx, INDEX_HALF_MAX, Oop, Pid, PoolId};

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
    /// Whether the creator has named the reporter. Otherwise it is the default one.
    pub reporter_named: bool,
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
    pub regions: Vec<u64>,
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
    /// Whether the creator has named the reporter. Otherwise it is the default one, which a failed start that has been reported
    /// already is not told once more.
    pub reporter_named: bool,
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
    /// What still refers to the record (ADR-017 amendment "M4 slice 0"): the accepted messages
    /// not yet done with — a message is done once its child record has settled and, when its
    /// turn ran, the turn's process is gone — and the endpoints whose recipient is this actor.
    /// A terminated actor's record is reclaimed when the last hold goes
    /// ([`Ledger::release_actor`]).
    pub holds: u32,
}

impl ActorRecord {
    /// Whether nothing in the runtime refers to the record any more (ADR-017 amendment "M4 slice
    /// 0"): the actor is terminated — no active turn, an empty queue, no waiting or handed sender,
    /// which closing drained — and holds nothing.
    pub fn is_reclaimable(&self) -> bool {
        self.state == ActorState::Terminated && self.holds == 0
    }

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

    /// Whether a collection may reclaim the record once nothing reaches its reference (ADR-023
    /// D.4; slice WS-W2.3): the actor is accepting, past its init turn, idle
    /// ([`is_idle`](Self::is_idle)) and held by nothing (`holds == 0`: no message is still being
    /// done with, no endpoint names it). Such a record is traced as an **ephemeron root** — its
    /// `reference` the key, its `behaviour`, `name`, `reporter` and `environment` the value part
    /// ([`ActorEphemerons`]) —, every other record as before. A busy actor, one in its init turn
    /// and one a message or an endpoint still holds stay strong: a request cycle's actors are busy.
    pub fn is_collectable(&self) -> bool {
        self.state == ActorState::Accepting && self.initialized && self.is_idle() && self.holds == 0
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

    /// The value part of the record's ephemeron root (ADR-023 D.4), in the order of
    /// [`ActorEphemerons::name`]: the behaviour, the name, the reporter, the environment.
    fn value_part(&self) -> [Oop; ACTOR_VALUE_PART] {
        [self.behaviour, self.name, self.reporter, self.environment]
    }
}

/// The oops of an actor's ephemeron root's value part (ADR-023 D.4): `behaviour`, `name`,
/// `reporter`, `environment`, in this order.
pub const ACTOR_VALUE_PART: usize = 4;

/// The collection's side of the actors' ephemeron roots (ADR-023 D.4; slice WS-W2.3), which the
/// runtime implements over the heap's ephemeron roots (`mt_interp`, over `mt_heap`'s interface):
/// while a collection traces the ledger ([`Ledger::trace_roots_with`]), every record that
/// [`ActorRecord::is_collectable`] is named here instead of being traced — its `ActorReference`
/// the key, which the collection does not trace, its value part traced only once the key is
/// reached from elsewhere. After the collection's fixpoint, the world still stopped, the runtime
/// hands the outcome to [`Ledger::settle_actor_ephemerons`].
pub trait ActorEphemerons {
    /// Names the record of `aid` as an ephemeron root: `key` its reference, `value_part` its
    /// behaviour, name, reporter and environment ([`ACTOR_VALUE_PART`]). Answers `false` when the
    /// trace takes no ephemeron roots — an image save's enumeration of persisted roots, a trace
    /// outside a collection —: the record is then traced strongly, as before.
    fn name(&mut self, aid: ActorId, key: Oop, value_part: [Oop; ACTOR_VALUE_PART]) -> bool;
}

/// What a collection found of a record named as an ephemeron root (ADR-023 D.4):
/// [`Ledger::settle_actor_ephemerons`]'s input, per record in naming order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorEphemeron {
    /// The reference was reached from elsewhere: the record's key and value part, relocated.
    Reached {
        /// The relocated `ActorReference`.
        key: Oop,
        /// The relocated behaviour, name, reporter and environment.
        value_part: [Oop; ACTOR_VALUE_PART],
    },
    /// Nothing but the actor's own state reached the reference: no message can ever arrive, and
    /// the record's oops, which the collection did not copy, are stale.
    Unreached,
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

/// The generation of a retired slot: above every generation an id can carry
/// ([`INDEX_HALF_MAX`]), so no id names it, and the slot is never reused.
const RETIRED: u32 = u32::MAX;

/// One slot of the actor table: the generation of its current actor (or of its next one while
/// it is free), and the actor's record while one holds it.
#[derive(Debug)]
struct ActorSlot {
    /// The generation of the actor that holds the slot, or that the next one takes; [`RETIRED`]
    /// once the slot's generations are spent.
    generation: u32,
    /// The first generation this session issued for the slot (0, or the slot's mark in the
    /// image the session restored): an id below it was issued by a saving session.
    floor: u32,
    /// The spawn serial of the actor that holds the slot (spawn order).
    serial: u64,
    /// The record, while an actor holds the slot.
    record: Option<Arc<Mutex<ActorRecord>>>,
}

/// The slots behind the table's lock.
#[derive(Debug, Default)]
struct Slots {
    entries: Vec<ActorSlot>,
    /// The free slots, the most recently freed last: a spawn takes that one, so the actor
    /// accepted right after a reclamation reuses the reclaimed slot. Its capacity grows with
    /// `entries`, so a reclamation pushes without allocating.
    free: VecDeque<u32>,
    /// The serial of the next actor accepted or restored.
    next_serial: u64,
}

impl Slots {
    /// The slot an id names while that id's actor holds it.
    fn holding(&self, aid: ActorId) -> Option<&ActorSlot> {
        self.entries
            .get(aid.slot as usize)
            .filter(|slot| slot.generation == aid.generation && slot.record.is_some())
    }

    /// Appends a free slot at `generation` (whose first generation in this session is
    /// `floor`) and keeps the free list's capacity at the slot count.
    fn push_free(&mut self, generation: u32, floor: u32) -> u32 {
        let index = self.entries.len() as u32;
        self.entries.push(ActorSlot {
            generation,
            floor,
            serial: 0,
            record: None,
        });
        let want = self.entries.len();
        if self.free.capacity() < want {
            self.free.reserve(want - self.free.len());
        }
        if generation <= INDEX_HALF_MAX {
            self.free.push_back(index);
        } else {
            self.entries[index as usize].generation = RETIRED;
        }
        index
    }
}

/// The actor records and their capacity (see the module documentation).
#[derive(Debug)]
pub(crate) struct ActorTable {
    slots: RwLock<Slots>,
    /// Records that exist or are reserved: bounded by `capacity`.
    committed: AtomicU32,
    capacity: u32,
    /// Records reclaimed in this session (`RuntimeDiagnostics actorCounts`).
    reclaimed: AtomicU64,
    /// Of those, the idle actors a collection reclaimed because nothing reached their reference
    /// (ADR-023 D.4, D.5: `RuntimeDiagnostics weakReferences`' `actorsCollected`).
    collected: AtomicU64,
    /// The actor each waiting or handed sender is registered with (one at a time), so that a
    /// sender that settles returns what it holds without a scan.
    senders: Mutex<HashMap<u64, ActorId>>,
    /// Entries of `senders`: settlement asks with one atomic load.
    sender_count: AtomicUsize,
}

impl ActorTable {
    pub(crate) fn new(capacity: u32) -> ActorTable {
        let table = ActorTable {
            slots: RwLock::new(Slots::default()),
            committed: AtomicU32::new(0),
            // A slot index must fit an id's half (`ActorId::pack`).
            capacity: capacity.min(INDEX_HALF_MAX),
            reclaimed: AtomicU64::new(0),
            collected: AtomicU64::new(0),
            senders: Mutex::new(HashMap::new()),
            sender_count: AtomicUsize::new(0),
        };
        // Lazily initialised std locks are touched once here, never first inside a settlement.
        drop(table.read());
        drop(table.write());
        drop(lock(&table.senders));
        table
    }

    fn read(&self) -> RwLockReadGuard<'_, Slots> {
        self.slots.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self) -> RwLockWriteGuard<'_, Slots> {
        self.slots.write().unwrap_or_else(PoisonError::into_inner)
    }

    /// The record of `aid`, if the slot still holds that actor: a reclaimed actor's id, whose
    /// slot is free or holds a later generation, finds nothing.
    fn record(&self, aid: ActorId) -> Option<Arc<Mutex<ActorRecord>>> {
        self.read()
            .holding(aid)
            .and_then(|slot| slot.record.clone())
    }

    /// Frees the slot of `aid` if it still holds `record` (idempotent): the slot's next actor
    /// takes the next generation — at least the slot's first one of this session — or the slot
    /// retires when its generations are spent. Answers the record, which the caller drops
    /// outside the lock. Allocates nothing.
    fn reclaim(
        &self,
        aid: ActorId,
        record: &Arc<Mutex<ActorRecord>>,
    ) -> Option<Arc<Mutex<ActorRecord>>> {
        let mut guard = self.write();
        let Slots { entries, free, .. } = &mut *guard;
        let slot = entries.get_mut(aid.slot as usize)?;
        if slot.generation != aid.generation
            || !slot.record.as_ref().is_some_and(|r| Arc::ptr_eq(r, record))
        {
            return None;
        }
        let taken = slot.record.take();
        let next = aid.generation.saturating_add(1).max(slot.floor);
        if next <= INDEX_HALF_MAX {
            slot.generation = next;
            free.push_back(aid.slot);
        } else {
            slot.generation = RETIRED;
        }
        // Counted before the lock goes: whoever finds the record gone finds it counted.
        self.reclaimed.fetch_add(1, Ordering::Relaxed);
        drop(guard);
        self.committed.fetch_sub(1, Ordering::AcqRel);
        taken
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

    /// Traces every record (ADR-017 A.2; the ledger is a GC root), naming to `ephemerons` the
    /// collectable ones (ADR-023 D.4) when it takes ephemeron roots.
    pub(crate) fn trace(
        &self,
        visitor: &mut dyn FnMut(&mut Oop),
        ephemerons: &mut dyn ActorEphemerons,
    ) {
        let slots = self.read();
        for (i, slot) in slots.entries.iter().enumerate() {
            let Some(record) = slot.record.as_ref() else {
                continue;
            };
            let mut actor = lock(record);
            let named = actor.is_collectable()
                && ephemerons.name(
                    ActorId::new(i as u32, slot.generation),
                    actor.reference,
                    actor.value_part(),
                );
            if !named {
                actor.trace(visitor);
            }
        }
    }
}

/// The [`ActorEphemerons`] of a trace that takes no ephemeron roots: every record strong.
pub(crate) struct Strong;

impl ActorEphemerons for Strong {
    fn name(&mut self, _: ActorId, _: Oop, _: [Oop; ACTOR_VALUE_PART]) -> bool {
        false
    }
}

impl Ledger {
    /// Reserves one actor record against the published capacity (§27.6.3), which bounds the
    /// records that exist at once; exhaustion is a pre-acceptance failure (`ResourceExhausted`).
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

    /// Accepts the reserved actor: answers its id — the most recently freed slot under that
    /// slot's current generation, or a new slot. The record starts `Accepting` with no region; the
    /// caller creates the home region for the id and records it ([`Ledger::add_actor_region`])
    /// before anybody else can know the actor.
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
            reporter_named: init.reporter_named,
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
            holds: 0,
        }));
        // The lock is first taken here, outside any settlement (see `ActorTable::new`).
        drop(lock(&record));
        let mut slots = self.actors.write();
        let index = match slots.free.pop_back() {
            Some(index) => index,
            None => {
                // A new slot (no saved id names it): queued by `push_free`, taken at once.
                let index = slots.push_free(0, 0);
                slots.free.pop_back();
                index
            }
        };
        let serial = slots.next_serial;
        slots.next_serial += 1;
        let slot = &mut slots.entries[index as usize];
        slot.record = Some(record);
        slot.serial = serial;
        ActorId::new(index, slot.generation)
    }

    /// Restores the actors of a saved image (ADR-017 H, as amended in M4 slice 0) into this
    /// table, which must be fresh: `marks` are the saved table's slots — the generation each
    /// slot's next actor takes, `None` for a retired slot ([`Ledger::actor_slot_marks`]) — and
    /// `actors` the idle actors that travelled, each at its saved id with its `regions` (the raw
    /// `RegionId`s the caller restored, home first), `Accepting` with its behaviour object. The
    /// spawning process no longer exists: every record names `Pid(0)`, which no process ever
    /// has, so after a restore only the actor's own turns may close it (an `ActorControl` saved
    /// in the image names its spawner's old pid and authorizes nothing). Every other slot waits
    /// at its mark, so an id a saved reference or control carries never names a later actor.
    /// Fails when the capacity is exhausted or an id does not fit the marks; answers the number
    /// of actors restored.
    pub fn restore_actors(
        &self,
        marks: &[Option<u32>],
        actors: Vec<(ActorId, ActorInit, Vec<u64>)>,
    ) -> Result<usize, String> {
        let mut slots = self.actors.write();
        if !slots.entries.is_empty() || slots.next_serial != 0 {
            return Err("actors are restored into a fresh table only".to_owned());
        }
        for mark in marks {
            let generation = mark.unwrap_or(RETIRED);
            slots.push_free(generation, generation.min(INDEX_HALF_MAX + 1));
        }
        let count = actors.len();
        for (aid, init, regions) in actors {
            let fits = slots
                .entries
                .get(aid.slot as usize)
                .is_some_and(|s| s.record.is_none() && aid.generation < s.generation);
            if !fits {
                return Err(format!(
                    "actor id {}:{} does not fit the saved table",
                    aid.slot, aid.generation
                ));
            }
            Ledger::commit(&self.actors.committed, 1, self.actors.capacity)
                .map_err(|_| "the admission ledger has no actor record left".to_owned())?;
            let record = Arc::new(Mutex::new(ActorRecord {
                state: ActorState::Accepting,
                reference: init.reference,
                name: init.name,
                behaviour: init.behaviour,
                initialized: true,
                regions,
                capacity: init.capacity,
                admission: init.admission,
                pool: init.pool,
                band: init.band,
                reporter: init.reporter,
                reporter_named: init.reporter_named,
                environment: init.environment,
                spawner: Pid(0),
                queue: VecDeque::new(),
                active: None,
                pending: WaitList::new(),
                handed: Vec::new(),
                turns: 0,
                failures: 0,
                discarded: 0,
                reports_dropped: 0,
                holds: 0,
            }));
            drop(lock(&record));
            let serial = slots.next_serial;
            slots.next_serial += 1;
            let slot = &mut slots.entries[aid.slot as usize];
            // The restored actor takes the slot at its saved generation; the slot's next actor
            // still takes the mark (the slot's floor), above every saved id.
            slot.generation = aid.generation;
            slot.record = Some(record);
            slot.serial = serial;
            slots.free.retain(|&s| s != aid.slot);
        }
        Ok(count)
    }

    /// Per slot of the table, the generation its next actor takes — every id this session
    /// issued or restored for the slot has a smaller one —, `None` for a retired slot: what an
    /// image save records (persisted root 2, ADR-017 H as amended) so that the restore issues
    /// none of those ids again. Empty when the session never had an actor.
    pub fn actor_slot_marks(&self) -> Vec<Option<u32>> {
        self.actors
            .read()
            .entries
            .iter()
            .map(|slot| match (slot.generation, &slot.record) {
                (RETIRED, _) => None,
                (generation, Some(_)) => Some(generation.saturating_add(1).max(slot.floor)),
                (generation, None) => Some(generation),
            })
            .collect()
    }

    /// Whether `aid` was issued by this session rather than restored from an image (ADR-017 H
    /// as amended): the control of a reclaimed actor speaks for its spawner only then, since an
    /// actor restored from an image has none.
    pub fn actor_spawned_in_session(&self, aid: ActorId) -> bool {
        self.actors
            .read()
            .entries
            .get(aid.slot as usize)
            .is_some_and(|slot| aid.generation >= slot.floor)
    }

    /// The spawning process of actor `aid` (`Pid(0)` after a restore, ADR-017 H): the principal
    /// an `ActorControl` must name to close the actor from outside its turns. `None` for an id
    /// whose record is gone (reclaimed).
    pub fn actor_spawner(&self, aid: ActorId) -> Option<Pid> {
        self.with_actor(aid, |r| r.spawner)
    }

    /// Records `region` (a raw `RegionId` of `Domain::Actor(aid)`) as one of the actor's
    /// regions (A.3; the home region first).
    pub fn add_actor_region(&self, aid: ActorId, region: u64) {
        self.with_actor(aid, |r| {
            if !r.regions.contains(&region) {
                r.regions.push(region);
            }
        });
    }

    /// Runs `f` on actor `aid` under its lock; `None` for an id whose actor the table does not
    /// hold — never issued, or reclaimed (its slot free or reused under a later generation).
    pub fn with_actor<R>(&self, aid: ActorId, f: impl FnOnce(&mut ActorRecord) -> R) -> Option<R> {
        let record = self.actors.record(aid)?;
        let mut guard = lock(&record);
        Some(f(&mut guard))
    }

    /// Number of actor records that exist: accepting, closing, and terminated ones not yet
    /// reclaimed.
    pub fn actor_count(&self) -> usize {
        self.actors
            .read()
            .entries
            .iter()
            .filter(|slot| slot.record.is_some())
            .count()
    }

    /// The ids of the actors whose records exist, in spawn order (restored ones first, in their
    /// saved order).
    pub fn actor_ids(&self) -> Vec<ActorId> {
        let slots = self.actors.read();
        let mut ids: Vec<(u64, ActorId)> = slots
            .entries
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.record.is_some())
            .map(|(i, slot)| (slot.serial, ActorId::new(i as u32, slot.generation)))
            .collect();
        drop(slots);
        ids.sort_unstable_by_key(|(serial, _)| *serial);
        ids.into_iter().map(|(_, aid)| aid).collect()
    }

    /// The spawn serial the next actor will get: a mark that tells the actors accepted after it
    /// (the actors' order in [`Ledger::actor_ids`]; [`Ledger::collectable_actors_since`]).
    pub fn next_actor_serial(&self) -> u64 {
        self.actors.read().next_serial
    }

    /// Records reclaimed in this session (ADR-017 F.1 as amended: counted, not listed), those a
    /// collection reclaimed included ([`Ledger::collected_actors`]).
    pub fn reclaimed_actors(&self) -> u64 {
        self.actors.reclaimed.load(Ordering::Relaxed)
    }

    /// Of the records reclaimed, the idle actors a collection reclaimed because nothing reached
    /// their reference (ADR-023 D.4, D.5; slice WS-W2.3).
    pub fn collected_actors(&self) -> u64 {
        self.actors.collected.load(Ordering::Relaxed)
    }

    /// How many records a collection could reclaim now if nothing reached their references
    /// (ADR-023 D.4): those [`ActorRecord::is_collectable`] answers for — accepting, past their
    /// init turn, idle and unheld. Counted when asked, by one pass over the table under its read
    /// lock: the spawn that finds the table full asks it before it collects once and tries again
    /// (`mt_interp`'s `actorSpawn`), so a table full of busy, held or initialising actors refuses
    /// at once, as before, and no transition pays for a count kept up to date.
    pub fn collectable_actors(&self) -> usize {
        self.collectable_actors_since(0)
    }

    /// [`collectable_actors`](Self::collectable_actors) among the actors accepted at or after
    /// spawn serial `mark` ([`Ledger::next_actor_serial`]): `manytalk test` asks it after a test
    /// for the actors the test spawned and left idle, which a collection would reclaim if nothing
    /// reaches them (ADR-023 D.4).
    pub fn collectable_actors_since(&self, mark: u64) -> usize {
        self.actors
            .read()
            .entries
            .iter()
            .filter(|slot| slot.serial >= mark)
            .filter_map(|slot| slot.record.as_ref())
            .filter(|record| lock(record).is_collectable())
            .count()
    }

    /// After a collection's fixpoint, the world still stopped (ADR-023 D.4; slice WS-W2.3): the
    /// fate of every record [`Ledger::trace_roots_with`] named as an ephemeron root, in naming
    /// order. A reached record takes its relocated reference and value part. An unreached one —
    /// no `ActorReference` of the actor, and so no `ActorControl`, reachable but from the actor's
    /// own state, so that no message can ever arrive — passes to `Terminated` with nothing to
    /// drain, wake, report or cancel, as a closing of an idle actor would (§15.7), and is reclaimed
    /// as the D17 amendment reclaims a terminated record, its slot freed for the next generation;
    /// its oops, which the collection did not copy, are dropped unread. The runtime's authority
    /// is reclamation (Companion §1.4; §15.8: the regions stay in the actor's domain "until
    /// reclaimed"), not a termination request, and nothing observes it but the diagnostics: a
    /// weak structure that held the reference was cleared in the same collection. Allocates
    /// nothing. Answers how many records it reclaimed.
    pub fn settle_actor_ephemerons(
        &self,
        settled: impl IntoIterator<Item = (ActorId, ActorEphemeron)>,
    ) -> usize {
        let mut collected = 0;
        for (aid, fate) in settled {
            match fate {
                ActorEphemeron::Reached { key, value_part } => {
                    self.with_actor(aid, |r| {
                        r.reference = key;
                        [r.behaviour, r.name, r.reporter, r.environment] = value_part;
                    });
                }
                ActorEphemeron::Unreached => collected += usize::from(self.collect_actor(aid)),
            }
        }
        collected
    }

    /// Reclaims the record of `aid`, which a collection found unreached (see
    /// [`settle_actor_ephemerons`](Self::settle_actor_ephemerons)); `false` when the slot no
    /// longer holds a collectable record (nothing changes it while the world is stopped).
    fn collect_actor(&self, aid: ActorId) -> bool {
        let Some(record) = self.actors.record(aid) else {
            return false;
        };
        {
            let mut actor = lock(&record);
            if !actor.is_collectable() {
                return false;
            }
            actor.state = ActorState::Terminated;
            // Not copied by the collection: stale, never read again.
            actor.reference = Oop::NULL;
            actor.behaviour = Oop::NULL;
            actor.name = Oop::NULL;
            actor.reporter = Oop::NULL;
            actor.environment = Oop::NULL;
        }
        // The actor's lock is released before the table's write lock is taken (table → actor).
        let reclaimed = self.actors.reclaim(aid, &record).is_some();
        if reclaimed {
            self.actors.collected.fetch_add(1, Ordering::Relaxed);
        }
        reclaimed
    }

    /// The published actor capacity: the records that may exist at once.
    pub fn actor_capacity(&self) -> u32 {
        self.actors.capacity
    }

    /// Releases `holds` holds of actor `aid` (see [`ActorRecord::holds`]): a message done with,
    /// an endpoint naming the actor freed — or none, to reclaim an actor that terminated with
    /// nothing held. When the actor is terminated and nothing holds it any more, its record is
    /// reclaimed and its slot freed for reuse under the next generation (ADR-017 amendment "M4
    /// slice 0"); answers whether this call reclaimed it. Allocates nothing.
    pub fn release_actor(&self, aid: ActorId, holds: u32) -> bool {
        let Some(record) = self.actors.record(aid) else {
            return false;
        };
        let reclaimable = {
            let mut actor = lock(&record);
            debug_assert!(actor.holds >= holds, "a hold released twice");
            actor.holds = actor.holds.saturating_sub(holds);
            if actor.is_reclaimable() {
                debug_assert!(
                    actor.active.is_none()
                        && actor.queue.is_empty()
                        && actor.pending.is_empty()
                        && actor.handed.is_empty(),
                    "a terminated actor has no turn, queue or waiting sender"
                );
            }
            actor.is_reclaimable()
        };
        // The actor's lock is released before the table's write lock is taken (lock order:
        // table → actor). A terminated actor never accepts again, so the decision holds; a
        // second caller that decided the same finds the slot freed already.
        reclaimable && self.actors.reclaim(aid, &record).is_some()
    }

    /// Takes a hold on actor `aid` (an endpoint whose recipient is the actor, ADR-017 amendment
    /// "M4 slice 0"); `false` when the table no longer holds it.
    pub(crate) fn hold_actor(&self, aid: ActorId) -> bool {
        self.with_actor(aid, |r| r.holds += 1).is_some()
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
        // Slice WS-K77: an actor message starts an origin of its own (`ChildRecord::origin`).
        init.origin = pid;
        let idx = self.accept_child(reservation, init);
        bind(idx);
        // The message holds the record until it is done with (ADR-017 amendment "M4 slice 0").
        actor.holds += 1;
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
    /// `None` for an id whose actor the table no longer holds (reclaimed: the send is refused
    /// `ActorUnavailable`, as for any terminated actor).
    pub fn has_room(&self, aid: ActorId, sender: Pid) -> Option<bool> {
        self.with_actor(aid, |r| r.has_room_for(sender))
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
            let Some(record) = self.actors.record(aid) else {
                // The actor is gone: closing forgot its senders before its record could be
                // reclaimed, so no entry should name it; one that does is dropped, keeping the
                // index's one-load fast path.
                self.actors.forget_sender(sender);
                return None;
            };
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

    /// Whether every actor is idle (ADR-017 H): the quiescence an image save needs. A terminated
    /// actor counts as idle; the first busy one is answered.
    pub fn idle_actors(&self) -> Result<(), ActorId> {
        let slots = self.actors.read();
        for (i, slot) in slots.entries.iter().enumerate() {
            let Some(record) = slot.record.as_ref() else {
                continue;
            };
            let actor = lock(record);
            if actor.state != ActorState::Terminated && !actor.is_idle() {
                return Err(ActorId::new(i as u32, slot.generation));
            }
        }
        Ok(())
    }

    /// Whether an actor has a turn pending (ADR-032 E.10; slice WS-K92, the idle trigger's quiet):
    /// a message queued, or a sender waiting for room, behind a turn that has not ended — work
    /// accepted that no process runs yet. An actor's active turn alone is none (a turn that waits
    /// is a process that waits, which the scheduler sees), nor is a terminated actor. A scan of
    /// the table, each record under its lock: once a quiet gap, never on a scheduling decision.
    pub fn has_pending_turns(&self) -> bool {
        let slots = self.actors.read();
        slots.entries.iter().any(|slot| {
            slot.record.as_ref().is_some_and(|record| {
                let actor = lock(record);
                actor.state != ActorState::Terminated
                    && !(actor.queue.is_empty() && actor.pending.is_empty())
            })
        })
    }

    /// Hands `see` every actor with its record.
    pub fn each_actor(&self, see: &mut dyn FnMut(ActorId, &ActorRecord)) {
        let slots = self.actors.read();
        for (i, slot) in slots.entries.iter().enumerate() {
            if let Some(record) = &slot.record {
                see(ActorId::new(i as u32, slot.generation), &lock(record));
            }
        }
    }

    /// Visits every oop the actor table holds, naming the collectable records to `ephemerons`
    /// when it takes ephemeron roots (ADR-023 D.4).
    pub(crate) fn trace_actors(
        &self,
        visitor: &mut dyn FnMut(&mut Oop),
        ephemerons: &mut dyn ActorEphemerons,
    ) {
        self.actors.trace(visitor, ephemerons);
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
                reporter_named: true,
                environment: Oop::NULL,
                spawner: Pid(1),
            },
        );
        ledger.add_actor_region(aid, 7);
        aid
    }

    fn init(pid: u64) -> ChildInit {
        ChildInit {
            pid: Pid(pid),
            handle: Oop::NULL,
            requested: Arc::new(AtomicBool::new(false)),
            hash: 0,
            id: None,
            pool: PoolId::DEFAULT,
            base_priority: 1,
            control_principal: Pid(1),
            origin: Pid(1),
            result_mode: ResultMode::Repeated,
            parent: None,
            actor: None,
        }
    }

    fn send(
        ledger: &Ledger,
        aid: ActorId,
        pid: u64,
        sender: u64,
    ) -> Result<(ChildIdx, Accepted), Refused> {
        let mut reservation = ledger.reserve(Plan::ONE_CHILD).unwrap();
        ledger.accept_message(
            aid,
            &mut reservation,
            init(pid),
            Oop::small_integer(pid as i64).unwrap(),
            MessageKind::Send,
            Pid(sender),
        )
    }

    fn settle(ledger: &Ledger, idx: ChildIdx) {
        assert!(ledger.settle_child(idx, Settled::Succeeded(Oop::NULL), |_, _, _| {}, |_| {}));
    }

    #[test]
    fn actors_take_fresh_slots_and_a_capacity() {
        let ledger = ledger();
        let a = spawn(&ledger, None, Admission::Reject);
        let b = spawn(&ledger, None, Admission::Reject);
        assert_eq!((a, b), (ActorId::new(0, 0), ActorId::new(1, 0)));
        assert_eq!(ledger.actor_count(), 2);
        assert_eq!(ledger.actor_ids(), vec![a, b], "spawn order");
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
        assert_eq!(ledger.with_actor(ActorId::new(9, 0), |_| ()), None);
        assert_eq!(
            ledger.with_actor(ActorId::new(0, 1), |_| ()),
            None,
            "another generation"
        );
    }

    /// Closes actor `aid` as `close_actor` does and answers the drained messages.
    fn close(ledger: &Ledger, aid: ActorId) -> (Close, Vec<Queued>) {
        let mut drained = Vec::new();
        let close = ledger.close_actor(aid, &mut drained);
        (close, drained)
    }

    #[test]
    fn a_terminated_actor_is_reclaimed_when_its_last_hold_goes() {
        // ADR-017 amendment "M4 slice 0": closing linearizes Closing; the drained message and
        // the active turn still hold the record; the turn end establishes Terminated, and the
        // record goes only when the last message is done with — never inside a transition.
        let ledger = ledger();
        let aid = spawn(&ledger, Some(1), Admission::Wait);
        let (active, _) = send(&ledger, aid, 10, 2).unwrap();
        let (queued, _) = send(&ledger, aid, 11, 2).unwrap();
        assert_eq!(ledger.with_actor(aid, |r| r.holds), Some(2));
        let (closing, drained) = close(&ledger, aid);
        assert!(closing.transitioned && !closing.terminated);
        assert_eq!(drained.len(), 1);
        // The drained message settles and is done with; the actor is only closing.
        settle(&ledger, queued);
        assert!(!ledger.release_actor(aid, 1));
        assert_eq!(ledger.with_actor(aid, |r| r.holds), Some(1));
        // The active turn ends: termination is established, and the record still exists (the
        // turn's process has not gone yet).
        settle(&ledger, active);
        assert_eq!(ledger.turn_ended(aid, active), TurnEnd::Terminated);
        assert_eq!(
            ledger.with_actor(aid, |r| (r.state, r.is_reclaimable())),
            Some((ActorState::Terminated, false))
        );
        assert_eq!(ledger.actor_count(), 1);
        assert!(
            ledger.release_actor(aid, 1),
            "the last hold reclaims the record"
        );
        assert_eq!(ledger.with_actor(aid, |_| ()), None);
        assert_eq!((ledger.actor_count(), ledger.reclaimed_actors()), (0, 1));
        assert!(!ledger.release_actor(aid, 0), "a reclaimed id names nobody");
        // An idle actor terminates at once when closed, and its closer reclaims it.
        let idle = spawn(&ledger, None, Admission::Reject);
        let (closing, _) = close(&ledger, idle);
        assert!(closing.terminated);
        assert!(ledger.release_actor(idle, 0));
        assert_eq!(ledger.reclaimed_actors(), 2);
    }

    #[test]
    fn a_record_that_is_gone_is_counted() {
        // ADR-017 F.1 as amended in M4 slice 0: `actors` lists the records that exist and `actorCounts` counts those
        // reclaimed; another worker that finds a record gone finds it counted.
        let ledger = ledger();
        let rounds = 50_000u32;
        let spawned = AtomicU32::new(0);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                // One slot serves all of them, so the round is the actor's generation.
                for round in 0..rounds {
                    let aid = spawn(&ledger, None, Admission::Reject);
                    spawned.store(round + 1, Ordering::Release);
                    assert!(close(&ledger, aid).0.terminated);
                    assert!(ledger.release_actor(aid, 0));
                }
            });
            loop {
                let latest = spawned.load(Ordering::Acquire);
                if latest > 0
                    && ledger
                        .with_actor(ActorId::new(0, latest - 1), |_| ())
                        .is_none()
                {
                    assert!(ledger.reclaimed_actors() >= u64::from(latest));
                    if latest == rounds {
                        break;
                    }
                }
            }
        });
    }

    #[test]
    fn a_reclaimed_slot_is_reused_under_the_next_generation() {
        // ADR-017 amendment "M4 slice 0": no ABA — the stale id of the reclaimed actor finds
        // nothing in any operation, and never the actor that reuses its slot.
        let ledger = ledger();
        let old = spawn(&ledger, Some(1), Admission::Wait);
        let (idx, _) = send(&ledger, old, 10, 2).unwrap();
        settle(&ledger, idx);
        assert_eq!(ledger.turn_ended(old, idx), TurnEnd::Idle);
        assert!(
            !ledger.release_actor(old, 1),
            "an accepting actor is never reclaimed"
        );
        assert!(close(&ledger, old).0.terminated);
        assert!(ledger.release_actor(old, 0));
        let new = spawn(&ledger, Some(1), Admission::Wait);
        assert_eq!(new, ActorId::new(old.slot, old.generation + 1));
        let (busy, _) = send(&ledger, new, 20, 3).unwrap();
        assert_eq!(ledger.with_actor(old, |_| ()), None);
        assert_eq!(send(&ledger, old, 12, 2), Err(Refused::Unavailable));
        assert_eq!(ledger.has_room(old, Pid(2)), None);
        assert_eq!(ledger.has_room(new, Pid(2)), Some(true));
        assert_eq!(
            ledger.register_pending(old, Pid(2)),
            PendingAdmission::Unavailable
        );
        assert!(!close(&ledger, old).0.transitioned);
        assert_eq!(ledger.turn_ended(old, busy), TurnEnd::Stale);
        assert_eq!(ledger.withdraw(old, busy), None);
        assert_eq!(ledger.actor_spawner(old), None);
        assert!(!ledger.release_actor(old, 1));
        // The slot's new actor is untouched by all of it.
        assert_eq!(
            ledger.with_actor(new, |r| (r.state, r.holds, r.active.map(|a| a.idx))),
            Some((ActorState::Accepting, 1, Some(busy)))
        );
        assert_eq!(ledger.actor_ids(), vec![new]);
    }

    #[test]
    fn the_capacity_bounds_the_actors_that_exist_at_once() {
        // `--ledger-actors` counts the records that exist: far more actors than the capacity
        // of 4 are spawned and closed one after another, and one slot serves them all.
        let ledger = ledger();
        let resident = spawn(&ledger, None, Admission::Reject);
        for round in 0..1000u32 {
            let aid = spawn(&ledger, None, Admission::Reject);
            assert_eq!(
                aid,
                ActorId::new(1, round),
                "round {round} reuses the freed slot"
            );
            assert!(close(&ledger, aid).0.terminated);
            assert!(ledger.release_actor(aid, 0));
        }
        assert_eq!(ledger.reclaimed_actors(), 1000);
        assert_eq!(ledger.actor_ids(), vec![resident]);
        for _ in 0..3 {
            spawn(&ledger, None, Admission::Reject);
        }
        assert_eq!(ledger.reserve_actor().unwrap_err().kind, "actors");
        assert_eq!(ledger.actor_count(), 4);
    }

    #[test]
    fn an_endpoint_naming_the_actor_holds_its_record() {
        // An endpoint whose recipient is the actor refers to it (ADR-017 amendment "M4 slice
        // 0"): the terminated record stays until the endpoint record is freed. M3 creates no
        // such endpoint; the hold keeps the rule exact for the first that does.
        let ledger = ledger();
        let aid = spawn(&ledger, None, Admission::Reject);
        let mut reservation = ledger.reserve(Plan::ONE_ENDPOINT).unwrap();
        let ep = ledger.accept_endpoint(
            &mut reservation,
            crate::EndpointInit {
                recipient: crate::Recipient::Actor(aid),
                handle: Oop::NULL,
            },
        );
        assert_eq!(ledger.with_actor(aid, |r| r.holds), Some(1));
        assert!(close(&ledger, aid).0.terminated);
        assert!(!ledger.release_actor(aid, 0));
        assert_eq!(
            ledger.with_actor(aid, |r| r.state),
            Some(ActorState::Terminated)
        );
        assert!(ledger.free_endpoint(ep));
        assert_eq!(ledger.with_actor(aid, |_| ()), None);
        assert_eq!(ledger.reclaimed_actors(), 1);
    }

    #[test]
    fn idle_actors_since_a_mark_are_collected_once_nothing_reaches_them() {
        // ADR-023 D.4 (slice WS-W2.3), which ended the test runner's close (D47, question 6): an
        // idle actor is traced as an ephemeron root, so a collection reclaims it once nothing
        // reaches its reference, whenever it was spawned; a busy one stays strong until its turn
        // has ended and its message is done with, and is collected at the next collection after.
        let ledger = ledger();
        let before = spawn(&ledger, None, Admission::Reject);
        let mark = ledger.next_actor_serial();
        let idle = spawn(&ledger, None, Admission::Reject);
        let busy = spawn(&ledger, None, Admission::Reject);
        for aid in [before, idle, busy] {
            initialize(&ledger, aid);
        }
        let (turn, _) = send(&ledger, busy, 10, 2).unwrap();
        // Counted by spawn serial, as the test runner asks after a test (ADR-023 D.4).
        assert_eq!(ledger.collectable_actors(), 2);
        assert_eq!(ledger.collectable_actors_since(mark), 1);
        let named = named_by_a_collection(&ledger, &[]);
        assert_eq!(
            names(&named),
            vec![before, idle],
            "the busy one is traced strongly"
        );
        assert_eq!(ledger.settle_actor_ephemerons(unreached(&[idle])), 1);
        assert_eq!(ledger.with_actor(idle, |_| ()), None);
        assert_eq!(
            ledger.with_actor(busy, |r| r.state),
            Some(ActorState::Accepting)
        );
        settle(&ledger, turn);
        assert_eq!(ledger.turn_ended(busy, turn), TurnEnd::Idle);
        assert!(
            !names(&named_by_a_collection(&ledger, &[])).contains(&busy),
            "idle now, but its message still holds it"
        );
        assert!(
            !ledger.release_actor(busy, 1),
            "still accepting: not reclaimed"
        );
        assert!(names(&named_by_a_collection(&ledger, &[])).contains(&busy));
        assert_eq!(ledger.settle_actor_ephemerons(unreached(&[busy])), 1);
        assert_eq!(ledger.actor_ids(), vec![before]);
        assert_eq!(
            (ledger.collected_actors(), ledger.reclaimed_actors()),
            (2, 2)
        );
    }

    /// Marks the init turn of `aid` done, as the executor does when it ends (ADR-017 C.3).
    fn initialize(ledger: &Ledger, aid: ActorId) {
        ledger.with_actor(aid, |r| r.initialized = true).unwrap();
    }

    /// What one collection's trace named (ADR-023 D.4), every other oop it visited counted in
    /// `strong`.
    #[derive(Default)]
    struct Named {
        pairs: Vec<(ActorId, Oop, [Oop; ACTOR_VALUE_PART])>,
        strong: Vec<Oop>,
    }

    impl ActorEphemerons for Named {
        fn name(&mut self, aid: ActorId, key: Oop, value_part: [Oop; ACTOR_VALUE_PART]) -> bool {
            self.pairs.push((aid, key, value_part));
            true
        }
    }

    /// The ledger traced as a collection that takes ephemeron roots traces it, after one extra
    /// hold was taken on each actor of `held` (as an endpoint naming it takes one).
    fn named_by_a_collection(ledger: &Ledger, held: &[ActorId]) -> Named {
        for aid in held {
            assert!(ledger.hold_actor(*aid));
        }
        let mut named = Named::default();
        let mut strong = Vec::new();
        ledger.trace_roots_with(&mut |o| strong.push(*o), &mut named);
        named.strong = strong;
        named
    }

    fn names(named: &Named) -> Vec<ActorId> {
        named.pairs.iter().map(|(aid, _, _)| *aid).collect()
    }

    fn unreached(aids: &[ActorId]) -> Vec<(ActorId, ActorEphemeron)> {
        aids.iter()
            .map(|aid| (*aid, ActorEphemeron::Unreached))
            .collect()
    }

    #[test]
    fn collectable_records_are_named_as_ephemeron_roots_and_others_traced_strongly() {
        // ADR-023 D.4: a record whose actor is accepting, past its init turn, idle and unheld is
        // named — its reference the key, its behaviour, name, reporter and environment the value
        // part — and not visited; one in its init turn, a busy one and a held one are visited as
        // before. A trace that takes no ephemeron roots (`trace_roots`) visits all of them.
        let ledger = ledger();
        let collectable = spawn(&ledger, None, Admission::Reject);
        let initialising = spawn(&ledger, None, Admission::Reject);
        let busy = spawn(&ledger, None, Admission::Reject);
        let held = spawn(&ledger, None, Admission::Reject);
        let oop = |n: i64| Oop::small_integer(n).unwrap();
        ledger
            .with_actor(collectable, |r| {
                r.initialized = true;
                (r.reference, r.behaviour, r.name, r.reporter, r.environment) =
                    (oop(100), oop(101), oop(102), oop(103), oop(104));
            })
            .unwrap();
        for aid in [busy, held] {
            initialize(&ledger, aid);
        }
        send(&ledger, busy, 10, 2).unwrap();
        let named = named_by_a_collection(&ledger, &[held]);
        assert_eq!(
            named.pairs,
            vec![(
                collectable,
                oop(100),
                [oop(101), oop(102), oop(103), oop(104)]
            )]
        );
        for n in 100..=104 {
            assert!(
                !named.strong.contains(&oop(n)),
                "{n} is left to the collection"
            );
        }
        assert!(named.strong.contains(&oop(10)), "the busy actor's message");
        assert_eq!(
            ledger.with_actor(initialising, |r| r.initialized),
            Some(false),
            "in its init turn, traced strongly"
        );
        let mut every = Vec::new();
        ledger.trace_roots(&mut |o| every.push(*o));
        assert!((100..=104).all(|n| every.contains(&oop(n))));
        assert_eq!(ledger.collectable_actors(), 1);
    }

    #[test]
    fn a_reached_record_takes_its_relocated_oops_and_an_unreached_one_is_reclaimed() {
        // ADR-023 D.4: after the fixpoint a reached record takes the key and value part the
        // collection relocated and stays accepting; an unreached one passes to Terminated with
        // its oops dropped and is reclaimed as a closed actor's record is (D17): its slot goes to
        // the next generation, its id names nobody, and the capacity it held is free again.
        let ledger = ledger();
        let reached = spawn(&ledger, None, Admission::Reject);
        let unreached_one = spawn(&ledger, None, Admission::Reject);
        for aid in [reached, unreached_one] {
            initialize(&ledger, aid);
        }
        let named = named_by_a_collection(&ledger, &[]);
        assert_eq!(names(&named), vec![reached, unreached_one]);
        let oop = |n: i64| Oop::small_integer(n).unwrap();
        let moved = [oop(201), oop(202), oop(203), oop(204)];
        let collected = ledger.settle_actor_ephemerons([
            (
                reached,
                ActorEphemeron::Reached {
                    key: oop(200),
                    value_part: moved,
                },
            ),
            (unreached_one, ActorEphemeron::Unreached),
        ]);
        assert_eq!(collected, 1);
        assert_eq!(
            ledger.with_actor(reached, |r| (
                r.state,
                r.reference,
                [r.behaviour, r.name, r.reporter, r.environment]
            )),
            Some((ActorState::Accepting, oop(200), moved))
        );
        assert_eq!(ledger.with_actor(unreached_one, |_| ()), None);
        assert_eq!(ledger.actor_count(), 1);
        let next = spawn(&ledger, None, Admission::Reject);
        assert_eq!(next.slot, unreached_one.slot, "the slot is reused");
        assert_ne!(next.generation, unreached_one.generation);
        assert_eq!(
            send(&ledger, unreached_one, 30, 2),
            Err(Refused::Unavailable),
            "the collected actor's id names nobody"
        );
        // A stale id, or a record that is no longer collectable, is left alone.
        assert_eq!(
            ledger.settle_actor_ephemerons(unreached(&[unreached_one])),
            0
        );
        send(&ledger, reached, 31, 2).unwrap();
        assert_eq!(ledger.settle_actor_ephemerons(unreached(&[reached])), 0);
        assert_eq!(
            ledger.with_actor(reached, |r| r.state),
            Some(ActorState::Accepting)
        );
        assert_eq!(ledger.collected_actors(), 1);
    }

    #[test]
    fn a_full_table_counts_the_records_a_collection_could_reclaim() {
        // ADR-023 D.4: a spawn that finds the table full collects once and tries again only when
        // the table holds idle unheld records; a table full of busy, held or initialising actors
        // counts none, so the spawn refuses at once as before.
        let ledger = ledger();
        let actors: Vec<ActorId> = (0..4)
            .map(|_| spawn(&ledger, None, Admission::Reject))
            .collect();
        assert!(ledger.reserve_actor().is_err(), "the table is full");
        assert_eq!(
            ledger.collectable_actors(),
            0,
            "every actor in its init turn"
        );
        initialize(&ledger, actors[0]);
        initialize(&ledger, actors[1]);
        send(&ledger, actors[1], 10, 2).unwrap();
        initialize(&ledger, actors[2]);
        assert!(ledger.hold_actor(actors[2]));
        assert_eq!(ledger.collectable_actors(), 1, "the idle unheld one");
        initialize(&ledger, actors[3]);
        assert_eq!(ledger.collectable_actors(), 2);
        assert_eq!(ledger.settle_actor_ephemerons(unreached(&actors)), 2);
        assert_eq!(ledger.collectable_actors(), 0);
        assert!(ledger.reserve_actor().is_ok(), "room again");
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
        // ADR-032 E.10 (slice WS-K92): an active turn alone is no pending turn; a queued
        // message is.
        assert!(!ledger.has_pending_turns());
        let (second, a2) = send(&ledger, aid, 11, 3).unwrap();
        let (third, a3) = send(&ledger, aid, 12, 2).unwrap();
        assert_eq!((a2, a3), (Accepted::Queued, Accepted::Queued));
        assert!(ledger.has_pending_turns());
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
        assert!(
            !ledger.has_pending_turns(),
            "the last message active, none queued"
        );
        settle(&ledger, third);
        assert_eq!(ledger.turn_ended(aid, third), TurnEnd::Idle);
        assert_eq!(ledger.with_actor(aid, |r| r.turns), Some(3));
        assert_eq!(ledger.idle_actors(), Ok(()));
        assert!(!ledger.has_pending_turns());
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
                |_, _, _| assert!(mt_core::no_alloc::is_active()),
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

    fn restored(behaviour: i64) -> ActorInit {
        ActorInit {
            reference: Oop::small_integer(1).unwrap(),
            name: Oop::NULL,
            behaviour: Oop::small_integer(behaviour).unwrap(),
            capacity: Some(3),
            admission: Admission::Wait,
            pool: PoolId::DEFAULT,
            band: 1,
            reporter: Oop::NULL,
            reporter_named: true,
            environment: Oop::NULL,
            spawner: Pid(9),
        }
    }

    #[test]
    fn restored_actors_keep_their_ids_and_stale_ids_stay_stale() {
        // ADR-017 H as amended: the saving session's slot marks travel with the idle actors; a
        // restored actor keeps its id and names no spawning process; ids of actors reclaimed
        // before the save never name a later actor.
        let saving = ledger();
        let gone = spawn(&saving, None, Admission::Reject);
        let kept = spawn(&saving, None, Admission::Reject);
        assert!(close(&saving, gone).0.terminated && saving.release_actor(gone, 0));
        let later = spawn(&saving, None, Admission::Reject);
        assert_eq!(later, ActorId::new(gone.slot, 1));
        assert!(close(&saving, later).0.terminated && saving.release_actor(later, 0));
        let marks = saving.actor_slot_marks();
        assert_eq!(marks, vec![Some(2), Some(1)]);

        let ledger = ledger();
        assert_eq!(
            ledger.restore_actors(&marks, vec![(kept, restored(2), vec![4, 5])]),
            Ok(1)
        );
        assert_eq!(
            ledger.with_actor(kept, |r| (
                r.state,
                r.initialized,
                r.regions.clone(),
                r.capacity,
                r.is_idle()
            )),
            Some((ActorState::Accepting, true, vec![4, 5], Some(3), true))
        );
        assert_eq!(ledger.actor_spawner(kept), Some(Pid(0)));
        assert!(!ledger.actor_spawned_in_session(kept));
        assert_eq!(ledger.idle_actors(), Ok(()));
        for stale in [gone, later] {
            assert_eq!(ledger.with_actor(stale, |_| ()), None);
        }
        // The slot of the reclaimed actors serves a fresh actor above both stale ids.
        let fresh = spawn(&ledger, None, Admission::Reject);
        assert_eq!(fresh, ActorId::new(gone.slot, 2));
        assert!(ledger.actor_spawned_in_session(fresh));
        assert_eq!(ledger.actor_ids(), vec![kept, fresh]);
        assert_eq!(ledger.actor_slot_marks(), vec![Some(3), Some(1)]);
        // The restored actor accepts messages.
        assert!(matches!(
            send(&ledger, kept, 10, 2),
            Ok((_, Accepted::Start(..)))
        ));
        // Only a fresh table restores, and only ids below their slot's mark.
        assert!(ledger.restore_actors(&marks, Vec::new()).is_err());
        assert!(
            Ledger::default()
                .restore_actors(&marks, vec![(ActorId::new(1, 1), restored(2), Vec::new())])
                .is_err()
        );
        assert!(
            Ledger::default()
                .restore_actors(&marks, vec![(ActorId::new(2, 0), restored(2), Vec::new())])
                .is_err(),
            "beyond the saved table"
        );
        // The capacity counts restored records.
        let small = Ledger::new(Capacities {
            actors: 1,
            ..Capacities::default()
        });
        assert!(
            small
                .restore_actors(
                    &[Some(1), Some(1)],
                    vec![
                        (ActorId::new(0, 0), restored(2), Vec::new()),
                        (ActorId::new(1, 0), restored(3), Vec::new())
                    ]
                )
                .is_err()
        );
    }

    #[test]
    fn a_slot_whose_generations_are_spent_retires() {
        // No id ever wraps around: the slot that reached the last generation an id can carry
        // is never reused, and a save keeps it retired.
        let ledger = ledger();
        assert_eq!(
            ledger.restore_actors(&[Some(INDEX_HALF_MAX)], Vec::new()),
            Ok(0)
        );
        let last = spawn(&ledger, None, Admission::Reject);
        assert_eq!(last, ActorId::new(0, INDEX_HALF_MAX));
        assert!(close(&ledger, last).0.terminated && ledger.release_actor(last, 0));
        let next = spawn(&ledger, None, Admission::Reject);
        assert_eq!(
            next,
            ActorId::new(1, 0),
            "a new slot instead of the spent one"
        );
        assert_eq!(ledger.actor_slot_marks(), vec![None, Some(1)]);
        let restored_table = Ledger::default();
        assert_eq!(
            restored_table.restore_actors(&[None, Some(1)], Vec::new()),
            Ok(0)
        );
        assert_eq!(
            spawn(&restored_table, None, Admission::Reject),
            ActorId::new(1, 1),
            "the retired slot stays retired"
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
