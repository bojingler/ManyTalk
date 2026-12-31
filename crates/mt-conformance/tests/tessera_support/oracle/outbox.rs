//! Version 9 of the format (TM6's slice 6h): the outbox lifecycle against the test journal and the
//! test recipient of NonProduction mode (TESSERA v1.6 §6.4.1, §6.4.2, §6.4.5; §1.5 'Retirement
//! releases only the completion record's duties'; §2.4 'Outbox backlog isolation'), judged over
//! the whole history in the order of its events ([`check`]).
//!
//! **What the history shows.** An item is pending from the committed completion that enqueued
//! it (its `effects`, each an item), and its home's `outboxControl` changes take it through the
//! lifecycle of L1618: Pending → Registered → Dispatching (attempt n) → Resolved → compacted,
//! with UnresolvedDelivery beside Dispatching, which "is left only by reconciliation, which either
//! resolves the item or authorizes one further attempt" (L1627). The leader's calls to the journal
//! and the recipient are events at the time the journal or the recipient handles them, with the
//! answer the caller got; an entry is written once it is known committed, so its `seq` bounds its
//! commit from above. A change seen committed before the journal's answer that allows it was
//! therefore committed before that answer: the oracle finds such an order, and cannot find the
//! converse (an entry written late hides how early it committed).
//!
//! **What the oracle decides a history can show** (check `outbox` for the home's changes,
//! `journal` for the journal's calls and answers, `recipient` for the dispatches):
//!
//! - a change out of the lifecycle's order, or naming an item that does not exist: no committed
//!   completion of the entry's home enqueued the effect ID at a lower revision, or the item was
//!   compacted before ("A compacted item has left the outbox ... and no change names it again");
//! - `registered` before the journal answered `registered` to a `register` of the item's key at
//!   its home that names the effect ID, or a `lookup` of it found it registered or later (§6.4.1
//!   L1613: "home commit and atomic application → durable registration of complete association");
//! - `dispatching` under attempt n before an `authorize` of the item answered `authorized` with
//!   n, or a `lookup` found n its last attempt ("→ authorized external dispatch"); n above the
//!   item's last attempt;
//! - leaving `unresolvedDelivery`, to `dispatching` or to `resolved`, with no reconciliation of
//!   the item after the authorization of its attempt (L1627, §6.4.2 L1649); and, for a recipient
//!   without idempotency, a further attempt from `dispatching` with none (L1649: "Do not
//!   authorize concurrent or replacement attempts automatically");
//! - `resolved` before a `report` answered `resolved`, a `reconcile` resolved it or a `lookup`
//!   found it resolved; `compacted` before an `acknowledge` answered `acknowledged` (the
//!   compaction evidence) or a `lookup` found it acknowledged;
//! - an item compacted other than from `resolved`: there is no discard (§6.4.5 L1800: "a
//!   committed instruction leaves the outbox only by being resolved"; §1.5: "The item itself is
//!   compacted only under §6.4.1"; §2.4 L1031). The format has no other record that removes an
//!   item, so a discard can show itself only so;
//! - a `register` of a key no committed completion of the home holds; a call naming an effect ID
//!   of no item, or of another home's; and the registrations of a key, judged by what the journal
//!   holds (below, 'One key, several items');
//! - at a recipient without idempotency, a reconciliation that allows a further attempt (a
//!   `reconcile` with `another` that took effect) after a call of the effect made its order:
//!   answered `created`, or `lost` or `ambiguous`, which took effect (§6.4.5). TESSERA v1.6's
//!   fifth draft (§6.4.2 L1649): "A further attempt is such an action only where reconciliation
//!   establishes that no attempt authorized for the item made an order ... What the recipient
//!   holds shows the first". The second half, that none can still be dispatched or arrive, a
//!   history of versions 9 to 11 shows only after the fact, by a call that reaches the recipient
//!   after the reconciliation (below); one of version 12 also shows when that call was sent;
//! - an attempt authorized for an effect that no registration that took effect holds, once the
//!   effect is resolved, or numbered at or below an attempt the journal had already given or
//!   shown ("one more than the effect's last"); for a recipient without idempotency, attempt n
//!   authorized with fewer than n − 1 reconciliations allowing another (§6.4.2 L1649: "durably
//!   authorize at most one outbound attempt"): a second attempt while one is outstanding, or after
//!   an unknown outcome without a reconciliation;
//! - in versions 9 to 11, whose events name no attempt (version 12's rules are below), a dispatch
//!   to the recipient that is not under the effect's latest authorization still open: no
//!   authorization answered before it, or one whose attempt a `report` or a reconciliation has
//!   since closed (a blind retry, L1649: "suspends blind retry"); for a recipient without
//!   idempotency, a second call under one attempt that may have made a second order. A call is
//!   noted when it reaches the recipient, so one after the latest attempt's outcome was reported
//!   unknown is accepted as that attempt's own packet, sent before the report and late (L1649:
//!   "A worker lease expiring does not prove its earlier packet cannot arrive"; TESSERA v1.6's
//!   fifth draft: "none in flight"), where it can be: no call of it has reached the recipient
//!   before (but one answered `unavailable`), and no reconciliation's finding has covered it since,
//!   after which none can arrive (L1649, §6.4.1 L1631: "An attempt that an earlier reconciliation's
//!   finding covered stays answered"). At an idempotent recipient a reconciliation that allows
//!   another rests on the idempotency alone, and one that resolves the item where an order was made
//!   on that order, so neither covers the attempt, which "can still arrive" (L1631; TESSERA v1.6's
//!   ninth draft). The recipient event names no attempt, so a resend of an attempt
//!   whose first packet never arrived looks the same and is accepted too: either way one call of
//!   it arrives;
//! - from an idempotent recipient (or the defect), a second `created` for one effect ID after a
//!   call that made the order or may have, and an `exists` for an effect ID that no earlier call
//!   created: the defect "seen before create" of §7.6 L2673 shows itself so (§6.4.2 L1641 to
//!   L1647: `createIfAbsent` "atomically creates one durable order or recognizes the same one ...
//!   Writing 'seen' before creating the order is not equivalent");
//! - an op the profile's recipient does not have (`createIfAbsent` from an idempotent recipient
//!   or the defect, `create` from one without idempotency), `crashed` from any but the defect,
//!   and an instruction's `[homeId, revision, ordinal]` that is not its item's (L1637);
//! - in a run whose profile dispatches nothing, any `outboxControl`, journal call or dispatch.
//!
//! **One key, several items** (version 10's `stock-1` `sellOneFor:andOneFor:`, the first
//! operation whose key owns two items; §6.4.1 L1607 to L1609, §7.6 L2674 and L2675). Every rule
//! above holds per item, each item by its own effect ID, so neither item's journal answers,
//! changes or dispatches stand for the other's. What the key adds, from what the journal holds of
//! it: the association of the first `register` of the key that took effect (answered
//! `registered`, `lost` or `ambiguous` while the journal held none of the key):
//!
//! - the first association that takes effect is the key's complete association, every item of the
//!   key, in ordinal order, and none of another key or of none (L1607: "durably register the
//!   complete association"; held otherwise, it would quarantine the complete one, L1609);
//! - a `register` of another association once the journal holds one is quarantined: answered
//!   `registered`, it is a journal that "authorize[s] a second set" (L1609), and the items only it
//!   names hold no registration that took effect, so no attempt of theirs may be authorized;
//! - a `register` of the association the journal holds is idempotent ("Re-registration of the same
//!   association is idempotent"), never `quarantined`, and `quarantined` answers only another
//!   association under a registered key (the format's 'Events');
//! - an `outboxControl` that registers an item of a key registers every item of the key, in that
//!   one entry (the format: "The items of one key are registered together, in one entry").
//!
//! A `register` of another association that the journal quarantines, or that changed nothing
//! (`unavailable`), is accepted: §7.6 L2675 has the gate attempt "to replace the binding or effect
//! set of a journaled key", and the history writes such an attempt as a call, which the oracle
//! cannot tell from a leader's error. The binding a registration carries is not in the event, so
//! another binding under the same effect set is not judged.
//!
//! **A journal that does not know an item** (version 11; TESSERA v1.6's third draft, §6.4.1
//! L1627, L1631; §6.3: the journal keeps what it has registered and recorded). The test may make
//! the journal fail its assumption: a `forget` of an effect that takes effect (answered
//! `forgotten`, or lost or ambiguous, while the journal knew the effect) leaves the journal
//! knowing neither the effect nor the registration that named it ([`Shown::forgotten`]). From
//! then, until a registration of the effect takes effect again, the oracle judges the journal's
//! answers as the format lists them for an effect it does not know, and the home's changes by
//! L1631:
//!
//! - the journal answers a `lookup` `unknown`, an `authorize` `unknown`, a `report` `stale`, and
//!   an `acknowledge` and a `reconcile` `refused` (or a fault); a reconciliation whose answer was
//!   lost or ambiguous allows nothing, since the journal refuses it. A `forget` is answered
//!   `forgotten` for an effect the journal knew and `unknown` for one it did not, and an
//!   `authorize` is answered `unknown` only for an effect that no registration names;
//! - the home takes an item it holds `registered` to `unresolvedDelivery`, under its last attempt
//!   (0), only on the change's evidence: a `lookup` of it answered `unknown` after a `forget` of
//!   it (L1627: "An item enters it from `Registered` as well"; L1631: "An item not yet `Resolved`
//!   goes to `UnresolvedDelivery`"). From `dispatching` under n it goes there under n, as in
//!   version 9, for this cause or another (§6.4.2 L1649);
//! - the home's leader never registers an item again once the journal has forgotten it, where its
//!   home holds it `registered` or later (L1631: "The home MUST NOT register the item again on its
//!   own"); an item still pending at its home is registered as any pending item is;
//! - only reconciliation takes an `unresolvedDelivery` item further, and the journal refuses it
//!   for an effect it does not know, so the item stays; a `resolved` item whose journal record was
//!   forgotten before the journal acknowledged it is compacted only once an `acknowledge` of it is
//!   answered `acknowledged` (TESSERA v1.6's sixth draft, L1633: "A `Resolved` item whose
//!   resolution the journal had not acknowledged before the loss is compacted once the journal
//!   acknowledges it in the new registration"), which the test journal, refusing the
//!   reconciliation that would make that registration, never answers, so it is never compacted.
//!
//! What the journal still holds of the other items of a forgotten effect's key is not in the
//! format, so their answers are judged as before, and the quarantine of a later `register` of that
//! key is not judged.
//!
//! **The attempt a call was sent under, and when** (version 12: a `recipient` event's `attempt` and
//! `sent`; [`Lifecycle::sent_under`]). A call is judged by its own attempt, not by the effect's
//! latest: it may be handled long after it was sent, by when its attempt was reported and another
//! authorized. What came first, the sending or an answer of the journal, the times say; of equal
//! times the history does not say it, and the oracle takes the order that the specification allows,
//! where one does. At most one of these rejects a call, the first that does:
//!
//! - **authorized before it was sent** (§6.4.1 L1613: "durable registration ... → authorized
//!   external dispatch"): an `authorize` answered `authorized` with the call's attempt no later
//!   than `sent`. An attempt that only a `lookup` showed by then is accepted and noted at an
//!   idempotent recipient, where a repeated call is safe; without idempotency it is rejected
//!   (L1649: "an attempt that the journal shows authorized and whose outcome the home has not
//!   recorded, whoever made it ... a leader does not resume it as its own"; §7.8 L2874);
//! - **never after the loss of its registration was found** (L1631: "only reconciliation authorizes
//!   anything further for it ... Its leader gives up the attempts that it holds unsent and reports
//!   them"), at either recipient, a call again included. A `lookup` answered `unknown` shows what
//!   the journal answered, not that the leader has the answer; the home's `unresolvedDelivery`
//!   change after it shows that. A deposed leader may know nothing of it. So a call sent after that
//!   change was seen committed is rejected where every entry of the group's log up to the change is
//!   of one term: its leader is then the only one that can hold an authorization given before the
//!   loss (§2.1 L907: a leader commits an entry of its term before it serves). Any other call sent
//!   after the lookup's answer is accepted and noted;
//! - **never sent, if its leader held it unsent when the item became `unresolvedDelivery`**, at
//!   either recipient (L1651: "An attempt that a leader holds unsent when its item enters
//!   `UnresolvedDelivery` is never sent: the leader gives it up and reports it to reconciliation";
//!   §7.8 L2877). No reconciliation releases it: not a resolution on an order found, nor another
//!   attempt allowed. The history shows it where the change, under the attempt or a later one, was
//!   seen committed before the sending, in a log of one term until then, as for a loss, and no call
//!   of the attempt reached the recipient before it or was sent by then. In a log of several terms
//!   a deposed leader may have sent it, which knows nothing of the change, and it is accepted and
//!   noted. A call sent before the change that never arrives is no event, so the first that the
//!   history shows is taken for the attempt's first;
//! - **no call of an attempt after a reconciliation that resolved the item stating that no order
//!   was made** (`notOrdered`), at either recipient, **nor, without idempotency, after one that
//!   allowed another** (L1649: "none that a leader or a worker holds unsent, and none in flight";
//!   L1651: such a resolution "needs the finding above that a further attempt needs, since an
//!   attempt that arrived after it would make the order that it denies: idempotency prevents a
//!   second order, not the first"; §7.8 L2876). A call that arrives after such a reconciliation
//!   proves its finding wrong whenever it was sent: at or before the reconciliation's time, it was
//!   in flight (or, at an equal time, held unsent), and the reconciliation is rejected (`journal`);
//!   later, it was held unsent, and the call is rejected (`recipient`). At an idempotent recipient
//!   another attempt needs no such finding (L1631: "unless the recipient's idempotency makes a
//!   repeated attempt safe"), so a call in flight as one is allowed, and an order made before it,
//!   are accepted. That attempt is not answered, "since it can still arrive, and a later finding
//!   covers it" (L1631): a `notOrdered` that takes effect later needs a finding of it as of any
//!   attempt authorized before (§7.8 L2880). Without idempotency the first finding that covered an
//!   attempt is the one that its call proves wrong, since the attempt "stays answered" (L1631);
//! - **without idempotency, one call for each attempt** (L1649: "at most one outbound attempt"): a
//!   second is a blind retry, unless the first was refused (`unavailable`: it changed nothing) no
//!   later than the second was sent;
//! - **without idempotency, no call after its attempt's outcome was definite**: a report of
//!   `created`, `exists` or `rejected` is of the recipient's answer to a call, and none of the
//!   attempt had reached it;
//! - **without idempotency, no call again by the leader whose home holds the item
//!   `unresolvedDelivery` under the attempt** (L1649: "suspends blind retry"), even after a refused
//!   one, where the history shows who knew it as above.
//!
//! After a resolution `ordered` a call needs no finding (L1651: "One that rests on an order found
//! needs none: at most one order can be made for the item, and that one is found"), so one sent in
//! time that arrives late is accepted. One that then makes a second order is found by the rules
//! above without idempotency: it is its attempt's second call, or its attempt is one of several, of
//! which a reconciliation allowed the later; and at an idempotent recipient by the answer
//! `created`, given twice (L1647).
//!
//! **What a resolution rests on, and that it stands** (version 12: a `reconcile`'s `finding`), at
//! either recipient, judged at the event (`journal`):
//!
//! - a resolution that took effect as `ordered` where no call had made an order by then (there is
//!   no order to find), or as `notOrdered` where one had (L1651);
//! - an attempt allowed or authorized after a resolution that took effect: "A resolution that an
//!   earlier reconciliation made stands", also once the journal has lost the registration it was
//!   recorded in (L1631; §7.8 L2878), and without a loss the resolved item has no further attempt
//!   (L1618). The test journal refuses to reconcile an effect it does not know, so after a `forget`
//!   only a journal that answers wrong, or one that a register of an item still pending at its home
//!   reached again, shows it.
//!
//! At an idempotent recipient everything else is accepted: an earlier attempt's call handled after
//! its report, after a later authorization and after the later attempt's own call, and a second
//! call under one attempt (L1647: "Lost replies may be resolved by lookup or retry of the same
//! ID"); one sent after its attempt was closed at the journal is noted. The order in which the
//! recipient handled the calls still decides `created` and `exists`.
//!
//! **Several lineages** (version 13). The journal and the recipient stand outside a restoration, so
//! what they show is one record over the whole history (§6.4.1 L1609: "keyed by the stable logical
//! request key, not placement or recovery lineage"). The items are each group's: a restored group's outbox
//! begins with what the group it began from held at the position, each item in its state there
//! ([`outboxes`]), and one that the old lineage enqueued afterwards is none of its items, a `late`
//! finding's effects among them, which are "held here and never dispatched" (the format), so no
//! change names it. "A home of a restored group dispatches nothing" (the format; §6.4.1 L1637), so
//! its leader calls neither the journal nor the recipient: an event about an item that a restored
//! group enqueued is rejected, and so is a change of a restored home's outbox that needs an answer,
//! which only the old lineage's leader got. What is left to it is to take an item that it holds
//! `dispatching` to `unresolvedDelivery` (check `restored-dispatch`). The old lineage's leader knows
//! nothing of that, and its calls are judged without it.
//!
//! The refusal `OutboxBacklogExceeded` is judged by each home's oracle (`Oracle::outbox_refusal`)
//! from what [`Backlog`] gathers of each group's log.

