//! Broader Level 0's chain of segments (ADR-028 B–E, I.1, I.2, I.5, B.7, J.1–J.3, R.2, R.3;
//! specification stage 8, §23, §24's conservative form, §26; slice WS-L2.1), beside restricted
//! Level 0's [`crate::level0`]: what `--level0=broad` adds to a continuation while its speculative
//! attempts run.
//!
//! # The chain (B)
//!
//! Under `--level0=broad` the continuation no longer stops at a store while it has live attempts:
//! it runs on as a **chain of segments**, one per live attempt, segment *k* the continuation from
//! slot *k*'s issue to the next issue of the process. The chain's logs live in one
//! [`mt_process::Attempt`] of kind [`AttemptKind::Level0Chain`] held in `Process.attempt` while the
//! chain is open — `Process.txn` stays `None`, the process is in no transaction (§22.1) —, each
//! segment one [`Layer`] of it: its marks in the logs, a fresh label for its allocations, the
//! issuing frame as its boundary (`Interpreter::level0_chain_push`, B.2–B.3). The record comes
//! from the process's spare (`Process.level0_spare`) after its first chain. The interpreter runs
//! a process with an open chain in the [`crate::transactions::Level0Chain`] mode (B.5): owned
//! stores in place under the undo log, logged in the innermost segment's range unless the innermost
//! segment allocated the object (C.1); shared reads through `Tx::read`, shared writes buffered
//! through `Tx::write` (C.2); the barriers of I.1 resolve the chain first and then run in the
//! `Level0` mode as ordinary execution.
//!
//! Only the innermost segment's label is open on the worker (`Interpreter::attach_attempt`): an
//! older segment allocates nothing more, so its release or recovery decides a label no worker has
//! open. A candidate send under an open chain refuses an operand an unreleased segment allocated
//! (`Interpreter::level0_chain_admits`), so that no helper's shell ever holds a reference into a
//! label a recovery discards.
//!
//! # The resolution (D.1)
//!
//! An observation, a barrier, a full log or B.7's bound resolves **every live slot in issue order**
//! (`Interpreter::level0_chain_resolve`): the whole-chain validation first (`#level0Validated`;
//! D.2: validation is not publication), then per slot — an attempt without an outcome waited for or
//! helped as M8 does; a `Done` one accepted (`#level0Accepted`, its result substituted, the slot
//! held `Resolved`) and its segment **released** (`Interpreter::level0_chain_release`: the TM's
//! `Tx::release_level0` over the segment's ranges, its label relabelled into committed state,
//! `#level0Published`); a dropped callee, a failed release, or the segment the validation found
//! stale **recovers** the segment (`Interpreter::level0_chain_recover`, D.4: its undo entries
//! replayed, its logs truncated, the labels of it and every later segment discarded, every later
//! slot dropped, the continuation restored at slot *k*'s rewind point — the send executing inline
//! for a dropped callee, after it with the accepted result standing otherwise —,
//! `#level0Recovered`). A resolution that has released every segment or recovered one closes the
//! chain (B.3): the logs cleared, the record back to the spare, the frontier reset. The released
//! segments are the process's irrevocable prefix (D.5): a recovery selects an unreleased slot's
//! checkpoint only, so no released write is retracted or repeated.
//!
//! # Coordination and progress (E, B.7, J)
//!
//! Every release locks its segment's write locations and validates its reads under those locks at
//! one linearization point (E.1). A chain holding a buffered write is resolved at the end of its
//! owner's pick, and any chain once it has been open for four times
//! [`crate::level0::LEVEL0_CHAIN_STEPS`] steps (B.7; `Interpreter::level0_end_of_pick`); a
//! recovered segment re-executes inline, so every resolution advances the frontier or reaches the
//! reference outcome of an inline re-execution (J.1).
//!
//! # The mandatory resources and row 6 of §27.6.10 (F; slice WS-L2.4)
//!
//! §23.7.7's mandatory resources are secured before the effect each serves, so that the runtime
//! never publishes an effect whose continuation it cannot preserve (F.1): the segment's label, at
//! the chain's opening the record (the process's spare), the layer's room and the slot's rewind
//! point before the issue (`Interpreter::level0_chain_secure`: what cannot be had makes the send
//! inline), and every log entry before its access — the undo log's before an owned store, the redo
//! buffer's and its index's before a shared write, the read set's inside `Tx::read` (ADR-020 F.6)
//! —, an entry that cannot be had making the access a barrier, as the cap
//! [`crate::level0::LEVEL0_CHAIN_ENTRIES`] does (B.4). A release allocates nothing (D.3).
//!
//! In the fault-injection build the governor's point `afterLevel0EffectPublished` is consulted
//! right after every release while a governor is installed (F.2; `X-27.6.10-06`): the admission
//! class stands for the failure of the chain's next bookkeeping request after the published
//! effect, and the progress-capable non-speculative path follows — every unreleased segment
//! recovered from the frontier (cause `RecoverCause::Exhausted`, `recoveredByExhaustion`),
//! candidacy suppressed until the frame that issued the frontier's slot returns, the suffix
//! re-executed inline; the released write stands, published once, and no failure reaches the
//! program. The application class fails the continuation's next application allocation instead
//! (`Interpreter::alloc`), which signals `ResourceExhausted` at its position after the published
//! prefix, nothing retracted.
//!
//! Every counter is an implementation observation outside the refinement guarantee (§21.6, §31).

use std::sync::Arc;

use mt_authority::ModeFault;
use mt_authority::tm::{self, Conflict};
use mt_bytecode::Instruction;
use mt_core::{AllocationClass, AttemptId, CheckpointId, FaultOperation, InjectionPoint, Oop};
use mt_heap::Heap;
use mt_process::attempt::{ChunkRanges, EntryCheckpoint, LayerMarks};
use mt_process::{
    Attempt, AttemptKind, ChainMarks, DropCause, FrameKind, FrameRef, LEVEL0_SLOTS, Layer,
    Level0State, Level0Table, Marker, NativeKind, Process, ReExecuteWait, WaitReason,
};

use crate::level0::{
    DROPPED, LEVEL0_CHAIN_STEPS, LEVEL0_LIVE_STEPS, Level0Arrival, PUBLISHED, RECOVERED, RESOLVING,
    REWOUND, VALIDATED,
};
use crate::runtime::rt_bytes;
use crate::transactions::{replay_undo, tx};
use crate::{Interpreter, Step, VmError};

/// What a resolution of the chain found (ADR-028 D.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChainResolution {
    /// Every segment released and the chain closed (D.1 step 3): the observing operation runs
    /// again, in the `Level0` mode.
    Closed,
    /// A segment recovered and the chain closed (D.4): the continuation stands at a rewind point,
    /// and the observing operation is abandoned — reached again by the re-execution, if at all.
    Recovered,
    /// The slot's attempt has no outcome yet: the observing operation waits on
    /// `WaitReason::Level0` (C.5 of ADR-022), the executor helping an unclaimed attempt.
    Wait(u8),
    /// A checkpoint the resolution arrives at before an effect — `#level0Resolving`,
    /// `#level0Validated`, `#level0Accepted`, `#level0Dropped` — is held: the observing operation
    /// parks and executes again after the release, arriving there again.
    Hold(CheckpointId),
    /// `#level0Published`, after a release, is held (R.2): its checkpoint frame is pushed above
    /// the observing frame, and the observing operation executes again once the frame passes.
    Again,
}

/// Why a segment is recovered (ADR-028 D.4; R.1's counters).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RecoverCause {
    /// Another process's write met at a validation (`recoveredByInterference`).
    Interference,
    /// The segment's callee dropped (`recoveredByDrop`), with the drop's cause.
    Dropped(DropCause),
    /// The code epoch moved since the chain opened (`recoveredByEpoch`; C.3).
    Epoch,
    /// Authority changed under a buffered write (`recoveredByAuthority`; D.3 step 1).
    Authority,
    /// A cancellation or a termination (`recoveredByCancellation`; D.8).
    Cancelled,
    /// A barrier met inside a primitive's function after it stored, or after it answered with
    /// its receiver and arguments gone (the review of slice WS-L2.1, findings 1 and 3): the
    /// frontier's segment is recovered, so that the primitive re-executes inline over the state
    /// it found and never over its own stores (§23.7.3). R.1 names no cause for it: counted in
    /// `recovered` alone.
    Barrier,
    /// The chain's mandatory bookkeeping failed after a release (`recoveredByExhaustion`; F.1,
    /// F.2, §23.7.7; slice WS-L2.4): every unreleased segment is recovered from the frontier and
    /// re-executed inline with candidacy suppressed — the progress-capable non-speculative path;
    /// the released prefix stands, published once.
    Exhausted,
}

