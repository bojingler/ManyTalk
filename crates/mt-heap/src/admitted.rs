//! **What a verdict has admitted, until this worker may stop** (builds with debug assertions; ADR-018's
//! amendment "what a verdict rests on once the lock is released", point 2). A loan over an object of a
//! shared region, or over the cells of a shared storage, appears in a stop of the world. So a verdict on
//! such an object says nothing any more once its worker may have stopped, and a primitive has to ask
//! again before it reads or writes the object.
//!
//! The worker's handle lists the objects that were admitted since, and forgets them at every call that
//! *may* reach a safepoint, whether it does or not: an allocation, a stop, a managed wait. A trusted
//! access to a shared object that is not listed is a defect, which the accessor reports
//! (`mt_authority::barrier`), in any run that passes there: with one worker, with nothing lent, without a
//! collection. A build without debug assertions has neither the list nor the question.
//!
//! **It guards the trusted accessors of shared objects and the cells of a shared storage, and nothing
//! else.** Not by it: a write of an object's header, such as the completion of a value; the
//! interpreter's own access to the slots of a receiver, which asks and accesses in one step; and the plain
//! trusted loads, which are for the runtime's own objects and must not be used for a program's.
//!
//! An object that was allocated since is listed too: nobody else has it yet, or could have lent it.

#[cfg(debug_assertions)]
use std::{cell::RefCell, collections::HashMap};

use mt_core::Oop;

use crate::Heap;

/// The objects, each with whether it may be written too.
#[cfg(debug_assertions)]
#[derive(Debug, Default)]
pub(crate) struct Admitted(RefCell<HashMap<Oop, bool>>, u64);

#[cfg(debug_assertions)]
thread_local! {
    /// How many [`NoStop`]s this thread has.
    static NO_STOP: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// While it lives, this worker reaches no point at which it may stop: it holds a lock that another may wait
/// for, who would then never stop. Builds with debug assertions check it.
#[must_use]
#[derive(Debug)]
pub struct NoStop(());

impl Drop for NoStop {
    fn drop(&mut self) {
        #[cfg(debug_assertions)]
        NO_STOP.set(NO_STOP.get() - 1);
    }
}

impl Heap {
    /// From here on this worker does not stop, until what this answers is dropped.
    #[inline(always)]
    pub fn no_stop(&self) -> NoStop {
        #[cfg(debug_assertions)]
        NO_STOP.set(NO_STOP.get() + 1);
        NoStop(())
    }

    /// This worker goes on with another process, or the same one after others: what was admitted before is no
    /// verdict on it.
    #[inline(always)]
    pub fn another_runs(&mut self) {
        self.may_stop();
    }

    /// Notes that a verdict has admitted this worker's process to `object`, to write it as well where
    /// `write`.
    #[inline]
    pub fn note_admitted(&self, object: Oop, write: bool) {
        #[cfg(debug_assertions)]
        {
            *self.admitted.0.borrow_mut().entry(object).or_default() |= write;
        }
        #[cfg(not(debug_assertions))]
        let _ = (object, write);
    }

    /// Whether `object` was admitted since this worker might have stopped last, to be written where
    /// `write`. Without debug assertions nobody knows, and it is so.
    #[inline]
    pub fn is_admitted(&self, object: Oop, write: bool) -> bool {
        #[cfg(debug_assertions)]
        return (self.admitted.0.borrow().get(&object)).is_some_and(|&written| written || !write);
        #[cfg(not(debug_assertions))]
        {
            let _ = (object, write);
            true
        }
    }

    /// This worker may stop here, or have stopped: whatever was admitted has to be asked for again.
    #[inline(always)]
    pub(crate) fn may_stop(&mut self) {
        #[cfg(debug_assertions)]
        {
            assert_eq!(
                NO_STOP.get(),
                0,
                "a point to stop at under a lock (Heap::no_stop)"
            );
            self.admitted.0.get_mut().clear();
            self.admitted.1 += 1;
        }
    }

    /// How often this worker might have stopped so far. Between two stops no loan appears.
    #[cfg(debug_assertions)]
    pub fn possible_stops(&self) -> u64 {
        self.admitted.1
    }
}