use std::collections::{HashMap, HashSet};

use super::super::history::{
    Body, Delivered, Dispatch, Entry, Fault, GroupSpec, History, Initial, ItemState, JournalAnswer,
    JournalCall, JournalState, Key, Oid, OutboxChange, Outcome, RecipientAnswer, RecipientKind,
    Record, Resolution, RestsOn, Sending,
};
use super::{Check, Finding, Verdict};

/// What each group's log shows of its outbox (§2.4 L1033: a home's or its group's quota), by
/// group: its entries' `seq` and index in log order, and each item's effect ID with the index of
/// the completion that enqueued it and of the change that compacted it.
#[derive(Default)]
pub(super) struct Backlog {
    by_group: HashMap<Option<u64>, GroupBacklog>,
}

#[derive(Default)]
struct GroupBacklog {
    entries: Vec<(u64, u64)>,
    items: HashMap<Oid, (u64, Option<u64>)>,
}

impl Backlog {
    /// An entry of a group's log, seen committed at `seq`.
    pub(super) fn add(&mut self, seq: u64, e: &Entry) {
        let g = self.by_group.entry(e.group).or_default();
        g.entries.push((seq, e.index));
        match &e.record {
            Record::MutationCompletion {
                outcome: Outcome::Committed { .. },
                effects,
                ..
            } => {
                for x in effects {
                    g.items.entry(x.effect_id).or_insert((e.index, None));
                }
            }
            Record::OutboxControl { changes } => {
                for c in changes.iter().filter(|c| c.state == ItemState::Compacted) {
                    if let Some(item) = g.items.get_mut(&c.effect_id) {
                        item.1.get_or_insert(e.index);
                    }
                }
            }
            _ => {}
        }
    }

    /// Whether the group's outbox held an item at some point from its last entry seen committed
    /// before `seq` on: an item of its log, enqueued at any index, not compacted at or below that
    /// entry's index. Entries commit in the order of their indexes, so one compacted at or below
    /// it was compacted before `seq`.
    pub(super) fn held_after(&self, group: Option<u64>, seq: u64) -> bool {
        let Some(g) = self.by_group.get(&group) else {
            return false;
        };
        let seen = g
            .entries
            .iter()
            .take_while(|(s, _)| *s < seq)
            .map(|(_, i)| *i)
            .max()
            .unwrap_or(0);
        g.items
            .values()
            .any(|&(_, compacted)| compacted.is_none_or(|c| c > seen))
    }
}

/// An outbox item, from the committed completion that enqueued it: its home, key, the
/// completion's revision and the instruction's ordinal (§6.4.1 L1637: `(homeId, home revision,
/// ordinal)`).
#[derive(Clone)]
struct Item {
    /// The group whose log enqueued it.
    group: Option<u64>,
    home: u64,
    key: Key,
    revision: u64,
    ordinal: u64,
}

/// An item's home-side state as its home's changes have taken it so far (§6.4.1 L1618).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum At {
    Pending,
    Registered,
    Dispatching(u64),
    Unresolved(u64),
    Resolved,
    Compacted,
}

impl At {
    fn of(state: ItemState, attempt: u64) -> At {
        match state {
            ItemState::Registered => At::Registered,
            ItemState::Dispatching => At::Dispatching(attempt),
            ItemState::UnresolvedDelivery => At::Unresolved(attempt),
            ItemState::Resolved => At::Resolved,
            ItemState::Compacted => At::Compacted,
        }
    }

    fn name(&self) -> String {
        match self {
            At::Pending => "pending".into(),
            At::Registered => "registered".into(),
            At::Dispatching(n) => format!("dispatching under attempt {n}"),
            At::Unresolved(n) => format!("unresolvedDelivery under attempt {n}"),
            At::Resolved => "resolved".into(),
            At::Compacted => "compacted".into(),
        }
    }
}

/// An item at its home: its state, its last attempt (0 before any), and the `seq` of the
/// journal's answer that showed its last attempt authorized.
#[derive(Clone)]
struct HomeItem {
    at: At,
    last: u64,
    authorized_at: u64,
}

