//! The precedence of a transaction that conflicts keep discarding (§16.8.2; ADR-019's amendment "A
//! bound on the discards of a transaction").
//!
//! §16.8.1 lets the runtime discard an attempt; §16.8.2 asks it to bring a transaction through that
//! nothing of §16.8.1 stops any more. A transaction counts the attempts that conflicts discarded.
//! At [`HOLD_AFTER`] it asks for the session's one token and gets a *pause* of the others, in two
//! stages:
//!
//! 1. **Holding back.** Each further discard leaves a [`Mark`], what caused it. Whoever is about to
//!    change what a mark names waits, before any effect, until the pause ends. Everybody else goes
//!    on.
//! 2. **Alone.** At [`ALONE_AFTER`] discards, or when a cause has no mark or no room, workers run
//!    only the transaction's own processes. The attempt then begins once no other run is left, so
//!    nothing can discard it.
//!
//! **A pause ends** with the transaction, when a process of the transaction parks for anything but its
//! own family, and after a number of steps of the family that doubles with each further discard. The
//! token goes back then, and the marks with it. The oldest transaction that asked has it next, once
//! the others have run as many steps as the pause took, one quantum at least (the *debt*), or when
//! none of them can run.
//!
//! **A mark is advice, not a lock.** Who passed the test before the mark stood makes its one change,
//! which costs one discard more. The versioned protocol alone decides what a transaction saw.
//!
//! **Who wakes whom.** Whoever could take the token has been woken since it last asked, and so has
//! everyone held back by a mark that stands no longer: every function that changes either answers
//! the processes to wake, found under the lock under which a process registers before it parks.
//!
//! *Cost when no pause stands:* one relaxed load and a branch ([`Precedence::pauses`]) at the
//! places that ask.

use std::cell::Cell;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use mt_core::{AttemptId, Oop, Pid};
use mt_heap::SharedHeap;
use mt_ledger::WaitList;

use crate::shared_tables::SharedTables;
use crate::tm::{Location, ReadEntry};

/// The discards by conflicts after which a transaction asks for the token (stage 1).
pub const HOLD_AFTER: u32 = 16;

/// The discards by conflicts after which it runs alone (stage 2).
pub const ALONE_AFTER: u32 = 32;

/// The marks that stand at once; one cause more leads to stage 2.
pub const MARKS: usize = 8;

/// The steps of the transaction's family that a pause lasts at first.
pub const FIRST_PAUSE: u64 = 1 << 16;

/// The state's bits: marks stand.
const HOLDS: u32 = 1;
/// Workers run the family's processes alone.
const ALONE: u32 = 2;
/// The others are owed steps after a pause.
const DEBT: u32 = 4;
/// A transaction waits for the token.
const ASKED: u32 = 8;

/// What caused a discard, by the name under which whoever changes it can be asked: a stripe of the
/// session's table, a cell or a binding — by the place its identity hash and its index would take
/// in that table, so that no object is kept alive or followed when it moves — or the code. Two causes
/// may share a mark; that holds an unrelated writer back once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Mark(u32);

impl Mark {
    /// The session's code epoch, which every change of code moves.
    pub const CODE: Mark = Mark(u32::MAX);

    /// Set for a location whose orec lies in its object.
    const INLINE: u32 = 1 << 30;

    /// The mark of the stripe `index`.
    pub const fn stripe(index: u32) -> Mark {
        // 0 is an empty place; a table has at most 2^28 stripes.
        Mark(index + 1)
    }

    /// The mark of a shared location, whatever carries its version.
    pub fn of_location(tables: &SharedTables, heap: &SharedHeap, location: Location) -> Mark {
        let at = |object, unit| tables.stripes().index_of(heap.ident_hash(object), unit) as u32;
        match location {
            Location::Cell { storage, index } => {
                Mark(Self::stripe(at(storage, index)).0 | Self::INLINE)
            }
            Location::Binding { binding } => Mark(Self::stripe(at(binding, 0)).0 | Self::INLINE),
            Location::Slot { object, slot } => Self::stripe(at(object, slot)),
        }
    }

