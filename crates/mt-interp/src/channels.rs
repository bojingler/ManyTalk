//! The interpreter's part of offer channels (§19.12.8–19.12.10, §19.12.12; ADR-041 I, J): how the
//! supervising process is delivered an offer and answers it, and who closes a channel. The records,
//! their states and the lock are `mt_ledger::offers`'.
//!
//! - **The channel** opens at the acceptance of a supervised child and lies with the child's record
//!   or, for the children of a scope, a collection or a reduction, with the scope's
//!   (`primitives::concurrency`, `structured`).
//! - **Posting** is the second step of an offer point (ADR-041 A): `Interpreter::offer_live`
//!   pushes the frame of the offer wait. The frame has the offer described, secures its record,
//!   posts, parks and reads how the offer ended (`Interpreter::step_offer_wait`); nothing has
//!   unwound until then. An offer that ends without an answer goes on with the failure, which
//!   carries it as lapsed.
//! - **Delivery** is a send of `privateDeliver` to a fresh [`LiveOffer`](live_offer), an ordinary
//!   activation of the corpus above the wait, marked [`Marker::Delivery`]: it signals the offer
//!   condition, and declines what nobody has answered. While it is live the offer is being handled
//!   and is not delivered again. The wait of a future or of a scoped result is a loop of the corpus
//!   around the primitive `offerAwait`; that of a join and of a collection is the step of its
//!   `StructuredJoin` frame, which sends from here (`Interpreter::deliver_from_join`).
//! - **An answer** is judged here before any effect, in the order of [`offer_answer`].
//! - **Whoever ends an offer wakes its process.** The ledger answers whom, and the functions here
//!   do it: an answer and a decline, the closing with a scope's body
//!   (`Interpreter::close_scope_channel`) and with the supervising process
//!   (`Interpreter::close_channels_of`).
//!
//! **Transactions.** Every row is `Forbidden` in a transaction (§19.12.9), refused by the effect
//! gate before its function runs, so the trusted accesses here never run in an attempt.

use mt_core::layout::{
    failure_description, live_offer, offer_description, offered_restart, scoped_result,
    well_known_classes as w,
};
use mt_core::{
    AllocationClass, ChannelIdx, FaultOperation, InjectionPoint, OfferIdx, Oop, Pid, ScopeIdx, Tag,
};
use mt_heap::{AllocRequest, Heap};
use mt_ledger::{Answer, OfferInit, OfferState, PendingOffer, Posting, Refusal, ScopeKind};
use mt_process::{
    Failed, FrameKind, JoinDelivery, Marker, NativeKind, OfferPhase, Pending, Process, Termination,
    WaitReason,
};

use crate::placeholders::global_names;
use crate::primitives::{PrimCall, PrimResult, read_arguments};
use crate::runtime::{rt_int, rt_set_slot, rt_slot, small};
use crate::unwind::RESTART_NAME;
use crate::{Interpreter, Step, VmError};

type Out = Result<PrimResult, VmError>;

/// Whether `oop` is a `LiveOffer` that the runtime made (runtime-protected: a `basicNew` of the
/// class, or a reflective copy, answers nothing).
fn is_live_offer(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    interp.is_instance_of_well_known(heap, oop, w::LIVE_OFFER)
        && heap.len(oop) >= live_offer::SLOT_COUNT
        && heap.tag(oop) == Tag::RUNTIME
}

/// The exception and the receiver of the offer wait whose frame is at `index`: the record of the
/// restarts on offer or, once it is made, the description. Every step reads them from the frame, where
/// the collector follows them, after whatever may allocate: a checkpoint that signals does.
fn waiting(process: &Process, index: usize) -> (Oop, Oop) {
    let frame = &process.frames[index];
    match frame.kind {
        FrameKind::Native(NativeKind::OfferWait { exception, .. }) => (exception, frame.receiver),
        _ => unreachable!("the frame of an offer wait"),
    }
}