/// What the journal's answers, and the dispatches, have shown of one effect ID so far, in the
/// order of `seq`.
#[derive(Default)]
struct Shown {
    /// Registrations answered `registered` that name it: each one's `seq`, home and key.
    registered: Vec<(u64, u64, Key)>,
    /// Whether a registration that names it took effect (answered `registered`, or lost or
    /// ambiguous), or a lookup found it registered or later.
    registration: bool,
    /// Attempts shown authorized, with the `seq` of the answer: an `authorize` answered
    /// `authorized`, or a lookup that found the attempt its last.
    authorized: Vec<(u64, u64)>,
    /// The highest attempt the journal has given or shown.
    highest: u64,
    /// Lookups that found it registered or later.
    looked: Vec<u64>,
    /// Answers that showed it resolved: a `report` or a `reconcile` answered `resolved`, a
    /// lookup that found it resolved or acknowledged.
    resolved: Vec<u64>,
    /// Answers that gave the compaction evidence: `acknowledge` answered `acknowledged`, or a
    /// lookup that found it acknowledged.
    acknowledged: Vec<u64>,
    /// Reconciliations that took effect, each with what it allows: another attempt, or the
    /// item resolved.
    reconciled: Vec<(u64, Resolution)>,
    /// The latest attempt shown authorized, and whether it is still open: no report or
    /// reconciliation of it has taken effect since.
    latest: Option<u64>,
    open: bool,
    /// The dispatches under the latest attempt that reached the recipient and may have made an
    /// order (any but one answered `unavailable`).
    calls: u32,
    /// Whether a packet of the latest attempt may still be on its way: its outcome was reported
    /// unknown, and no reconciliation's finding has covered it since (§6.4.2 L1649: "A worker lease
    /// expiring does not prove its earlier packet cannot arrive").
    late: bool,
    /// An idempotent recipient (or the defect): whether a dispatch made the order or may have.
    ordered: bool,
    /// The `seq` of the first call of the effect that made its order at the recipient: answered
    /// `created` or `exists`, or `lost` or `ambiguous`, which took effect (§6.4.5).
    made: Option<u64>,
    /// Version 11: the `seq` of the `forget` that took effect while the journal knew the effect,
    /// where no registration of it has taken effect since: the journal knows neither the effect
    /// nor the registration that named it (§6.4.1 L1631; the format's `forget`).
    forgotten: Option<u64>,
    /// Version 11: the lookups answered `unknown` while the effect was forgotten, the evidence of
    /// a change from `registered` to `unresolvedDelivery` (the format, version 11).
    unknown: Vec<u64>,
    /// Version 12, for [`Lifecycle::sent_under`]: each answer that gave an attempt or showed it
    /// authorized, each that closed one, each lookup that found the registration lost, each change
    /// that took the item to `unresolvedDelivery`, and each call that reached the recipient.
    given: Vec<Given>,
    closed: Vec<Closed>,
    found_lost: Vec<FoundLost>,
    suspended: Vec<Suspended>,
    arrived: Vec<Arrived>,
    /// Version 12: the earliest `sent` of each attempt's calls in the whole history, those that
    /// arrive later included.
    first_sent: HashMap<u64, u64>,
    /// Version 12: the `seq` of the first reconciliation that resolved the item, and what it rests
    /// on. A `forget` leaves it: the resolution stands (§6.4.1 L1631).
    stands: Option<(u64, RestsOn)>,
}

/// Version 12: the journal's answer at `seq` and `time` that authorized `attempt`, or, `looked`,
/// that showed it authorized to a lookup.
struct Given {
    seq: u64,
    time: u64,
    attempt: u64,
    looked: bool,
}

/// Version 12: an answer of the journal that took effect on an attempt, or on every attempt
/// authorized before it (`attempt` is `None`: a reconciliation).
struct Closed {
    seq: u64,
    time: u64,
    attempt: Option<u64>,
    how: Closing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Closing {
    ReportedUnknown,
    ReportedDefinite,
    AllowedAnother,
    /// A reconciliation that resolved the item stating that no order was made.
    DeniedOrder,
    /// One that resolved it on an order found.
    FoundOrder,
}

/// Version 12: a lookup answered `unknown` at `time` after the `forget` at `forgot`.
struct FoundLost {
    forgot: u64,
    time: u64,
}

/// Version 12: the home's change at `seq` to `unresolvedDelivery` under `attempt`, after the loss
/// of the registration forgotten at `lost` was found, if one was. `committed` is a time by which
/// the change was committed, if a later event shows one; `alone` whether every entry of its group's
/// log up to it is of one term, so that any leader that held an authorization of the item by then
/// is the one that committed it.
struct Suspended {
    seq: u64,
    attempt: u64,
    lost: Option<u64>,
    committed: Option<u64>,
    alone: bool,
}

/// Version 12: a call that reached the recipient; `refused` where it was answered `unavailable`.
struct Arrived {
    seq: u64,
    time: u64,
    attempt: u64,
    refused: bool,
}

/// What [`Lifecycle::sent_under`] finds of a call: a rejection at an event, or a note at the call.
enum Judged {
    Rejected(Check, u64, String),
    Noted(String),
    Fine,
}

impl Shown {
    /// The `seq` of the first answer that showed attempt `n` authorized.
    fn authorized(&self, n: u64) -> Option<u64> {
        self.authorized
            .iter()
            .find(|(_, m)| *m == n)
            .map(|(seq, _)| *seq)
    }

    fn reconciled_after(&self, since: u64, allows: Resolution) -> bool {
        self.reconciled
            .iter()
            .any(|(seq, r)| *seq > since && *r == allows)
    }

    fn authorize(&mut self, seq: u64, n: u64) {
        self.authorized.push((seq, n));
        self.highest = self.highest.max(n);
        if self.latest.is_none_or(|l| n > l) {
            self.latest = Some(n);
            self.open = true;
            self.calls = 0;
            self.late = false;
        }
    }

    /// The latest attempt closed by an answer that took effect on attempt `n`.
    fn close(&mut self, n: Option<u64>) {
        if n.is_none() || n == self.latest {
            self.open = false;
        }
    }

    /// Whether the journal knows the effect: a registration of it took effect (or a lookup found
    /// it registered or later) and no `forget` has taken effect since.
    fn known(&self) -> bool {
        self.registration && self.forgotten.is_none()
    }
}

/// Version 11: what the journal answers `call` for an effect it does not know (the format's
/// `forget`: "From then the journal answers a `lookup` of the effect `unknown`, an `authorize`
/// `unknown`, a `report` `stale`, and an `acknowledge` and a `reconcile` `refused`, as for an
/// effect it never registered"), and whether `answer` is it or a fault.
fn answer_when_forgotten(call: &JournalCall, answer: JournalAnswer) -> (&'static str, bool) {
    let expected = match call {
        JournalCall::Lookup { .. } | JournalCall::Authorize { .. } => "unknown",
        JournalCall::Report { .. } => "stale",
        _ => "refused",
    };
    let ok = matches!(
        (call, answer),
        (_, JournalAnswer::Fault(_))
            | (
                JournalCall::Lookup { .. },
                JournalAnswer::State(JournalState::Unknown, _)
            )
            | (JournalCall::Authorize { .. }, JournalAnswer::Unknown)
            | (JournalCall::Report { .. }, JournalAnswer::Stale)
            | (
                JournalCall::Acknowledge { .. } | JournalCall::Reconcile { .. },
                JournalAnswer::Refused
            )
    );
    (expected, ok)
}

/// The format's name of a recipient's kind (the profile's `recipient`).
fn kind_name(kind: RecipientKind) -> &'static str {
    match kind {
        RecipientKind::Idempotent => "idempotent",
        RecipientKind::NonIdempotent => "nonIdempotent",
        RecipientKind::SeenBeforeCreate => "seenBeforeCreate",
    }
}

/// Whether a fault says that the call took effect (§6.4.5: "lost and ambiguous replies").
fn took_effect(f: Fault) -> bool {
    matches!(f, Fault::Lost | Fault::Ambiguous)
}

/// Whether a call answered so made its effect's order, or found it made.
fn makes_order(answer: RecipientAnswer) -> bool {
    match answer {
        RecipientAnswer::Created | RecipientAnswer::Exists => true,
        RecipientAnswer::Fault(f) => took_effect(f),
        RecipientAnswer::Rejected | RecipientAnswer::Crashed => false,
    }
}

struct Lifecycle {
    kind: RecipientKind,
    items: HashMap<Oid, Item>,
    /// Each key's complete association at its home: its effect IDs in ordinal order.
    associations: HashMap<(u64, Key), Vec<Oid>>,
    /// The association the journal holds for each key at its home (§6.4.1 L1609: "The journal is
    /// keyed by the stable logical request key"): the effect IDs of the first `register` of the
    /// key that took effect, and the `seq` of its answer.
    held: HashMap<(u64, Key), (u64, Vec<Oid>)>,
    /// Version 11: the keys whose association the journal held until a `forget` of one of its
    /// effects; what it still holds of them is not in the format.
    forgotten_keys: HashSet<(u64, Key)>,
    shown: HashMap<Oid, Shown>,
    /// Each item's state in the group whose outbox holds it: in version 13 an item may stand in
    /// one group of each lineage.
    at_home: HashMap<(Option<u64>, Oid), HomeItem>,
    /// Version 13: the items that each group's outbox holds at any point, and the restored groups.
    held_by: Option<HashMap<u64, HashSet<Oid>>>,
    restored: HashSet<u64>,
    /// Version 12: the time of the event being judged (0 of an entry, and before version 12), and
    /// for an entry [`Suspended::committed`] and [`Suspended::alone`].
    now: u64,
    committed: Option<u64>,
    alone: bool,
    v: Verdict,
}

