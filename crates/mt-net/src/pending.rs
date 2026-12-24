//! The places of connections that have not opened yet (ADR-T01 F row H7, slice tessera-carrier, on
//! the branch TESSERA; TESSERA §6.5.4, "Opening limits").
//!
//! An image that opens its connections with a handshake and proofs of its own holds, until a
//! connection has proved itself, whatever anyone who can reach the port sends it. So it holds a
//! listener to a rule (`netPending`): at most so many of its connections are pending at a time,
//! each for at most so long, both from their acceptance on.
//!
//! - A connection takes a place when it is accepted and gives it back when the image says that it
//!   has opened (`netOpened`) or closes it (`netClose`).
//! - While no place is free no connection is accepted: the next ones wait in the listener's
//!   backlog, which the system bounds, and hold nothing of the image.
//! - At its deadline the pool closes a connection that is still pending by itself, whatever the
//!   image does or does not: one thread per pool does nothing else.
//!
//! One rule and one count hold for a pool, over all listeners held to it. The clock is
//! [`Instant`]'s, monotonic.
//!
//! **Beside an admission** ([`crate::admission`]; slice WS-RJ3), which bounds the same thing for
//! `manytalk serve`: an admission waits for the head of an HTTP request, which it reads itself,
//! before the image sees the connection, and makes room by closing the oldest. Here the image does
//! the opening, over several exchanges the pool knows nothing of, and says when it is done; and no
//! connection is closed before its deadline to make room, since a peer that opens honestly has the
//! whole of it (§6.5.4). What serves both is the accept loop and its gate (`pool`); the rules stay
//! apart, and a listener is held to one of them.

use std::collections::{HashSet, VecDeque};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::error::{NetError, NetErrorKind};
use crate::pool::Handle;

/// The most places a rule may give. TESSERA asks for 64 (§6.5.4).
pub const MAX_PENDING_PLACES: usize = 1_024;

/// The longest deadline a rule may set. TESSERA asks for 10 s (§6.5.4).
pub const MAX_PENDING_DEADLINE: Duration = Duration::from_secs(600);

/// How many connections may be pending at a time, and for how long each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PendingRule {
    places: usize,
    deadline: Duration,
}

impl PendingRule {
    /// 1 to [`MAX_PENDING_PLACES`] places, and a deadline of a millisecond to
    /// [`MAX_PENDING_DEADLINE`].
    pub fn new(places: usize, deadline: Duration) -> Result<PendingRule, NetError> {
        if !(1..=MAX_PENDING_PLACES).contains(&places) {
            return Err(refused(format!(
                "a listener has 1 to {MAX_PENDING_PLACES} pending places"
            )));
        }
        if !(Duration::from_millis(1)..=MAX_PENDING_DEADLINE).contains(&deadline) {
            return Err(refused(format!(
                "a pending connection has 1 to {} milliseconds",
                MAX_PENDING_DEADLINE.as_millis()
            )));
        }
        Ok(PendingRule { places, deadline })
    }
}

fn refused(why: impl Into<String>) -> NetError {
    NetError::new(NetErrorKind::InvalidArgument, why)
}

/// The pending connections of a pool, and the listeners held to its rule.
#[derive(Default)]
pub(crate) struct Pending {
    state: Mutex<State>,
    /// Told when a connection begins to wait, and when the pool stops.
    changed: Condvar,
}

#[derive(Default)]
struct State {
    rule: Option<PendingRule>,
    listeners: HashSet<u32>,
    /// The connections that hold a place, each with its deadline, in the order of their acceptance.
    /// The rule stands still while there is one, so it is the order of their deadlines too.
    held: VecDeque<(Handle, Instant)>,
    /// Places taken by an accept that has no connection yet ([`Place`]).
    taken: usize,
    stopping: bool,
}

/// A place an accept took before it accepts, given back when it is dropped unused.
pub(crate) struct Place<'a>(&'a Pending);

impl Drop for Place<'_> {
    fn drop(&mut self) {
        self.0.state().taken -= 1;
    }
}

impl Place<'_> {
    /// Gives the place to the connection accepted at `since`.
    pub(crate) fn hold(self, connection: Handle, since: Instant) {
        let mut state = self.0.state();
        if let Some(rule) = state.rule {
            state.held.push_back((connection, since + rule.deadline));
        }
        drop(state);
        self.0.changed.notify_all();
        // Dropped here, `self` gives back the place it took: the connection counts instead.
    }
}

impl Pending {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Holds `listener` to `rule`. The pool's rule is one: another one is refused while a listener
    /// is held to it or a connection is pending, and stands once none is.
    pub(crate) fn join(&self, listener: Handle, rule: PendingRule) -> Result<(), NetError> {
        let mut state = self.state();
        if state.rule != Some(rule) {
            if !state.listeners.is_empty() || !state.held.is_empty() || state.taken > 0 {
                return Err(refused(
                    "the pending places of this process stand under another rule",
                ));
            }
            state.rule = Some(rule);
        }
        state.listeners.insert(listener.0);
        Ok(())
    }

