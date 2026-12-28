//! Builds with debug assertions, for the tests: a process held at one point where its worker may stop,
//! until a stop of another worker has done what the test waits for, such as beginning a loan. Between a
//! verdict and the access that goes by it lies no such point (ADR-018's amendment "what a verdict rests on
//! once the lock is released", point 2); a primitive that allocates or stops the world in between asks
//! again, and a test of that needs the loan to begin just there, and not by luck.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use mt_heap::{Heap, Roots};
use mt_process::Process;

use crate::{Interpreter, lock};

/// Where a process may be held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Point {
    /// Before it allocates an object with so many indexed slots or bytes.
    Allocation(usize),
    /// Before it stops the world.
    Stop,
    /// After it has validated the arguments of a message to an actor, before the message is made.
    Message,
}

/// Asked again and again at every such point, of every process: whether this one is held here.
pub type Holds = Box<dyn FnMut(&Interpreter, &mut Heap, &Process, Point) -> bool + Send>;

/// What a test has set for the world.
#[derive(Default)]
pub(crate) struct Held {
    armed: AtomicBool,
    holds: Mutex<Option<Holds>>,
}

impl Interpreter {
    /// Holds the processes of this world where `holds` says so, on whichever worker they run; `None` for
    /// nowhere.
    pub fn hold_processes(&self, holds: Option<Holds>) {
        let held = &self.world.held;
        held.armed.store(holds.is_some(), Ordering::Release);
        *lock(&held.holds) = holds;
    }

    /// How many roots lie on this worker's stack for the primitives.
    pub fn roots_on_the_stack(&self) -> usize {
        self.scratch.len()
    }

    /// `process` is at `point`: it stays there, answering the stops of the other workers, as long as it is
    /// held.
    pub(crate) fn held_at(&mut self, heap: &mut Heap, process: &mut Process, point: Point) {
        if !self.world.held.armed.load(Ordering::Acquire) {
            return;
        }
        loop {
            let world = std::sync::Arc::clone(&self.world);
            let held = (lock(&world.held.holds).as_mut())
                .is_some_and(|holds| holds(self, heap, process, point));
            if !held {
                return;
            }
            process.authority.flush();
            let mut roots: [&mut dyn Roots; 2] = [process, self];
            heap.safepoint(&mut roots);
            std::thread::yield_now();
        }
    }
}