/// The outbox lifecycle of a history from version 9 on (the module's comment).
pub(super) fn check(h: &History) -> Verdict {
    let kind = match h.header.profile.dispatch {
        Some(Dispatch::NonProduction(kind)) => kind,
        _ => return nothing_dispatched(h),
    };
    let mut items = HashMap::new();
    let mut associations: HashMap<(u64, Key), Vec<Oid>> = HashMap::new();
    for ev in &h.events {
        if let Body::Entry(e) = &ev.body
            && let Record::MutationCompletion {
                key,
                outcome: Outcome::Committed { .. },
                effects,
                ..
            } = &e.record
            && !effects.is_empty()
        {
            for x in effects {
                items.entry(x.effect_id).or_insert(Item {
                    group: e.group,
                    home: e.home,
                    key: key.clone(),
                    revision: e.revision,
                    ordinal: x.ordinal,
                });
            }
            associations
                .entry((e.home, key.clone()))
                .or_insert_with(|| {
                    let mut ids: Vec<(u64, Oid)> =
                        effects.iter().map(|x| (x.ordinal, x.effect_id)).collect();
                    ids.sort();
                    ids.into_iter().map(|(_, id)| id).collect()
                });
        }
    }
    let (began, held_by) = outboxes(h).map_or((HashMap::new(), None), |(b, i)| (b, Some(i)));
    let mut l = Lifecycle {
        kind,
        items,
        associations,
        held: HashMap::new(),
        forgotten_keys: HashSet::new(),
        shown: HashMap::new(),
        at_home: began,
        held_by,
        restored: h
            .header
            .groups
            .iter()
            .filter(|g| g.from.is_some())
            .map(|g| g.group)
            .collect(),
        now: 0,
        committed: None,
        alone: false,
        v: Verdict::default(),
    };
    // Version 12: an entry has no time, but it was written, and so committed, no later than the
    // next event that has one; and whether a group's log has held entries of several terms.
    let mut next = vec![None; h.events.len()];
    let mut later = None;
    for (i, ev) in h.events.iter().enumerate().rev() {
        next[i] = later;
        later = ev.time.or(later);
    }
    for ev in &h.events {
        if let Body::Recipient {
            effect_id,
            sending: Some(c),
            ..
        } = &ev.body
        {
            let first = &mut l.shown.entry(*effect_id).or_default().first_sent;
            let sent = first.entry(c.attempt).or_insert(c.sent);
            *sent = c.sent.min(*sent);
        }
    }
    let mut terms: HashMap<Option<u64>, (u64, bool)> = HashMap::new();
    for (i, ev) in h.events.iter().enumerate() {
        l.now = ev.time.unwrap_or_default();
        if let Body::Entry(e) = &ev.body {
            let (term, several) = terms.entry(e.group).or_insert((e.term, false));
            *several |= *term != e.term;
            l.committed = next[i];
            l.alone = !*several;
        }
        match &ev.body {
            Body::Journal { home, call, answer } => l.journal(ev.seq, *home, call, *answer),
            Body::Recipient {
                home,
                create_if_absent,
                effect_id,
                order,
                answer,
                sending,
            } => l.recipient(
                ev.seq,
                *home,
                *create_if_absent,
                *effect_id,
                *order,
                *answer,
                *sending,
            ),
            Body::Entry(e) => {
                if let Record::OutboxControl { changes } = &e.record {
                    for c in changes {
                        l.change(ev.seq, e, c);
                    }
                    l.together(ev.seq, e, changes);
                }
            }
            _ => {}
        }
    }
    l.v
}

/// What each group's outbox began with, and each group's items.
type Outboxes = (
    HashMap<(Option<u64>, Oid), HomeItem>,
    HashMap<u64, HashSet<Oid>>,
);

/// Version 13: the state of each item with which a restored group began, as the changes of the
/// group it began from had taken it by the position (which changes are right, the group's own
/// judgement says), and the items that each group's outbox holds: those it began with and those its
/// own completions enqueue. `None` before version 13, where an item is its one group's.
fn outboxes(h: &History) -> Option<Outboxes> {
    if h.header.version < 13 {
        return None;
    }
    let mut groups: Vec<&GroupSpec> = h.header.groups.iter().collect();
    groups.sort_by_key(|g| g.lineage);
    let mut began: HashMap<(Option<u64>, Oid), HomeItem> = HashMap::new();
    let mut items: HashMap<u64, HashSet<Oid>> = HashMap::new();
    for g in groups {
        // The group's outbox at a position: what it began with, and then its own entries.
        let state_at = |group: u64, index: u64, began: &HashMap<(Option<u64>, Oid), HomeItem>| {
            let mut state: HashMap<Oid, HomeItem> = began
                .iter()
                .filter(|((x, _), _)| *x == Some(group))
                .map(|((_, id), item)| (*id, item.clone()))
                .collect();
            for ev in &h.events {
                let Body::Entry(e) = &ev.body else {
                    continue;
                };
                if e.group != Some(group) || e.index > index {
                    continue;
                }
                match &e.record {
                    Record::MutationCompletion { effects, .. } => {
                        for x in effects {
                            state.entry(x.effect_id).or_insert(HomeItem {
                                at: At::Pending,
                                last: 0,
                                authorized_at: 0,
                            });
                        }
                    }
                    Record::OutboxControl { changes } => {
                        for c in changes {
                            if let Some(item) = state.get_mut(&c.effect_id) {
                                item.at = At::of(c.state, c.attempt);
                                item.last = item.last.max(c.attempt);
                            }
                        }
                    }
                    _ => {}
                }
            }
            state
        };
        if let Some(f) = g.from {
            let homes: HashSet<u64> = g
                .homes
                .iter()
                .filter(|s| s.initial == Initial::Inherited)
                .map(|s| s.home)
                .collect();
            let mine: HashSet<Oid> = h
                .events
                .iter()
                .filter_map(|ev| match &ev.body {
                    Body::Entry(e) if homes.contains(&e.home) => Some(e),
                    _ => None,
                })
                .flat_map(|e| super::ids_of(e).1)
                .collect();
            for (id, item) in state_at(f.group, f.index, &began) {
                if mine.contains(&id) {
                    began.insert((Some(g.group), id), item);
                }
            }
        }
        let all = state_at(g.group, u64::MAX, &began);
        items.insert(g.group, all.into_keys().collect());
    }
    Some((began, items))
}

/// A run whose profile's dispatch is `none`: no item leaves the outbox (the format; Phase 0a),
/// so it has no journal, no recipient and no change of an item.
fn nothing_dispatched(h: &History) -> Verdict {
    let mut v = Verdict::default();
    for ev in &h.events {
        let what = match &ev.body {
            Body::Journal { call, .. } => format!("a call {:?} to the journal", call.name()),
            Body::Recipient { .. } => "a dispatch to the recipient".to_string(),
            Body::Entry(e) if matches!(e.record, Record::OutboxControl { .. }) => {
                format!("an outboxControl of home {}", e.home)
            }
            _ => continue,
        };
        v.rejections.push(Finding {
            check: Check::Outbox,
            seq: Some(ev.seq),
            message: format!(
                "{what} in a run whose profile's dispatch is \"none\": no item leaves its outbox, \
                 and it has no journal and no recipient (the format, version 9; §6.4.5)"
            ),
        });
    }
    v
}

impl Lifecycle {
    fn reject(&mut self, check: Check, seq: u64, message: String) {
        self.v.rejections.push(Finding {
            check,
            seq: Some(seq),
            message,
        });
    }

    /// Version 13: whether an event names an item that a restored group enqueued, which rejects it.
    fn of_restored(&mut self, seq: u64, what: &str, named: &[Oid]) -> bool {
        let of = |id: &Oid| self.items.get(id).and_then(|i| i.group);
        let restored = |id: &&Oid| of(id).is_some_and(|g| self.restored.contains(&g));
        let Some((id, group)) = named.iter().find(restored).map(|id| (*id, of(id))) else {
            return false;
        };
        let msg = format!(
            "{what} names effect ID {id}, an item of group {}, which was restored: a home of a \
             restored group dispatches nothing, and an event is about an item of a group that began \
             with nothing (the format, version 13; §6.4.1 L1637)",
            group.unwrap_or_default()
        );
        self.reject(Check::RestoredDispatch, seq, msg);
        true
    }