/// The offer wait whose frame is at `index` is in the phase `next` now. The rest of the frame stays,
/// but a refused one has no offer any more.
fn enter_phase(process: &mut Process, index: usize, next: OfferPhase) {
    if let FrameKind::Native(NativeKind::OfferWait { offer, phase, .. }) =
        &mut process.frames[index].kind
    {
        *phase = next;
        if next == OfferPhase::Refused {
            *offer = None;
        }
    }
}

/// Pops the frame of the offer wait, which is on top, with the description under it.
fn pop_wait(process: &mut Process) {
    if let Some(frame) = process.pop_frame() {
        process.stack.truncate(frame.receiver_slot());
    }
}

/// The offer that the live offer `live` names.
fn offer_of(heap: &Heap, live: Oop) -> Option<OfferIdx> {
    rt_int(heap, live, live_offer::RECORD)
        .ok()
        .and_then(OfferIdx::unpack)
}

/// What became of the live offer of an offer point, where the signal goes on (§19.12.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LiveOutcome {
    /// An answer was accepted: the restart it names is invoked.
    Answered {
        /// The answer.
        answer: Answer,
        /// The description, whose list the answer's number counts in.
        description: Oop,
    },
    /// The offer has ended otherwise, or was never posted; the signal is unhandled.
    Ended {
        /// How: the disposition of the lapsed offer (§19.12.11).
        disposition: &'static str,
        /// The description it was made with.
        description: Oop,
    },
}

impl Interpreter {
    /// The channel of `process`, open or not; `None` for an unsupervised one.
    fn channel_of(&self, process: &Process) -> Option<ChannelIdx> {
        match (process.child, process.invocation) {
            (Some(child), _) => self.ledger.channel_of(child),
            (None, Some((scope, _))) => self.ledger.channel_of_scope(scope),
            (None, None) => None,
        }
    }

    /// Step 2 of the offer point at the body of `process` (§19.12.4), for `failed`, an exception with
    /// the record of what is on offer: `Err` with the step that begins the wait, or the failure where
    /// nobody answers for the process. The wait's frame is there before anything of the channel is
    /// read, for a hold at the checkpoint `#offerPoint`.
    pub(crate) fn offer_live(
        &mut self,
        process: &mut Process,
        failed: Failed,
    ) -> Result<Failed, Step> {
        if self.channel_of(process).is_none() {
            return Ok(failed);
        }
        process.push_native_fresh(
            NativeKind::OfferWait {
                offer: None,
                exception: failed.exception,
                phase: OfferPhase::Arrived,
            },
            Marker::None,
            failed.offer,
        );
        Err(Step::Continue)
    }

    /// Makes the offer of `process` at its offer point (§19.12.8), for `failed`, an exception with the
    /// record of what is on offer. `Err` with the step that begins the wait, or the cancellation
    /// transfer where one is requested or went with the closing of the channel (`Refusal`); the
    /// failure where the channel has closed otherwise, under a cancellation of the process, in a
    /// cleanup block that defers a request (§8.4), or where the offer cannot be made. It says of the
    /// last that an offer was omitted (§27.6.4).
    ///
    /// Nothing is speculative here: a speculative execution signals no exception, and the open chain
    /// of broader Level 0 ends before `unhandledException`, an external effect (ADR-041 I.2).
    fn make_offer(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        failed: Failed,
    ) -> Result<Failed, Step> {
        let Some(channel) = self.channel_of(process) else {
            return Ok(failed);
        };
        if process.cancel.is_under_way() {
            return Ok(failed);
        }
        let in_cleanup = process.cancel.mask_depth != 0;
        let refusal =
            (self.ledger).offer_refusal(channel, process.cancel.request_word(), in_cleanup);
        match refusal {
            Some(Refusal::Cancelled) => return Err(self.cancel_at_signal_point(heap, process)),
            Some(Refusal::Lapsed) => return Ok(failed),
            None => {}
        }
        let mark = self.scratch.len();
        self.scratch.push(failed.exception);
        let described = self.pending_description(heap, process, failed);
        let exception = self.scratch[mark];
        self.scratch.truncate(mark);
        let Some(description) = described.map_err(Step::Error)? else {
            let offer = self.true_object;
            return Ok(Failed { exception, offer });
        };
        // Again: the description took time.
        let reserved =
            (self.ledger).reserve_offer(channel, process.cancel.request_word(), in_cleanup);
        let offer = match reserved {
            Ok(offer) => offer,
            Err(Refusal::Cancelled) => return Err(self.cancel_at_signal_point(heap, process)),
            Err(Refusal::Lapsed) => {
                return self
                    .lapse(heap, process, exception, description, "unanswered")
                    .map_err(Step::Error);
            }
        };
        process.push_native_fresh(
            NativeKind::OfferWait {
                offer: Some(offer),
                exception,
                phase: OfferPhase::Posting,
            },
            Marker::None,
            description,
        );
        Err(Step::Continue)
    }