/// The chain mode's call of a primitive's function begins (ADR-028 B.5; the review's findings 1
/// and 3): the record's barrier flag cleared, its store count answered for
/// [`chain_call_stored`].
#[inline]
pub(crate) fn chain_call_begins(process: &mut Process) -> u32 {
    match process.attempt.as_deref_mut() {
        Some(chain) => {
            chain.chain.barrier = false;
            chain.chain.stores
        }
        None => 0,
    }
}

/// Whether the access refused one of the chain's accesses during the call (`ChainMarks::barrier`,
/// taken).
#[inline]
pub(crate) fn chain_call_flagged(process: &mut Process) -> bool {
    process
        .attempt
        .as_deref_mut()
        .is_some_and(|chain| std::mem::take(&mut chain.chain.barrier))
}

/// Whether the chain stored since its call began with the store count `before`.
#[inline]
pub(crate) fn chain_call_stored(process: &Process, before: u32) -> bool {
    process
        .attempt
        .as_deref()
        .is_some_and(|chain| chain.chain.stores != before)
}

/// One relaxed increment (the session's counters, R.3).
#[inline]
fn bump(counter: &std::sync::atomic::AtomicU64, by: u64) {
    counter.fetch_add(by, std::sync::atomic::Ordering::Relaxed);
}

impl Interpreter {
    /// Whether the process's chain may hand its candidate send's receiver and `arity` arguments on
    /// the stack (from `base - 1`) to an attempt (ADR-028 B.2; slice WS-L2.1): none of them lies
    /// in a label of an unreleased segment, which a recovery may discard while the attempt still
    /// runs on a helper. An immediate always may.
    pub(crate) fn level0_chain_admits(
        &mut self,
        heap: &Heap,
        process: &mut Process,
        base: usize,
        arity: usize,
    ) -> bool {
        let Process { stack, attempt, .. } = process;
        let Some(chain) = attempt.as_deref_mut() else {
            return true;
        };
        stack[base - 1..base + arity]
            .iter()
            .all(|&oop| !oop.is_reference() || !chain.owns(heap, oop))
    }

