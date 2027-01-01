//! The bound of a process's two stacks, the frames and the values (ADR-003's amendment "the bound of a
//! process's stacks"; §27.6.1): a recursion without an end is an ordinary failure of its process.
//!
//! **Where it is asked.** Once for each quantum, before it ([`Interpreter::run_for`]), and only of a process
//! that has a large stack ([`mt_process::Process::has_large_stacks`]). No push and no send asks anything.
//! Between two of these looks the stacks grow by what a quantum pushes, and a push that needs more than the
//! room that was secured for the quantum ends it (`mt_heap::ATTN_STACK`).
//!
//! **What happens.** Over the bound the runtime signals `ResourceExhausted` in the process. A handler finds
//! it like any other exception, and `ensure:` blocks run. They have room of their own above the bound, an
//! eighth of it. A process that uses this up too ends as failed, by the way of one that has found the heap
//! full. When the stacks are within the bound again, the next recursion is signalled like the first.
//!
//! **Where the signal comes.** Only where a cancellation could be accepted (§8.2, §8.3): at a send or a
//! backward jump, before its effect, and not while cancellation is masked. So a cleanup runs whole, and what
//! the library has written against a cancellation holds against this signal too. A process that is elsewhere
//! goes on in the room above the bound, step by step and asked after each, so that the first such place is
//! found. Nothing is noted for it: with the stacks within the bound again there is no signal. A recursion
//! within a cleanup has to end as well: where the room is used up it is signalled in spite of the mask, and
//! has as much room again for that.

use mt_bytecode::Instruction;
use mt_core::layout::well_known_classes;
use mt_heap::Heap;
use mt_process::{FaultCompletion, Marker, Process, ProcessState};

use crate::level0_chain::ChainResolution;
use crate::{Interpreter, Step, VmError};

/// The least room above the bound: what a quantum under the JIT pushes, several times. The eighth of a
/// bound that a test or a small heap sets would be less.
const LEAST_ROOM: usize = 4 << 20;

/// The steps of the longest quantum that an executor gives: the scheduler's, scaled for compiled code. A large
/// stack gets room for no more than these ahead. A longer quantum, which only a host can ask for, ends after
/// them, so that the stacks are asked again. Room for all of it would be 640 GiB for 2^32 steps. Some systems
/// reserve that, others count it as memory in use or refuse it, and a refusal passes for the end of the memory.
const LONGEST_QUANTUM: u32 = crate::jit::JIT_QUANTUM_SCALE * mt_sched::DEFAULT_QUANTUM;

/// The room above the bound `bound` for what the signal runs.
fn room(bound: usize) -> usize {
    (bound / 8).max(LEAST_ROOM)
}

/// What a process with a large stack does next.
enum Asked {
    /// It runs, with the signal's frames on top where it has one.
    Runs,
    /// It is over the bound, and the signal cannot come here: one step, and it is asked again.
    Waits,
    /// Its run ends: [`VmError::StackExhausted`], or a wait of Level 0.
    Ends(Step),
}

impl Interpreter {
    /// Before a quantum of `budget` steps: asks whether the stacks of `process` are within their bound, and
    /// secures their room for the quantum. It makes the quantum shorter for want of room, and where it is
    /// longer than any that an executor gives. `None` where the quantum runs. Otherwise how it has ended.
    ///
    /// A process that is over the bound where no signal may come takes the quantum step by step here, until
    /// one may or the stacks are within the bound. A question for each quantum alone could meet the same
    /// cleanup every time, in a recursion whose levels have as many steps as a quantum.
    #[cold]
    #[inline(never)]
    pub(crate) fn poll_stacks(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        budget: &mut u32,
    ) -> Option<Step> {
        *budget = (*budget).min(LONGEST_QUANTUM);
        match self.ask_stacks(heap, process, budget) {
            Asked::Runs => return None,
            Asked::Ends(step) => return Some(step),
            Asked::Waits => {}
        }
        if let Some(step) = self.begin_quantum(heap, process) {
            return Some(step);
        }
        heap.with_growth_alarm(|heap| {
            loop {
                // Each step goes the way of a quantum, with all that the process's mode does around one: its
                // local domain attached, the bounds of Level 0 asked. Compiled code goes on to its next poll,
                // which is the next place where a signal could come.
                let before = process.steps;
                self.budget_spent = false;
                match self.run_modes(heap, process, &mut 1) {
                    // A yield that a send has asked for, which its next step would perform.
                    Step::Yield if self.budget_spent => {
                        if std::mem::take(&mut self.yield_requested) {
                            return Some(Step::Yield);
                        }
                    }
                    // Any other yield is performed, that of a stop too.
                    step => return Some(step),
                }
                let taken = process.steps.saturating_sub(before).max(1);
                *budget = u32::try_from(taken).map_or(0, |taken| budget.saturating_sub(taken));
                if *budget == 0 {
                    return Some(Step::Yield);
                }
                match self.ask_stacks(heap, process, budget) {
                    Asked::Runs => return None,
                    Asked::Ends(step) => return Some(step),
                    Asked::Waits => {}
                }
            }
        })
    }