    /// The mark of what the read-set entry `entry` was validated against.
    pub fn of_entry(tables: &SharedTables, heap: &SharedHeap, entry: ReadEntry) -> Mark {
        match entry {
            ReadEntry::Cell { storage, index, .. } => {
                let index = index as usize;
                Self::of_location(tables, heap, Location::Cell { storage, index })
            }
            ReadEntry::Binding { binding, .. } => {
                Self::of_location(tables, heap, Location::Binding { binding })
            }
            ReadEntry::Stripe { stripe, .. } => Self::stripe(stripe),
        }
    }
}

thread_local! {
    /// Whether what this thread runs passes the marks ([`Pass`]).
    static PASSES: Cell<bool> = const { Cell::new(false) };
}

/// While it lives, the writes of this thread pass the marks: whoever was held back once issues its
/// access again under it, so that one pause at most delays each.
///
/// A primitive that writes several locations enters it too, once it has asked for all of them: it
/// could not wait between two writes.
#[derive(Debug)]
pub struct Pass {
    /// Whether an outer pass goes on.
    before: bool,
}

impl Pass {
    /// Passes the marks from here on, until the answer drops.
    pub fn enter() -> Pass {
        Pass {
            before: PASSES.replace(true),
        }
    }
}

impl Drop for Pass {
    fn drop(&mut self) {
        PASSES.set(self.before);
    }
}

/// The pauses that stand, as a relaxed look finds them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pauses(u32);

impl Pauses {
    /// No pause, no debt and nobody who waits for the token.
    #[inline]
    pub const fn none(self) -> bool {
        self.0 == 0
    }

    /// Stage 1: marks stand.
    #[inline]
    pub const fn holds(self) -> bool {
        self.0 & HOLDS != 0
    }

    /// Stage 2: only the family runs.
    #[inline]
    pub const fn alone(self) -> bool {
        self.0 & ALONE != 0
    }

    /// The others are owed steps.
    #[inline]
    pub const fn owes(self) -> bool {
        self.0 & DEBT != 0
    }
}

/// What a transaction that asked for the token has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The token, in stage 1.
    Holds,
    /// The token, in stage 2: the attempt begins when no other run is left.
    Alone,
    /// It is registered and parks until it is woken.
    Waits,
}

/// What the end of a pause leaves to do, once the lock is released: the processes to wake.
#[must_use = "the processes held back wait for the wake"]
#[derive(Debug, Default)]
pub struct Ended {
    /// Those that a mark held back.
    pub held: WaitList,
    /// The transaction that has the token next, when nothing is owed.
    pub next: Option<Pid>,
}

/// The transaction that has the token.
#[derive(Debug)]
struct Holder {
    age: AttemptId,
    /// The process that runs `atomic:`.
    pid: Pid,
    /// The steps the family has run in this pause, and those it may.
    spent: u64,
    limit: u64,
    alone: bool,
    /// A cause had no mark, or no place was left: stage 2 comes with the next attempt.
    escalates: bool,
}

#[derive(Debug, Default)]
struct Inner {
    holder: Option<Holder>,
    /// The steps the others are owed.
    debt: u64,
    /// The transactions that wait for the token, by their ages.
    askers: Vec<(AttemptId, Pid)>,
    /// The processes that marks hold back.
    held: WaitList,
}

impl Inner {
    /// The oldest transaction that waits, when it could have the token.
    fn next(&self) -> Option<Pid> {
        if self.holder.is_some() || self.debt > 0 {
            return None;
        }
        self.askers.iter().min().map(|&(_, pid)| pid)
    }
}

/// The session's token and what stands with it; see the module documentation.
#[derive(Debug, Default)]
pub struct Precedence {
    state: AtomicU32,
    /// The holder's age and its process, 0 for none: read without the lock by who asks whether a
    /// process is of its family.
    age: AtomicU64,
    pid: AtomicU64,
    marks: [AtomicU32; MARKS],
    inner: Mutex<Inner>,
    /// How many processes marks have held back in this session (for tests and diagnostics).
    held_back: AtomicU64,
}