    /// A call to the journal and its answer: checked against what was shown before it, then
    /// recorded.
    fn journal(&mut self, seq: u64, home: Option<u64>, call: &JournalCall, answer: JournalAnswer) {
        let named = match call {
            JournalCall::Register { effect_ids, .. } => effect_ids.clone(),
            _ => call.effect_id().into_iter().collect(),
        };
        if self.of_restored(
            seq,
            &format!("a call {:?} to the journal", call.name()),
            &named,
        ) {
            return;
        }
        if let JournalCall::Register { key, effect_ids } = call {
            self.register(seq, home.unwrap_or_default(), key, effect_ids, answer);
            return;
        }
        let id = call
            .effect_id()
            .expect("every call but a registration names an effect ID");
        match (self.items.get(&id), home) {
            (None, _) => {
                let msg = format!(
                    "a call {:?} to the journal names effect ID {id}, which no committed \
                     completion enqueued (§1.5: an item is its transition's)",
                    call.name()
                );
                self.reject(Check::Journal, seq, msg);
            }
            (Some(item), Some(home)) if item.home != home => {
                let msg = format!(
                    "home {home}'s leader calls {:?} for effect ID {id}, an item of home {}: an \
                     item is registered and dispatched by its own home (§6.4.1)",
                    call.name(),
                    item.home
                );
                self.reject(Check::Journal, seq, msg);
            }
            _ => {}
        }
        if let JournalCall::Forget { .. } = call {
            self.forget(seq, id, answer);
            return;
        }
        let kind = self.kind;
        let time = self.now;
        let s = self.shown.entry(id).or_default();
        let mut wrong = Vec::new();
        // Version 12: a resolution stands, and no attempt is opened after it (§6.4.1 L1631; §7.8
        // L2878).
        let opens = match (call, answer) {
            (JournalCall::Authorize { .. }, JournalAnswer::Authorized(n)) => Some(format!(
                "the journal authorizes attempt {n} of effect ID {id}"
            )),
            (JournalCall::Reconcile { .. }, JournalAnswer::Retryable) => Some(format!(
                "a reconciliation allows a further attempt of effect ID {id}"
            )),
            (
                JournalCall::Reconcile {
                    resolution: Resolution::Another,
                    ..
                },
                JournalAnswer::Fault(f),
            ) if took_effect(f) && s.forgotten.is_none() => Some(format!(
                "a reconciliation, its answer lost or ambiguous, allows a further attempt of \
                 effect ID {id}"
            )),
            _ => None,
        };
        let reopened = opens.is_some() && s.stands.is_some();
        if let (Some(opens), Some((at, rests))) = (opens, s.stands) {
            let how = match rests {
                RestsOn::Ordered => "on an order found (ordered)",
                RestsOn::NotOrdered => "stating that no order was made (notOrdered)",
            };
            let knows = match s.forgotten {
                Some(f) => format!(
                    ", and which the journal no longer knows since the forget at seq {f}, so that \
                     it answers {}",
                    answer_when_forgotten(call, answer).0
                ),
                None => String::new(),
            };
            wrong.push(format!(
                "{opens}, which the reconciliation at seq {at} resolved, {how}{knows}: a resolved \
                 effect has no further attempt (§6.4.1 L1618), and after a loss \"A resolution \
                 that an earlier reconciliation made stands\" (L1631; §7.8 L2878)"
            ));
        }
        // Version 11: an effect the journal no longer knows is answered as one it never
        // registered (the format's `forget`; §6.4.1 L1631).
        if let (Some(at), false) = (s.forgotten, reopened) {
            let (expected, ok) = answer_when_forgotten(call, answer);
            if !ok {
                wrong.push(format!(
                    "the journal answers {} to a call {:?} for effect ID {id}, which it no longer \
                     knows since the forget at seq {at}: it answers {expected}, as for an effect \
                     it never registered (the format, version 11; §6.4.1 L1631)",
                    answer_name(answer),
                    call.name()
                ));
            }
        }
        match (call, answer) {
            (JournalCall::Authorize { .. }, JournalAnswer::Unknown) if s.known() => {
                wrong.push(format!(
                    "the journal answers unknown to an authorize of effect ID {id}, whose \
                     registration took effect and was not forgotten since: unknown is for an \
                     effect that no registration names (the format, version 11)"
                ));
            }
            (JournalCall::Authorize { .. }, JournalAnswer::Authorized(n)) => {
                if !s.registration && s.forgotten.is_none() {
                    wrong.push(format!(
                        "the journal authorizes attempt {n} of effect ID {id}, which no \
                         registration that took effect holds: the order is durable registration, \
                         then authorized external dispatch (§6.4.1 L1613)"
                    ));
                }
                if let (Some(at), false) = (s.resolved.first(), reopened) {
                    wrong.push(format!(
                        "the journal authorizes attempt {n} of effect ID {id}, resolved at seq \
                         {at}: a resolved effect has no further attempt (§6.4.1 L1618)"
                    ));
                }
                if n <= s.highest {
                    wrong.push(format!(
                        "the journal authorizes attempt {n} of effect ID {id}, whose attempt {} \
                         it had given or shown already: an authorization is one more than the \
                         effect's last (the format's 'Events')",
                        s.highest
                    ));
                }
                let allowed = s
                    .reconciled
                    .iter()
                    .filter(|(_, r)| *r == Resolution::Another)
                    .count() as u64;
                if kind == RecipientKind::NonIdempotent && allowed + 1 < n {
                    let before = match (s.latest, s.open) {
                        (Some(m), true) => format!("while attempt {m} is outstanding"),
                        (Some(m), false) => format!(
                            "after attempt {m}'s outcome was reported, with no reconciliation \
                             allowing another"
                        ),
                        (None, _) => "with no attempt shown before it".to_string(),
                    };
                    wrong.push(format!(
                        "the journal authorizes attempt {n} of effect ID {id} {before}, for a \
                         recipient without idempotency, after {allowed} reconciliation(s) \
                         allowing another: \"durably authorize at most one outbound attempt. Do \
                         not authorize concurrent or replacement attempts automatically\" \
                         (§6.4.2 L1649)"
                    ));
                }
                s.authorize(seq, n);
                s.given.push(Given {
                    seq,
                    time,
                    attempt: n,
                    looked: false,
                });
            }
            (
                JournalCall::Report {
                    attempt, outcome, ..
                },
                answer,
            ) => {
                if answer == JournalAnswer::Resolved {
                    s.resolved.push(seq);
                }
                let closes = match answer {
                    JournalAnswer::Resolved
                    | JournalAnswer::Retryable
                    | JournalAnswer::Unresolved => true,
                    JournalAnswer::Fault(f) => took_effect(f),
                    _ => false,
                };
                if closes && s.open && s.latest == Some(*attempt) {
                    // An outcome reported unknown leaves the attempt's packet possibly on its way;
                    // a definite one, or a resolution, does not.
                    s.late = *outcome == Delivered::Unknown && answer != JournalAnswer::Resolved;
                }
                if closes {
                    s.close(Some(*attempt));
                    s.closed.push(Closed {
                        seq,
                        time,
                        attempt: Some(*attempt),
                        how: if *outcome == Delivered::Unknown {
                            Closing::ReportedUnknown
                        } else {
                            Closing::ReportedDefinite
                        },
                    });
                }
            }
            (JournalCall::Acknowledge { .. }, JournalAnswer::Acknowledged) => {
                s.acknowledged.push(seq);
            }
            (JournalCall::Lookup { .. }, JournalAnswer::State(state, last)) => {
                if state != JournalState::Unknown {
                    s.registration = true;
                    s.looked.push(seq);
                } else if let Some(forgot) = s.forgotten {
                    s.unknown.push(seq);
                    s.found_lost.push(FoundLost { forgot, time });
                }
                if matches!(state, JournalState::Resolved | JournalState::Acknowledged) {
                    s.resolved.push(seq);
                }
                if state == JournalState::Acknowledged {
                    s.acknowledged.push(seq);
                }
                if let Some(n) = last.filter(|n| *n >= 1) {
                    if state == JournalState::Registered || state == JournalState::Unknown {
                        s.highest = s.highest.max(n);
                    } else {
                        // The effect's last attempt n was authorized; dispatching, it is open.
                        if s.authorized(n).is_none() {
                            s.authorize(seq, n);
                            s.given.push(Given {
                                seq,
                                time,
                                attempt: n,
                                looked: true,
                            });
                        }
                        if state != JournalState::Dispatching {
                            s.close(Some(n));
                        }
                    }
                }
            }
            (
                JournalCall::Reconcile {
                    resolution,
                    finding,
                    ..
                },
                answer,
            ) => {
                let allows = match answer {
                    JournalAnswer::Resolved => {
                        s.resolved.push(seq);
                        Some(Resolution::Resolve)
                    }
                    JournalAnswer::Retryable => Some(Resolution::Another),
                    // Version 11: a journal that does not know the effect refuses it, so a lost or
                    // ambiguous answer allows nothing.
                    JournalAnswer::Fault(f) if took_effect(f) && s.forgotten.is_none() => {
                        Some(*resolution)
                    }
                    _ => None,
                };
                // TESSERA v1.6's fifth draft: a further attempt at a recipient without idempotency
                // only where no attempt made an order, which what the recipient holds shows.
                if allows == Some(Resolution::Another)
                    && kind == RecipientKind::NonIdempotent
                    && !reopened
                    && let Some(at) = s.made
                {
                    wrong.push(format!(
                        "a reconciliation allows a further attempt of effect ID {id}, at a \
                         recipient without idempotency, after the call at seq {at} made its \
                         order (created, or lost or ambiguous: the call took effect, §6.4.5): \
                         \"A further attempt is such an action only where reconciliation \
                         establishes that no attempt authorized for the item made an order ... \
                         What the recipient holds shows the first\" (§6.4.2 L1649)"
                    ));
                }
                // Version 12: what a resolution says it rests on, at either recipient (L1651).
                let rests = finding.filter(|_| allows == Some(Resolution::Resolve));
                match (rests, s.made) {
                    (Some(RestsOn::Ordered), None) => wrong.push(format!(
                        "a reconciliation resolves effect ID {id} on an order that the recipient \
                         holds (ordered), where no call that reached the recipient before had made \
                         one: a resolution without the finding that no attempt can still arrive \
                         \"rests on an order found\" (§6.4.2 L1651; the format, version 12)"
                    )),
                    (Some(RestsOn::NotOrdered), Some(at)) => wrong.push(format!(
                        "a reconciliation resolves effect ID {id} stating that no order was made \
                         (notOrdered), after the call at seq {at} made its order (created, or lost \
                         or ambiguous: the call took effect, §6.4.5): it \"needs the finding above \
                         that a further attempt needs\", at either kind of recipient (§6.4.2 \
                         L1651), \"that no attempt authorized for the item made an order\" (L1649)"
                    )),
                    _ => {}
                }
                if let (Some(rests), None) = (rests, s.stands) {
                    s.stands = Some((seq, rests));
                }
                if let Some(r) = allows {
                    // An attempt that its finding covered stays answered: no packet of it can still
                    // arrive (§6.4.2 L1649; §6.4.1 L1631). At an idempotent recipient there is no
                    // such finding of another attempt, nor of a resolution on an order made.
                    s.reconciled.push((seq, r));
                    s.close(None);
                    if kind == RecipientKind::NonIdempotent
                        || (r == Resolution::Resolve && s.made.is_none())
                    {
                        s.late = false;
                    }
                    s.closed.push(Closed {
                        seq,
                        time,
                        attempt: None,
                        how: match r {
                            Resolution::Another => Closing::AllowedAnother,
                            Resolution::Resolve if *finding == Some(RestsOn::NotOrdered) => {
                                Closing::DeniedOrder
                            }
                            Resolution::Resolve => Closing::FoundOrder,
                        },
                    });
                }
            }
            _ => {}
        }
        for msg in wrong {
            self.reject(Check::Journal, seq, msg);
        }
    }

