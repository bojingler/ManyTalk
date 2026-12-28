//! Offer channels and the offers posted on them (§19.12.8–19.12.10; ADR-041 I): what a supervised
//! child asks of its supervising execution while it waits at its signal point.
//!
//! - An [`OfferChannel`] joins the children that one facility supervises — a future's or a task's
//!   single producer, or all supervised children of a scope, a collection or a reduction — to the
//!   process that answers for them. It holds the pending offers in posting order.
//! - An [`OfferRecord`] is one offer. It is `Pending` from [`Ledger::post_offer`] on and ends once,
//!   as `Answered`, `Declined`, `Abandoned` or `Withdrawn` ([`OfferState`]). The offering process
//!   reads the ending and frees the record ([`Ledger::take_ended_offer`]); until then the
//!   description and the answer's arguments are roots of the collector.
//!
//! **One lock.** Both slabs lie behind the ledger's offers' lock, the last in the lock order (actor
//! → scope → child shard → lease → endpoint → offers). No function here takes another lock or
//! calls anything of its caller's while it holds this one, so a caller may hold any other. Every
//! change of an offer's state happens under it, which orders an answer against a cancellation
//! request, a closing and a decline: the first ends the offer, and the others find it ended.
//!
//! **Whoever ends an offer wakes its process**, after the offer has ended and with this lock
//! released. The functions here wake nobody but answer whom to wake: an answer and a decline the
//! one process, a closing all whose offers it ended ([`EndedOffers`]). No other wake follows them:
//! a scope's settlement or its cancellation reaches its members for reasons of its own.
//!
//! **A request for cancellation** has three steps, in this order whatever its source: it sets the
//! cancellation word, ends the offer ([`Ledger::withdraw_offer_of`] for one process,
//! [`Ledger::withdraw_offers`] for the members of a scope), and wakes the process, as it wakes one
//! in any other wait. Posting reads the word under this lock. So either the request finds the
//! offer or the posting finds the request, and no answer is accepted after a request. Where the
//! process waits inside a cleanup block, the request is deferred (§8.4) and the offer ends as
//! `Abandoned`, else as `Withdrawn`.
//!
//! **A closed channel** takes no further offer. It keeps how it was closed ([`Closing`]), so a child
//! that arrives afterwards ends as one that waited: as cancelled where the cancellation went with the
//! closing, whichever of the two the runtime did first ([`Refusal`]). An index of a channel or an
//! offer whose record is gone reads as closed or ended: the generation tells a reused slot.

use std::collections::VecDeque;
use std::sync::MutexGuard;
use std::sync::atomic::{AtomicBool, Ordering};

use mt_core::{ChannelIdx, NoAllocZone, OfferIdx, Oop, Pid};

use crate::{Ledger, Slab, lock};

/// The states of an offer (§19.12.8): `Pending`, then exactly one of the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OfferState {
    /// The offering process waits at its signal point.
    Pending,
    /// An answer was accepted; the process invokes the restart it names.
    Answered,
    /// The supervising execution declined; the signal goes on as unhandled.
    Declined,
    /// The channel closed, or cancellation was requested while the process waited inside a cleanup
    /// block; the signal goes on as unhandled.
    Abandoned,
    /// Cancellation was requested; the process takes the cancellation transfer.
    Withdrawn,
}

/// An accepted answer (§19.12.5): the restart by its number in the list that the offer point
/// computed, so that no selection by name is repeated, and the arguments in an Array of the
/// runtime's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
    /// The number of the restart in the offer's list, from 0.
    pub restart: u32,
    /// The Array of the arguments, empty where the restart takes none: the offering process
    /// allocates nothing to apply an accepted answer.
    pub arguments: Oop,
}

/// What ends every pending offer of a channel at once. A closed channel keeps it, for a child that
/// arrives later ([`Refusal`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closing {
    /// The channel closes and nobody requested cancellation (§19.12.10): the offers are abandoned.
    Abandon,
    /// The cancellation of the children goes with the closing: it was requested before (a scope,
    /// §10.5), or is requested in the same event (§4.20.2, a `Pending` endpoint abandoned). The
    /// offers are withdrawn, and abandoned inside a cleanup block.
    Withdraw,
}

/// Why a child cannot offer (§19.12.10; ADR-041 I.2), decided under the offers' lock from the
/// child's cancellation word and from how its channel was closed. One of the two is enough: the
/// request of an abandonment sets the word after the closing (ADR-041 K), that of a scope before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Cancellation has been requested, and the child is outside every cleanup block. It takes the
    /// cancellation transfer from its signal point and ends as cancelled.
    Cancelled,
    /// The channel has closed, or a cleanup block defers a request (§8.4). The offer point goes on
    /// with its lapse.
    Lapsed,
}

/// What an offer is posted with.
#[derive(Clone, Copy, Debug)]
pub struct OfferInit {
    /// The offering process.
    pub process: Pid,
    /// Whether it reached its offer point inside a cleanup block (§8.4).
    pub in_cleanup: bool,
    /// The `OfferDescription`.
    pub description: Oop,
}