    /// Takes a place for a connection that is about to be accepted, `None` while none is free.
    pub(crate) fn place(&self) -> Option<Place<'_>> {
        let mut state = self.state();
        state.has_place().then(|| {
            state.taken += 1;
            Place(self)
        })
    }

    /// Whether a place is free now.
    pub(crate) fn has_place(&self) -> bool {
        self.state().has_place()
    }

    /// Gives back the place of a connection that has opened, if it holds one.
    pub(crate) fn opened(&self, connection: Handle) {
        self.state().give_back(connection);
    }

    /// Gives back the place of a connection that was closed, if it holds one, and forgets a listener
    /// that was.
    pub(crate) fn closed(&self, handle: Handle) {
        let mut state = self.state();
        state.listeners.remove(&handle.0);
        state.give_back(handle);
    }

    /// Runs until [`Pending::stop`]: calls `close` with each connection whose deadline has passed.
    /// The place is given back after it, and `close` runs under the lock that `netOpened` takes, so
    /// that a connection is either opened or closed at its deadline, never both.
    pub(crate) fn run(&self, close: impl Fn(Handle)) {
        let mut state = self.state();
        while !state.stopping {
            state = match state.held.front().copied() {
                None => self
                    .changed
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner),
                Some((connection, deadline)) => {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        close(connection);
                        state.held.pop_front();
                        continue;
                    }
                    self.changed
                        .wait_timeout(state, left)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                }
            };
        }
    }

    /// Ends [`Pending::run`].
    pub(crate) fn stop(&self) {
        self.state().stopping = true;
        self.changed.notify_all();
    }
}

impl State {
    fn give_back(&mut self, connection: Handle) {
        if let Some(index) = self.held.iter().position(|(held, _)| *held == connection) {
            self.held.remove(index);
        }
    }

    fn has_place(&self) -> bool {
        self.rule
            .is_some_and(|rule| self.held.len() + self.taken < rule.places)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    fn rule(places: usize, millis: u64) -> PendingRule {
        PendingRule::new(places, Duration::from_millis(millis)).unwrap()
    }

    #[test]
    fn a_rule_has_bounds() {
        assert!(PendingRule::new(0, Duration::from_secs(1)).is_err());
        assert!(PendingRule::new(MAX_PENDING_PLACES + 1, Duration::from_secs(1)).is_err());
        assert!(PendingRule::new(1, Duration::ZERO).is_err());
        assert!(PendingRule::new(1, MAX_PENDING_DEADLINE + Duration::from_millis(1)).is_err());
        assert!(PendingRule::new(MAX_PENDING_PLACES, MAX_PENDING_DEADLINE).is_ok());
    }

    #[test]
    fn places_are_counted_over_accepts_and_connections_and_given_back() {
        let pending = Pending::default();
        assert!(!pending.has_place(), "no rule, no place");
        pending.join(Handle(1), rule(2, 60_000)).unwrap();
        let first = pending.place().unwrap();
        let second = pending.place().unwrap();
        assert!(pending.place().is_none());
        // An accept that found no connection gives its place back.
        drop(second);
        let second = pending.place().unwrap();
        first.hold(Handle(7), Instant::now());
        second.hold(Handle(8), Instant::now());
        assert!(!pending.has_place());
        pending.closed(Handle(9));
        assert!(!pending.has_place());
        pending.closed(Handle(7));
        pending.closed(Handle(7));
        assert!(pending.has_place());
        let third = pending.place().unwrap();
        assert!(pending.place().is_none());
        drop(third);
    }

    #[test]
    fn one_rule_stands_while_it_is_used() {
        let pending = Pending::default();
        pending.join(Handle(1), rule(2, 1_000)).unwrap();
        pending.join(Handle(2), rule(2, 1_000)).unwrap();
        assert!(pending.join(Handle(3), rule(3, 1_000)).is_err());
        // A listener is none of the connections that open.
        pending.opened(Handle(1));
        pending.opened(Handle(2));
        assert!(pending.join(Handle(3), rule(3, 1_000)).is_err());
        pending.place().unwrap().hold(Handle(7), Instant::now());
        pending.closed(Handle(1));
        pending.closed(Handle(2));
        assert!(pending.join(Handle(3), rule(3, 1_000)).is_err());
        pending.closed(Handle(7));
        pending.join(Handle(3), rule(3, 1_000)).unwrap();
    }

    #[test]
    fn a_connection_is_closed_at_its_deadline_and_not_once_it_opened() {
        let pending = Pending::default();
        pending.join(Handle(1), rule(3, 40)).unwrap();
        let closed = Mutex::new(Vec::new());
        thread::scope(|scope| {
            scope.spawn(|| pending.run(|handle| closed.lock().unwrap().push(handle)));
            let started = Instant::now();
            for handle in 7..10 {
                pending.place().unwrap().hold(Handle(handle), started);
            }
            pending.opened(Handle(8));
            while !pending.state().held.is_empty() {
                assert!(started.elapsed() < Duration::from_secs(5));
                thread::sleep(Duration::from_millis(1));
            }
            assert!(started.elapsed() >= Duration::from_millis(40));
            pending.stop();
        });
        assert_eq!(*closed.lock().unwrap(), [Handle(7), Handle(9)]);
    }
}
