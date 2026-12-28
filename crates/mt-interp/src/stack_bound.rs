//! The bound of a process's two stacks, the frames and the values (ADR-003's amendment "the bound of a
//! process's stacks"; §27.6.1): a recursion without an end is an ordinary failure of its process.
//!
//! **Where it is asked.** Once for each quantum, before it ([`Interpreter::run_for`]), and only of a process
//! that has a large stack ([`mt_process::Process::has_large_stacks`]). No push and no send asks anything.
//! Between two of these looks the stacks grow by what a quantum pushes, and a push that needs more than the
//! room that was secured for the quantum ends it (`mt_heap::ATTN_STACK`).
//!
//! **What happens.** Over the bound the runtime signals `ResourceExhausted` in the process, between two of
//! its instructions. A handler finds it like any other exception, and `ensure:` blocks run. They have room of
//! their own above the bound, an eighth of it. A process that uses this up too ends as failed, by the way of
//! one that has found the heap full. When the stacks are within the bound again, the next recursion is
//! signalled like the first.

use mt_core::layout::well_known_classes;
use mt_heap::Heap;
use mt_process::{FaultCompletion, Process, ProcessState};

use crate::level0_chain::ChainResolution;
use crate::{Interpreter, Step, VmError};

/// The least room above the bound: what a quantum under the JIT pushes, several times. The eighth of a
/// bound that a test or a small heap sets would be less.
const LEAST_ROOM: usize = 4 << 20;

/// The room above the bound `bound` for what the signal runs.
fn room(bound: usize) -> usize {
    (bound / 8).max(LEAST_ROOM)
}

impl Interpreter {
    /// Asks whether the stacks of `process` are within their bound, and secures their room for the next
    /// `budget` steps, or makes them fewer. `None` for a process that goes on, with the signal's frames on
    /// top where it has one. Otherwise how its run ends: [`VmError::StackExhausted`], or a wait of Level 0.
    #[cold]
    #[inline(never)]
    pub(crate) fn poll_stacks(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        budget: &mut u32,
    ) -> Option<Step> {
        let bound = self.world.stack_bound();
        let bytes = process.stack_bytes();
        let within = bytes <= bound;
        // Signalled before, and now below where that was.
        if within && bytes.saturating_add(room(bound)) < process.stack_end {
            process.stack_end = 0;
        }
        // Where the process ends. Before a signal the room is there twice: a waiting or unwinding process,
        // whose top frame is native, cannot be signalled now and is asked again after the quantum.
        let end = match process.stack_end {
            0 => bound.saturating_add(2 * room(bound)),
            end => end,
        };
        let steps = if bytes <= end {
            process.secure_stacks(*budget, end)
        } else {
            0
        };
        if within && steps == *budget {
            return None;
        }
        let interrupts = process.stack_end == 0
            && process.state == ProcessState::Runnable
            && process.frames.last().is_some_and(|top| !top.is_native());
        if !interrupts {
            if steps == 0 {
                return self.stack_exhausted(heap, process);
            }
            *budget = steps;
            return None;
        }
        if let Some(step) = self.settle_level0_for_stacks(heap, process) {
            return match step {
                Step::Continue | Step::ModeSwitch => None,
                parked => Some(parked),
            };
        }
        process.stack_end = bytes.max(bound).saturating_add(room(bound));
        *budget = process.secure_stacks(*budget, process.stack_end);
        if *budget == 0 {
            return self.stack_exhausted(heap, process);
        }
        let frames = process.frames.len();
        let message = if within {
            format!(
                "{frames} nested calls are open, their stack takes {} MB, and the system gives it no more \
                 memory. Is the recursion endless?",
                bytes >> 20
            )
        } else {
            format!(
                "{frames} nested calls are open, and the stack of a process ends at {} MB. Is the recursion \
                 endless?",
                bound >> 20
            )
        };
        // The exception is not resumable; were it resumed, the process would go on at its next instruction.
        match self.signal_well_known(
            heap,
            process,
            well_known_classes::RESOURCE_EXHAUSTED,
            &message,
            FaultCompletion::Discard,
        ) {
            Step::Continue | Step::ModeSwitch => None,
            step => Some(step),
        }
    }

    /// How a process ends that has used up the room above the bound as well. `None` where Level 0 takes the
    /// process back to a live send instead, as from any other error (ADR-022 C.8).
    fn stack_exhausted(&mut self, heap: &mut Heap, process: &mut Process) -> Option<Step> {
        let error = Step::Error(VmError::StackExhausted {
            frames: process.frames.len(),
            bytes: process.stack_bytes(),
        });
        match self.level0_past_error(heap, process, error) {
            Step::ModeSwitch => None,
            error => Some(error),
        }
    }

    /// Brings Level 0 to an end before a signal, as an accepted cancellation does (ADR-022 C.8; ADR-028
    /// B.7): a live attempt takes the process back to its send, an open chain is resolved. `None` where
    /// there is neither. Otherwise how the run goes on, and the stacks are asked again after it.
    fn settle_level0_for_stacks(&mut self, heap: &mut Heap, process: &mut Process) -> Option<Step> {
        if Self::level0_error_goes_back(process) {
            return Some(self.level0_past_error(
                heap,
                process,
                Step::Error(VmError::StackExhausted {
                    frames: process.frames.len(),
                    bytes: process.stack_bytes(),
                }),
            ));
        }
        if !process.level0_chain_open() {
            return None;
        }
        Some(match self.level0_chain_resolve(heap, process) {
            ChainResolution::Closed | ChainResolution::Again | ChainResolution::Recovered => {
                Step::ModeSwitch
            }
            ChainResolution::Wait(slot) => self.level0_park(process, slot),
            ChainResolution::Hold(id) => self.level0_park_checkpoint(process, id),
        })
    }
}