/// What became of a posting ([`Ledger::post_offer`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Posting {
    /// The offer is pending, and the process waits. `wake` names the supervising process if it
    /// waits for an offer of this channel.
    Posted {
        /// The supervising process, to be woken.
        wake: Option<Pid>,
    },
    /// Nothing was posted.
    Refused(Refusal),
}

/// A pending offer as the supervising execution finds it ([`Ledger::next_offer`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PendingOffer {
    /// The offer.
    pub offer: OfferIdx,
    /// The offering process.
    pub process: Pid,
    /// The `OfferDescription`.
    pub description: Oop,
}

/// An offer that has ended, as the offering process takes it ([`Ledger::take_ended_offer`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndedOffer {
    /// How it ended; never [`OfferState::Pending`].
    pub state: OfferState,
    /// The answer of an `Answered` one.
    pub answer: Option<Answer>,
    /// The `OfferDescription` it was posted with.
    pub description: Oop,
}

/// The processes whose offers one event ended, for the caller to wake once it holds no lock that
/// the scheduler must not meet. Allocates nothing: it is the channel's queue itself.
#[derive(Debug, Default)]
#[must_use = "the processes whose offers ended have to be woken"]
pub struct EndedOffers(VecDeque<Queued>);

impl EndedOffers {
    /// The processes, in the order in which they had posted.
    pub fn processes(&self) -> impl Iterator<Item = Pid> + '_ {
        self.0.iter().map(|queued| queued.process)
    }

    /// Whether no offer was ended.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A place in a channel's queue.
#[derive(Clone, Copy, Debug)]
struct Queued {
    offer: OfferIdx,
    process: Pid,
}

/// A channel between supervised children and their supervising execution (§19.12.8).
#[derive(Debug)]
struct OfferChannel {
    /// The process that answers and declines, fixed at creation.
    supervisor: Pid,
    /// How it was closed first; `None` while offers may still be posted.
    closed: Option<Closing>,
    /// The pending offers in posting order.
    pending: VecDeque<Queued>,
    /// Offers reserved and not yet posted: `pending` has room for them.
    reserved: usize,
    /// Whether the supervising process waits for an offer of this channel.
    awaited: bool,
}

/// One offer, from its posting until the offering process has read its ending.
#[derive(Debug)]
struct OfferRecord {
    channel: ChannelIdx,
    process: Pid,
    in_cleanup: bool,
    state: OfferState,
    description: Oop,
    answer: Option<Answer>,
}

impl OfferRecord {
    /// How a request for cancellation ends this offer (§8.4, §19.12.10).
    fn requested(&self) -> OfferState {
        if self.in_cleanup {
            OfferState::Abandoned
        } else {
            OfferState::Withdrawn
        }
    }
}

/// The channels and the offers, behind the ledger's offers' lock.
#[derive(Debug, Default)]
pub(crate) struct OfferTable {
    channels: Slab<OfferChannel>,
    offers: Slab<OfferRecord>,
    /// Slots of `offers` taken by [`Ledger::reserve_offer`] and not yet filled.
    reserved: usize,
}

impl OfferTable {
    /// [`Ledger::age_free_slots`]'s part.
    #[cfg(debug_assertions)]
    pub(crate) fn age_free(&mut self, generation: u32) {
        self.channels.age_free(generation);
        self.offers.age_free(generation);
    }

    /// [`Ledger::retired_slots`]' part: the offers'.
    #[cfg(debug_assertions)]
    pub(crate) fn retired(&self) -> u32 {
        self.offers.retired
    }

    fn channel(&mut self, idx: ChannelIdx) -> Option<&mut OfferChannel> {
        self.channels.get_mut(idx.slot, idx.generation)
    }

    fn offer(&mut self, idx: OfferIdx) -> Option<&mut OfferRecord> {
        self.offers.get_mut(idx.slot, idx.generation)
    }

    /// Closes `channel` and ends its pending offers; the first closing stays.
    fn close(&mut self, channel: ChannelIdx, closing: Closing) -> EndedOffers {
        if let Some(record) = self.channel(channel) {
            record.closed.get_or_insert(closing);
        }
        self.end_all(channel, closing)
    }

    /// Why a child of `channel` cannot offer now; `None` where it can. A freed channel has closed.
    fn refusal(
        &mut self,
        channel: ChannelIdx,
        requested: &AtomicBool,
        in_cleanup: bool,
    ) -> Option<Refusal> {
        let closed = (self.channel(channel)).map_or(Some(Closing::Abandon), |c| c.closed);
        let cancelled = requested.load(Ordering::Acquire) || closed == Some(Closing::Withdraw);
        match (cancelled, closed) {
            (true, _) if !in_cleanup => Some(Refusal::Cancelled),
            (false, None) => None,
            _ => Some(Refusal::Lapsed),
        }
    }