/// How long a pause may last after `discards`, in steps of the family.
fn limit(discards: u32, alone: bool) -> u64 {
    let since = discards.saturating_sub(if alone { ALONE_AFTER } else { HOLD_AFTER });
    FIRST_PAUSE << since.min(40)
}

impl Precedence {
    /// Touches the lock once, so that its lazy initialisation never falls into a settlement
    /// (§27.6.8).
    pub fn warm(&self) {
        drop(self.lock());
    }

    /// The pauses that stand: one relaxed load.
    #[inline]
    pub fn pauses(&self) -> Pauses {
        Pauses(self.state.load(Ordering::Relaxed))
    }

    /// [`pauses`](Self::pauses) in the one order with the workers' published runs: a worker
    /// publishes its run and looks here, the token's holder changes the state and looks at the runs,
    /// so one of the two sees the other.
    #[inline]
    pub fn pauses_ordered(&self) -> Pauses {
        Pauses(self.state.load(Ordering::SeqCst))
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the process `pid`, in the transaction `family` if in any, is of the family that has
    /// the token. At its retry point the transaction's own process is in no attempt, so its pid is
    /// asked for as well.
    #[inline]
    pub fn is_family(&self, pid: Pid, family: Option<AttemptId>) -> bool {
        self.pid.load(Ordering::Acquire) == pid.0
            || family.is_some_and(|age| self.age.load(Ordering::Acquire) == age.0)
    }

    /// The process of the transaction that has the token (for diagnostics).
    pub fn holder(&self) -> Option<Pid> {
        let pid = self.pid.load(Ordering::Acquire);
        (pid != 0).then_some(Pid(pid))
    }

    /// Whether the transaction `age` has the token.
    #[inline]
    pub fn has(&self, age: AttemptId) -> bool {
        self.age.load(Ordering::Acquire) == age.0
    }

    /// Whether a mark stands for `mark`.
    fn is_marked(&self, mark: Mark) -> bool {
        self.marks
            .iter()
            .any(|place| place.load(Ordering::Relaxed) == mark.0)
    }

    /// Whether whoever is about to change what `mark` names waits, unless it passes ([`Pass`]).
    #[inline]
    pub fn holds_back(&self, mark: Mark) -> bool {
        self.pauses().holds() && self.is_marked(mark) && !PASSES.get()
    }

    /// The mark that holds back whoever is about to change `location`: the test of an ordinary
    /// write to shared storage. One relaxed load and a branch while no marks stand.
    #[inline]
    pub fn held_back(
        &self,
        tables: &SharedTables,
        heap: &SharedHeap,
        location: Location,
    ) -> Option<Mark> {
        if !self.pauses().holds() {
            return None;
        }
        self.mark_ahead(tables, heap, location)
    }

    /// [`held_back`](Self::held_back) for a primitive about to write several slots or units of
    /// `object`, before the first of them: it could not wait between two.
    #[inline]
    pub fn held_back_range(
        &self,
        tables: &SharedTables,
        heap: &SharedHeap,
        object: Oop,
        slots: std::ops::Range<usize>,
    ) -> Option<Mark> {
        if !self.pauses().holds() || PASSES.get() {
            return None;
        }
        slots
            .map(|slot| Mark::of_location(tables, heap, Location::Slot { object, slot }))
            .find(|&mark| self.is_marked(mark))
    }

    /// [`held_back`](Self::held_back) while marks stand, out of the write's line.
    #[cold]
    #[inline(never)]
    fn mark_ahead(
        &self,
        tables: &SharedTables,
        heap: &SharedHeap,
        location: Location,
    ) -> Option<Mark> {
        let mark = Mark::of_location(tables, heap, location);
        self.holds_back(mark).then_some(mark)
    }

    /// Registers `pid`, which one of `marks` holds back, to be woken at the pause's end; whether it
    /// has to wait: `false` when none of them stands any more.
    pub fn hold(&self, pid: Pid, marks: impl IntoIterator<Item = Mark>) -> bool {
        let mut inner = self.lock();
        if !self.pauses().holds() || !marks.into_iter().any(|mark| self.is_marked(mark)) {
            return false;
        }
        inner.held.push(pid);
        self.held_back.fetch_add(1, Ordering::Relaxed);
        true
    }

    /// How many processes marks have held back so far.
    pub fn held_back_so_far(&self) -> u64 {
        self.held_back.load(Ordering::Relaxed)
    }

    /// The transaction `age`, whose process `pid` stands at its retry point after `discards`, asks
    /// for the token. It has it, or gets it when it is free, nothing is owed and no older one waits;
    /// else it is registered. `none_can_run` says whether no process outside can run: then nothing
    /// is owed any more.
    pub fn ask(
        &self,
        age: AttemptId,
        pid: Pid,
        discards: u32,
        none_can_run: impl FnOnce() -> bool,
    ) -> Answer {
        let mut inner = self.lock();
        let alone = discards >= ALONE_AFTER;
        if let Some(holder) = inner.holder.as_mut().filter(|holder| holder.age == age) {
            if (alone || holder.escalates) && !holder.alone {
                holder.alone = true;
                holder.spent = 0;
                holder.limit = limit(discards, true);
            }
            let alone = holder.alone;
            self.publish(&inner);
            return if alone { Answer::Alone } else { Answer::Holds };
        }
        let free = inner.holder.is_none()
            && inner.askers.iter().all(|&(other, _)| other >= age)
            && (inner.debt == 0 || none_can_run());
        if !free {
            if !inner.askers.iter().any(|&(other, _)| other == age) {
                inner.askers.push((age, pid));
            }
            self.publish(&inner);
            return Answer::Waits;
        }
        inner.askers.retain(|&(other, _)| other != age);
        inner.debt = 0;
        inner.holder = Some(Holder {
            age,
            pid,
            spent: 0,
            limit: limit(discards, alone),
            alone,
            escalates: false,
        });
        self.pid.store(pid.0, Ordering::Release);
        self.age.store(age.0, Ordering::Release);
        self.publish(&inner);
        if alone { Answer::Alone } else { Answer::Holds }
    }

    /// The wait of the transaction `age` for the token has ended without it, cancelled or fatally.
    /// Answers whom to wake: the next one, when it could have the token. Allocates nothing.
    pub fn leave(&self, age: AttemptId) -> Option<Pid> {
        let mut inner = self.lock();
        let waiting = inner.askers.len();
        inner.askers.retain(|&(other, _)| other != age);
        if inner.askers.len() == waiting {
            return None;
        }
        self.publish(&inner);
        inner.next()
    }

    /// The process `pid` ends and waits for no token any more: [`leave`](Self::leave) by its pid.
    pub fn forget(&self, pid: Pid) -> Option<Pid> {
        let mut inner = self.lock();
        let waiting = inner.askers.len();
        inner.askers.retain(|&(_, other)| other != pid);
        if inner.askers.len() == waiting {
            return None;
        }
        self.publish(&inner);
        inner.next()
    }

    /// `mark`, or `None` for a cause that has none, discarded an attempt of the transaction `age`.
    /// Nothing unless it has the token in stage 1.
    pub fn blame(&self, age: AttemptId, mark: Option<Mark>) {
        if !self.has(age) {
            return;
        }
        let mut inner = self.lock();
        let Some(holder) = inner.holder.as_mut().filter(|h| h.age == age && !h.alone) else {
            return;
        };
        let Some(mark) = mark else {
            holder.escalates = true;
            return;
        };
        if self.is_marked(mark) {
            return;
        }
        match self
            .marks
            .iter()
            .find(|place| place.load(Ordering::Relaxed) == 0)
        {
            Some(place) => place.store(mark.0, Ordering::Relaxed),
            None => holder.escalates = true,
        }
    }

    /// The pause of the transaction `age` ends, if it has the token: it is established or ended
    /// otherwise, or a process of its family parks for somebody else. Allocates nothing.
    pub fn end(&self, age: AttemptId) -> Option<Ended> {
        self.end_if(|holder| holder.age == age)
    }

    /// The pause ends whose transaction runs in the process `pid` or is `family`: a process of the
    /// family waits for somebody outside.
    pub fn end_of(&self, pid: Pid, family: Option<AttemptId>) -> Option<Ended> {
        self.end_if(|holder| holder.pid == pid || family == Some(holder.age))
    }

    /// The family has run `steps`: the pause ends when they pass its limit.
    pub fn spend(&self, steps: u64) -> Option<Ended> {
        let mut inner = self.lock();
        let holder = inner.holder.as_mut()?;
        holder.spent = holder.spent.saturating_add(steps);
        if holder.spent < holder.limit {
            return None;
        }
        Some(self.end_locked(&mut inner))
    }

    /// Processes outside the family have run `steps`: they pay the debt. Answers the transaction that
    /// can have the token once nothing is owed.
    pub fn pay(&self, steps: u64) -> Option<Pid> {
        let mut inner = self.lock();
        if inner.debt == 0 {
            return None;
        }
        inner.debt = inner.debt.saturating_sub(steps);
        if inner.debt > 0 {
            return None;
        }
        self.publish(&inner);
        inner.next()
    }

    /// Nothing runs and nothing can run. A pause that stands ends, since its family waits for
    /// somebody, whatever its processes parked for; nothing is owed to processes that cannot run.
    pub fn nothing_runs(&self) -> Option<Ended> {
        let mut inner = self.lock();
        if inner.holder.is_some() {
            return Some(self.end_locked(&mut inner));
        }
        if inner.debt == 0 {
            return None;
        }
        inner.debt = 0;
        self.publish(&inner);
        Some(Ended {
            held: WaitList::new(),
            next: inner.next(),
        })
    }

    fn end_if(&self, which: impl FnOnce(&Holder) -> bool) -> Option<Ended> {
        let mut inner = self.lock();
        if !inner.holder.as_ref().is_some_and(which) {
            return None;
        }
        Some(self.end_locked(&mut inner))
    }

    /// The pause that stands ends: the marks go, the others are owed its steps.
    fn end_locked(&self, inner: &mut Inner) -> Ended {
        let spent = inner.holder.take().map_or(0, |holder| holder.spent);
        self.pid.store(0, Ordering::Release);
        self.age.store(0, Ordering::Release);
        for place in &self.marks {
            place.store(0, Ordering::Relaxed);
        }
        // One at least: whoever can run gets a quantum between two pauses.
        inner.debt = spent.max(1);
        self.publish(inner);
        Ended {
            held: std::mem::take(&mut inner.held),
            next: inner.next(),
        }
    }

    /// Publishes the state `inner` has, under its lock, in the one order with the workers' published
    /// runs.
    fn publish(&self, inner: &Inner) {
        let mut state = match &inner.holder {
            None => 0,
            Some(holder) if holder.alone => ALONE,
            Some(_) => HOLDS,
        };
        if inner.debt > 0 {
            state |= DEBT;
        }
        if !inner.askers.is_empty() {
            state |= ASKED;
        }
        self.state.store(state, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: AttemptId = AttemptId(10);
    const B: AttemptId = AttemptId(20);
    const C: AttemptId = AttemptId(30);

    fn busy() -> bool {
        false
    }

    #[test]
    fn one_transaction_at_a_time_has_the_token_and_the_oldest_is_next() {
        // ADR-019's amendment "A bound on the discards of a transaction", the token.
        let p = Precedence::default();
        assert!(p.pauses().none());
        assert_eq!(p.ask(B, Pid(2), HOLD_AFTER, busy), Answer::Holds);
        assert!(p.pauses().holds() && !p.pauses().alone());
        assert_eq!(p.ask(C, Pid(3), HOLD_AFTER, busy), Answer::Waits);
        assert_eq!(p.ask(A, Pid(1), ALONE_AFTER, busy), Answer::Waits);
        assert_eq!(
            p.ask(B, Pid(2), HOLD_AFTER + 1, busy),
            Answer::Holds,
            "it keeps it"
        );
        // Whoever can run gets a quantum first; then the oldest is woken, and the younger waits
        // still.
        let ended = p.end(B).expect("it had the token");
        assert_eq!(ended.next, None);
        assert!(p.pauses().owes());
        assert_eq!(p.pay(0), None);
        assert_eq!(p.pay(1), Some(Pid(1)));
        assert!(!p.pauses().none(), "two wait for it");
        assert_eq!(p.ask(C, Pid(3), HOLD_AFTER, busy), Answer::Waits);
        assert_eq!(p.ask(A, Pid(1), ALONE_AFTER, busy), Answer::Alone);
        assert!(p.pauses().alone() && !p.pauses().holds());
        assert!(p.end(B).is_none(), "once");
        assert_eq!(p.holder(), Some(Pid(1)));
        let _ = p.end(A);
        assert_eq!((p.holder(), p.pay(1)), (None, Some(Pid(3))));
        // One that waited and is cancelled leaves its place to the next.
        assert_eq!(p.ask(C, Pid(3), HOLD_AFTER, busy), Answer::Holds);
        assert_eq!(p.ask(A, Pid(1), HOLD_AFTER, busy), Answer::Waits);
        assert_eq!(p.ask(B, Pid(2), HOLD_AFTER, busy), Answer::Waits);
        assert_eq!(p.leave(A), None, "the token is not free");
        let _ = p.end(C);
        assert_eq!(p.pay(1), Some(Pid(2)));
        assert_eq!(
            p.ask(A, Pid(1), HOLD_AFTER, busy),
            Answer::Waits,
            "the older one goes first"
        );
        assert_eq!(p.leave(A), Some(Pid(2)));
        assert_eq!(p.leave(A), None, "once");
        assert_eq!(p.forget(Pid(2)), None);
        assert!(p.pauses().none());
    }

    #[test]
    fn a_cause_without_a_place_leads_to_the_second_stage() {
        // 2.2 of the amendment: 8 marks, a ninth cause or one without a mark, or 32 discards.
        let p = Precedence::default();
        p.blame(A, Some(Mark::stripe(1)));
        assert!(
            !p.is_marked(Mark::stripe(1)),
            "only the holder's causes are kept"
        );
        assert_eq!(p.ask(A, Pid(1), HOLD_AFTER, busy), Answer::Holds);
        for k in 0..MARKS as u32 {
            p.blame(A, Some(Mark::stripe(k)));
            p.blame(A, Some(Mark::stripe(k)));
            p.blame(B, Some(Mark::stripe(99)));
        }
        assert!(p.is_marked(Mark::stripe(0)) && p.is_marked(Mark::stripe(7)));
        assert!(!p.is_marked(Mark::stripe(99)) && !p.is_marked(Mark::CODE));
        assert_eq!(p.ask(A, Pid(1), 20, busy), Answer::Holds, "eight are kept");
        p.blame(A, Some(Mark::CODE));
        assert_eq!(p.ask(A, Pid(1), 21, busy), Answer::Alone);
        let _ = p.end(A);
        let _ = p.pay(1);
        assert!(!p.is_marked(Mark::stripe(0)), "the marks go with the token");
        assert_eq!(p.ask(A, Pid(1), 22, busy), Answer::Holds);
        p.blame(A, None);
        assert_eq!(p.ask(A, Pid(1), 23, busy), Answer::Alone);
        let _ = p.end(A);
        let _ = p.pay(1);
        assert_eq!(p.ask(A, Pid(1), 24, busy), Answer::Holds);
        assert_eq!(p.ask(A, Pid(1), ALONE_AFTER, busy), Answer::Alone);
    }

    #[test]
    fn who_is_held_back_is_woken_at_the_end_and_nobody_else_waits() {
        let p = Precedence::default();
        let mark = Mark::stripe(5);
        assert!(!p.hold(Pid(7), [mark]), "no pause stands");
        assert_eq!(p.ask(A, Pid(1), HOLD_AFTER, busy), Answer::Holds);
        p.blame(A, Some(mark));
        assert!(!p.hold(Pid(7), [Mark::stripe(6)]), "an unrelated location");
        assert!(p.hold(Pid(7), [Mark::stripe(6), mark]));
        assert!(p.hold(Pid(8), [mark]));
        assert_eq!(p.held_back_so_far(), 2);
        assert!(p.holds_back(mark) && !p.holds_back(Mark::CODE));
        {
            let _pass = Pass::enter();
            assert!(!p.holds_back(mark), "who was held back once passes");
        }
        assert!(p.holds_back(mark));
        let _zone = mt_core::NoAllocZone::enter();
        let mut ended = p.end_of(Pid(1), None).expect("its process waits");
        drop(_zone);
        assert_eq!(ended.held.len(), 2);
        ended.held = WaitList::new();
        assert!(!p.hold(Pid(7), [mark]));
    }

    #[test]
    fn a_pause_ends_after_its_steps_and_the_others_are_owed_as_many() {
        // The first two rules: the pause ends, and the next one waits for the debt.
        let p = Precedence::default();
        assert_eq!(p.ask(A, Pid(1), ALONE_AFTER, busy), Answer::Alone);
        assert!(p.spend(FIRST_PAUSE - 1).is_none());
        assert_eq!(p.ask(B, Pid(2), HOLD_AFTER, busy), Answer::Waits);
        let ended = p.spend(1).expect("the limit");
        assert_eq!(ended.next, None, "the others are owed steps first");
        assert!(p.pauses().owes() && !p.pauses().alone());
        assert_eq!(p.ask(B, Pid(2), HOLD_AFTER, busy), Answer::Waits);
        assert_eq!(p.pay(FIRST_PAUSE - 1), None);
        assert_eq!(p.pay(5), Some(Pid(2)));
        assert!(
            !p.pauses().owes() && !p.pauses().none(),
            "one waits for the token"
        );
        assert_eq!(p.pay(5), None);
        assert_eq!(p.ask(B, Pid(2), HOLD_AFTER, busy), Answer::Holds);
        // The limit doubles with each discard after the stage's first.
        let _ = p.end(B);
        assert_eq!(p.pay(1), None);
        assert!(p.pauses().none());
        assert_eq!(p.ask(A, Pid(1), ALONE_AFTER + 2, busy), Answer::Alone);
        assert!(p.spend(4 * FIRST_PAUSE - 1).is_none());
        assert!(p.spend(1).is_some());
        // Nothing is owed to processes that cannot run.
        assert_eq!(p.ask(A, Pid(1), ALONE_AFTER, || true), Answer::Alone);
        assert!(p.spend(FIRST_PAUSE).is_some());
        assert_eq!(p.ask(B, Pid(2), HOLD_AFTER, busy), Answer::Waits);
        assert_eq!(p.nothing_runs().expect("a debt stood").next, Some(Pid(2)));
        assert!(p.nothing_runs().is_none());
        assert_eq!(p.ask(B, Pid(2), HOLD_AFTER, busy), Answer::Holds);
        assert!(p.nothing_runs().is_some(), "its family waits for somebody");
        assert!(p.nothing_runs().is_some(), "nobody can run to pay");
        assert!(p.nothing_runs().is_none() && p.pauses().none());
    }

    #[test]
    fn a_family_is_known_by_its_age_and_at_its_retry_point_by_its_process() {
        let p = Precedence::default();
        assert!(!p.is_family(Pid(1), None) && !p.is_family(Pid(1), Some(A)));
        assert_eq!(p.ask(A, Pid(1), HOLD_AFTER, busy), Answer::Holds);
        assert!(p.is_family(Pid(1), None) && p.is_family(Pid(4), Some(A)));
        assert!(!p.is_family(Pid(4), None) && !p.is_family(Pid(4), Some(B)));
        assert!(p.end_of(Pid(4), Some(B)).is_none());
        assert!(p.end_of(Pid(4), Some(A)).is_some());
        assert!(!p.is_family(Pid(1), Some(A)));
    }
}