    /// One question of [`poll_stacks`](Self::poll_stacks), and the signal where it may come.
    fn ask_stacks(&mut self, heap: &mut Heap, process: &mut Process, budget: &mut u32) -> Asked {
        let bound = self.world.stack_bound();
        let bytes = process.stack_bytes();
        let within = bytes <= bound;
        // Signalled before, and now below where that was.
        if within && bytes.saturating_add(room(bound)) < process.stack_end {
            process.stack_end = 0;
        }
        // Where the process ends. Before a signal the room is there twice: one for a process that is waiting,
        // unwinding or in a cleanup, where no signal comes, and one for the signal and what it runs.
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
            return Asked::Runs;
        }
        // Once signalled it has the room up to its end.
        if process.stack_end != 0 || process.state != ProcessState::Runnable {
            if steps == 0 {
                return self.stack_exhausted(heap, process);
            }
            *budget = steps;
            return Asked::Runs;
        }
        // Or the system refuses most of what the quantum needs, and there will be no more room than this.
        let last = bytes > bound.saturating_add(room(bound)) || steps < *budget / 4;
        let may_come = match process.frames.last() {
            Some(top) if !top.is_native() && (last || !process.cancel.is_masked()) => {
                // Without room for a step it comes wherever the process is. Else at a place of its own, and
                // not on top of an `ensure:` whose cleanup block is yet to begin, which only the last resort
                // meets: that cleanup would never run.
                steps == 0
                    || (top.marker != Marker::MaskedCleanup
                        && self.at_cancellation_point(heap, process))
            }
            _ => false,
        };
        if !may_come {
            return match steps {
                0 => self.stack_exhausted(heap, process),
                _ => Asked::Waits,
            };
        }
        if let Some(step) = self.settle_level0_for_stacks(heap, process) {
            return match step {
                Step::Continue | Step::ModeSwitch => Asked::Runs,
                parked => Asked::Ends(parked),
            };
        }
        process.stack_end = bytes.max(bound).saturating_add(room(bound));
        process.gives_storage_back = true;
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
            Step::Continue | Step::ModeSwitch => Asked::Runs,
            step => Asked::Ends(step),
        }
    }

    /// Whether the next instruction of `process` accepts a cancellation before its effect, where none is
    /// masked (§8.2).
    fn at_cancellation_point(&mut self, heap: &Heap, process: &Process) -> bool {
        let Some(top) = process.frames.last() else {
            return false;
        };
        self.code_places
            .fetch(heap, top.bytecodes)
            .is_ok_and(|code| {
                Instruction::decode(code, top.pc as usize)
                    .is_ok_and(|(instruction, _)| instruction.is_safepoint())
            })
    }

    /// How a process ends that has used up the room above the bound as well. It runs on where Level 0 takes
    /// it back to a live send instead, as from any other error (ADR-022 C.8). An attempt's shell has none of
    /// its own: it ends, and the attempts of its owner are not its.
    fn stack_exhausted(&mut self, heap: &mut Heap, process: &mut Process) -> Asked {
        let error = Step::Error(VmError::StackExhausted {
            frames: process.frames.len(),
            bytes: process.stack_bytes(),
        });
        if process.kind.is_shell() {
            return Asked::Ends(error);
        }
        match self.level0_past_error(heap, process, error) {
            Step::ModeSwitch => Asked::Runs,
            error => Asked::Ends(error),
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