    /// Ends the pending offer `idx` as `state` and takes it out of its channel's queue; the process
    /// to wake, or `None` if the offer has ended before.
    fn end(&mut self, idx: OfferIdx, state: OfferState, answer: Option<Answer>) -> Option<Pid> {
        let record = self.offer(idx)?;
        if record.state != OfferState::Pending {
            return None;
        }
        record.state = state;
        record.answer = answer;
        let (channel, process) = (record.channel, record.process);
        self.unqueue(channel, idx);
        Some(process)
    }

    /// Ends every pending offer of `channel` and answers its queue.
    fn end_all(&mut self, channel: ChannelIdx, closing: Closing) -> EndedOffers {
        let Some(record) = self.channel(channel) else {
            return EndedOffers::default();
        };
        let ended = std::mem::take(&mut record.pending);
        for queued in &ended {
            if let Some(offer) = self.offer(queued.offer) {
                debug_assert_eq!(offer.state, OfferState::Pending, "only pending ones queue");
                offer.state = match closing {
                    Closing::Abandon => OfferState::Abandoned,
                    Closing::Withdraw => offer.requested(),
                };
            }
        }
        EndedOffers(ended)
    }

    fn unqueue(&mut self, channel: ChannelIdx, idx: OfferIdx) {
        if let Some(channel) = self.channel(channel)
            && let Some(at) = channel.pending.iter().position(|q| q.offer == idx)
        {
            channel.pending.remove(at);
        }
    }

    /// Hands the reserved slot `idx` and the place in the queue of `channel` back.
    fn unreserve(&mut self, channel: ChannelIdx, idx: OfferIdx) {
        self.offers.put_free(idx.slot);
        self.reserved -= 1;
        if let Some(channel) = self.channel(channel) {
            channel.reserved -= 1;
        }
    }

    /// Visits the oops of the offers (§4.12.4): a pending one's description, an answered one's
    /// arguments until the offering process has read them.
    pub(crate) fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for offer in self.offers.iter_mut() {
            visitor(&mut offer.description);
            if let Some(answer) = &mut offer.answer {
                visitor(&mut answer.arguments);
            }
        }
    }
}