    /// The description that the offer of `failed` is posted with: the one its failure would carry,
    /// made by the same encoder, without a disposition. `None` where it cannot be made.
    fn pending_description(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        failed: Failed,
    ) -> Result<Option<Oop>, VmError> {
        let secured = mt_ledger::check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Reporting,
            FaultOperation::OfferPost,
        );
        if secured.is_err() {
            return Ok(None);
        }
        self.offer_description(heap, process, failed)
    }

    /// As [`pending_description`](Self::pending_description), of an offer that nobody is asked about.
    fn offer_description(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        failed: Failed,
    ) -> Result<Option<Oop>, VmError> {
        let Some(encode) = self.failure_encoder else {
            return Ok(None);
        };
        let Some(failure) = encode(self, heap, process, failed, None, false)? else {
            return Ok(None);
        };
        let description = rt_slot(heap, failure, failure_description::LAPSED_OFFER)?;
        if !self.is_instance_of_well_known(heap, description, w::OFFER_DESCRIPTION) {
            return Ok(None);
        }
        // The encoder answers a completed value, which nothing changes: hence a copy.
        self.disposed(heap, process, description, None)
    }

    /// `failed`, with which the body of a process or of a task scope fails (§5.4, §10.8), its offer
    /// described: `#unanswered` where nobody was asked and there is only the record of the restarts, else
    /// as it lapsed. Unchanged where it offered nothing. Without memory for the description it says that
    /// an offer was omitted.
    pub(crate) fn offer_lapsed_with_body(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        failed: Failed,
    ) -> Result<Failed, VmError> {
        let Failed { exception, offer } = failed;
        if offer.is_null()
            || offer == self.true_object
            || self.is_instance_of_well_known(heap, offer, w::OFFER_DESCRIPTION)
        {
            return Ok(failed);
        }
        let mark = self.scratch.len();
        self.scratch.push(exception);
        let described = self.offer_description(heap, process, failed);
        let exception = self.scratch[mark];
        self.scratch.truncate(mark);
        match described? {
            Some(description) => self.lapse(heap, process, exception, description, "unanswered"),
            None => Ok(Failed {
                exception,
                offer: self.true_object,
            }),
        }
    }

    /// `exception` with the offer of `description`, which has lapsed as `disposition` says. Without
    /// memory for it the failure says that an offer was omitted.
    fn lapse(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        exception: Oop,
        description: Oop,
        disposition: &str,
    ) -> Result<Failed, VmError> {
        let mark = self.scratch.len();
        self.scratch.push(exception);
        let copied = self.disposed(heap, process, description, Some(disposition));
        let exception = self.scratch[mark];
        self.scratch.truncate(mark);
        let offer = copied?.unwrap_or(self.true_object);
        Ok(Failed { exception, offer })
    }

    /// A description of its own of the offer that `description` describes, with `disposition` (`nil`
    /// for a pending one) and the same identity: others may hold the first (§19.12.11). `None` without
    /// memory for it.
    fn disposed(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        description: Oop,
        disposition: Option<&str>,
    ) -> Result<Option<Oop>, VmError> {
        let mark = self.scratch.len();
        self.scratch.push(description);
        let copied = (|| -> Result<Oop, VmError> {
            let disposition = match disposition {
                Some(name) => self.intern(heap, process, name.as_bytes())?,
                None => self.nil,
            };
            self.scratch.push(disposition);
            let class = self.require_class(w::OFFER_DESCRIPTION)?;
            let tag = self.runtime_tag(process)?;
            let request = AllocRequest::pointers(class, offer_description::SLOT_COUNT)
                .with_tag(tag)
                .for_runtime()
                .in_class(AllocationClass::Reporting);
            let copy = self.alloc(heap, process, request)?;
            for slot in 0..offer_description::SLOT_COUNT {
                let value = if slot == offer_description::DISPOSITION {
                    self.scratch[mark + 1]
                } else {
                    rt_slot(heap, self.scratch[mark], slot)?
                };
                rt_set_slot(heap, copy, slot, value)?;
            }
            heap.set_tag(copy, Tag::VALUE);
            Ok(copy)
        })();
        self.scratch.truncate(mark);
        match copied {
            Ok(copy) => Ok(Some(copy)),
            Err(VmError::Allocation(_) | VmError::AllocFault(_)) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Steps the offer wait of `process`, whose frame at `index` is on top (§19.12.8, §19.12.10):
    /// makes the offer, posts it, parks while it is pending, and goes on as it ended. The wait is a
    /// cancellation point, but the offer decides and not the word: a request ends the offer before it
    /// wakes the process (ADR-041 I.3), so an answer that was accepted first is applied, and the
    /// request is delivered at the next point. A script's error at a checkpoint ends the offer and is
    /// signalled above the wait, where nothing is offered (`Interpreter::offer_point`).
    pub(crate) fn step_offer_wait(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        offer: Option<OfferIdx>,
        phase: OfferPhase,
    ) -> Step {
        let unmasked = process.cancel.mask_depth == 0;
        let cancelled = unmasked && process.cancel.is_requested();
        if let Some(step) = self.resume_join_hold(process, cancelled) {
            return step;
        }
        if phase == OfferPhase::Arrived {
            if !cancelled && let Some(step) = self.frame_checkpoint(heap, process, "offerPoint") {
                if !matches!(step, Step::Parked(_)) {
                    enter_phase(process, index, OfferPhase::Refused);
                }
                return step;
            }
            let (exception, offer) = waiting(process, index);
            pop_wait(process);
            let failed = Failed { exception, offer };
            return match self.make_offer(heap, process, failed) {
                Ok(failed) => self.end_signal(heap, process, failed),
                Err(step) => step,
            };
        }
        if phase == OfferPhase::Refused {
            // A handler has put another signal in the place of the script's error, and it went on.
            let (exception, offer) = waiting(process, index);
            if self.is_instance_of_well_known(heap, offer, w::OFFER_DESCRIPTION) {
                let outcome = LiveOutcome::Ended {
                    disposition: "unanswered",
                    description: offer,
                };
                return self.leave_offer_wait(heap, process, outcome);
            }
            pop_wait(process);
            return self.end_signal(heap, process, Failed { exception, offer });
        }
        let Some(offer) = offer else {
            return Step::Error(VmError::Layout("an offer wait without its offer"));
        };
        if phase == OfferPhase::Posting {
            let Some(channel) = self.channel_of(process) else {
                return Step::Error(VmError::Layout("an offer without its channel"));
            };
            if !cancelled && let Some(step) = self.frame_checkpoint(heap, process, "offerPosting") {
                if !matches!(step, Step::Parked(_)) {
                    self.ledger.release_offer(channel, offer);
                    enter_phase(process, index, OfferPhase::Refused);
                }
                return step;
            }
            let init = OfferInit {
                process: Pid(process.pid),
                in_cleanup: !unmasked,
                description: process.frames[index].receiver,
            };
            // ADR-037 C.4: the description enters the ledger, for the supervising process.
            heap.local_escape(init.description);
            let posting =
                self.ledger
                    .post_offer(channel, offer, init, process.cancel.request_word());
            match posting {
                Posting::Posted { wake } => {
                    if let Some(supervisor) = wake {
                        self.sched.wake(supervisor);
                    }
                    enter_phase(process, index, OfferPhase::Posted);
                }
                Posting::Refused(Refusal::Cancelled) => {
                    return self.withdraw_from_offer_wait(heap, process);
                }
                Posting::Refused(Refusal::Lapsed) => {
                    let outcome = LiveOutcome::Ended {
                        disposition: "unanswered",
                        description: process.frames[index].receiver,
                    };
                    return self.leave_offer_wait(heap, process, outcome);
                }
            }
        }
        if let Some(ended) = self.ledger.take_ended_offer(offer) {
            let description = ended.description;
            let outcome = match (ended.state, ended.answer) {
                (OfferState::Withdrawn, _) => return self.withdraw_from_offer_wait(heap, process),
                (OfferState::Answered, Some(answer)) => LiveOutcome::Answered {
                    answer,
                    description,
                },
                (OfferState::Declined, _) => LiveOutcome::Ended {
                    disposition: "declined",
                    description,
                },
                _ => LiveOutcome::Ended {
                    disposition: "abandoned",
                    description,
                },
            };
            return self.leave_offer_wait(heap, process, outcome);
        }
        if phase != OfferPhase::Waiting {
            if let Some(step) = self.frame_checkpoint(heap, process, "offerPosted") {
                if !matches!(step, Step::Parked(_)) {
                    self.ledger.discard_offer(offer);
                    enter_phase(process, index, OfferPhase::Refused);
                }
                return step;
            }
            enter_phase(process, index, OfferPhase::Waiting);
        }
        Step::Parked(WaitReason::Offer(offer))
    }

    /// The cancellation of `process` is delivered at its offer wait, whose offer is withdrawn or
    /// was refused at the posting (§8.3, §19.12.10): the wait's frame goes and the transfer begins.
    fn withdraw_from_offer_wait(&mut self, heap: &mut Heap, process: &mut Process) -> Step {
        pop_wait(process);
        self.cancel_at_signal_point(heap, process)
    }

    /// The cancellation control transfer of `process` begins at its signal point, on top of which no
    /// wait stands (§8.3).
    fn cancel_at_signal_point(&mut self, heap: &mut Heap, process: &mut Process) -> Step {
        // The word may follow the withdrawal or the closing: an abandoned endpoint ends the offer
        // first (ADR-041 K). The transfer begins all the same.
        process.accept_cancellation();
        self.unwind(heap, process, Pending::Terminate(Termination::Cancelled))
    }

    /// The offer wait of `process`, on top, is over and its signal goes on with `outcome`.
    fn leave_offer_wait(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        outcome: LiveOutcome,
    ) -> Step {
        let (exception, _) = waiting(process, process.frames.len() - 1);
        pop_wait(process);
        match outcome {
            LiveOutcome::Answered {
                answer,
                description,
            } => self.apply_answer(heap, process, exception, answer, description),
            LiveOutcome::Ended {
                disposition,
                description,
            } => match self.lapse(heap, process, exception, description, disposition) {
                Ok(failed) => self.end_signal(heap, process, failed),
                Err(error) => Step::Error(error),
            },
        }
    }

    /// The restart that `answer` names in the list of `description` is invoked as a handler of
    /// `exception` in this process would invoke it (§19.12.5, §5.5.4): `#resume` returns the
    /// argument from the signal, every other transfers to its establishment. The offered name is the
    /// innermost of its kind that the signal sees, and nothing has unwound since. Allocates nothing.
    fn apply_answer(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        exception: Oop,
        answer: Answer,
        description: Oop,
    ) -> Step {
        let found = (|| {
            let rows = rt_slot(heap, description, offer_description::ROWS)?;
            let row = rt_slot(heap, rows, answer.restart as usize)?;
            let signal = (process.signal_of(exception))
                .ok_or(VmError::Layout("an offer without its signal"))?;
            if rt_slot(heap, row, offered_restart::STANDARD)? == self.true_object {
                return Ok(Pending::Resume {
                    signal: process.frame_ref(signal),
                    value: rt_slot(heap, answer.arguments, 0)?,
                    evaluate: false,
                });
            }
            let name = rt_slot(heap, row, offered_restart::NAME)?;
            for (index, _) in process.restarts_below(signal) {
                if self.read_temp(heap, process, index, RESTART_NAME)? == name {
                    return Ok(Pending::Restart {
                        frame: process.frame_ref(index),
                        arguments: answer.arguments,
                    });
                }
            }
            Err(VmError::Layout("an offered restart without its frame"))
        })();
        match found {
            Ok(pending) => self.unwind(heap, process, pending),
            Err(error) => Step::Error(error),
        }
    }

    /// The offers whose condition `process` is handling (§19.12.9): a delivery point leaves them
    /// out.
    pub fn handled_offers(&self, heap: &Heap, process: &Process) -> Vec<OfferIdx> {
        process
            .handled_offers()
            .filter_map(|live| offer_of(heap, live))
            .collect()
    }

    /// The live offer by which `process` answers `offer`: an object of the runtime that every
    /// boundary refuses (ADR-041 J.5).
    pub fn new_live_offer(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        offer: PendingOffer,
    ) -> Result<Oop, VmError> {
        let class = self.require_class(w::LIVE_OFFER)?;
        let mark = self.scratch.len();
        self.scratch.push(offer.description);
        let request = AllocRequest::pointers(class, live_offer::SLOT_COUNT)
            .with_tag(Tag::RUNTIME)
            .in_class(AllocationClass::Admission);
        let allocated = self.alloc(heap, process, request);
        let description = self.scratch[mark];
        self.scratch.truncate(mark);
        let live = allocated?;
        let record = offer
            .offer
            .pack()
            .ok_or(VmError::Layout("an offer's index"))?;
        for (slot, value) in [
            (live_offer::RECORD, small(record)),
            (live_offer::DESCRIPTION, description),
            (live_offer::OWNER, small(Pid(process.pid).as_small())),
        ] {
            rt_set_slot(heap, live, slot, value)?;
        }
        Ok(live)
    }

    /// The delivery point of a join or of a collection's wait for settlement (§19.12.12): the
    /// earliest deliverable offer of the operation's children is signalled above the join's frame
    /// at `index`, under the cancellation mask that the wait was entered with (ADR-041 J.2). `None`
    /// where there is none, the owner then recorded as waiting for one.
    pub(crate) fn deliver_from_join(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        scope: ScopeIdx,
    ) -> Option<Step> {
        let channel = self.ledger.channel_of_scope(scope)?;
        let FrameKind::Native(NativeKind::StructuredJoin { accepts, .. }) =
            process.frames[index].kind
        else {
            return None;
        };
        let handled = self.handled_offers(heap, process);
        let offer = self.ledger.next_offer(channel, None, &handled, true)?;
        let live = match self.new_live_offer(heap, process, offer) {
            Ok(live) => live,
            Err(error) => return Some(Step::Error(error)),
        };
        self.scratch.push(live);
        let selector = self.intern(heap, process, b"privateDeliver");
        let live = self.scratch.pop().expect("pushed above");
        let selector = match selector {
            Ok(selector) => selector,
            Err(error) => return Some(Step::Error(error)),
        };
        let forks = self.ledger.with_scope(scope, |r| r.kind) == Some(ScopeKind::Forks);
        process.cancel.mask_depth -= 1;
        process.frames[index].kind = FrameKind::Native(NativeKind::StructuredJoin {
            scope,
            accepts,
            delivery: if forks {
                JoinDelivery::Join
            } else {
                JoinDelivery::Operation
            },
        });
        process.stack.push(live);
        Some(self.send(heap, process, selector, 0, None))
    }

    /// The handler of an offer has returned to the join at `index`, which waits again under its
    /// mask.
    pub(crate) fn resume_join_after_delivery(
        &self,
        process: &mut Process,
        index: usize,
        scope: ScopeIdx,
        accepts: bool,
    ) {
        let operands = process.frames[index].operand_base();
        process.stack.truncate(operands);
        process.cancel.mask_depth += 1;
        process.frames[index].kind = FrameKind::Native(NativeKind::StructuredJoin {
            scope,
            accepts,
            delivery: JoinDelivery::None,
        });
    }

    /// The channel of the task scope `scope` closes with its body (§19.12.10): the offers still
    /// pending are abandoned and their processes woken. An operation's stays open until it settles.
    pub(crate) fn close_scope_channel(&self, scope: ScopeIdx) {
        for pid in self.ledger.close_scope_channel(scope).processes() {
            self.sched.wake(pid);
        }
    }

    /// The record of the offer that `process` still waits with goes at its fatal end, which unwinds
    /// nothing and so never reads how the offer ended.
    pub(crate) fn discard_offer_wait(&self, process: &Process) {
        for frame in process.frames.iter() {
            if let FrameKind::Native(NativeKind::OfferWait {
                offer: Some(offer), ..
            }) = frame.kind
            {
                self.ledger.discard_offer(offer);
            }
        }
    }

    /// The channels that the ending process `pid` answers for close, before its outcome is published
    /// (§19.12.10; Companion §1.1).
    pub(crate) fn close_channels_of(&self, pid: Pid) {
        self.ledger.close_channels_of(pid, |process| {
            self.sched.wake(process);
        });
    }
}

/// `LiveOffer >> description` (`offerDescription`; §19.12.9): the description the offer was posted
/// with, for every holder: an alias in another process conveys nothing else. No program reads a slot
/// of an object of the runtime's.
pub fn live_offer_description(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let live = call.receiver(process);
    if !is_live_offer(interp, heap, live) {
        return Ok(PrimResult::Fail);
    }
    rt_slot(heap, live, live_offer::DESCRIPTION).map(PrimResult::Return)
}

/// The checks both `offerAnswer` and `offerDecline` make first (ADR-041 J.5): the receiver is a
/// live offer of the runtime's, and the running process supervises — `OwnershipError` before
/// anything else is looked at.
fn checked_offer(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<Result<OfferIdx, PrimResult>, VmError> {
    let live = call.receiver(process);
    if !is_live_offer(interp, heap, live) {
        return Ok(Err(PrimResult::Fail));
    }
    if rt_int(heap, live, live_offer::OWNER) != Ok(Pid(process.pid).as_small()) {
        return interp
            .signal_well_known_from_primitive(
                heap,
                process,
                call,
                w::OWNERSHIP_ERROR,
                "only the supervising process answers or declines an offer (§19.12.9)",
            )
            .map(Err);
    }
    Ok(offer_of(heap, live).ok_or(PrimResult::Fail))
}

/// `LiveOffer >> primAnswer: aName with: anArray` (`offerAnswer`; §19.12.9, §19.12.5): answers the
/// pending offer and wakes its process, `true`; `false`, without any effect, once the offer has
/// ended. Checked in this order, the offer pending until all of it has passed: the caller, the
/// offer, the name and the arguments (`InvalidAnswer`), each argument for the offering process
/// (`BoundaryViolation`). The state is tested again as the answer is accepted.
pub fn offer_answer(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let offer = match checked_offer(interp, heap, process, call)? {
        Ok(offer) => offer,
        Err(out) => return Ok(out),
    };
    let Some(recipient) = interp.ledger.offering_process(offer) else {
        return Ok(PrimResult::Return(interp.boolean(false)));
    };
    let (name, array) = (call.arg(process, 0), call.arg(process, 1));
    if !interp.is_array(heap, array) {
        return Ok(PrimResult::Fail);
    }
    let count = interp.logical_len(heap, array);
    let arguments = match read_arguments(interp, heap, process, array, count) {
        Ok(arguments) => arguments,
        Err(refused) => {
            return Ok(crate::primitives::fault(
                interp, heap, process, call, refused,
            ));
        }
    };
    let live = call.receiver(process);
    let description = rt_slot(heap, live, live_offer::DESCRIPTION)?;
    let rows = rt_slot(heap, description, offer_description::ROWS)?;
    let mut named = None;
    for number in 0..heap.len(rows) {
        let row = rt_slot(heap, rows, number)?;
        if rt_slot(heap, row, offered_restart::NAME)? == name {
            named = Some((number, rt_slot(heap, row, offered_restart::DECLARATION)?));
            break;
        }
    }
    let refusal = match named {
        None => Some("the offer has no restart of this name (§19.12.5)"),
        Some((_, declaration))
            if !crate::declarations::arguments_satisfy(interp, heap, declaration, &arguments) =>
        {
            Some("the arguments do not satisfy the declaration of the restart (§19.12.5)")
        }
        Some(_) => None,
    };
    if let Some(message) = refusal {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_ANSWER,
            message,
        );
    }
    let restart = named.map_or(0, |(number, _)| number);
    for &argument in &arguments {
        let verdict = mt_authority::boundary::validate(
            heap,
            &interp.authority,
            argument,
            mt_authority::boundary::Recipient::Child(recipient),
            mt_authority::boundary::Mode::RepeatedSharing,
        )
        .verdict;
        if let Err(violation) = verdict {
            return interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                w::BOUNDARY_VIOLATION,
                violation.describe(),
            );
        }
    }
    // Empty too: once the answer is accepted nothing may fail that it needs.
    let mark = interp.scratch.len();
    interp.scratch.extend_from_slice(&arguments);
    let array = interp.new_runtime_array(heap, process, arguments.len());
    let rooted = interp.scratch.split_off(mark);
    let array = array?;
    for (index, &argument) in rooted.iter().enumerate() {
        rt_set_slot(heap, array, index, argument)?;
    }
    heap.set_tag(array, Tag::VALUE);
    // ADR-037 C.4: the arguments enter the ledger, for another process.
    heap.local_escape(array);
    let answer = Answer {
        restart: restart as u32,
        arguments: array,
    };
    let accepted = interp.ledger.answer_offer(offer, answer);
    if let Some(pid) = accepted {
        interp.sched.wake(pid);
    }
    Ok(PrimResult::Return(interp.boolean(accepted.is_some())))
}