    /// A `register` of `key` at `home` naming `named` (the module's 'One key, several items'):
    /// judged against the key's complete association and what the journal holds of the key, then
    /// recorded.
    fn register(&mut self, seq: u64, home: u64, key: &Key, named: &[Oid], answer: JournalAnswer) {
        let complete = self.associations.get(&(home, key.clone())).cloned();
        if complete.is_none() {
            let msg = format!(
                "home {home}'s leader registers key {key}, of which no committed completion with \
                 instructions is at the home: the order is home commit, then durable registration \
                 of the complete association (§6.4.1 L1613)"
            );
            self.reject(Check::Journal, seq, msg);
        }
        let took = match answer {
            JournalAnswer::Registered => true,
            JournalAnswer::Fault(f) => took_effect(f),
            _ => false,
        };
        let said = match answer {
            JournalAnswer::Fault(Fault::Lost) => "its answer lost",
            JournalAnswer::Fault(_) => "its answer ambiguous",
            _ => "answered registered",
        };
        let held = self.held.get(&(home, key.clone())).cloned();
        let mut wrong = Vec::new();
        // Version 11 (§6.4.1 L1631): "The home MUST NOT register the item again on its own,
        // because an attempt may have been authorized and dispatched under the registration that
        // was lost". An item its home holds pending has had no attempt, and is registered as any
        // pending item is.
        for id in named {
            let forgotten = self.shown.get(id).and_then(|s| s.forgotten);
            // Version 13: the call is of the group that enqueued the item, whatever a restored one
            // holds of it.
            let of = self.items.get(id).map(|i| (i.group, *id));
            let at = of.and_then(|of| self.at_home.get(&of)).map(|i| i.at);
            if let (Some(f), Some(at)) = (forgotten, at)
                && at != At::Pending
            {
                wrong.push(format!(
                    "home {home}'s leader registers effect ID {id} of key {key} again, which the \
                     journal forgot at seq {f} and its home holds {}: \"The home MUST NOT \
                     register the item again on its own, because an attempt may have been \
                     authorized and dispatched under the registration that was lost\" (§6.4.1 \
                     L1631)",
                    at.name()
                ));
            }
        }
        // Version 11: what the journal holds of a key after a `forget` of one of its effects is
        // not in the format, so a quarantine of it is not judged.
        let unjudged = self.forgotten_keys.contains(&(home, key.clone()));
        match &held {
            None if took => {
                if let Some(ids) = complete.as_deref()
                    && ids != named
                {
                    wrong.push(format!(
                        "home {home}'s leader registers key {key} with effect ID(s) {}, and the \
                         registration takes effect ({said}) as the association the journal holds \
                         of the key, where its complete association is {} in ordinal order: {}. \
                         The journal must register the complete association before dispatch \
                         (§6.4.1 L1607); holding another, it quarantines the complete one (L1609; \
                         §7.6 L2674: \"register the original complete association\")",
                        hexes(named),
                        hexes(ids),
                        self.mismatch(home, key, ids, named)
                    ));
                }
                self.held.insert((home, key.clone()), (seq, named.to_vec()));
            }
            None if answer == JournalAnswer::Quarantined && !unjudged => wrong.push(format!(
                "the journal answers quarantined to a register of key {key} at home {home} while \
                 it holds no association of the key: quarantine is for another association under \
                 a registered key (the format's 'Events'; §6.4.1 L1609)"
            )),
            None => {}
            Some((at, first))
                if first.as_slice() == named && answer == JournalAnswer::Quarantined =>
            {
                wrong.push(format!(
                    "the journal answers quarantined to a register of key {key} at home {home} \
                     naming {}, the association it holds since seq {at}: \"Re-registration of \
                     the same association is idempotent\" (§6.4.1 L1609)",
                    hexes(named)
                ));
            }
            Some((at, first))
                if first.as_slice() != named && answer == JournalAnswer::Registered =>
            {
                wrong.push(format!(
                    "the journal answers registered to a register of key {key} at home {home} \
                     naming {}, where it holds the association {} since seq {at}: \"A \
                     different binding or effect set for that key is quarantined; it cannot \
                     authorize a second set\" (§6.4.1 L1609; §7.6 L2675)",
                    hexes(named),
                    hexes(first)
                ));
            }
            // The same association again, answered registered or a fault, is idempotent; another
            // one answered quarantined or a fault is quarantined (L1609).
            Some(_) => {}
        }
        // A registration takes effect for the effect IDs it names only as the association the
        // journal holds: the first that took effect, or the same again. Another association is
        // quarantined, whatever its answer, and authorizes none of them.
        let registers = took
            && held
                .as_ref()
                .is_none_or(|(_, first)| first.as_slice() == named);
        for id in named {
            let s = self.shown.entry(*id).or_default();
            s.registration |= registers;
            if registers {
                // Version 11: registered again, the journal knows the effect again.
                s.forgotten = None;
                s.unknown.clear();
            }
            if answer == JournalAnswer::Registered {
                s.registered.push((seq, home, key.clone()));
            }
        }
        for msg in wrong {
            self.reject(Check::Journal, seq, msg);
        }
    }

    /// Version 11: the test's `forget` of effect ID `id` (the format; §6.3, §6.4.1 L1631): its
    /// answer judged against what the journal knew of the effect, then recorded. A `forget` that
    /// takes effect while the journal knew the effect (answered `forgotten`, lost or ambiguous),
    /// or one answered `forgotten`, leaves the journal knowing neither the effect nor the
    /// registration that named it, which drops the association it held of the effect's key.
    fn forget(&mut self, seq: u64, id: Oid, answer: JournalAnswer) {
        let s = self.shown.entry(id).or_default();
        let known = s.known();
        let mut wrong = None;
        match answer {
            JournalAnswer::Forgotten if !known => {
                let why = match s.forgotten {
                    Some(at) => format!(
                        "it forgot it at seq {at}, and no registration of it took effect since"
                    ),
                    None => "no registration of it took effect".to_string(),
                };
                wrong = Some(format!(
                    "the journal answers forgotten to a forget of effect ID {id}, which it did not \
                     know ({why}): it answers unknown for an effect it did not know (the format, \
                     version 11)"
                ));
            }
            JournalAnswer::Unknown if known => {
                wrong = Some(format!(
                    "the journal answers unknown to a forget of effect ID {id}, whose registration \
                     took effect and was not forgotten since: it answers forgotten for an effect \
                     it knew (the format, version 11)"
                ));
            }
            _ => {}
        }
        let forgets = match answer {
            JournalAnswer::Forgotten => true,
            JournalAnswer::Fault(f) => took_effect(f) && known,
            _ => false,
        };
        if forgets {
            // The first forget since the journal last knew the effect; a later one changes
            // nothing.
            if s.forgotten.is_none() {
                s.forgotten = Some(seq);
                s.unknown.clear();
            }
            s.registration = false;
            if let Some(item) = self.items.get(&id) {
                let k = (item.home, item.key.clone());
                if self.held.remove(&k).is_some() {
                    self.forgotten_keys.insert(k);
                }
            }
        }
        if let Some(msg) = wrong {
            self.reject(Check::Journal, seq, msg);
        }
    }

    /// How `named` differs from `complete`, the complete association of `key` at `home`: the
    /// items it leaves out, those of another key or of none, and an order other than the
    /// ordinals'.
    fn mismatch(&self, home: u64, key: &Key, complete: &[Oid], named: &[Oid]) -> String {
        let mut parts = Vec::new();
        let left: Vec<Oid> = complete
            .iter()
            .filter(|id| !named.contains(id))
            .copied()
            .collect();
        if !left.is_empty() {
            parts.push(format!("it leaves out {}", hexes(&left)));
        }
        for id in named.iter().filter(|id| !complete.contains(id)) {
            parts.push(match self.items.get(id) {
                Some(item) if item.home == home && item.key != *key => {
                    format!("{id} is an item of key {}", item.key)
                }
                Some(item) if item.home != home => format!("{id} is an item of home {}", item.home),
                _ => format!("{id} is no item"),
            });
        }
        let mut seen = HashSet::new();
        if named.iter().any(|id| !seen.insert(*id)) {
            parts.push("it names an effect ID twice".to_string());
        }
        if parts.is_empty() {
            parts.push("its effect IDs are not in ordinal order".to_string());
        }
        parts.join("; ")
    }

    /// An `outboxControl` seen committed at `seq`: every key with an item that it registers has
    /// all its items registered in it (the format, version 9: "The items of one key are
    /// registered together, in one entry"; §6.4.1 L1607, the complete association).
    fn together(&mut self, seq: u64, e: &Entry, changes: &[OutboxChange]) {
        let registered: HashSet<Oid> = changes
            .iter()
            .filter(|c| c.state == ItemState::Registered)
            .map(|c| c.effect_id)
            .collect();
        let mut keys: Vec<Key> = Vec::new();
        for c in changes.iter().filter(|c| c.state == ItemState::Registered) {
            if let Some(item) = self.items.get(&c.effect_id)
                && item.home == e.home
                && !keys.contains(&item.key)
            {
                keys.push(item.key.clone());
            }
        }
        for key in keys {
            let Some(all) = self.associations.get(&(e.home, key.clone())) else {
                continue;
            };
            let (with, left): (Vec<Oid>, Vec<Oid>) =
                all.iter().copied().partition(|id| registered.contains(id));
            if !left.is_empty() {
                let msg = format!(
                    "home {}'s outboxControl registers {} of key {key} without {}: the items of \
                     one key are registered together, in one entry (the format, version 9), as \
                     the journal registers the key's complete association (§6.4.1 L1607)",
                    e.home,
                    hexes(&with),
                    hexes(&left)
                );
                self.reject(Check::Outbox, seq, msg);
            }
        }
    }