impl Ledger {
    fn offers(&self) -> MutexGuard<'_, OfferTable> {
        lock(&self.offers)
    }

    /// Opens a channel whose offers `supervisor` answers: before the acceptance of the first child
    /// that will use it, whose record names it. May allocate.
    pub fn open_channel(&self, supervisor: Pid) -> ChannelIdx {
        let mut table = self.offers();
        let needed = table.channels.len() + 1;
        table.channels.ensure_capacity(needed);
        let (slot, generation) = table
            .channels
            .insert(OfferChannel {
                supervisor,
                closed: None,
                pending: VecDeque::new(),
                reserved: 0,
                awaited: false,
            })
            .expect("a slot has just been made");
        self.offer_supervisors.add(supervisor);
        ChannelIdx::new(slot, generation)
    }

    /// Closes `channel` (§19.12.10): no further offer is posted on it, and the pending ones end as
    /// `closing` says, which also decides for a child that arrives later. Answers whom to wake.
    /// Without effect on a channel that is closed or freed. Allocates nothing.
    pub fn close_channel(&self, channel: ChannelIdx, closing: Closing) -> EndedOffers {
        let _zone = NoAllocZone::enter();
        self.offers().close(channel, closing)
    }

    /// Closes every channel that `supervisor` answers for and wakes the offering processes through
    /// `wake`, with no lock of the ledger held: the termination of a supervising process, before
    /// its outcome is published (Companion §1.1). Costs one read where `supervisor` answers for no
    /// channel. Allocates nothing.
    pub fn close_channels_of(&self, supervisor: Pid, mut wake: impl FnMut(Pid)) {
        if !self.offer_supervisors.may_hold(supervisor) {
            return;
        }
        let _zone = NoAllocZone::enter();
        let mut from = 0;
        loop {
            let (slot, ended) = {
                let mut table = self.offers();
                let next = table
                    .channels
                    .live_slots()
                    .filter(|&slot| slot >= from)
                    .filter_map(|slot| Some((slot, table.channels.entry_at(slot)?)))
                    .find(|(_, (_, c))| c.supervisor == supervisor && c.closed.is_none())
                    .map(|(slot, (generation, _))| ChannelIdx::new(slot, generation));
                let Some(channel) = next else { return };
                (channel.slot, table.close(channel, Closing::Abandon))
            };
            ended.processes().for_each(&mut wake);
            from = slot + 1;
        }
    }

    /// Frees the record of `channel` once nothing will use it: the child has settled, the scope or
    /// the operation is freed, or the creation was refused. The channel has been closed if a child
    /// was ever accepted with it.
    pub fn free_channel(&self, channel: ChannelIdx) {
        let freed = self
            .offers()
            .channels
            .remove(channel.slot, channel.generation);
        if let Some(record) = freed {
            debug_assert!(
                record.pending.is_empty() && record.reserved == 0,
                "a channel is freed after its offers have ended"
            );
            self.offer_supervisors.remove(record.supervisor);
        }
    }

    /// Whether `channel` still takes offers.
    pub fn channel_is_open(&self, channel: ChannelIdx) -> bool {
        (self.offers().channel(channel)).is_some_and(|c| c.closed.is_none())
    }

    /// Why a child of `channel` cannot offer now, `None` where it can: the look before its offer is
    /// described. `requested` is its cancellation word, `in_cleanup` says that it is inside a
    /// cleanup block. [`reserve_offer`](Self::reserve_offer) and [`post_offer`](Self::post_offer)
    /// look again.
    pub fn offer_refusal(
        &self,
        channel: ChannelIdx,
        requested: &AtomicBool,
        in_cleanup: bool,
    ) -> Option<Refusal> {
        self.offers().refusal(channel, requested, in_cleanup)
    }

    /// Reserves what an offer on `channel` needs until its end, step 3 of §19.12.8: its record and
    /// its place in the queue. The index is that of the offer once it is posted;
    /// [`release_offer`](Self::release_offer) hands it back where nothing will be. Refuses as
    /// [`offer_refusal`](Self::offer_refusal) does. May allocate.
    pub fn reserve_offer(
        &self,
        channel: ChannelIdx,
        requested: &AtomicBool,
        in_cleanup: bool,
    ) -> Result<OfferIdx, Refusal> {
        let mut table = self.offers();
        if let Some(refusal) = table.refusal(channel, requested, in_cleanup) {
            return Err(refusal);
        }
        let record = (table.channel(channel)).expect("a channel without a record refuses");
        record.reserved += 1;
        record.pending.reserve(record.reserved);
        table.reserved += 1;
        let needed = table.offers.len() + table.reserved;
        table.offers.ensure_capacity(needed);
        let (slot, generation) = table.offers.take_free().expect("a slot has just been made");
        Ok(OfferIdx::new(slot, generation))
    }

    /// Hands a reservation back: nothing will be posted.
    pub fn release_offer(&self, channel: ChannelIdx, offer: OfferIdx) {
        self.offers().unreserve(channel, offer);
    }

    /// Posts the reserved offer (§19.12.8, "Posting linearization") or says why not, and hands the
    /// reservation back then. `requested` is the offering process's cancellation word, read under
    /// the lock with the channel's state ([`Refusal`]). Allocates nothing.
    pub fn post_offer(
        &self,
        channel: ChannelIdx,
        offer: OfferIdx,
        init: OfferInit,
        requested: &AtomicBool,
    ) -> Posting {
        let _zone = NoAllocZone::enter();
        let mut table = self.offers();
        if let Some(refusal) = table.refusal(channel, requested, init.in_cleanup) {
            table.unreserve(channel, offer);
            return Posting::Refused(refusal);
        }
        let record = (table.channel(channel)).expect("a channel without a record refuses");
        record.reserved -= 1;
        record.pending.push_back(Queued {
            offer,
            process: init.process,
        });
        let wake = std::mem::take(&mut record.awaited).then_some(record.supervisor);
        table.reserved -= 1;
        let filled = table.offers.insert_taken(
            offer.slot,
            offer.generation,
            OfferRecord {
                channel,
                process: init.process,
                in_cleanup: init.in_cleanup,
                state: OfferState::Pending,
                description: init.description,
                answer: None,
            },
        );
        debug_assert!(filled, "a reserved slot is free under its generation");
        Posting::Posted { wake }
    }

    /// The earliest pending offer of `channel` that is not among `handled`, the offers whose
    /// condition the supervising process is handling (§19.12.9); of the child `process` alone where
    /// one is named. Without one, and where `await_it` is set, the supervising process is recorded
    /// as waiting, under the same lock, so that a later posting wakes it.
    pub fn next_offer(
        &self,
        channel: ChannelIdx,
        process: Option<Pid>,
        handled: &[OfferIdx],
        await_it: bool,
    ) -> Option<PendingOffer> {
        let mut table = self.offers();
        let record = table.channel(channel)?;
        let found = record
            .pending
            .iter()
            .find(|q| process.is_none_or(|p| p == q.process) && !handled.contains(&q.offer))
            .copied();
        record.awaited = found.is_none() && await_it && record.closed.is_none();
        let Queued { offer, process } = found?;
        let description = table.offer(offer)?.description;
        Some(PendingOffer {
            offer,
            process,
            description,
        })
    }

    /// The state of `offer`; `None` once the offering process has read its ending.
    pub fn offer_state(&self, offer: OfferIdx) -> Option<OfferState> {
        self.offers().offer(offer).map(|r| r.state)
    }

    /// The process that waits for an answer to `offer`; `None` once the offer has ended.
    pub fn offering_process(&self, offer: OfferIdx) -> Option<Pid> {
        self.offers()
            .offer(offer)
            .filter(|r| r.state == OfferState::Pending)
            .map(|r| r.process)
    }

    /// Accepts `answer` for `offer` (§19.12.9, "Answer linearization"): the offering process, to be
    /// woken, or `None` if the offer has ended, without any effect then. The caller has checked who
    /// answers, the name and the arguments. Allocates nothing.
    pub fn answer_offer(&self, offer: OfferIdx, answer: Answer) -> Option<Pid> {
        let _zone = NoAllocZone::enter();
        self.offers().end(offer, OfferState::Answered, Some(answer))
    }

    /// Declines `offer`: the offering process, to be woken, or `None` if the offer has ended.
    /// Allocates nothing.
    pub fn decline_offer(&self, offer: OfferIdx) -> Option<Pid> {
        let _zone = NoAllocZone::enter();
        self.offers().end(offer, OfferState::Declined, None)
    }

    /// Ends the pending offer of `process` on `channel`, because its cancellation has been
    /// requested: the caller has set its cancellation word before (§19.12.10). Answers whether
    /// there was one. The caller wakes the process afterwards. Allocates nothing.
    pub fn withdraw_offer_of(&self, channel: ChannelIdx, process: Pid) -> bool {
        let _zone = NoAllocZone::enter();
        let mut table = self.offers();
        let Some(offer) = table.channel(channel).and_then(|c| {
            c.pending
                .iter()
                .find(|q| q.process == process)
                .map(|q| q.offer)
        }) else {
            return false;
        };
        let state = table
            .offer(offer)
            .map_or(OfferState::Withdrawn, |r| r.requested());
        table.end(offer, state, None).is_some()
    }

    /// Ends every pending offer of `channel`, because the cancellation of all its children has been
    /// requested: the caller has set the word they share before, and wakes them all afterwards,
    /// offering or not. The channel stays open; what a child posts afterwards, with a reservation
    /// made before or after, finds the word. Answers whether there was an offer. Allocates nothing.
    pub fn withdraw_offers(&self, channel: ChannelIdx) -> bool {
        let _zone = NoAllocZone::enter();
        let ended = self.offers().end_all(channel, Closing::Withdraw);
        !ended.is_empty()
    }

    /// The offering process reads how its offer ended and frees the record; `None` while the offer
    /// is pending. Allocates nothing.
    pub fn take_ended_offer(&self, offer: OfferIdx) -> Option<EndedOffer> {
        let mut table = self.offers();
        if table.offer(offer)?.state == OfferState::Pending {
            return None;
        }
        let record = table.offers.remove(offer.slot, offer.generation)?;
        Some(EndedOffer {
            state: record.state,
            answer: record.answer,
            description: record.description,
        })
    }

    /// Frees the record of an offer whose process ends without reading it (a fatal end), pending or
    /// not. Without effect on a stale index.
    pub fn discard_offer(&self, offer: OfferIdx) {
        let mut table = self.offers();
        if let Some(record) = table.offers.remove(offer.slot, offer.generation) {
            table.unqueue(record.channel, offer);
        }
    }

    /// The live channels and the live offers.
    pub fn offer_counts(&self) -> (usize, usize) {
        let table = self.offers();
        (table.channels.len(), table.offers.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUPERVISOR: Pid = Pid(2);
    const CHILD: Pid = Pid(3);

    fn oop(value: i64) -> Oop {
        Oop::small_integer(value).unwrap()
    }

    fn init(process: Pid, in_cleanup: bool) -> OfferInit {
        OfferInit {
            process,
            in_cleanup,
            description: oop(process.0 as i64),
        }
    }

    fn answer() -> Answer {
        Answer {
            restart: 1,
            arguments: oop(70),
        }
    }

    /// Posts an offer of `process` on `channel`; the cancellation word is clear.
    fn post(ledger: &Ledger, channel: ChannelIdx, process: Pid, in_cleanup: bool) -> OfferIdx {
        let word = AtomicBool::new(false);
        let offer =
            (ledger.reserve_offer(channel, &word, in_cleanup)).expect("the channel is open");
        let posting = ledger.post_offer(channel, offer, init(process, in_cleanup), &word);
        assert!(matches!(posting, Posting::Posted { .. }));
        offer
    }

    fn pids(ended: &EndedOffers) -> Vec<Pid> {
        ended.processes().collect()
    }

    /// The events that end a pending offer.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum End {
        Answer,
        Decline,
        Request,
        RequestAll,
        Close,
        CloseAndRequest,
        Terminate,
    }

    const ENDS: [End; 7] = [
        End::Answer,
        End::Decline,
        End::Request,
        End::RequestAll,
        End::Close,
        End::CloseAndRequest,
        End::Terminate,
    ];

    impl End {
        /// Performs the event; whether it ended the offer.
        fn run(self, ledger: &Ledger, channel: ChannelIdx, offer: OfferIdx) -> bool {
            match self {
                End::Answer => ledger.answer_offer(offer, answer()) == Some(CHILD),
                End::Decline => ledger.decline_offer(offer) == Some(CHILD),
                End::Request => ledger.withdraw_offer_of(channel, CHILD),
                End::RequestAll => ledger.withdraw_offers(channel),
                End::Close => !ledger.close_channel(channel, Closing::Abandon).is_empty(),
                End::CloseAndRequest => {
                    !ledger.close_channel(channel, Closing::Withdraw).is_empty()
                }
                End::Terminate => {
                    let mut woken = Vec::new();
                    ledger.close_channels_of(SUPERVISOR, |pid| woken.push(pid));
                    woken == [CHILD]
                }
            }
        }

        fn state(self, in_cleanup: bool) -> OfferState {
            match self {
                End::Answer => OfferState::Answered,
                End::Decline => OfferState::Declined,
                End::Close | End::Terminate => OfferState::Abandoned,
                End::Request | End::RequestAll | End::CloseAndRequest => {
                    if in_cleanup {
                        OfferState::Abandoned
                    } else {
                        OfferState::Withdrawn
                    }
                }
            }
        }
    }

    #[test]
    fn of_two_events_that_end_an_offer_the_first_wins() {
        // §19.12.8: a pending offer ends in exactly one way. Every ordered pair of events, for a
        // process that waits inside a cleanup block and outside.
        for in_cleanup in [false, true] {
            for first in ENDS {
                for second in ENDS {
                    let ledger = Ledger::default();
                    let channel = ledger.open_channel(SUPERVISOR);
                    let offer = post(&ledger, channel, CHILD, in_cleanup);
                    assert_eq!(ledger.offer_state(offer), Some(OfferState::Pending));
                    assert_eq!(ledger.take_ended_offer(offer), None, "still pending");
                    assert_eq!(ledger.offering_process(offer), Some(CHILD));
                    assert!(first.run(&ledger, channel, offer), "{first:?}");
                    assert!(
                        !second.run(&ledger, channel, offer),
                        "{first:?}, then {second:?}: the offer has ended"
                    );
                    assert_eq!(ledger.offering_process(offer), None, "nobody waits");
                    let ended = ledger.take_ended_offer(offer).unwrap();
                    assert_eq!(
                        ended,
                        EndedOffer {
                            state: first.state(in_cleanup),
                            answer: (first == End::Answer).then(answer),
                            description: oop(3),
                        },
                        "{first:?}, then {second:?}"
                    );
                    assert_eq!(ledger.offer_state(offer), None, "the record is freed");
                    assert!(!second.run(&ledger, channel, offer), "a stale index");
                    assert!(ledger.close_channel(channel, Closing::Abandon).is_empty());
                    ledger.free_channel(channel);
                    assert_eq!(ledger.offer_counts(), (0, 0));
                }
            }
        }
    }

    #[test]
    fn a_request_finds_the_offer_or_the_posting_finds_the_request() {
        // ADR-041 I.3: the request sets the word and then ends the offer, the posting reads the word
        // under the lock. Every order of the request's two steps with the posting and an answer:
        // once the request is complete no offer is pending and none is answered.
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Step {
            SetWord,
            End,
            Post,
            Answer,
        }
        let mut orders = Vec::new();
        for a in 0..4 {
            for b in 0..4 {
                for c in 0..4 {
                    for d in 0..4 {
                        let order = [a, b, c, d];
                        // A permutation in which the word is set before the offer ends, and the
                        // posting comes before the answer.
                        let at = |step: usize| order.iter().position(|&s| s == step);
                        if let (Some(set), Some(end), Some(post), Some(answer)) =
                            (at(0), at(1), at(2), at(3))
                            && set < end
                            && post < answer
                        {
                            orders.push(order);
                        }
                    }
                }
            }
        }
        assert_eq!(orders.len(), 6);
        for in_cleanup in [false, true] {
            for order in &orders {
                let ledger = Ledger::default();
                let channel = ledger.open_channel(SUPERVISOR);
                let word = AtomicBool::new(false);
                let offer = (ledger.reserve_offer(channel, &word, in_cleanup)).unwrap();
                let (mut posting, mut answered, mut requested) = (None, false, false);
                for &step in order {
                    match [Step::SetWord, Step::End, Step::Post, Step::Answer][step] {
                        Step::SetWord => word.store(true, Ordering::Release),
                        Step::End => {
                            ledger.withdraw_offer_of(channel, CHILD);
                            requested = true;
                        }
                        Step::Post => {
                            posting = Some(ledger.post_offer(
                                channel,
                                offer,
                                init(CHILD, in_cleanup),
                                &word,
                            ));
                        }
                        Step::Answer => {
                            answered = ledger.answer_offer(offer, answer()).is_some();
                            assert!(!(answered && requested), "{order:?}: after a request");
                        }
                    }
                }
                assert_ne!(ledger.offer_state(offer), Some(OfferState::Pending));
                match posting.unwrap() {
                    Posting::Posted { .. } => {
                        let ended = ledger.take_ended_offer(offer).unwrap();
                        let expected = if answered {
                            OfferState::Answered
                        } else {
                            End::Request.state(in_cleanup)
                        };
                        assert_eq!(ended.state, expected, "{order:?}");
                    }
                    Posting::Refused(Refusal::Cancelled) => assert!(!in_cleanup, "{order:?}"),
                    Posting::Refused(Refusal::Lapsed) => assert!(in_cleanup, "{order:?}"),
                }
                assert_eq!(ledger.offer_counts(), (1, 0), "{order:?}");
            }
        }
    }

    #[test]
    fn a_child_that_comes_after_a_closing_or_a_request_ends_as_one_that_waited() {
        // §19.12.10: a child whose channel has closed makes no further live offers. ADR-041 I.2: it is
        // cancelled if the closing was a withdrawal or its word is set, so that nobody sees one
        // without the other; a cleanup block defers both (§8.4). The three looks of an offer point
        // decide alike, and the first closing stays.
        use Closing::{Abandon, Withdraw};
        let closings = [None, Some(Abandon), Some(Withdraw)];
        for (first, second) in closings.map(|c| closings.map(|d| (c, d))).concat() {
            for (requested, in_cleanup) in
                [(false, false), (false, true), (true, false), (true, true)]
            {
                let ledger = Ledger::default();
                let channel = ledger.open_channel(SUPERVISOR);
                let word = AtomicBool::new(false);
                let offer = ledger.reserve_offer(channel, &word, in_cleanup).unwrap();
                for closing in [first, second].into_iter().flatten() {
                    assert!(ledger.close_channel(channel, closing).is_empty());
                }
                word.store(requested, Ordering::Release);
                let closed = first.or(second);
                assert_eq!(ledger.channel_is_open(channel), closed.is_none());
                let cancelled = requested || closed == Some(Withdraw);
                let expected = match (cancelled, in_cleanup) {
                    (true, false) => Some(Refusal::Cancelled),
                    (false, _) if closed.is_none() => None,
                    _ => Some(Refusal::Lapsed),
                };
                let case = (first, second, requested, in_cleanup);
                let look = |ledger: &Ledger| ledger.offer_refusal(channel, &word, in_cleanup);
                assert_eq!(look(&ledger), expected, "{case:?}");
                let again = ledger.reserve_offer(channel, &word, in_cleanup);
                assert_eq!(again.err(), expected, "{case:?}");
                if let Ok(again) = again {
                    ledger.release_offer(channel, again);
                }
                let posting = ledger.post_offer(channel, offer, init(CHILD, in_cleanup), &word);
                match expected {
                    Some(refusal) => assert_eq!(posting, Posting::Refused(refusal), "{case:?}"),
                    None => {
                        assert_eq!(posting, Posting::Posted { wake: None });
                        ledger.discard_offer(offer);
                    }
                }
                ledger.free_channel(channel);
                assert_eq!(ledger.offer_counts(), (0, 0));
                // A stale index is a channel that has closed.
                let gone = if requested && !in_cleanup {
                    Refusal::Cancelled
                } else {
                    Refusal::Lapsed
                };
                assert_eq!(look(&ledger), Some(gone), "{case:?}");
            }
        }
    }

    #[test]
    fn a_reservation_that_is_released_leaves_nothing() {
        let ledger = Ledger::default();
        let channel = ledger.open_channel(SUPERVISOR);
        let word = AtomicBool::new(false);
        let [first, second] =
            [(); 2].map(|()| ledger.reserve_offer(channel, &word, false).unwrap());
        assert_ne!(first, second);
        ledger.release_offer(channel, first);
        let posting = ledger.post_offer(channel, second, init(CHILD, false), &word);
        assert_eq!(posting, Posting::Posted { wake: None });
        assert_eq!(ledger.offer_counts(), (1, 1));
        ledger.discard_offer(second);
        assert_eq!(ledger.next_offer(channel, None, &[], false), None);
        ledger.free_channel(channel);
        assert_eq!(ledger.offer_counts(), (0, 0));
    }

    #[test]
    fn offers_are_delivered_in_posting_order_without_those_being_handled() {
        // §19.12.9: "the earliest posted offer of its facility that is pending and is not already
        // being handled".
        let ledger = Ledger::default();
        let channel = ledger.open_channel(SUPERVISOR);
        let offers: Vec<OfferIdx> = (3..6)
            .map(|pid| post(&ledger, channel, Pid(pid), false))
            .collect();
        let next = |process, handled: &[OfferIdx]| {
            ledger
                .next_offer(channel, process, handled, false)
                .map(|found| found.offer)
        };
        assert_eq!(next(None, &[]), Some(offers[0]));
        assert_eq!(next(None, &offers[..1]), Some(offers[1]));
        assert_eq!(next(None, &offers), None);
        assert_eq!(next(Some(Pid(5)), &[]), Some(offers[2]));
        assert_eq!(next(Some(Pid(5)), &offers[2..]), None);
        assert_eq!(next(Some(Pid(9)), &[]), None);
        assert_eq!(ledger.decline_offer(offers[1]), Some(Pid(4)));
        assert_eq!(next(None, &offers[..1]), Some(offers[2]));
        assert_eq!(
            ledger.next_offer(channel, None, &[], false),
            Some(PendingOffer {
                offer: offers[0],
                process: Pid(3),
                description: oop(3),
            })
        );
    }

    #[test]
    fn a_posting_wakes_the_supervisor_that_waits_and_no_other() {
        let ledger = Ledger::default();
        let channel = ledger.open_channel(SUPERVISOR);
        let word = AtomicBool::new(false);
        let try_post = |process| {
            let offer = ledger.reserve_offer(channel, &word, false).unwrap();
            let posting = ledger.post_offer(channel, offer, init(process, false), &word);
            (offer, posting)
        };
        let (first, posting) = try_post(Pid(3));
        assert_eq!(posting, Posting::Posted { wake: None }, "nobody waits");
        assert!(ledger.next_offer(channel, None, &[], true).is_some());
        let (_, posting) = try_post(Pid(4));
        assert_eq!(posting, Posting::Posted { wake: None }, "it found an offer");
        let handled = [first];
        assert_eq!(ledger.decline_offer(first), Some(Pid(3)));
        assert!(ledger.next_offer(channel, None, &handled, true).is_some());
        assert!(ledger.withdraw_offers(channel));
        assert_eq!(ledger.next_offer(channel, None, &[], true), None);
        let (_, posting) = try_post(Pid(5));
        let wake = Some(SUPERVISOR);
        assert_eq!(posting, Posting::Posted { wake }, "it waits");
        let (_, posting) = try_post(Pid(6));
        assert_eq!(posting, Posting::Posted { wake: None }, "woken once");
    }

    #[test]
    fn closing_a_channel_ends_all_its_offers_and_no_other_channels() {
        let ledger = Ledger::default();
        let [closed, other] = [(); 2].map(|()| ledger.open_channel(SUPERVISOR));
        let plain = post(&ledger, closed, Pid(3), false);
        let cleaning = post(&ledger, closed, Pid(4), true);
        let elsewhere = post(&ledger, other, Pid(5), false);
        let ended = ledger.close_channel(closed, Closing::Withdraw);
        assert_eq!(pids(&ended), [Pid(3), Pid(4)]);
        assert_eq!(ledger.offer_state(plain), Some(OfferState::Withdrawn));
        assert_eq!(ledger.offer_state(cleaning), Some(OfferState::Abandoned));
        assert_eq!(ledger.offer_state(elsewhere), Some(OfferState::Pending));
        assert!(ledger.channel_is_open(other));
        // A request for one child leaves the others of its channel alone.
        let beside = post(&ledger, other, Pid(6), false);
        assert!(ledger.withdraw_offer_of(other, Pid(5)));
        assert!(!ledger.withdraw_offer_of(other, Pid(5)));
        assert_eq!(ledger.offer_state(elsewhere), Some(OfferState::Withdrawn));
        assert_eq!(ledger.offer_state(beside), Some(OfferState::Pending));
    }

    #[test]
    fn the_termination_of_a_supervisor_closes_its_channels_alone() {
        // Companion §1.1; F-34.3-740's ledger half.
        let ledger = Ledger::default();
        let mine: Vec<ChannelIdx> = (0..3).map(|_| ledger.open_channel(SUPERVISOR)).collect();
        let others = ledger.open_channel(Pid(9));
        let first = post(&ledger, mine[0], Pid(3), false);
        let last = post(&ledger, mine[2], Pid(5), true);
        let foreign = post(&ledger, others, Pid(6), false);
        let mut woken = Vec::new();
        ledger.close_channels_of(Pid(8), |pid| woken.push(pid));
        assert!(woken.is_empty(), "a process that supervises nothing");
        // The waker runs with no lock held: it may ask the ledger.
        ledger.close_channels_of(SUPERVISOR, |pid| {
            assert_eq!(ledger.offer_state(foreign), Some(OfferState::Pending));
            woken.push(pid);
        });
        assert_eq!(woken, [Pid(3), Pid(5)]);
        for offer in [first, last] {
            assert_eq!(ledger.offer_state(offer), Some(OfferState::Abandoned));
        }
        assert!(mine.iter().all(|&channel| !ledger.channel_is_open(channel)));
        assert!(ledger.channel_is_open(others));
        for channel in mine {
            ledger.free_channel(channel);
        }
        assert!(!ledger.offer_supervisors.may_hold(SUPERVISOR));
        assert!(ledger.offer_supervisors.may_hold(Pid(9)));
    }

    #[test]
    fn the_descriptions_and_the_arguments_are_roots_until_the_ending_is_read() {
        // §4.12.4.
        let ledger = Ledger::default();
        let channel = ledger.open_channel(SUPERVISOR);
        let roots = || {
            let mut seen = Vec::new();
            ledger.trace_roots(&mut |oop| seen.push(*oop));
            seen
        };
        let offer = post(&ledger, channel, CHILD, false);
        assert_eq!(roots(), [oop(3)]);
        assert_eq!(ledger.answer_offer(offer, answer()), Some(CHILD));
        assert_eq!(roots(), [oop(3), oop(70)]);
        // A collector that moves them is followed.
        ledger.trace_roots(&mut |root| *root = oop(root.small_integer_value().unwrap() + 1));
        let ended = ledger.take_ended_offer(offer).unwrap();
        assert_eq!(ended.description, oop(4));
        assert_eq!(ended.answer.unwrap().arguments, oop(71));
        assert!(roots().is_empty());
    }
}