/// `LiveOffer >> primDecline` (`offerDecline`; §19.12.9): declines the pending offer and wakes its
/// process, `true`; `false`, without any effect, once the offer has ended. Checks as
/// [`offer_answer`].
pub fn offer_decline(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let offer = match checked_offer(interp, heap, process, call)? {
        Ok(offer) => offer,
        Err(out) => return Ok(out),
    };
    let declined = interp.ledger.decline_offer(offer);
    if let Some(pid) = declined {
        interp.sched.wake(pid);
    }
    Ok(PrimResult::Return(interp.boolean(declined.is_some())))
}

/// Whether the owner of the scoped result `handle` is delivered offers while it waits for the fork
/// (§19.12.12): the scope has a channel, whichever of its children is supervised.
pub fn scope_offers(interp: &Interpreter, heap: &Heap, handle: Oop) -> bool {
    scope_of_result(heap, handle)
        .is_some_and(|scope| interp.ledger.channel_of_scope(scope).is_some())
}

/// The scope whose fork the scoped result `handle` observes; `None` once the scope has exited, when
/// every fork has settled.
pub fn scope_of_result(heap: &Heap, handle: Oop) -> Option<ScopeIdx> {
    let scope = rt_slot(heap, handle, scoped_result::SCOPE).ok()?;
    crate::structured::scope_index(heap, scope)
}