    /// Version 12: the call of effect ID `id` that `c` describes, handled at `seq`, against the
    /// journal's answers and the home's changes seen before it (the module's 'The attempt a call
    /// was sent under, and when').
    fn sent_under(kind: RecipientKind, s: &Shown, id: Oid, seq: u64, c: Sending) -> Judged {
        let Sending { attempt: n, sent } = c;
        let idempotent = kind != RecipientKind::NonIdempotent;
        let call = format!("a dispatch of effect ID {id} under attempt {n}, sent at time {sent},");
        let at_call = |msg: String| Judged::Rejected(Check::Recipient, seq, msg);
        let mut note = None;

        // Authorized before it was sent (§6.4.1 L1613).
        let of_n = |looked: bool| {
            s.given
                .iter()
                .find(move |g| g.attempt == n && g.looked == looked)
        };
        let given = match (of_n(false), of_n(true)) {
            (Some(g), _) if g.time <= sent => g,
            (_, Some(g)) if g.time <= sent && idempotent => {
                note = Some(format!(
                    "{call} an attempt that a lookup had shown at seq {} and no answer of the \
                     journal had authorized: a repeated call is safe at an idempotent recipient \
                     (§6.4.2 L1641)",
                    g.seq
                ));
                g
            }
            (Some(g), _) => {
                return at_call(format!(
                    "{call} which the journal authorized only at seq {}, time {}: the order is \
                     durable registration, then authorized external dispatch (§6.4.1 L1613)",
                    g.seq, g.time
                ));
            }
            (None, Some(g)) if !idempotent => {
                return at_call(format!(
                    "{call} which no answer of the journal authorized and a lookup showed at seq \
                     {}, to a recipient without idempotency: an attempt that the journal shows \
                     authorized \"may have been dispatched, and a leader does not resume it as \
                     its own\" (§6.4.2 L1649; §7.8 L2874)",
                    g.seq
                ));
            }
            _ => {
                return at_call(format!(
                    "{call} which no answer of the journal had authorized by then: the order is \
                     durable registration, then authorized external dispatch (§6.4.1 L1613), and \
                     each dispatch is under an authorized attempt (the format, version 12)"
                ));
            }
        };

        // Not after the loss of its registration was found (§6.4.1 L1631).
        let under = |forgot: u64| {
            given.seq < forgot && !s.given.iter().any(|g| g.attempt == n && g.seq > forgot)
        };
        let committed_before = |x: &&Suspended| x.committed.is_some_and(|t| t < sent);
        if let Some(x) = s
            .suspended
            .iter()
            .filter(|x| x.alone && x.lost.is_some_and(under))
            .find(committed_before)
        {
            return at_call(format!(
                "{call} after its home's leader found the registration it was authorized under \
                 lost, and committed the item unresolvedDelivery for it at seq {}, the only \
                 leader of its log until then: \"only reconciliation authorizes anything further \
                 for it ... Its leader gives up the attempts that it holds unsent and reports \
                 them\" (§6.4.1 L1631)",
                x.seq
            ));
        }
        if let Some(x) = s
            .found_lost
            .iter()
            .find(|x| under(x.forgot) && x.time < sent)
        {
            note = Some(format!(
                "{call} after a lookup at time {} found the registration it was authorized under \
                 lost: only reconciliation authorizes anything further (§6.4.1 L1631), and the \
                 history does not show whether the sender knew it",
                x.time
            ));
        }

        // Never sent, if it was held unsent when its item became unresolved (§6.4.2 L1651).
        let sent_by = |t: u64| {
            s.arrived.iter().any(|a| a.attempt == n)
                || s.first_sent.get(&n).is_some_and(|f| *f <= t)
        };
        let unresolved = s
            .suspended
            .iter()
            .filter(|x| n <= x.attempt)
            .find(committed_before);
        if let Some(x) = unresolved.filter(|x| !x.committed.is_some_and(sent_by)) {
            let held = "\"An attempt that a leader holds unsent when its item enters \
                        UnresolvedDelivery is never sent: the leader gives it up and reports it to \
                        reconciliation\" (§6.4.2 L1651; §7.8 L2877)";
            if x.alone {
                return at_call(format!(
                    "{call} the attempt's first, after its home's leader, the only one of its log \
                     until then, committed the item unresolvedDelivery under attempt {} at seq {}: \
                     {held}",
                    x.attempt, x.seq
                ));
            }
            note.get_or_insert(format!(
                "{call} the attempt's first, after its home committed the item unresolvedDelivery \
                 under attempt {} at seq {}: {held}, and the history does not show whether its \
                 sender, of an earlier term perhaps, knew of the change",
                x.attempt, x.seq
            ));
        }

        // What closed the attempt at the journal, before the call was handled.
        let closed = |how: Closing| {
            s.closed.iter().find(move |x| {
                x.how == how && x.seq > given.seq && x.attempt.is_none_or(|a| a == n)
            })
        };
        let refuted = [Closing::AllowedAnother, Closing::DeniedOrder]
            .into_iter()
            .filter(|how| !idempotent || *how == Closing::DeniedOrder)
            .filter_map(closed)
            .min_by_key(|r| r.seq);
        if let Some(r) = refuted {
            let (does, rule) = if r.how == Closing::AllowedAnother {
                (
                    "allows a further attempt of",
                    "a further attempt at a recipient without idempotency is safe only where \
                         reconciliation establishes that none authorized before \"can still be \
                         dispatched or arrive: none that a leader or a worker holds unsent, and \
                         none in flight\" (§6.4.2 L1649)",
                )
            } else {
                (
                    "states that no order was made (notOrdered) as it resolves",
                    "at either kind of recipient it \"needs the finding above that a further \
                         attempt needs\", that none can still be dispatched or arrive, \"since an \
                         attempt that arrived after it would make the order that it denies: \
                         idempotency prevents a second order, not the first\" (§6.4.2 L1651; §7.8 \
                         L2876)",
                )
            };
            return if sent <= r.time {
                Judged::Rejected(
                    Check::Journal,
                    r.seq,
                    format!(
                        "a reconciliation at time {} {does} effect ID {id} while its attempt \
                             {n} was still to arrive: its call, sent at time {sent}, reached the \
                             recipient at seq {seq}; {rule}",
                        r.time
                    ),
                )
            } else {
                at_call(format!(
                    "{call} after the reconciliation at seq {}, time {}, which {does} the \
                         effect: {rule}",
                    r.seq, r.time
                ))
            };
        }
        if !idempotent {
            if let Some(x) = s
                .arrived
                .iter()
                .find(|x| x.attempt == n && !(x.refused && x.time <= sent))
            {
                return at_call(format!(
                    "{call} to a recipient without idempotency, is the attempt's second: the one \
                     at seq {} made an order or may have, or was not yet refused when this one \
                     was sent: \"durably authorize at most one outbound attempt\", and \
                     uncertainty \"suspends blind retry\" (§6.4.2 L1649)",
                    x.seq
                ));
            }
            if let Some(x) = closed(Closing::ReportedDefinite) {
                return at_call(format!(
                    "{call} reaches a recipient without idempotency after the attempt's outcome \
                     was reported definite at seq {}, where no call of it that made or refused an \
                     order had reached the recipient (§6.4.2 L1649)",
                    x.seq
                ));
            }
            if let Some(x) = unresolved.filter(|x| x.alone) {
                return at_call(format!(
                    "{call} to a recipient without idempotency, after its home's leader, the only \
                     one of its log until then, committed the item unresolvedDelivery at seq {}, \
                     is a retry of a call of the attempt, refused or sent before: \
                     UnresolvedDelivery \"suspends blind retry\" (§6.4.2 L1649), and is \
                     \"left only by reconciliation\" (§6.4.1 L1627)",
                    x.seq
                ));
            }
            if let Some(x) = unresolved {
                note.get_or_insert(format!(
                    "{call} again to a recipient without idempotency, after its home committed the \
                     item unresolvedDelivery at seq {}: that \"suspends blind retry\" (§6.4.2 \
                     L1649), and the history does not show whether its sender, of an earlier term \
                     perhaps, knew of the change",
                    x.seq
                ));
            }
        }
        let after = [
            Closing::ReportedUnknown,
            Closing::ReportedDefinite,
            Closing::AllowedAnother,
            Closing::DeniedOrder,
            Closing::FoundOrder,
        ]
        .into_iter()
        .filter_map(closed)
        .find(|x| x.time < sent);
        if let (None, Some(x)) = (&note, after) {
            note = Some(format!(
                "{call} after its attempt was closed at the journal at seq {}, time {}: the \
                 history does not show whether its leader knew it (§6.4.2 L1649: \"none that a \
                 leader or a worker holds unsent\")",
                x.seq, x.time
            ));
        }
        note.map_or(Judged::Fine, Judged::Noted)
    }

    /// Versions 9 to 11, whose event names no attempt: a call of effect ID `id` against the
    /// effect's latest authorization, as far as the journal has shown it (the module's comment).
    fn under_latest(kind: RecipientKind, s: &Shown, id: Oid) -> Option<String> {
        match (s.latest, s.open) {
            (None, _) => Some(format!(
                "a dispatch of effect ID {id} that no answer of the journal authorized before \
                 it: the order is durable registration, then authorized external dispatch \
                 (§6.4.1 L1613), and each dispatch is under an authorized attempt (the format)"
            )),
            // The history notes a call when it reaches the recipient: after an outcome reported
            // unknown, attempt n's own packet may still arrive, sent before the report, and that
            // is no retry (§6.4.2 L1649: "A worker lease expiring does not prove its earlier
            // packet cannot arrive"). It can be that packet while none of attempt n has reached
            // the recipient and no reconciliation has answered the attempt.
            (Some(_), false) if s.late && s.calls == 0 => None,
            (Some(n), false) => Some(format!(
                "a dispatch of effect ID {id} once its latest attempt {n} is reported or \
                 reconciled, before another is authorized, where it cannot be attempt {n}'s \
                 packet still on its way (one reached the recipient before, a reconciliation \
                 answered the attempt, or its outcome was definite): a dispatch is under the \
                 effect's latest authorization, and uncertainty \"suspends blind retry\" (§6.4.2 \
                 L1649)"
            )),
            (Some(n), true) if kind == RecipientKind::NonIdempotent && s.calls >= 1 => {
                Some(format!(
                    "a second dispatch of effect ID {id} under attempt {n}, to a recipient \
                     without idempotency, after one that made an order or may have: \"durably \
                     authorize at most one outbound attempt\" (§6.4.2 L1649)"
                ))
            }
            (Some(_), true) => None,
        }
    }

    /// A dispatch to the recipient: checked against the profile, the item and what the journal
    /// has shown of the effect's authorization, then recorded.
    #[allow(clippy::too_many_arguments)]
    fn recipient(
        &mut self,
        seq: u64,
        home: u64,
        create_if_absent: bool,
        id: Oid,
        order: (u64, u64, u64),
        answer: RecipientAnswer,
        sending: Option<Sending>,
    ) {
        if self.of_restored(seq, "a dispatch", &[id]) {
            return;
        }
        let kind = self.kind;
        let mut wrong = Vec::new();
        let idempotent = kind != RecipientKind::NonIdempotent;
        if create_if_absent != idempotent {
            let (op, other) = if create_if_absent {
                ("createIfAbsent", "create")
            } else {
                ("create", "createIfAbsent")
            };
            wrong.push(format!(
                "a dispatch by {op} to a recipient of kind {}, which is sent {other} (the \
                 format's 'Events'; §6.4.2)",
                kind_name(kind)
            ));
        }
        if answer == RecipientAnswer::Crashed && kind != RecipientKind::SeenBeforeCreate {
            wrong.push(format!(
                "a dispatch answered crashed by a recipient of kind {}: only the defect that \
                 marks an effect ID seen before it creates the order stops between the two (the \
                 format's 'Events'; §7.6 L2673)",
                kind_name(kind)
            ));
        }
        match self.items.get(&id) {
            Some(item) if item.home == home => {
                let instruction = (item.home, item.revision, item.ordinal);
                if order != instruction {
                    wrong.push(format!(
                        "a dispatch of effect ID {id} names the instruction {order:?}, where its \
                         item is [homeId, revision, ordinal] {instruction:?}, the revision that of \
                         the completion that enqueued it (§6.4.1 L1637)"
                    ));
                }
            }
            Some(item) => wrong.push(format!(
                "home {home}'s leader dispatches effect ID {id}, an item of home {} (§6.4.1)",
                item.home
            )),
            None => wrong.push(format!(
                "home {home}'s leader dispatches effect ID {id}, which no committed completion \
                 enqueued (§1.5, §6.4.1)"
            )),
        }
        let time = self.now;
        let s = self.shown.entry(id).or_default();
        let judged = match sending {
            Some(c) => Self::sent_under(kind, s, id, seq, c),
            None => match Self::under_latest(kind, s, id) {
                Some(msg) => Judged::Rejected(Check::Recipient, seq, msg),
                None => Judged::Fine,
            },
        };
        if idempotent {
            match answer {
                RecipientAnswer::Created if s.ordered => wrong.push(format!(
                    "a second order created for effect ID {id} by an idempotent recipient, after \
                     a dispatch that made it or may have: createIfAbsent \"atomically creates \
                     one durable order or recognizes the same one\" (§6.4.2 L1647)"
                )),
                RecipientAnswer::Exists if !s.ordered => wrong.push(format!(
                    "exists for effect ID {id}, which no earlier dispatch created: the recipient \
                     marked the ID seen before it created the order, which \"is not \
                     equivalent\" to createIfAbsent (§6.4.2 L1647; §7.6 L2673)"
                )),
                _ => {}
            }
            s.ordered |= makes_order(answer);
        }
        let refused = answer == RecipientAnswer::Fault(Fault::Unavailable);
        if !refused {
            s.calls += 1;
        }
        if let Some(c) = sending {
            s.arrived.push(Arrived {
                seq,
                time,
                attempt: c.attempt,
                refused,
            });
        }
        if makes_order(answer) && s.made.is_none() {
            s.made = Some(seq);
        }
        match judged {
            Judged::Rejected(check, at, msg) => self.reject(check, at, msg),
            Judged::Noted(message) => self.v.notes.push(Finding {
                check: Check::Recipient,
                seq: Some(seq),
                message,
            }),
            Judged::Fine => {}
        }
        for msg in wrong {
            self.reject(Check::Recipient, seq, msg);
        }
    }