    /// Opens segment *k* after slot `slot`'s issue (ADR-028 B.1–B.3): at the chain's opening
    /// (`record` the fresh id of the chain, its age) the record — the process's spare, or a new
    /// one — becomes `Process.attempt` with the read version sampled and the code epoch recorded;
    /// then a [`Layer`] with the logs' marks, the fresh `label` and the issuing frame as its
    /// boundary is pushed (the undo log's filter cleared, C.1), the read set's filter cleared
    /// (C.2), the slot told its layer's index, the previous segment's label closed on this
    /// worker and the new one opened. Answers whether the chain opened.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn level0_chain_push(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        table: &Level0Table,
        slot: u8,
        label: AttemptId,
        record: Option<AttemptId>,
        frame: FrameRef,
    ) -> bool {
        let worker = heap.worker();
        let opened = match record {
            Some(id) if !process.level0_chain_open() => {
                let mut chain = process.level0_spare.take().unwrap_or_else(|| {
                    Box::new(Attempt::new(
                        id,
                        FrameRef::default(),
                        0,
                        0,
                        0,
                        EntryCheckpoint::default(),
                    ))
                });
                chain.id = id;
                chain.age = id;
                chain.kind = AttemptKind::Level0Chain;
                chain.retries = 0;
                chain.boundary = frame;
                chain.rv = tm::read_version();
                chain.code_epoch = self.code_epoch();
                chain.chain = ChainMarks {
                    opened: process.steps,
                    quantum: process.steps,
                    ..ChainMarks::default()
                };
                process.attempt = Some(chain);
                true
            }
            _ => {
                self.detach_attempt(heap, process);
                false
            }
        };
        let Some(chain) = process.attempt.as_deref_mut() else {
            return false;
        };
        let marks: LayerMarks = chain.entry_marks();
        chain.push_layer(Layer {
            marks,
            label,
            chunks: ChunkRanges::new(),
            boundary: frame,
            // B.2: the per-process state a segment leaves unchanged (every primitive that changes
            // it is a barrier, I.1), its counts captured so that a recovery can assert them; the
            // vectors are not copied (slice WS-L2.1's departure: a copy per issue for an assertion).
            checkpoint: EntryCheckpoint {
                operand_height: process.stack.len(),
                mask_depth: process.cancel.mask_depth,
                handlers: process.handlers.len(),
                ..EntryCheckpoint::default()
            },
            reserved: Oop::NULL,
            spare: Oop::NULL,
        });
        chain.reads.clear_filter();
        let index = u8::try_from(chain.layers.len() - 1).unwrap_or(u8::MAX);
        table.with_issue(slot, |issue| issue.layer = index);
        heap.begin_nested_attempt(worker, label);
        bump(
            &self.world.level0_counters().worker(self.worker).segments,
            1,
        );
        opened
    }

    /// Whether the code epoch moved since the chain opened (ADR-028 B.5, C.3): a backward jump of
    /// the `Level0Chain` mode that finds it so resolves at once.
    #[inline]
    pub(crate) fn level0_chain_epoch_moved(&self, process: &Process) -> bool {
        process
            .attempt
            .as_deref()
            .is_some_and(|chain| chain.code_epoch != self.code_epoch())
    }

    /// A barrier of the chain met inside a primitive's function (ADR-028 B.5; slice WS-L2.1): a
    /// refusal meant for a transaction, a conflict, a retry. Inside the chain mode's call of a
    /// primitive the fault is noted ([`Interpreter::level0_chain_fault`]) and `Step::Continue`
    /// answered with nothing changed, for the send to resolve the chain and issue itself again;
    /// anywhere else it is a defect.
    pub(crate) fn level0_chain_barrier_in_primitive(
        &mut self,
        _heap: &mut Heap,
        _process: &mut Process,
    ) -> Step {
        if self.level0_chain_call {
            self.level0_chain_fault = true;
            return Step::Continue;
        }
        Step::Error(VmError::Layout(
            "a barrier of broader Level 0's chain outside the chain mode's call of a primitive (ADR-028 B.5)",
        ))
    }

    /// Adds what the chain's logs gained since the last count to the session's counters (R.1's
    /// `storesLogged`, `sharedReads`, `sharedWrites`), before a recovery truncates them or the
    /// close clears them.
    fn level0_chain_count(&self, process: &mut Process) {
        let Some(chain) = process.attempt.as_deref_mut() else {
            return;
        };
        let lengths = [chain.undo.len(), chain.reads.len(), chain.redo.len()]
            .map(|len| u32::try_from(len).unwrap_or(u32::MAX));
        let counters = self.world.level0_counters().worker(self.worker);
        let gained = |k: usize| u64::from(lengths[k].saturating_sub(chain.chain.counted[k]));
        bump(&counters.stores_logged, gained(0));
        bump(&counters.shared_reads, gained(1));
        bump(&counters.shared_writes, gained(2));
        chain.chain.counted = lengths;
    }

    /// The resolution of the process's chain (ADR-028 D.1; see the module documentation): the
    /// innermost segment's label closed on this worker first — a release or a recovery decides
    /// it, and nothing allocates for the chain until the resolution ends —, opened again when the
    /// chain is still open afterwards.
    pub(crate) fn level0_chain_resolve(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
    ) -> ChainResolution {
        self.detach_attempt(heap, process);
        let resolution = match process.level0.clone() {
            Some(table) => self.level0_chain_resolve_slots(heap, process, &table),
            None => {
                self.level0_chain_close(heap, process, None);
                ChainResolution::Closed
            }
        };
        if process.level0_chain_open() {
            self.attach_attempt(heap, process);
        }
        resolution
    }

    /// D.1's steps over `table`'s live slots (see [`level0_chain_resolve`](Self::level0_chain_resolve)).
    fn level0_chain_resolve_slots(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        table: &Arc<Level0Table>,
    ) -> ChainResolution {
        if table.live() == 0 {
            self.level0_chain_close(heap, process, Some(table));
            return ChainResolution::Closed;
        }
        // F.2 (slice WS-L2.4): an exhaustion injected after a release whose `#level0Published` a
        // script held is taken before anything else of the resolution's next execution.
        if process
            .attempt
            .as_deref_mut()
            .is_some_and(|chain| std::mem::take(&mut chain.chain.exhausted))
        {
            return self.level0_chain_exhausted(heap, process, table);
        }
        // ADR-022 N.2: "a hold parks it with the attempt untouched".
        if let Level0Arrival::Hold(id) = self.level0_arrive(heap, process, RESOLVING) {
            return ChainResolution::Hold(id);
        }
        // D.1 step 1, D.2: the whole chain validated, publishing nothing.
        let stale = self.level0_chain_validate(heap, process);
        if let Level0Arrival::Hold(id) = self.level0_arrive(heap, process, VALIDATED) {
            return ChainResolution::Hold(id);
        }
        let mut order = [0u8; LEVEL0_SLOTS];
        let n = table.live_slots_in_order(&mut order);
        for &slot in &order[..n] {
            if table.with_issue(slot, |issue| issue.abandoned) {
                self.level0_settle_abandoned(heap, table, slot);
                continue;
            }
            match table.state(slot) {
                Level0State::Done => {
                    let epoch = table.with_issue(slot, |issue| issue.code_epoch);
                    if epoch != self.code_epoch() {
                        // ADR-022 C.5: a stale result is a drop of cause `Epoch` — the segment
                        // recovered to the send, which executes inline.
                        if let Level0Arrival::Hold(id) = self.level0_arrive(heap, process, DROPPED)
                        {
                            return ChainResolution::Hold(id);
                        }
                        self.level0_discard_stale(heap, table, slot);
                        self.level0_count_drop(DropCause::Epoch, table, slot, heap);
                        self.level0_chain_recover(
                            heap,
                            process,
                            table,
                            slot,
                            RecoverCause::Dropped(DropCause::Epoch),
                            None,
                        );
                        return ChainResolution::Recovered;
                    }
                    if let Level0Arrival::Hold(id) =
                        self.level0_arrive(heap, process, crate::level0::ACCEPTED)
                    {
                        return ChainResolution::Hold(id);
                    }
                    let Some(result) = self.level0_accept_slot(heap, process, table, slot) else {
                        continue;
                    };
                    let layer = usize::from(table.with_issue(slot, |issue| issue.layer));
                    // D.1 step 2: the earliest segment the validation found stale recovers, its
                    // accepted result standing (D.4 step 5).
                    if let Some((at, cause)) = stale
                        && at <= layer
                    {
                        self.level0_chain_recover(heap, process, table, slot, cause, Some(result));
                        return ChainResolution::Recovered;
                    }
                    match self.level0_chain_release(heap, process, table, slot) {
                        Ok(()) => {
                            self.level0_chain_released(heap, process, table, slot);
                            // F.2 (slice WS-L2.4): the injection point, right after the release.
                            let exhausted = self.level0_chain_published(process, table)
                                && process.level0_chain_open();
                            // R.2: after the release, before the next slot's resolution; a hold
                            // there parks the owner under the checkpoint's frame (an injected
                            // exhaustion noted for the resolution's next execution).
                            if let Level0Arrival::Hold(_) =
                                self.level0_arrive(heap, process, PUBLISHED)
                            {
                                if exhausted && let Some(chain) = process.attempt.as_deref_mut() {
                                    chain.chain.exhausted = true;
                                }
                                self.level0_push_checkpoint(process, PUBLISHED);
                                return ChainResolution::Again;
                            }
                            if exhausted {
                                return self.level0_chain_exhausted(heap, process, table);
                            }
                        }
                        Err(cause) => {
                            self.level0_chain_recover(
                                heap,
                                process,
                                table,
                                slot,
                                cause,
                                Some(result),
                            );
                            return ChainResolution::Recovered;
                        }
                    }
                }
                Level0State::Dropped => {
                    if let Level0Arrival::Hold(id) = self.level0_arrive(heap, process, DROPPED) {
                        return ChainResolution::Hold(id);
                    }
                    let cause = table.cause(slot);
                    self.level0_count_drop(cause, table, slot, heap);
                    self.level0_chain_recover(
                        heap,
                        process,
                        table,
                        slot,
                        RecoverCause::Dropped(cause),
                        None,
                    );
                    return ChainResolution::Recovered;
                }
                Level0State::Issued
                | Level0State::Preempted
                | Level0State::Running
                | Level0State::Held => return ChainResolution::Wait(slot),
                Level0State::Free | Level0State::Resolved => {}
            }
        }
        self.level0_chain_close(heap, process, Some(table));
        ChainResolution::Closed
    }

    /// The step after slot `slot`'s segment was released (D.1 step 3, D.5): the slot freed, and
    /// the chain closed once every segment of it is released — also while an abandoned slot an
    /// earlier recovery left still runs on another worker and keeps the table's live count above
    /// zero (the review of slice WS-L2.1, finding 4: the continuation ran on in the chain mode
    /// after a held `#level0Published`, its shared writes buffered past every release) —, else
    /// the frontier advanced to the next unreleased segment's slot.
    pub(crate) fn level0_chain_released(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        table: &Level0Table,
        slot: u8,
    ) {
        table.free(slot);
        let every = process
            .attempt
            .as_deref()
            .is_none_or(|chain| usize::from(chain.chain.released) >= chain.layers.len());
        if every || table.live() == 0 {
            self.level0_chain_close(heap, process, Some(table));
        } else {
            // The first unreleased segment's slot (D.5): the earliest that is wanted.
            table.set_frontier(table.earliest().unwrap_or(0));
        }
    }

    /// A barrier met inside a primitive's function after it stored, or after it answered with
    /// its receiver and arguments gone (ADR-028 D.4; the review of slice WS-L2.1, findings 1 and
    /// 3): the frontier's segment — the earliest unreleased one — is recovered, with every later
    /// one, its slot accepted when it is `Done` in the current epoch (its result standing, D.4
    /// step 5), dropped otherwise with its send executed inline once. Nothing waits; the released
    /// prefix stays (D.5), and everything after it, the primitive included, re-executes inline in
    /// the `Level0` mode over the state the frontier found. Answers `Step::ModeSwitch`.
    pub(crate) fn level0_chain_recover_frontier(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
    ) -> Step {
        let Some(table) = process.level0.clone() else {
            debug_assert!(false, "an open chain has its table (ADR-028 B.2)");
            self.level0_chain_undo_unreleased(heap, process);
            self.level0_chain_close(heap, process, None);
            return Step::ModeSwitch;
        };
        self.detach_attempt(heap, process);
        self.level0_chain_recover_from_frontier(heap, process, &table, RecoverCause::Barrier);
        Step::ModeSwitch
    }

    /// The recovery of every unreleased segment from the frontier's (ADR-028 D.4, D.5), the
    /// innermost segment's label closed on this worker by the caller: the frontier's slot — the
    /// earliest unreleased segment's — accepted when it is `Done` in the current epoch (its result
    /// standing, D.4 step 5), dropped otherwise with its send executed inline once, every later
    /// segment recovered with it, the chain closed. For a barrier inside a primitive
    /// ([`level0_chain_recover_frontier`](Self::level0_chain_recover_frontier), cause `Barrier`)
    /// and for an exhaustion after a release (F.2, cause `Exhausted`). Answers the recovered
    /// slot's issuing frame, `None` when no unreleased segment's slot was found (then the
    /// unreleased stores are undone and the chain closed all the same, the review's N1).
    ///
    /// Unlike a resolution it does not wait for the frontier's attempt, which a worker may run on
    /// until the slot is freed. How that attempt ended is therefore asked once, by
    /// [`level0_chain_recover`](Self::level0_chain_recover).
    fn level0_chain_recover_from_frontier(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        table: &Arc<Level0Table>,
        cause: RecoverCause,
    ) -> Option<FrameRef> {
        let released = process
            .attempt
            .as_deref()
            .map_or(0, |chain| usize::from(chain.chain.released));
        let mut order = [0u8; LEVEL0_SLOTS];
        let n = table.live_slots_in_order(&mut order);
        let frontier = order[..n].iter().copied().find(|&slot| {
            !table.with_issue(slot, |issue| issue.abandoned)
                && usize::from(table.with_issue(slot, |issue| issue.layer)) == released
        });
        debug_assert!(
            frontier.is_some(),
            "an unreleased segment's slot is live until its release or recovery (ADR-028 D.5)"
        );
        let Some(slot) = frontier else {
            // The review's N1: never without the unreleased segments' stores undone.
            self.level0_chain_undo_unreleased(heap, process);
            self.level0_chain_close(heap, process, Some(table));
            return None;
        };
        let frame = table.with_issue(slot, |issue| issue.frame);
        let current = table.with_issue(slot, |issue| issue.code_epoch) == self.code_epoch();
        // Only `Done` is final here. A slot in any other state may still be dropped by the worker
        // that runs it, so the recovery counts that attempt's end where it frees the slot.
        let result = if table.state(slot) == Level0State::Done && current {
            self.level0_pass_chain(heap, process, crate::level0::ACCEPTED);
            self.level0_accept_slot(heap, process, table, slot)
        } else {
            None
        };
        self.level0_chain_recover(heap, process, table, slot, cause, result);
        Some(frame)
    }

    /// The injection point `afterLevel0EffectPublished` of the fault-injection build (ADR-028
    /// F.2; `InjectionPoint::AfterLevel0EffectPublished`, §27.6.10 row 6, `X-27.6.10-06`; slice
    /// WS-L2.4), consulted right after a segment's release, at `#level0Published`, while a
    /// governor is installed. A release allocates nothing (D.3), so the failure injected there
    /// stands for the chain's next mandatory bookkeeping request after a published effect — the
    /// next log entry's reservation, a later slot's snapshot (F.1, §23.7.7) —: with the admission
    /// class answered failed it answers `true`, and the caller takes the progress-capable path
    /// ([`level0_chain_exhausted`](Self::level0_chain_exhausted)). Otherwise it arms the
    /// application class's check for the process's next application allocation
    /// ([`level0_application_check`](Self::level0_application_check)), candidacy suppressed while
    /// it is armed. Without the cargo feature `fault-injection` it is a constant `false`.
    fn level0_chain_published(&self, process: &mut Process, table: &Level0Table) -> bool {
        if !mt_ledger::is_available() || !mt_ledger::has_governor() {
            return false;
        }
        if self
            .ledger
            .check(
                InjectionPoint::AfterLevel0EffectPublished,
                AllocationClass::Admission,
                FaultOperation::Any,
            )
            .is_err()
        {
            return true;
        }
        if table.arm_application_check() {
            process.level0_off = process.level0_off.saturating_add(1);
        }
        false
    }

    /// F.2's progress-capable non-speculative path after a release whose next bookkeeping
    /// request failed (ADR-028 F.1, F.2, J.3; §23.7.7, §27.6.10 row 6; slice WS-L2.4): every
    /// unreleased segment recovered to the earliest unreleased slot's rewind point (cause
    /// `Exhausted`, `recoveredByExhaustion`), its accepted result standing when its callee is
    /// done, and candidacy suppressed for the process until the frame that issued that slot
    /// returns — so the suffix re-executes inline, as ordinary execution, without a segment that
    /// would need the bookkeeping again. The released prefix is never retracted or repeated (D.5):
    /// its writes stay published once, and no failure reaches the program, which answers the
    /// reference execution's result. With no unreleased segment left the chain closed at the
    /// release and nothing is recovered.
    fn level0_chain_exhausted(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        table: &Arc<Level0Table>,
    ) -> ChainResolution {
        if !process.level0_chain_open() {
            return ChainResolution::Closed;
        }
        if let Some(frame) =
            self.level0_chain_recover_from_frontier(heap, process, table, RecoverCause::Exhausted)
            && table.set_exhaustion_frame(Some(frame)).is_none()
        {
            process.level0_off = process.level0_off.saturating_add(1);
        }
        ChainResolution::Recovered
    }

    /// Ends the candidacy suppression an exhaustion imposed (ADR-028 F.2; slice WS-L2.4) once the
    /// frame it names has returned: `Process.level0_off` lowered by the suppression's one count.
    /// Asked at the head of a send's candidacy while `level0_off` is not 0, out of line.
    #[cold]
    #[inline(never)]
    pub(crate) fn level0_chain_suppression_over(&self, process: &mut Process) {
        let ended = process.level0.as_deref().is_some_and(|table| {
            table
                .exhaustion_frame()
                .is_some_and(|frame| !process.is_live(frame))
                && table.set_exhaustion_frame(None).is_some()
        });
        if ended {
            process.level0_off = process.level0_off.saturating_sub(1);
        }
    }

    /// F.2's application class (ADR-028; the fault-injection build; slice WS-L2.4): an application
    /// allocation of `process` — its own, in ordinary execution, no chain open — while the check a
    /// release armed is pending takes it, lifts the candidacy suppression it imposed and asks the
    /// governor at `afterLevel0EffectPublished` for the application class. Answers whether the
    /// allocation must behave as an allocator failure, which the allocating primitive's send
    /// signals as the ordinary `ResourceExhausted` at its logical position — after the published
    /// prefix, retracting nothing. A shell's allocation, and one an open chain's segment makes,
    /// leave the check armed.
    #[cfg(feature = "fault-injection")]
    #[cold]
    #[inline(never)]
    pub(crate) fn level0_application_check(&self, process: &mut Process) -> bool {
        if process.kind.is_shell() || process.level0_chain_open() {
            return false;
        }
        if !process
            .level0
            .as_deref()
            .is_some_and(Level0Table::take_application_check)
        {
            return false;
        }
        process.level0_off = process.level0_off.saturating_sub(1);
        self.ledger
            .check(
                InjectionPoint::AfterLevel0EffectPublished,
                AllocationClass::Application,
                FaultOperation::Any,
            )
            .is_err()
    }

    /// F.1's mandatory resources of the segment slot `slot`'s issue opens (ADR-028 B.3, B.4,
    /// F.1; slices WS-L2.1, WS-L2.4), secured before anything is issued: the label's id and, at
    /// the chain's opening, the record's id; the record itself — the process's spare, made now
    /// when it has none (a `Box`, whose allocation Rust's standard library makes infallible: once
    /// per process, kept in the spare after its first chain) —; the layer's room in the record's
    /// layer stack; and the slot's rewind point — the issuing frame's temporaries and the operands
    /// from the receiver up, the send's `arity` arguments on the stack's top
    /// ([`Level0Table::reserve_snapshot`]). `None` when any cannot be had: the send runs inline
    /// (§23.7.7, J.3: speculation constrained, never a failure).
    pub(crate) fn level0_chain_secure(
        &mut self,
        process: &mut Process,
        table: &Level0Table,
        slot: u8,
        frame: usize,
        arity: usize,
    ) -> Option<(AttemptId, Option<AttemptId>)> {
        let label = self.world.next_attempt_id()?;
        let open = process.level0_chain_open();
        let record = if open {
            None
        } else {
            Some(self.world.next_attempt_id()?)
        };
        let height = process.stack.len() - arity - 1;
        let temps = height - process.frames[frame].base as usize;
        let chain = match record {
            None => process.attempt.as_deref_mut()?,
            Some(id) => process
                .level0_spare
                .get_or_insert_with(|| {
                    Box::new(Attempt::new(
                        id,
                        FrameRef::default(),
                        0,
                        0,
                        0,
                        EntryCheckpoint::default(),
                    ))
                })
                .as_mut(),
        };
        chain.layers.try_reserve(1).ok()?;
        table
            .reserve_snapshot(slot, temps, arity + 1)
            .then_some((label, record))
    }

    /// D.1 step 1's whole-chain validation (D.2; arriving at `#level0Validated` is the caller's):
    /// the code epoch against the chain's, and every unreleased segment's read entries after the
    /// chain's first buffered shared write against the current orecs, without a lock. Answers the
    /// earliest segment — its layer's index — that cannot be justified now, with the cause, or
    /// `None`. It publishes nothing and protects nothing (§23.7.1): each release validates again.
    fn level0_chain_validate(
        &self,
        heap: &Heap,
        process: &Process,
    ) -> Option<(usize, RecoverCause)> {
        let chain = process.attempt.as_deref()?;
        let released = usize::from(chain.chain.released);
        if chain.code_epoch != self.code_epoch() {
            return Some((released, RecoverCause::Epoch));
        }
        let first = chain.chain.first_write? as usize;
        let entries = chain.reads.entries();
        for j in released..chain.layers.len() {
            let from = (chain.layers[j].marks.reads as usize).max(first);
            let to = chain
                .layers
                .get(j + 1)
                .map_or(entries.len(), |next| next.marks.reads as usize);
            if from < to && !tm::revalidate(&self.authority, heap, [&entries[from..to]]) {
                return Some((j, RecoverCause::Interference));
            }
        }
        None
    }

    /// The release of slot `slot`'s segment (ADR-028 D.3; E): the code epoch compared, the shared
    /// regions' grants asked for the segment's buffered writes (ADR-019 J.6, as a commit asks
    /// them), then the TM's `Tx::release_level0` over the segment's redo range and its read range
    /// after the chain's first buffered write — lock, validate, write back, release at an ordinary
    /// version, no tick —, its label relabelled into committed state and the record's count of
    /// released layers raised. Answers the cause of a failure, after which nothing was published.
    pub(crate) fn level0_chain_release(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        table: &Level0Table,
        slot: u8,
    ) -> Result<(), RecoverCause> {
        let layer = usize::from(table.with_issue(slot, |issue| issue.layer));
        let epoch = self.code_epoch();
        #[cfg(feature = "level0-trace")]
        let pid = process.pid;
        let Process {
            attempt, authority, ..
        } = process;
        let Some(chain) = attempt.as_deref_mut() else {
            return Ok(());
        };
        debug_assert_eq!(
            layer,
            usize::from(chain.chain.released),
            "segments are released in issue order (ADR-028 D.1)"
        );
        if chain.code_epoch != epoch {
            return Err(RecoverCause::Epoch);
        }
        let Some(marks) = chain.layers.get(layer).map(|l| l.marks) else {
            return Ok(());
        };
        let next = chain.layers.get(layer + 1).map(|l| l.marks);
        let redo = marks.redo as usize..next.map_or(chain.redo.len(), |m| m.redo as usize);
        // D.3 step 2: the segment's reads after the chain's first buffered write — none when the
        // segment ended before it (its reads are placed where they were made), so the range is
        // empty then, never one whose start passes its end.
        let reads = match chain.chain.first_write {
            Some(first) => {
                let to = next.map_or(chain.reads.len(), |m| m.reads as usize);
                (marks.reads as usize).max(first as usize).min(to)..to
            }
            None => 0..0,
        };
        if !redo.is_empty()
            && !mt_authority::shared_writes_admitted(
                &self.authority,
                authority,
                heap,
                chain.redo.entries()[redo.clone()]
                    .iter()
                    .map(|entry| (entry.location, entry.unit().is_some())),
            )
        {
            return Err(RecoverCause::Authority);
        }
        let released = tx(chain).release_level0(&self.authority, heap, redo, reads);
        let written = match released {
            Ok(n) => n,
            Err(ModeFault::Conflict(Conflict::AuthorityChanged)) => {
                return Err(RecoverCause::Authority);
            }
            Err(_) => return Err(RecoverCause::Interference),
        };
        let label = chain.layers[layer].label;
        let committed = heap.commit_attempt(label, None);
        debug_assert!(
            committed.is_ok(),
            "a released segment's label is open on no worker"
        );
        chain.chain.released += 1;
        // B.7: a release that leaves no unreleased segment holding a buffered write resets the
        // bound's mark (the review's finding 5): the next buffered write starts it again.
        let unreleased = chain
            .layers
            .get(usize::from(chain.chain.released))
            .map_or(chain.redo.len(), |next| next.marks.redo as usize);
        if unreleased >= chain.redo.len() {
            chain.chain.written = 0;
        }
        let counters = self.world.level0_counters().worker(self.worker);
        bump(&counters.released, 1);
        bump(&counters.writes_released, written as u64);
        // ADR-028 K.2: the measuring build's trace recorder places the segment's pending events
        // here, at its release (never shipped).
        #[cfg(feature = "level0-trace")]
        crate::level0_trace::released(self, pid, layer);
        Ok(())
    }

    /// The recovery of slot `slot`'s segment (ADR-028 D.4, §23.6's five steps) and the chain's
    /// close: (1) slot *k*'s rewind point, never behind the frontier; (2) the undo entries from the
    /// segment's mark replayed backwards and truncated, the redo and read entries truncated, the
    /// labels of it and every later segment discarded; (3) every later live slot dropped; (4) the
    /// frames above the issuing frame dropped and its region rebuilt — at the send for a callee
    /// without an outcome to keep (`result` `None`: it executes inline once, ADR-022 H.3), after it
    /// with the accepted `result` standing (D.4 step 5) —; (5) the continuation goes on from
    /// there. Then `#level0Recovered` (R.2) and `#level0Rewound` when the send was rewound to, a
    /// hold at either parking the owner under its checkpoint's frame. Recovery runs no `ensure:`
    /// block and no handler and keeps the process's identity (Companion §2.2).
    ///
    /// **Who counts slot *k*'s attempt** (ADR-028's amendment of D.4). Each attempt leaves
    /// `liveAttempts` once. The caller has counted it where `cause` says how it ended — a callee's
    /// drop, a stale epoch — and where `result` is its accepted answer. Under `Barrier` and
    /// `Exhausted` nobody has looked at it, and it may end while the recovery runs: it is counted
    /// here, by the same look at the slot that decides how it is freed.
    pub(crate) fn level0_chain_recover(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        table: &Arc<Level0Table>,
        slot: u8,
        cause: RecoverCause,
        result: Option<Oop>,
    ) {
        // ADR-028 J.4 item 2 (slice WS-L2.3): a recovery by interference — a stripe collision
        // included (WS-L2.1's finding 8) —, an epoch or an authority change teaches slot k's site
        // as a drop does; a callee's drop taught the method already (`level0_count_drop`), and a
        // cancellation or a barrier inside a primitive is no lesson of the site.
        if matches!(
            cause,
            RecoverCause::Interference | RecoverCause::Epoch | RecoverCause::Authority
        ) {
            self.level0_teach_site(heap, table, slot);
        }
        self.level0_chain_count(process);
        let layer = usize::from(table.with_issue(slot, |issue| issue.layer));
        let mut recorded_mask = None;
        if let Some(chain) = process.attempt.as_deref_mut() {
            debug_assert!(
                layer >= usize::from(chain.chain.released),
                "a recovery never selects a checkpoint behind the frontier (ADR-028 D.5)"
            );
            if let Some(marks) = chain.layers.get(layer).map(|l| l.marks) {
                recorded_mask = Some(chain.layers[layer].checkpoint.mask_depth);
                debug_assert!(
                    chain.layers[layer].checkpoint.handlers <= process.handlers.len(),
                    "a segment leaves the per-process state unchanged (ADR-028 B.2, I.1)"
                );
                {
                    let _zone = mt_core::no_alloc::NoAllocZone::enter();
                    replay_undo(heap, &chain.undo.entries()[marks.undo as usize..]);
                }
                chain.undo.truncate(marks.undo as usize);
                chain.redo.truncate_to(marks.redo);
                chain.reads.truncate(marks.reads as usize);
                process.authority.forget_suspended();
                for discarded in &chain.layers[layer..] {
                    let gone = heap.discard_attempt(discarded.label);
                    debug_assert!(
                        gone.is_ok(),
                        "a recovered segment's label is open on no worker"
                    );
                }
                chain.layers.truncate(layer);
            }
        }
        // Step 3: every later live slot dropped (ADR-022 C.7's later slots).
        let order = table.order(slot);
        let mut live = [0u8; LEVEL0_SLOTS];
        let n = table.live_slots_in_order(&mut live);
        for &later in &live[..n] {
            if later != slot && table.order(later) > order {
                self.level0_abandon(heap, table, later, DropCause::Cancelled);
            }
        }
        // Step 4: the continuation restored.
        let rewound = match (cause, result) {
            (RecoverCause::Cancelled, _) => {
                self.level0_restore(process, table, slot);
                self.level0_abandon(heap, table, slot, DropCause::Cancelled);
                true
            }
            (_, Some(result)) => {
                if !self.level0_restore_after(heap, process, table, slot, result) {
                    self.level0_restore(process, table, slot);
                }
                table.free(slot);
                false
            }
            (_, None) => {
                self.level0_restore(process, table, slot);
                #[cfg(test)]
                if let Some(step) = tests::BEFORE_THE_LOOK.take() {
                    step();
                }
                let uncounted = matches!(cause, RecoverCause::Barrier | RecoverCause::Exhausted);
                // One look: a worker may drop the attempt between two of them.
                if table.state(slot) == Level0State::Dropped {
                    if uncounted {
                        // As the resolution counts it (the review's N3): the drop with its cause,
                        // the gauge, and the lesson for the method (H.2).
                        let dropped = table.cause(slot);
                        self.level0_count_drop(dropped, table, slot, heap);
                    }
                    table.free(slot);
                } else if uncounted {
                    // The frontier's attempt still without an outcome: dropped, and its send
                    // executed inline once.
                    self.level0_abandon(heap, table, slot, DropCause::Cancelled);
                }
                true
            }
        };
        // The mask is compared once step 4 dropped the segment's frames: an `ensure:` activation
        // whose protected block completed in the segment holds it until it leaves (slice WS-EN).
        debug_assert!(
            recorded_mask.is_none_or(|mask| mask == process.cancel.mask_depth),
            "a segment leaves the per-process state unchanged (ADR-028 B.2, I.1)"
        );
        let counters = self.world.level0_counters().worker(self.worker);
        bump(&counters.recovered, 1);
        let by = match cause {
            RecoverCause::Interference => Some(&counters.recovered_by_interference),
            RecoverCause::Dropped(_) => Some(&counters.recovered_by_drop),
            RecoverCause::Epoch => Some(&counters.recovered_by_epoch),
            RecoverCause::Authority => Some(&counters.recovered_by_authority),
            RecoverCause::Cancelled => Some(&counters.recovered_by_cancellation),
            RecoverCause::Exhausted => Some(&counters.recovered_by_exhaustion),
            RecoverCause::Barrier => None,
        };
        if let Some(by) = by {
            bump(by, 1);
        }
        if rewound {
            bump(&counters.rewinds, 1);
        }
        self.level0_chain_close(heap, process, Some(table));
        if cause == RecoverCause::Cancelled {
            // D.8: the cancellation's arrivals are passes; the caller arrives at `#level0Rewound`.
            self.level0_pass_chain(heap, process, RECOVERED);
            return;
        }
        // R.2: `#level0Recovered` after the discard and the restoration, then `#level0Rewound`
        // when the send was rewound to; a hold at either parks the owner under its checkpoint's
        // frame — a held `#level0Recovered`'s frame above a `#level0Rewound` frame, which arrives
        // after it.
        if let Level0Arrival::Hold(_) = self.level0_arrive(heap, process, RECOVERED) {
            if rewound {
                self.level0_push_checkpoint(process, REWOUND);
            }
            self.level0_push_checkpoint(process, RECOVERED);
            return;
        }
        if rewound && let Level0Arrival::Hold(_) = self.level0_arrive(heap, process, REWOUND) {
            self.level0_push_checkpoint(process, REWOUND);
        }
    }

    /// D.4 step 4 with the accepted `result` standing (step 5): the frames above slot `slot`'s
    /// issuing frame dropped without their cleanups, its region rebuilt from the rewind point —
    /// the temporaries and the operands pending under the receiver —, the result in the
    /// receiver's place and `pc` after the send, so that the continuation resumes after it. Answers
    /// `false` when the send cannot be decoded again (then the caller rewinds to the send, which
    /// re-executes the pure callee inline: §23.7.3's last paragraph permits it).
    fn level0_restore_after(
        &self,
        heap: &Heap,
        process: &mut Process,
        table: &Level0Table,
        slot: u8,
        result: Oop,
    ) -> bool {
        table.with_issue(slot, |issue| {
            let Some(fi) = process.live_index(issue.frame) else {
                return false;
            };
            let Ok(code) = rt_bytes(heap, process.frames[fi].bytecodes) else {
                return false;
            };
            let Ok((_, next)) = Instruction::decode(code, issue.pc as usize) else {
                return false;
            };
            process.drop_frames_above(fi);
            let base = process.frames[fi].base as usize;
            process.stack.truncate(base);
            process.stack.extend_from_slice(&issue.temps);
            debug_assert_eq!(process.stack.len(), issue.operand_height as usize);
            process.stack.push(result);
            process.frames[fi].pc = next as u32;
            true
        })
    }

    /// Closes the chain (ADR-028 B.3): what its logs gained counted, every label of an unreleased
    /// layer discarded (none is left but after a termination's recovery, which keeps no frame),
    /// the logs cleared — allocation-free, their capacity kept up to ADR-019 M's —, the record back
    /// to the process's spare, the frontier reset.
    pub(crate) fn level0_chain_close(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        table: Option<&Level0Table>,
    ) {
        if !process.level0_chain_open() {
            return;
        }
        // ADR-028 K.2: the measuring build's trace recorder drops the unreleased segments'
        // pending events (never shipped).
        #[cfg(feature = "level0-trace")]
        crate::level0_trace::closed(self, process.pid);
        self.level0_chain_count(process);
        self.detach_attempt(heap, process);
        let Some(mut chain) = process.attempt.take() else {
            return;
        };
        let released = usize::from(chain.chain.released);
        process.authority.forget_suspended();
        for layer in chain.layers.iter().skip(released) {
            let _ = heap.discard_attempt(layer.label);
        }
        chain.undo.clear();
        chain.reads.clear();
        chain.redo.clear();
        chain.layers.clear();
        chain.marks = LayerMarks::default();
        chain.chain = ChainMarks::default();
        chain.chunks.clear();
        process.level0_spare = Some(chain);
        if let Some(table) = table {
            table.set_frontier(0);
        }
    }

    /// D.8's cancellation under an open chain (ADR-022 C.8 generalised): every unreleased live
    /// slot dropped — `#level0Dropped` each, passes —, the earliest's segment recovered (cause
    /// `Cancelled`) with the frame rewound to its send, so that the delivery unwinds from that
    /// send's safepoint and runs only the `ensure:` blocks established before it; the released
    /// segments stay published. `#level0Rewound` passed after. Answers whether a chain was open.
    pub(crate) fn level0_chain_cancel(&mut self, heap: &mut Heap, process: &mut Process) -> bool {
        if !process.level0_chain_open() {
            return false;
        }
        let Some(table) = process.level0.clone() else {
            self.level0_chain_close(heap, process, None);
            return true;
        };
        self.detach_attempt(heap, process);
        let mut order = [0u8; LEVEL0_SLOTS];
        let n = table.live_slots_in_order(&mut order);
        let wanted: Vec<u8> = order[..n]
            .iter()
            .copied()
            .filter(|&slot| !table.with_issue(slot, |issue| issue.abandoned))
            .collect();
        for _ in &wanted {
            self.level0_pass_chain(heap, process, DROPPED);
        }
        match wanted.first() {
            Some(&earliest) => {
                self.level0_chain_recover(
                    heap,
                    process,
                    &table,
                    earliest,
                    RecoverCause::Cancelled,
                    None,
                );
                self.level0_pass_chain(heap, process, REWOUND);
            }
            None => self.level0_chain_close(heap, process, Some(&table)),
        }
        true
    }

    /// D.8's termination under an open chain: the process ends — its frames gone or going —, so
    /// its unreleased segments are undone and discarded without restoring a frame, its live
    /// slots dropped (the caller's `level0_end`) and the record freed to the spare.
    pub(crate) fn level0_chain_end(&mut self, heap: &mut Heap, process: &mut Process) {
        if !process.level0_chain_open() {
            return;
        }
        self.level0_chain_count(process);
        self.detach_attempt(heap, process);
        self.level0_chain_undo_unreleased(heap, process);
        let counters = self.world.level0_counters().worker(self.worker);
        bump(&counters.recovered, 1);
        bump(&counters.recovered_by_cancellation, 1);
        self.level0_chain_close(heap, process, process.level0.clone().as_deref());
    }

    /// The owned stores of every unreleased segment undone (D.4 step 2's replay from the first
    /// unreleased layer's mark, allocation-free) and the undo log truncated there, before a close
    /// that restores no frame: D.8's termination, and the frontier recovery's fallbacks (the
    /// review's N1).
    fn level0_chain_undo_unreleased(&self, heap: &mut Heap, process: &mut Process) {
        let Some(chain) = process.attempt.as_deref_mut() else {
            return;
        };
        let released = usize::from(chain.chain.released);
        if let Some(marks) = chain.layers.get(released).map(|l| l.marks) {
            {
                let _zone = mt_core::no_alloc::NoAllocZone::enter();
                replay_undo(heap, &chain.undo.entries()[marks.undo as usize..]);
            }
            chain.undo.truncate(marks.undo as usize);
        }
    }

    /// A pass of the chain's checkpoint `name` that never holds (the cancellation's, D.8).
    fn level0_pass_chain(&mut self, heap: &Heap, process: &Process, name: &str) {
        if self.sched.pass_if_unscripted(name) {
            return;
        }
        let (role, context) = if self.sched.script_installed() {
            (
                self.process_name(heap, process),
                self.frame_context(heap, process),
            )
        } else {
            (None, mt_sched::FrameContext::none())
        };
        let _ = self
            .sched
            .pass(mt_core::Pid(process.pid), name, role.as_deref(), &context);
    }

    /// B.7's bound, asked where a quantum of the `Level0Chain` mode ends (`at_pick_end` false: the
    /// interpreter's dispatch, after `run_mode` answered `Step::Yield`) and where the executor
    /// would end its pick (`at_pick_end` true: `run_quanta`, which skips it when the attention word
    /// asks for a world stop): a chain whose redo buffer holds a write is resolved once its owner
    /// has run [`LEVEL0_CHAIN_STEPS`] steps since its first buffered write, or as its owner gives
    /// its worker up, and any chain once it has been open for four times as many. The resolution
    /// is a barrier's: `None` when nothing was due, else the step that ends the run — the yield,
    /// the chain closed or a segment recovered, or `Step::Parked` when it must wait for a callee a
    /// helper runs (a `ReExecute` frame above, so that the run resumes where it stood), which the
    /// executor parks under C.5's protocol — the yield turned into a park. Counted apart since
    /// slice WS-K13 (ADR-029 K row 10): `resolvedByStepBound` when a step bound was due, at a
    /// pick's end too, and `resolvedAtPickEnd` when only the pick's end was.
    pub(crate) fn level0_chain_bound(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        at_pick_end: bool,
    ) -> Option<Step> {
        let chain = process.attempt.as_deref()?;
        if chain.kind != AttemptKind::Level0Chain || process.txn.is_some() {
            return None;
        }
        let steps = process.steps;
        let written = chain.chain.written != 0;
        // The pick's end resolves a chain with a buffered write under the parallel executor only:
        // under the reference executor, whose one worker ends a pick at every quantum and at every
        // seeded yield, it would resolve every chain the deterministic form's scripts order
        // across a yield, while the step bound alone keeps B.7's progress (a polling peer runs in
        // the owner's quanta' stead and the owner reaches the bound in its own).
        let give_up = at_pick_end && !self.level0_reference();
        let by_steps = (written && steps.saturating_sub(chain.chain.written) >= LEVEL0_CHAIN_STEPS)
            || steps.saturating_sub(chain.chain.opened) >= LEVEL0_LIVE_STEPS;
        if !by_steps && !(written && give_up) {
            return None;
        }
        // ADR-029 K row 10 (slice WS-K13): B.7's two cases counted apart, a resolution both would
        // make the step bound's, which makes it whatever the pick does.
        let counters = self.world.level0_counters().worker(self.worker);
        bump(
            if by_steps {
                &counters.resolved_by_step_bound
            } else {
                &counters.resolved_at_pick_end
            },
            1,
        );
        Some(self.level0_chain_resolved_between(heap, process))
    }

    /// Resolves the chain between two instructions of `process`, as a barrier does, and answers the
    /// step that ends the run ([`level0_chain_bound`](Self::level0_chain_bound)). Where a class's
    /// layout has changed since the chain opened (§28.3), at the start of a quantum: the code epoch
    /// has moved with it, so every segment that is not released is recovered, and nothing is read or
    /// released by the old slot numbers.
    pub(crate) fn level0_chain_resolved_between(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
    ) -> Step {
        let nil = self.nil;
        // Here again after a wait that the line below began: its frame has done its work.
        if let Some(top) = process.frames.last().copied()
            && let FrameKind::Native(NativeKind::ReExecute {
                wait: ReExecuteWait::Level0(_) | ReExecuteWait::Level0Checkpoint,
            }) = top.kind
        {
            process.pop_frame();
            process.stack.truncate(top.receiver_slot());
        }
        match self.level0_chain_resolve(heap, process) {
            ChainResolution::Closed | ChainResolution::Again => Step::Yield,
            ChainResolution::Recovered => {
                // As in `level0_bound`: what a dropped frame had registered goes with it.
                self.release_pending(process);
                Step::Yield
            }
            ChainResolution::Wait(slot) => {
                process.push_native_fresh(
                    NativeKind::ReExecute {
                        wait: ReExecuteWait::Level0(slot),
                    },
                    Marker::RuntimeCleanup,
                    nil,
                );
                crate::level0::park_or_deliver(process, WaitReason::Level0(slot))
            }
            ChainResolution::Hold(id) => {
                process.push_native_fresh(
                    NativeKind::ReExecute {
                        wait: ReExecuteWait::Level0Checkpoint,
                    },
                    Marker::RuntimeCleanup,
                    nil,
                );
                crate::level0::park_or_deliver(process, WaitReason::Checkpoint(id))
            }
        }
    }

    /// The pick's end of a process with an open chain (ADR-028 B.7; the review's re-check finding
    /// 17): `run_quanta` calls it where it would return a yield, unless a world stop is asked for;
    /// [`level0_chain_bound`](Self::level0_chain_bound) with `at_pick_end`.
    pub(crate) fn level0_end_of_pick(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
    ) -> Option<Step> {
        if !process.level0_chain_open() {
            return None;
        }
        self.level0_chain_bound(heap, process, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::{ClassIndex, WorkerId};
    use mt_heap::{AllocRequest, HeapConfig, RootSet};
    use mt_process::{Level0Ref, ProcessKind};

    thread_local! {
        /// What the next recovery of this thread runs before its look at the slot, in place of a
        /// step of the worker that runs the attempt.
        pub(super) static BEFORE_THE_LOOK: std::cell::Cell<Option<Box<dyn FnOnce()>>> =
            const { std::cell::Cell::new(None) };
    }

    fn process(pid: u64) -> Process {
        Process::new(
            pid,
            Oop::NULL,
            mt_authority::AuthorityContext::new(
                pid,
                mt_authority::RegionId(1),
                mt_authority::SubdivisionId(3),
            ),
        )
    }

    fn shell(owner: u64, slot: u8) -> Box<Process> {
        let mut p = process(owner);
        p.kind = ProcessKind::Shell { owner, slot };
        Box::new(p)
    }

    /// An owner with an open chain of one segment, whose slot 0 a worker has claimed, and the live
    /// gauge raised as the issue raises it: with the slot's reference and the shell the worker runs.
    fn chain_of_one() -> (
        Heap,
        Interpreter,
        Process,
        Arc<Level0Table>,
        Level0Ref,
        Box<Process>,
    ) {
        let heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let interp = Interpreter::new(&heap);
        let mut owner = process(7);
        let frame = owner.push_frame(mt_process::Frame::new(
            mt_process::FrameKind::Method,
            Oop::NULL,
            0,
            0,
            Oop::NULL,
        ));
        let table = Arc::new(Level0Table::new(7));
        let reference = table.issue(0, shell(7, 0), |issue| {
            issue.frame = frame;
            issue.layer = 0;
        });
        let running = table.claim(reference, false).expect("claimed");
        let mut chain = Box::new(Attempt::new(
            AttemptId(11),
            FrameRef::default(),
            0,
            tm::read_version(),
            0,
            EntryCheckpoint::default(),
        ));
        chain.kind = AttemptKind::Level0Chain;
        let marks = chain.entry_marks();
        chain.push_layer(Layer {
            marks,
            label: AttemptId(12),
            chunks: ChunkRanges::new(),
            boundary: FrameRef::default(),
            checkpoint: EntryCheckpoint::default(),
            reserved: Oop::NULL,
            spare: Oop::NULL,
        });
        owner.attempt = Some(chain);
        owner.level0 = Some(Arc::clone(&table));
        let counters = interp.world.level0_counters().worker(interp.worker);
        counters
            .live_attempts
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        (heap, interp, owner, table, reference, running)
    }

    #[test]
    fn a_dropped_slot_at_the_frontier_is_counted_when_a_barrier_recovers_it() {
        // WS-L2.1's finding 11 (the review's N3; slice WS-L2.3): the frontier recovery both a
        // barrier inside a primitive and an exhaustion after a release use frees a `Dropped`
        // slot, whose drop the helper published and no resolution has seen. The recovery counts
        // it — the drop by its cause, the live gauge lowered —, as the resolution does; without
        // that `liveAttempts` drifted up by one per such recovery.
        let (mut heap, mut interp, mut owner, table, reference, running) = chain_of_one();
        table.drop_attempt(reference, running, DropCause::Guard);
        assert_eq!(table.state(0), Level0State::Dropped);
        assert_eq!(
            interp.level0_chain_recover_frontier(&mut heap, &mut owner),
            Step::ModeSwitch
        );
        let sum = interp.world.level0_counters().snapshot();
        assert_eq!((sum[3], sum[4]), (1, 1), "the drop and its cause (Guard)");
        assert_eq!(sum[13], 0, "liveAttempts lowered");
        assert_eq!(sum[16], 1, "one recovery");
        assert_eq!(table.state(0), Level0State::Free, "the slot freed");
        assert!(!owner.level0_chain_open(), "the chain closed");
    }

    #[test]
    fn a_recovery_counts_the_drop_it_finds_and_teaches_the_method() {
        // ADR-028's amendment of D.4: under `Barrier` nobody has looked at the attempt before the
        // recovery frees its slot. It takes the drop with its own cause, and the method is
        // suppressed as after any drop (H.2).
        let (mut heap, mut interp, mut owner, table, reference, running) = chain_of_one();
        // Any object stands for the method, which a lesson knows by its identity hash.
        let request = AllocRequest::pointers(ClassIndex::new(2).unwrap(), 0);
        let method = heap
            .alloc(WorkerId(0), &mut RootSet::new(), request)
            .unwrap();
        table.with_issue(0, |issue| {
            issue.method = method;
            issue.class_key = 5;
            issue.selector_hash = 9;
        });
        table.drop_attempt(reference, running, DropCause::Exception);
        interp.level0_chain_recover(
            &mut heap,
            &mut owner,
            &table,
            0,
            RecoverCause::Barrier,
            None,
        );
        let sum = interp.world.level0_counters().snapshot();
        assert_eq!((sum[3], sum[5]), (1, 1), "the drop and its cause");
        assert_eq!(sum[13], 0, "liveAttempts lowered");
        assert_eq!((table.state(0), table.live()), (Level0State::Free, 0));
        let method_hash = heap.ident_hash(method);
        let predictor = interp.level0_predictor();
        let at = predictor.find(5, 9, method_hash).expect("a record");
        assert_eq!(predictor.records[at].suppression(), Some(false));
    }

    #[test]
    fn an_attempt_dropped_while_a_barrier_recovers_it_is_counted_once() {
        // The worker drops the attempt after the frontier's recovery has begun and before the slot
        // is freed, as a send does that signals just as its owner meets an error (ADR-022 C.8 as
        // amended). Two looks at the slot, one that counted and one that freed, let it go
        // uncounted.
        let (mut heap, mut interp, mut owner, table, reference, running) = chain_of_one();
        let worker = Arc::clone(&table);
        BEFORE_THE_LOOK.set(Some(Box::new(move || {
            worker.drop_attempt(reference, running, DropCause::Exception);
        })));
        assert_eq!(
            interp.level0_chain_recover_frontier(&mut heap, &mut owner),
            Step::ModeSwitch
        );
        assert!(BEFORE_THE_LOOK.take().is_none(), "the worker had its step");
        let sum = interp.world.level0_counters().snapshot();
        assert_eq!((sum[3], sum[5]), (1, 1), "the drop and its cause");
        assert_eq!(sum[13], 0, "liveAttempts lowered");
        assert_eq!((table.state(0), table.live()), (Level0State::Free, 0));
        assert!(!owner.level0_chain_open(), "the chain closed");
    }

    #[test]
    fn a_release_that_leaves_no_segment_unreleased_closes_the_chain_with_an_abandoned_slot_live() {
        // ADR-028 D.1 step 3, D.5 (the review of slice WS-L2.1, finding 4): an earlier recovery
        // abandoned slot 0, whose shell still runs on another worker — `Running`, live —, and the
        // chain's one segment, slot 1's, has just been released. The chain closes: with the
        // table's live count alone deciding, it stayed open, and after a held
        // `#level0Published` (B.7's bound, whose continuation runs on) the owner buffered its
        // next shared writes into a range no release covers.
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let mut interp = Interpreter::new(&heap);
        let mut owner = process(7);
        let table = Arc::new(Level0Table::new(7));
        let abandoned = table.issue(0, shell(7, 0), |_| {});
        assert!(table.claim(abandoned, false).is_some(), "its shell runs");
        table.with_issue(0, |issue| issue.abandoned = true);
        let released = table.issue(1, shell(7, 1), |issue| issue.layer = 0);
        let running = table.claim(released, false).expect("claimed");
        assert!(!table.complete(released, running, Oop::NULL));
        assert_eq!(table.resolve(1), Some(Oop::NULL), "accepted");
        let mut chain = Box::new(Attempt::new(
            AttemptId(11),
            FrameRef::default(),
            0,
            tm::read_version(),
            0,
            EntryCheckpoint::default(),
        ));
        chain.kind = AttemptKind::Level0Chain;
        let marks = chain.entry_marks();
        chain.push_layer(Layer {
            marks,
            label: AttemptId(12),
            chunks: ChunkRanges::new(),
            boundary: FrameRef::default(),
            checkpoint: EntryCheckpoint::default(),
            reserved: Oop::NULL,
            spare: Oop::NULL,
        });
        chain.chain.released = 1;
        owner.attempt = Some(chain);
        owner.level0 = Some(Arc::clone(&table));
        assert!(owner.level0_chain_open());
        interp.level0_chain_released(&mut heap, &mut owner, &table, 1);
        assert_eq!(
            table.state(0),
            Level0State::Running,
            "the abandoned slot runs on"
        );
        assert_eq!(table.live(), 1);
        assert!(
            !owner.level0_chain_open(),
            "every segment released: the chain is closed"
        );
        assert!(owner.level0_spare.is_some(), "the record back to the spare");
    }

    /// One row of [`the_step_bound_and_the_picks_end_are_counted_apart`].
    struct BoundCase {
        name: &'static str,
        parallel: bool,
        at_pick_end: bool,
        written: u64,
        steps: u64,
        step_bound: u64,
        pick_end: u64,
    }

    #[test]
    fn the_step_bound_and_the_picks_end_are_counted_apart() {
        // ADR-029 K row 10, ADR-028 B.7 (slice WS-K13; WS-P6.2's finding 3): a chain resolved by
        // a step bound and one resolved at its owner's pick's end count in different fields —
        // a resolution both would make the step bound's, under the parallel executor alone a pick's
        // end resolving one with a write buffered —, and nothing counts when nothing is due.
        const BOUND: u64 = LEVEL0_CHAIN_STEPS;
        let cases = [
            BoundCase {
                name: "a write held for the step bound, the reference executor",
                parallel: false,
                at_pick_end: false,
                written: 5,
                steps: 5 + BOUND,
                step_bound: 1,
                pick_end: 0,
            },
            BoundCase {
                name: "a write held for the step bound, a quantum's end, parallel",
                parallel: true,
                at_pick_end: false,
                written: 5,
                steps: 5 + BOUND,
                step_bound: 1,
                pick_end: 0,
            },
            BoundCase {
                name: "any chain open for four times the bound, no write",
                parallel: true,
                at_pick_end: false,
                written: 0,
                steps: 1 + 4 * BOUND,
                step_bound: 1,
                pick_end: 0,
            },
            BoundCase {
                name: "a pick's end with a write buffered, parallel",
                parallel: true,
                at_pick_end: true,
                written: 5,
                steps: 100,
                step_bound: 0,
                pick_end: 1,
            },
            BoundCase {
                name: "a pick's end where the step bound is due as well",
                parallel: true,
                at_pick_end: true,
                written: 5,
                steps: 5 + BOUND,
                step_bound: 1,
                pick_end: 0,
            },
            BoundCase {
                name: "a pick's end under the reference executor resolves nothing",
                parallel: false,
                at_pick_end: true,
                written: 5,
                steps: 100,
                step_bound: 0,
                pick_end: 0,
            },
            BoundCase {
                name: "a pick's end without a buffered write resolves nothing",
                parallel: true,
                at_pick_end: true,
                written: 0,
                steps: 100,
                step_bound: 0,
                pick_end: 0,
            },
            BoundCase {
                name: "a quantum's end before the bound resolves nothing",
                parallel: true,
                at_pick_end: false,
                written: 5,
                steps: 100,
                step_bound: 0,
                pick_end: 0,
            },
        ];
        for case in cases {
            let mut heap = Heap::new(HeapConfig {
                initial_words: 1 << 12,
                max_words: 1 << 16,
                ..HeapConfig::default()
            });
            let mut interp = Interpreter::new(&heap);
            interp.set_scheduler(Arc::new(mt_sched::Scheduler::new(if case.parallel {
                mt_sched::Mode::Parallel { workers: 1 }
            } else {
                mt_sched::Mode::Reference { seed: 1 }
            })));
            // A chain of no slot: its resolution closes it at once.
            let mut chain = Box::new(Attempt::new(
                AttemptId(11),
                FrameRef::default(),
                0,
                tm::read_version(),
                0,
                EntryCheckpoint::default(),
            ));
            chain.kind = AttemptKind::Level0Chain;
            chain.chain.opened = 1;
            chain.chain.written = case.written;
            let mut owner = process(7);
            owner.attempt = Some(chain);
            owner.steps = case.steps;
            let due = case.step_bound + case.pick_end != 0;
            assert_eq!(
                interp.level0_chain_bound(&mut heap, &mut owner, case.at_pick_end),
                due.then_some(Step::Yield),
                "{}",
                case.name
            );
            assert_eq!(owner.level0_chain_open(), !due, "{}", case.name);
            let sum = interp.world.level0_counters().snapshot();
            let counts = crate::level0::Level0Counters::COUNTS;
            assert_eq!(
                (sum[counts - 2], sum[counts - 1]),
                (case.step_bound, case.pick_end),
                "{}",
                case.name
            );
        }
    }
}
