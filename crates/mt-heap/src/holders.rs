//! What a holder of references holds in the established execution (§4.12.4), told apart from what only the
//! runtime keeps. The collector visits everything ([`Roots::trace`]); a transfer that has to know whether somebody
//! holds an object asks here ([`Roots::held`], `mt_interp::unit_members`).

use mt_core::{Oop, ScopeIdx};

use crate::clean_stop::stopped;
use crate::{Roots, WorldStop};

/// Something that a holder holds ([`Roots::held`]). An oop may be null.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// This object.
    Object(Oop),
    /// The `Context` of an activation that runs: its receiver and its variables. Any other context holds
    /// nothing (§28.1).
    Activation(Oop),
    /// What the activation of a block has captured.
    Environment {
        /// The closure, which tells what that is. Null or something else in the body of a child or of a safe
        /// callable, and then it is all of `outer` and of the contexts around it.
        closure: Oop,
        /// The context that the block was made in.
        outer: Oop,
    },
    /// Something in an operation under way, or of a holder that doesn't say more. If it is a `Context`, it
    /// counts as one of an activation that runs.
    Any(Oop),
    /// The published contents `old` of slot `slot` of `object`, which an open attempt has displaced. A nested
    /// attempt displaces what the one around it has written, so the contents of the lowest `attempt` count, and
    /// of one attempt the first.
    Displaced {
        /// The object written.
        object: Oop,
        /// Its slot.
        slot: usize,
        /// What the slot held before.
        old: Oop,
        /// The attempt's id.
        attempt: u64,
    },
    /// An open transaction has begun this structured operation. So nothing is established that the operation's record
    /// has, and it holds nothing.
    Tentative(ScopeIdx),
}

/// What an attempt may reach, asked of whoever decides ([`Roots::recall`]): an object, or what a slot of it
/// holds now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reached {
    /// The object.
    Object(Oop),
    /// The present contents of this slot.
    Slot(Oop, usize),
    /// What the record of this structured operation has: its callback and the results so far, say.
    Operation(ScopeIdx),
}

impl WorldStop<'_> {
    /// Hands `see` what every other worker has lent for this stop: the process that it runs and its
    /// interpreter, as a rule.
    pub fn each_lent(&self, see: &mut dyn FnMut(&mut dyn Roots)) {
        for slot in stopped(&self.slots, &self.others) {
            slot.with_lent(see);
        }
    }
}