    /// One change of an `outboxControl` entry seen committed at `seq`, against the item's state
    /// at its home and what the journal had answered before `seq`.
    fn change(&mut self, seq: u64, e: &Entry, c: &OutboxChange) {
        let id = c.effect_id;
        let Some(item) = self
            .items
            .get(&id)
            .filter(|i| i.home == e.home && i.revision < e.revision)
            .cloned()
        else {
            let msg = format!(
                "an outboxControl of home {} at revision {} names effect ID {id}, which no \
                 committed completion of the home enqueued before it: an item is pending from the \
                 completion that enqueued it until a change names it (the format; §1.5)",
                e.home, e.revision
            );
            self.reject(Check::Outbox, seq, msg);
            return;
        };
        let group = e.group.unwrap_or_default();
        if let Some(held) = &self.held_by
            && !held.get(&group).is_some_and(|ids| ids.contains(&id))
        {
            let msg = format!(
                "an outboxControl of home {} in group {group} names effect ID {id}, an item of an \
                 earlier lineage that the group's outbox never held: the state that the group began \
                 with lacks it, and what a late finding tells of it is \"held here and never \
                 dispatched\" (the format, version 13; finding 43)",
                e.home
            );
            self.reject(Check::Outbox, seq, msg);
            return;
        }
        let kind = self.kind;
        let empty = Shown::default();
        let s = self.shown.get(&id).unwrap_or(&empty);
        let cur = self.at_home.entry((e.group, id)).or_insert(HomeItem {
            at: At::Pending,
            last: 0,
            authorized_at: 0,
        });
        let n = c.attempt;
        let from = cur.at;
        let to = c.state.name();
        if self.restored.contains(&group) {
            // The item in the state that the group began with, or that it left it in since.
            let from = cur.at;
            let given_up = c.state == ItemState::UnresolvedDelivery && from == At::Dispatching(n);
            if given_up {
                cur.at = At::Unresolved(n);
                return;
            }
            let msg = format!(
                "home {} of the restored group {group} takes effect ID {id}, which it holds {}, to \
                 {to} under attempt {n}: a home of a restored group dispatches nothing and calls no \
                 journal, so that no answer allows the change (the format, version 13; §6.4.1 L1637)",
                e.home,
                from.name()
            );
            self.reject(Check::RestoredDispatch, seq, msg);
            return;
        }
        let mut wrong = Vec::new();
        let at_last = |wrong: &mut Vec<String>, last: u64| {
            if n != last {
                wrong.push(format!(
                    "{to} names attempt {n}, where the item's last is {last} (the format: \
                     \"otherwise the item's last\")"
                ));
            }
        };
        match (from, c.state) {
            (At::Compacted, _) => wrong.push(format!(
                "{to} for effect ID {id}, compacted before: a compacted item has left the \
                 outbox, and no change names it again (the format; §1.5)"
            )),
            (At::Pending, ItemState::Registered) => {
                let registered = s
                    .registered
                    .iter()
                    .any(|(_, h, k)| *h == item.home && *k == item.key)
                    || !s.looked.is_empty();
                if !registered {
                    wrong.push(format!(
                        "registered before the journal answered registered to a register of its \
                         key {} at home {} that names it: the order is home commit, then durable \
                         registration, then authorized dispatch (§6.4.1 L1613)",
                        item.key, item.home
                    ));
                }
                at_last(&mut wrong, cur.last);
            }
            (At::Registered | At::Dispatching(_) | At::Unresolved(_), ItemState::Dispatching) => {
                if n <= cur.last {
                    wrong.push(format!(
                        "dispatching under attempt {n}, not above the item's last attempt {}",
                        cur.last
                    ));
                }
                let replacing = match from {
                    At::Unresolved(_) => true,
                    At::Dispatching(_) => kind == RecipientKind::NonIdempotent,
                    _ => false,
                };
                if replacing && !s.reconciled_after(cur.authorized_at, Resolution::Another) {
                    let why = if matches!(from, At::Unresolved(_)) {
                        "UnresolvedDelivery is left only by reconciliation (§6.4.1 L1627)"
                    } else {
                        "without recipient idempotency, \"Do not authorize concurrent or \
                         replacement attempts automatically\" (§6.4.2 L1649)"
                    };
                    wrong.push(format!(
                        "dispatching under attempt {n} from {}, with no reconciliation allowing \
                         another attempt after the authorization of attempt {}: {why}",
                        from.name(),
                        cur.last
                    ));
                }
                match s.authorized(n) {
                    Some(at) => cur.authorized_at = at,
                    None => {
                        wrong.push(format!(
                            "dispatching under attempt {n} before the journal answered \
                             authorized with attempt {n} to an authorize of effect ID {id}: the \
                             order is durable registration, then authorized external dispatch \
                             (§6.4.1 L1613)"
                        ));
                        cur.authorized_at = seq;
                    }
                }
                cur.last = cur.last.max(n);
            }
            (At::Registered, ItemState::UnresolvedDelivery) => {
                // Version 11 (§6.4.1 L1627: "An item enters it from `Registered` as well"; L1631:
                // "Where a lookup finds no registration at the journal for an item that the home
                // has recorded as `Registered` or later ... An item not yet `Resolved` goes to
                // `UnresolvedDelivery`"): the change's evidence is a lookup answered unknown
                // after a forget of it (the format).
                if s.forgotten.is_none() || s.unknown.is_empty() {
                    let why = match s.forgotten {
                        Some(at) => format!(
                            "the journal forgot it at seq {at}, and no lookup of it answered \
                             unknown since"
                        ),
                        None => "no forget of it took effect before".to_string(),
                    };
                    wrong.push(format!(
                        "unresolvedDelivery from registered before a lookup found no registration \
                         of it at the journal ({why}): an item enters UnresolvedDelivery from \
                         Registered where a lookup finds that the journal does not know it, the \
                         change's evidence a lookup answered unknown after a forget of it \
                         (§6.4.1 L1627, L1631; the format, version 11)"
                    ));
                }
                at_last(&mut wrong, cur.last);
            }
            (At::Resolved, ItemState::UnresolvedDelivery) => wrong.push(
                "unresolvedDelivery from resolved: a resolved item stays resolved, and only an \
                 item not yet Resolved goes to UnresolvedDelivery (§6.4.1 L1618, L1631)"
                    .to_string(),
            ),
            (At::Dispatching(m), ItemState::UnresolvedDelivery) => {
                if n != m {
                    wrong.push(format!(
                        "unresolvedDelivery under attempt {n}, where the item is dispatching \
                         under attempt {m} (the format)"
                    ));
                }
            }
            (At::Dispatching(_), ItemState::Resolved) => {
                if s.resolved.is_empty() {
                    wrong.push(format!(
                        "resolved before a report of effect ID {id} was answered resolved or a \
                         reconciliation resolved it (§6.4.1 L1618)"
                    ));
                }
                at_last(&mut wrong, cur.last);
            }
            (At::Unresolved(_), ItemState::Resolved) => {
                if !s.reconciled_after(cur.authorized_at, Resolution::Resolve) {
                    wrong.push(format!(
                        "resolved from unresolvedDelivery with no reconciliation resolving it \
                         after the authorization of attempt {}: UnresolvedDelivery is left only \
                         by reconciliation (§6.4.1 L1627)",
                        cur.last
                    ));
                }
                at_last(&mut wrong, cur.last);
            }
            (At::Resolved, ItemState::Compacted) => {
                if let (true, Some(at)) = (s.acknowledged.is_empty(), s.forgotten) {
                    wrong.push(format!(
                        "compacted, resolved, where the journal forgot its record at seq {at} \
                         before it acknowledged the resolution, and no acknowledgement of it was \
                         answered: \"A Resolved item whose resolution the journal had not \
                         acknowledged before the loss is compacted once the journal acknowledges \
                         it in the new registration\" (§6.4.1 L1633), which the reconciliation \
                         that the test journal refuses for an effect it does not know would make \
                         (the format, version 11)"
                    ));
                } else if s.acknowledged.is_empty() {
                    wrong.push(format!(
                        "compacted before an acknowledge of effect ID {id} was answered \
                         acknowledged, the journal's compaction evidence (§6.4.5; the format)"
                    ));
                }
                at_last(&mut wrong, cur.last);
            }
            (from, ItemState::Compacted) => wrong.push(format!(
                "compacted while {}: there is no discard, and a committed instruction leaves \
                 the outbox only by being resolved (§6.4.5 L1800; §1.5: \"The item itself is \
                 compacted only under §6.4.1\")",
                from.name()
            )),
            (from, _) => wrong.push(format!(
                "{to} from {}, which the lifecycle does not allow: Pending → Registered → \
                 Dispatching → Resolved → compacted, UnresolvedDelivery beside Dispatching \
                 (§6.4.1 L1618)",
                from.name()
            )),
        }
        if cur.at != At::Compacted {
            cur.at = At::of(c.state, n);
        }
        if c.state == ItemState::UnresolvedDelivery {
            let (committed, alone) = (self.committed, self.alone);
            let s = self.shown.entry(id).or_default();
            let lost = s.forgotten.filter(|_| !s.unknown.is_empty());
            s.suspended.push(Suspended {
                seq,
                attempt: n,
                lost,
                committed,
                alone,
            });
        }
        let home = e.home;
        for msg in wrong {
            let msg = format!("home {home}, effect ID {id}: {msg}");
            self.reject(Check::Outbox, seq, msg);
        }
    }
}

/// The format's name of a journal's answer (its 'Events').
fn answer_name(answer: JournalAnswer) -> String {
    match answer {
        JournalAnswer::Registered => "registered".into(),
        JournalAnswer::Quarantined => "quarantined".into(),
        JournalAnswer::Authorized(n) => format!("authorized (attempt {n})"),
        JournalAnswer::Refused => "refused".into(),
        JournalAnswer::Resolved => "resolved".into(),
        JournalAnswer::Retryable => "retryable".into(),
        JournalAnswer::Unresolved => "unresolved".into(),
        JournalAnswer::Stale => "stale".into(),
        JournalAnswer::Acknowledged => "acknowledged".into(),
        JournalAnswer::State(state, _) => format!("{state:?}").to_lowercase(),
        JournalAnswer::Forgotten => "forgotten".into(),
        JournalAnswer::Unknown => "unknown".into(),
        JournalAnswer::Fault(f) => format!("{f:?}").to_lowercase(),
    }
}

fn hexes(ids: &[Oid]) -> String {
    let all: Vec<String> = ids.iter().map(Oid::hex).collect();
    format!("[{}]", all.join(", "))
}
