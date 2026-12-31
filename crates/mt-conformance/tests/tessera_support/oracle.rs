//! The oracle of TESSERA §7.2 (L2142–L2163) for one home, the operation specifications `stock-1`,
//! `shop-1` and `shop-2` of `tessera/docs/history-format.md`, and the durable-status order of §1.4;
//! for version 3 of the format, several homes in one group (§1.1.2), the same for each home and the
//! checks of the group's log that binds them ([`check`]); for version 4, several groups, the same
//! for each group's log; and for version 5, the same with each completion's dependency set.
//!
//! **What it takes as given.** The operation specification, the invocations with their keys,
//! bindings and arguments, and the committed log as the evidence that §7.2 lets it use: the order
//! of the home's transitions (each entry advances the home revision by one), what was published
//! and allocated, and so what is spent at a revision (§1.1.1, L2162). It never takes a logged
//! answer as an expected result (L2144): every outcome, read, status and receipt is computed again
//! from the operation specification over the log's order and compared with what the log records
//! and with what each caller received. Where the specification leaves a part open (the detail of
//! a `shop-1` rejection it does not fix, the OID a new object is published under), the recorded
//! part is taken and checked for what the specification does fix: a new object's reference names
//! the object its transition publishes, under an OID no earlier transition published, inside the
//! reservations held when the transition commits.
//!
//! **What it finds.** One serial history explaining every authoritative response (§0.1): the log's
//! order, in which each authoritative response is given a position — a completion answers the
//! deliveries of its key, a logged status observation answers a lookup or a retry, a read
//! observation a strict read, a `NoOp` a query's failure (§2.3, §6.2) — where the status it
//! reports stands, in real time: a response received before an invocation began is placed before
//! it (§0.1). Positions are chosen greedily in order of invocation, the earliest that real time
//! allows, which finds a placement whenever one exists, the constraints being of the form "after".
//! `NotAdmitted` and `OutcomeUnknown` stand outside the order and are checked against rules 5 and
//! 6 of §1.4 (L2146): a refused delivery never runs, and a refusal never carries a reason that
//! §1.4 requires recorded.
//!
//! **What version 2 of the format lets it check besides** (§1.5, §1.1.1, Appendix A): that each
//! retirement meets §1.5's four conditions — the completion committed before it, a verified
//! inclusion of the completion in a qualifying manifest, `T_retire` elapsed since that inclusion
//! by the ledger of elapsed time, the retirement naming the key (its digest, `H(TCE(KEY))`) — with
//! the completion's disposition, and that a retired key never runs again; that each compaction
//! meets conditions 1, 2 and 4 with the disposition the home's admissions give; that each tick
//! carries a committed position below its own index, and that one term's ticks read a timer that
//! does not run back; that each inclusion names a cut entry and a qualifying set of voters; and
//! that the home's reservations are numbered in order, never given out again, disjoint, and hold
//! every allocation block. A `close` answered `closed` stands where the session's close commits
//! (§1.5 'Closing a session'), so that no key of the session runs after a caller has seen it closed,
//! and an uncertified close names the caller of the home's session record, if it has one (§1.4 'A
//! caller's close').
//!
//! **What version 3 adds** (§1.1.2): each home is checked over its own history — its entries, the
//! invocations addressed to it and their replies — so that its results, keys, revisions (from 1),
//! allocation, retirements, ticks, checkpoints and closed sessions are its own, and its creation
//! (`homeCreate`) is its first entry other than its allocation blocks; across the homes, every
//! entry and invocation names a listed home, the log is one sequence of indices with one term and
//! one home at each, and no OID or effect ID is of two homes. Declared dependencies are read,
//! encoded and compared (two bindings that differ in them alone are two bindings), nothing more.
//! An observation of publication (TM5's slice 5e1; §2.3 'Observations of publication') advances
//! its home's revision, changes no state and answers no caller, its answers being in no entry;
//! among the entries that take the home's slot of serialized admission two may follow each other
//! where no other work waits (TESSERA v1.6 §2.3 L966 'Within two entries'), and the oracle rejects
//! an entry made between them to make room, and two in a row while one channel's order shows a
//! ready attempt of the home waiting. From TM5's slice 5e2 a completion recorded
//! `NotYetPublished` or `ObjectGone` naming another home and a position there is decided from that
//! home's log (§1.2 rule 5; §2.3 'What it records'): the OID is the receiver, in a range reserved
//! to that home (TESSERA v1.6 §1.1.2) and declared by the binding; the position is an observation
//! of publication of that home, committed before the completion and after a delivery that could
//! run the key; nothing is published under the OID there through it; the reason is 11 exactly
//! where the prefix through it shows the OID spent (§1.1.1, L2162); and an OID found spent is never
//! published there later. One naming the turn's own home for an OID of no range its state holds is
//! `NotYetPublished`, and the OID is of no range the history shows reserved to another home before
//! the key's first delivery (TESSERA v1.6 §1.2 rule 5 'An OID that no home holds').
//!
//! **What version 4 and `shop-2` add** (slice 5j; the format's 'Several groups' and `shop-2`): each
//! group's log is checked as version 3's is, every entry naming a group of the header and a home of
//! that group; a rejection or a query's failure naming a home of another group is decided from that
//! home's entries as in version 3, its observation's index compared with the turn's only within a
//! group. `shop-2`'s turns and queries read, test and store into objects of other homes; what each
//! gives is decided from what the request declared and what the object's home's log shows of it,
//! as §1.1.3, §1.1.4's table and §1.2's rules 2, 5 and 7 say ([`shop2`]).
//!
//! **What version 5 adds** (TM5's slice 5q; TESSERA v1.6 §1.3 L582, §2.1 L923 and L925, Appendix
//! A L3332): each completion's dependency set, "each published object of the turn's own home that
//! it read, tested, or stored into, counted once", with the version that it read
//! ([`Oracle::dependency_set`]): each object once, in the format's order, at most 10,000; each a
//! published object of the home in the state the evaluation read, so neither one the completion
//! publishes nor one of another home; every object of `changed` among them; the version of an
//! object the same in two completions with no change of it between them; and what the operation
//! specification reads or tests of the home's own. A refusal `LimitExceeded(dependencySet)` stands
//! only at a home whose log publishes more objects than the bound.
//!
//! **What version 6 adds** (slice tessera-checker-gaps; the format's 'OIDs and reservations';
//! TESSERA v1.6 §1.1.1, §1.1.2, §1.2 rule 5): the identity authority's further reservations as
//! events ([`Authority`]), one per range, each home's numbered 2, 3, … per kind in order after the
//! header's first, disjoint; a `rangeReservation` names the header's first or a range an earlier
//! event reserved to its home under the same number, and the log may pass a number over. An OID
//! is of the home whose first range or event's range holds it: a rejection naming another home
//! needs a range of that home, the header's or one an event made before the reply that records
//! the decision, whether or not its log holds the range; one naming the turn's own home needs an
//! OID of no other home's range shown reserved before the key's first delivery. And `shop-2`'s
//! `republish:`, `publishDeeplyImmutable` sent to an object ([`shop2`]).
//!
//! **What version 7 adds** (TM6's slice 6c; TESSERA v1.6 §1.5 'Evidence for closing a session at a
//! home', L832, 'Monotonic IDs, retired ranges, and horizons', L865 to L867; §1.4 rules 1 and 4):
//! the closure of a certified range of sessions, `closeRange` ([`Oracle::first_close`]). At it the
//! home closes every session of the range that it had neither closed nor compacted, those it never
//! saw among them; a session closed before keeps its first closure, from whose verified inclusion
//! its compaction is measured (condition 4), and a compacted one stays compacted. From the entry on
//! no key of a session it closed is admitted, a key with no completion is `ClosedSession` until its
//! session is compacted, and a `closed` answer to a close of a session the range holds stands
//! there. A range that the certified coverage already holds changes nothing, which the
//! specification allows (L866: "Closing a certified range again ... restarts nothing"; §7.3 step
//! 10, L2550): a note, since the format says the port does not commit it.
//!
//! **What version 8 adds** (TM6's slice 6d; TESSERA v1.6 §1.5 'The disposition of a compacted
//! session' L857 to L860, 'Monotonic IDs, retired ranges, and horizons' L868 to L870, 'Pinned
//! sessions' L875 to L878, the five conditions of 'Compacting a closed session'; §1.4 rule 1):
//! the compaction of a run of sessions to a retired range, `compactRange`
//! ([`Oracle::compact_range`]). Its run is the sessions of its range that no earlier compaction
//! retired, sessions the home never saw among them. The range lies within the home's certified
//! coverage and the ranges retired before (L2884: no retired range "committed without the
//! authority's certification"); every session of the run is closed (condition 1), has every
//! completion retired (condition 2) and has had `T_retire` credited since the verified inclusion
//! of the closure that first closed it (condition 4, L868); and `admitted` names exactly the
//! sessions of the run under which a key was admitted. From the entry on a key of a session of
//! the run is never admitted and answers `SessionRetired` with the disposition of the record
//! whose run holds its session, or with none ([`Oracle::retired_at`]); a session retired earlier
//! keeps its own record's.
//!
//! **What version 9 adds** (TM6's slice 6h; TESSERA v1.6 §6.4.1, §6.4.2, §6.4.5, §1.5, §2.4): the
//! outbox lifecycle against the test journal and the test recipient ([`outbox`]). Each
//! `outboxControl` change names an item of its home, enqueued by a committed completion before
//! it, and follows the lifecycle, each step after the journal's answer that allows it; the
//! journal registers a key's complete association and authorizes attempts in order, one at a time
//! for a recipient without idempotency unless a reconciliation allows the next; each dispatch is
//! under the effect's latest authorization, and an idempotent recipient makes one order per
//! effect ID. A refusal `OutboxBacklogExceeded` stands only for a request that enqueues an
//! instruction in some state its evaluation may have read, while an item of the group's outbox
//! was held ([`Oracle::outbox_refusal`]). An `outboxControl` takes the home's slot of serialized
//! admission.
//!
//! **What version 10 adds** (TM6's slice 6j; TESSERA v1.6 §6.4.1 L1607 to L1609, §7.6 L2674):
//! `stock-1`'s `sellOneFor: a andOneFor: b`, two sales in one request ([`TWO_SALES`]), whose
//! committed completion enqueues two instructions, ordinals 1 and 2, so that one key's
//! association holds two items. Their lifecycle is judged per item as version 9's; what a key of
//! several items adds — its complete association registered first, another one quarantined, and
//! its items registered together in one entry — is [`outbox`]'s.
//!
//! **What version 11 adds** (TM6's slice 6m; TESSERA v1.6's third draft, §6.4.1 L1627 to L1631,
//! §6.3): the test's `forget` of an effect at the journal, after which the journal knows neither
//! the effect nor the registration that named it, and `authorize`'s answer `unknown`. What the
//! journal answers for an effect it no longer knows, the home's `unresolvedDelivery` of an item
//! it held `registered` on a lookup answered `unknown` after a `forget`, and that the home never
//! registers such an item again are [`outbox`]'s.
//!
//! **What version 12 adds** (TM6's slice 6o; TESSERA v1.6 §6.4.2 L1649, Appendix A L3336): the
//! attempt each call to the recipient was sent under, and when, by which [`outbox`] judges the call
//! rather than by the effect's latest attempt; and `shop-2`'s requests `countOf:`
//! ([`COUNT_OF`]), `enqueueMany:` ([`ENQUEUE_MANY`]), whose key may own up to sixteen items, and
//! `keepItems:` ([`KEEP_ITEMS`]). `publishPriceList: c of: s` publishes `c + 1` objects, the list
//! and its entries, where the versions before state `c`. What each of them changes of the home's
//! published objects is checked against its completion's `changed` ([`Oracle::changes`]).
//!
//! **What version 13 adds** (TM9; TESSERA v1.6 §6.4.3, §6.4.4, §2.3 'Across a restoration', §1.4
//! 'What a restored table does not determine'): a history of several recovery lineages, whose
//! groups' logs it holds whole ([`lineages`]). Each lineage is judged as a history is, a restored
//! home beginning with the state that the group it began from had at the position given; and
//! beside that what a home may answer before its `fence` and its `inService`, what it may say of a
//! key whose session an earlier lineage issued, whether each proof is true of that lineage's log,
//! what stands beside an answer, and the identity authority's steps.
//!
//! **Stale reads** (§2.3) stand outside every order: each answer is checked against the state at
//! the revision it names, which the committed log holds, in the home's timeline and the run's one
//! recovery lineage, no lower than a minimum position given and in its lineage and timeline. A
//! stale read proposes no entry, so no logged observation answers one, and a query that would
//! store is answered `MutationRequiresRequest`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fmt;

use super::history::{
    Beside, Binding, Body, DEPENDENCY_SET_REFUSAL, Declared, Dependency, Disposition, EffectRecord,
    Entry, Event, Header, History, HomeSpec, Initial, Key, OUTBOX_REFUSAL, Observation, Oid, Op,
    Outcome, Position, Profile, Query, QueryRef, RangeKind, Record, Response, Retired, RetiredKey,
    Value, hex,
};
use super::sha384::sha384;
use super::tce::{self, Tce};

mod lineages;
mod outbox;
mod shop2;

use lineages::{LateAt, Past};
use shop2::{Kept, NodeKey, Turn, World};

/// The check a finding names; its `name` is stable, for tests and reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Check {
    /// The header is not one the oracle can check.
    Header,
    /// A reply that no delivery explains, or a delivery whose key names another caller.
    Delivery,
    /// The committed log's own order: home, revisions, terms, indices, batches.
    LogOrder,
    /// Allocation by term (§1.1.1): blocks of their own term, disjoint and in order; every
    /// effect ID and published OID from a block of its entry's term; none twice.
    Allocation,
    /// A key applied twice (§0.2, §1.4).
    DuplicateApplication,
    /// A completion that no delivery could have run: none presented its binding, only lookups
    /// did, or every one was refused; or one under a closed session.
    Admission,
    /// A recorded outcome that the operation specification does not give at its position.
    Outcome,
    /// The outbox: each committed request the instructions its specification gives (a `stock-1`
    /// sale one, a `shop-1` shipment one), in order, none for a rejection. Version 9 ([`outbox`];
    /// §6.4.1, §6.4.5): an `outboxControl` change that names no item of its home, follows no
    /// order of the lifecycle (L1618: Pending → Registered → Dispatching → Resolved → compacted,
    /// UnresolvedDelivery left only by reconciliation, L1627), names a compacted item again, or
    /// compacts one that is not resolved (no discard, L1800); a change that comes before the
    /// journal's answer that allows it (registered, authorized with its attempt, resolved,
    /// acknowledged, or a reconciliation); an `outboxControl` that registers some items of a key
    /// and not the others (the format: "The items of one key are registered together, in one
    /// entry"); and the journal's or the recipient's events in a run whose profile dispatches
    /// nothing.
    Outbox,
    /// Version 9 ([`outbox`]; §6.4.1, §6.4.2): a call to the test journal that the
    /// specification forbids, or an answer of the journal that its contract forbids: a first
    /// registration of a key that takes effect with other than its complete association (L1607);
    /// another association answered `registered` where the journal holds one, and the same
    /// association, or one of a key it holds none of, answered `quarantined` (L1609); an attempt
    /// authorized for an effect not registered, once it is resolved, under a number not above the
    /// effect's last, or, for a recipient without idempotency, beyond the one attempt that each
    /// reconciliation allows (L1649: "durably authorize at most one outbound attempt").
    Journal,
    /// Version 9 ([`outbox`]; §6.4.1 L1637, §6.4.2, §7.6 L2673): a dispatch to the test
    /// recipient that is not under the effect's latest authorization still open, a second order
    /// under one attempt of a recipient without idempotency, a second order or an `exists` with
    /// no order before it from an idempotent one (the defect "seen before create"), an op or an
    /// answer that the profile's recipient does not have, or an instruction's `[homeId, revision,
    /// ordinal]` that is not its item's.
    Recipient,
    /// A receipt that differs from the key's other receipts, or from what it must hold (R7).
    Receipt,
    /// A response whose content the operation specification does not give, or of a kind its op
    /// cannot have.
    Response,
    /// `Committed` or `Rejected` to a binding that did not run, or `RequestIdConflict` to the one
    /// that did.
    Binding,
    /// An authoritative response that reports a status other than the one standing where it
    /// could be placed (§1.4's order).
    StatusOrder,
    /// No position of the serial history can explain an authoritative response.
    Unexplained,
    /// No placement respects real time (§0.1).
    RealTime,
    /// `Unrecorded` to a mutating attempt, or naming a revision with no observation of the key.
    Unrecorded,
    /// A refusal with a reason that §1.4 requires recorded; or one whose reason names a bound or
    /// a quota that the history shows the delivery could not pass: version 5's
    /// `LimitExceeded(dependencySet)` at a home too small, version 9's `OutboxBacklogExceeded`
    /// for a lookup, a close or a request that enqueues nothing, or while the group's outbox held
    /// no item (§2.4 L1033, L1034).
    NotAdmitted,
    /// `NotYetPublished` or `ObjectGone` that the committed prefix contradicts (§1.1.1, L2162).
    Spent,
    /// A logged observation whose answer is not the one at its position.
    Observation,
    /// A strict read whose result is not the query's at its revision.
    Read,
    /// A disposition that does not match the completion or the session's admissions; from
    /// version 8 also a `compactRange` whose `admitted` names a session outside its run (§1.5
    /// L857: "A record names the sessions of its run under which a key was admitted").
    Disposition,
    /// A retirement that §1.5's four conditions do not allow, or a retired key that runs again.
    Retirement,
    /// A compaction that conditions 1, 2 and 4 of §1.5 do not allow; from version 8 also a
    /// retired range outside the home's certified coverage and the ranges retired before (§1.5
    /// L875, L877; L2884).
    Compaction,
    /// A tick that the ledger of elapsed time does not allow (§1.5 'Ticks').
    Ledger,
    /// A checkpoint's inclusion that names no cut entry, or a set of voters that does not qualify
    /// (§1.5 'Inclusion lag', Appendix A).
    Checkpoint,
    /// A reservation out of order, given out again or overlapping another, or a block outside
    /// every reservation of the home (§1.1.1).
    Reservation,
    /// A stale read whose answer is not the query's at the revision it names, or that its minimum
    /// position, its timeline or its lineage forbids (§2.3).
    StaleRead,
    /// A close that the requester could not ask for: uncertified, from a caller other than the one
    /// the home's session record names (§1.4 'A caller's close', §1.5). In a note, version 7's
    /// closure of a range that the certified coverage already holds (§1.5 L866).
    Closure,
    /// Version 3: a home's creation that is not its first entry other than its allocation blocks,
    /// or that comes again; an entry of a home before its creation (§1.1.2, §2.1).
    Placement,
    /// Version 3: an entry of the home's slot made between two of its observations of
    /// publication to make room for the second, a `NoOp` that confirms no strict query of the
    /// home, in the term of both (TESSERA v1.6 §2.3 L966 'Within two entries': "Where no other
    /// work waits, an observation follows an observation, and the leader makes no entry between
    /// them to make room for it"; §7.2 L2306).
    Publication,
    /// Version 3 (TM5's slice 5e2): `NotYetPublished` or `ObjectGone` naming another home that
    /// rests on no observation of publication there as §1.2 rule 5 requires: the position named is
    /// not such an observation of that home, or it is not committed before the rejection, or it
    /// was committed before any delivery that could have run the key was invoked.
    Observed,
    /// Version 3 (TM5's slice 5e2): an OID that a rejection at another home found spent at its
    /// home, published there later (§1.1.1 'Spent OIDs': nothing ever will be).
    NeverPublished,
    /// Version 3 (TESSERA v1.6 §1.2 rule 5 'An OID that no home holds', §1.1.1, §1.1.2):
    /// `NotYetPublished` or `ObjectGone` naming another home whose reserved ranges do not hold
    /// the OID, or naming the turn's own home for an OID of a range that the history shows
    /// reserved to another home before the key's first delivery that could run it.
    Range,
    /// Version 5 (TM5's slice 5q; TESSERA v1.6 §1.3 L582, §2.1 L923 and L925, Appendix A L3332):
    /// a completion's dependency set that is not one: an object named twice or out of the
    /// format's order, past the bound, not a published object of the home before the completion,
    /// without an object the completion changed, or without one that its operation reads or
    /// tests by the operation specification; or a dependency whose version differs from the one
    /// an earlier completion read of the object, with no change of it between them.
    Dependencies,
    /// Version 13 (§6.4.3, §6.4.1): a step of the identity authority that its record does not
    /// allow (a fence of a lineage that does not serve, one given again or that falls, a return to
    /// service of another lineage than the one that took the last one's place), or a machine of a
    /// fenced lineage that answers from a point after its leases ended.
    Lineage,
    /// Version 13 (§6.4.3 'The session fence', step 3; §7.6 L2688 and finding 49): a home's `fence`
    /// that is not the authority's, an entry of the home that has to follow it, or an answer other
    /// than `OutcomeUnknown` or `Unavailable` before it.
    Fence,
    /// Version 13 (§6.4.3 steps 4 and 6; finding 44): a home's `inService` before the authority's,
    /// or a change admitted, a strict observation or an answer other than the format gives before it.
    Service,
    /// Version 13 (§6.4.3: "No new request key under a session at or below `S_fence` is ever
    /// admitted"; §6.4.1: "Sessions are immutably associated with their issuing lineage"): a key
    /// admitted in another lineage than the one that issued its session.
    FencedSession,
    /// Version 13 (§1.4 'What a restored table does not determine', rules 5 and 6; §6.4.4): an
    /// answer, a refusal or a logged observation for a key of which the home knows nothing, its
    /// session at or below the fence and the table not complete for it.
    Incomplete,
    /// Version 13 (§6.4.4): a proof (`complete`, `notAdmitted`, `late`) that is not true of the
    /// issuing lineage's whole log or not about a session of it, or a `decided` of no late finding.
    Proof,
    /// Version 13 (§1.4 'Across restoration'; §6.4.4): an answer that a key of an earlier lineage
    /// did not run, where that lineage carried it out.
    Denial,
    /// Version 13 (§2.3; finding 48): `lineages` beside an answer that are not the one that
    /// completed the request and the one that serves, missing at a home of a restored group, or
    /// there at a home of another.
    AnswerLineages,
    /// Version 13 (finding 43; `LATE`, code 51): `late` beside an answer that is not the canonical
    /// bytes for the home's `late` entry of the key, or missing, or there without one.
    Late,
    /// Version 13 (§6.4.1 L1637; the format: "A home of a restored group dispatches nothing"): a call
    /// to the journal or the recipient about an item of a restored group, a change of such a home's
    /// outbox that needs an answer of the journal, or an attempt authorized after a return to
    /// service.
    RestoredDispatch,
    /// Outside what the oracle can decide (an operation specification it does not know, or an
    /// operation the specification does not define).
    Unsupported,
}

impl Check {
    pub fn name(&self) -> &'static str {
        match self {
            Check::Header => "header",
            Check::Delivery => "delivery",
            Check::LogOrder => "log-order",
            Check::Allocation => "allocation",
            Check::DuplicateApplication => "duplicate-application",
            Check::Admission => "admission",
            Check::Outcome => "outcome",
            Check::Outbox => "outbox",
            Check::Journal => "journal",
            Check::Recipient => "recipient",
            Check::Receipt => "receipt",
            Check::Response => "response",
            Check::Binding => "binding",
            Check::StatusOrder => "status-order",
            Check::Unexplained => "unexplained",
            Check::RealTime => "real-time",
            Check::Unrecorded => "unrecorded",
            Check::NotAdmitted => "not-admitted",
            Check::Spent => "spent",
            Check::Observation => "observation",
            Check::Read => "read",
            Check::Disposition => "disposition",
            Check::Retirement => "retirement",
            Check::Compaction => "compaction",
            Check::Ledger => "ledger",
            Check::Checkpoint => "checkpoint",
            Check::Reservation => "reservation",
            Check::StaleRead => "stale-read",
            Check::Closure => "closure",
            Check::Placement => "placement",
            Check::Publication => "publication",
            Check::Observed => "observed",
            Check::NeverPublished => "never-published",
            Check::Range => "range",
            Check::Dependencies => "dependencies",
            Check::Lineage => "lineage",
            Check::Fence => "fence",
            Check::Service => "service",
            Check::FencedSession => "fenced-session",
            Check::Incomplete => "fenced-incomplete",
            Check::Proof => "proof",
            Check::Denial => "denial",
            Check::AnswerLineages => "answer-lineages",
            Check::Late => "late",
            Check::RestoredDispatch => "restored-dispatch",
            Check::Unsupported => "unsupported",
        }
    }
}

/// One finding: the check, the event (`seq`) it is about, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub check: Check,
    pub seq: Option<u64>,
    pub message: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.seq {
            Some(seq) => write!(f, "{} at seq {}: {}", self.check.name(), seq, self.message),
            None => write!(f, "{}: {}", self.check.name(), self.message),
        }
    }
}

/// The oracle's verdict: the history is accepted when nothing is rejected. Notes report what is
/// legal and worth saying, such as a sender that reused an attempt ID (L2161).
#[derive(Clone, Debug, Default)]
pub struct Verdict {
    pub rejections: Vec<Finding>,
    pub notes: Vec<Finding>,
}

impl Verdict {
    pub fn accepted(&self) -> bool {
        self.rejections.is_empty()
    }

    /// Whether some rejection names `check` at `seq`.
    pub fn rejects(&self, check: Check, seq: u64) -> bool {
        self.rejections
            .iter()
            .any(|f| f.check == check && f.seq == Some(seq))
    }
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.accepted() {
            writeln!(f, "accepted")?;
        } else {
            writeln!(f, "rejected")?;
        }
        for r in &self.rejections {
            writeln!(f, "  {r}")?;
        }
        for n in &self.notes {
            writeln!(f, "  note: {n}")?;
        }
        Ok(())
    }
}

/// Checks a history: in versions 1 and 2 its one home; from version 3 each home and each group's
/// log that binds them (`check_group`).
pub fn check(h: &History) -> Verdict {
    if h.header.version >= 13 {
        return lineages::check(h);
    }
    if h.header.version >= 3 {
        return check_group(h, None).v;
    }
    // Version 2: a home alone in its group may run `shop-2` (the format), whose reads need what
    // its log publishes.
    let world = (h.header.operations == "shop-2").then(|| World::of_one_home(h));
    let mut o = Oracle::new(h);
    o.facts = world.as_ref();
    if o.specification() && o.profile() {
        o.run();
    }
    o.v
}

/// An invocation not yet answered, as [`check_group`] follows it: the home it is addressed to
/// (`None` for one the header does not list), and its place in [`World::sent`] for a keyed request.
type Unanswered = (Option<u64>, Option<usize>);

/// What [`check_group`] finds, and for version 13 what a later lineage begins with: each home's
/// states and outcomes, and the OIDs of the objects of graphs that the lineage's results named.
struct Checked {
    v: Verdict,
    ends: HashMap<u64, End>,
    names: BTreeMap<NodeKey, Oid>,
}

/// A home at the end of its log: its state before each entry and after the last, and the outcome
/// that its operation specification gives each key it completed.
struct End {
    states: Vec<State>,
    outcomes: HashMap<Key, Outcome>,
}

/// Version 3 of the format (TESSERA §1.1.2: several homes in one group). A group's homes share its
/// log, its terms and its leader, and nothing else: each home is checked by the oracle of one home
/// over its own history — its entries, the invocations addressed to it and their replies (a reply
/// is its invocation's, by connection and attempt) — with its own operation specification,
/// starting state and first reservations, so that its keys, revisions, allocation, retirements,
/// ticks, checkpoints and closed sessions are its own. What binds the homes is checked here: every
/// entry and invocation names a home the header lists; the log is one sequence of indices, one
/// term at each index, terms not decreasing, and an entry (a batch) of one home (§1.2 'Home
/// batches'); no OID is published, and no effect ID recorded, by two homes (§1.1.1: no ID is
/// allocated twice across homes, the identity authority's ranges are disjoint; §1.1.2: an object
/// belongs to the one home whose commit published it); and the stale reads of the whole history
/// name one recovery lineage. Real time is each home's (§0.1: "for each home ... one legal serial
/// history"); in `stock-1` and `shop-1` a send to another home's object is refused as unsupported
/// (§1.1.4), except where it is recorded `NotYetPublished` or `ObjectGone` naming that home, which
/// the oracle of the sending home decides from what each home's log shows of publication
/// ([`HomeFacts`], TM5's slice 5e2; §1.2 rule 5); in `shop-2` every such send is decided from it
/// ([`World`], slice 5j).
///
/// Versions 4 and 5 (the format's 'Several groups'): the same, with each group's log checked by
/// itself (its indices, terms and homes' entries), every entry naming a group of the header and a
/// home of that group; what binds the groups is what binds two homes beyond their log, which the
/// homes' oracles decide over every group's entries.
///
/// Version 13: the history of one recovery lineage, as [`lineages`] makes it, with each home's
/// `pasts`. What its homes inherited stands before its own events, at `seq` 0, and is judged where
/// it happened: a finding there is dropped.
fn check_group(h: &History, pasts: Option<&BTreeMap<u64, Past>>) -> Checked {
    let hd = &h.header;
    let mut top = Oracle::new(h);
    let go_on = top.profile();
    let mut v = top.v;
    if !go_on {
        return Checked {
            v,
            ends: HashMap::new(),
            names: BTreeMap::new(),
        };
    }
    let reject = |v: &mut Verdict, check: Check, seq: u64, message: String| {
        v.rejections.push(Finding {
            check,
            seq: Some(seq),
            message,
        });
    };
    // Each home with its group (`None` in version 3) and that group's voters.
    let homes: Vec<(&HomeSpec, Option<u64>, u64)> = if hd.version >= 4 {
        hd.groups
            .iter()
            .flat_map(|g| g.homes.iter().map(move |s| (s, Some(g.group), g.voters)))
            .collect()
    } else {
        hd.homes.iter().map(|s| (s, None, hd.voters)).collect()
    };
    let listed: BTreeSet<u64> = homes.iter().map(|(s, _, _)| s.home).collect();
    let groups: BTreeSet<u64> = hd.groups.iter().map(|g| g.group).collect();
    let mut by_home: BTreeMap<u64, Vec<Event>> = listed.iter().map(|&n| (n, Vec::new())).collect();
    // The home of each unanswered invocation by connection and attempt, `None` for one addressed
    // to a home the header does not list, with its place among the world's keyed requests.
    let mut open: HashMap<(u64, String), VecDeque<Unanswered>> = HashMap::new();
    // Each group's last entry: version 4's checks of a log are each group's (the format,
    // 'Several groups').
    let mut prev: HashMap<Option<u64>, &Entry> = HashMap::new();
    let mut publisher: HashMap<Oid, (u64, u64)> = HashMap::new();
    let mut recorder: HashMap<Oid, (u64, u64)> = HashMap::new();
    let mut world = World {
        homes: homes
            .iter()
            .map(|(s, _, _)| (s.home, HomeFacts::reserving(s.oids)))
            .collect(),
        specs: homes
            .iter()
            .map(|(s, g, _)| (s.home, (s.operations.clone(), *g)))
            .collect(),
        ..World::default()
    };
    // Version 6: the identity authority's reservations, by home and kind: each listed home's
    // first, the header's, and those its events show.
    let mut authority = Authority::default();
    if hd.version >= 6 {
        for (s, _, _) in &homes {
            authority.first(s.home, s.oids, s.effect_ids);
        }
    }
    for ev in &h.events {
        let seq = ev.seq;
        match &ev.body {
            Body::Reservation {
                home,
                kind,
                number,
                range,
                ..
            } => {
                if !listed.contains(home) {
                    v.notes.push(Finding {
                        check: Check::Reservation,
                        seq: Some(seq),
                        message: format!(
                            "a reservation to home {home}, which the header's homes do not list \
                             {listed:?}: it resolves the OIDs of its range to that home all the \
                             same (§1.1.2)"
                        ),
                    });
                }
                for msg in authority.reserve(seq, *home, *kind, *number, *range) {
                    reject(&mut v, Check::Reservation, seq, msg);
                }
            }
            Body::Invoke {
                caller,
                connection,
                attempt,
                home,
                op,
                ..
            } => {
                let home = home.unwrap_or_default();
                let known = listed.contains(&home);
                let sent = match op {
                    Op::Request { key, binding } if known => {
                        world.sent.push(Sent {
                            seq,
                            home,
                            caller: caller.clone(),
                            connection: *connection,
                            key: key.clone(),
                            binding: binding.clone(),
                            refused: false,
                        });
                        Some(world.sent.len() - 1)
                    }
                    _ => None,
                };
                open.entry((*connection, attempt.clone()))
                    .or_default()
                    .push_back((known.then_some(home), sent));
                match by_home.get_mut(&home) {
                    Some(events) => events.push(ev.clone()),
                    None => reject(
                        &mut v,
                        Check::Delivery,
                        seq,
                        format!(
                            "an invocation addressed to home {home}, which the header's homes do \
                             not list {listed:?}"
                        ),
                    ),
                }
            }
            Body::Reply {
                connection,
                attempt,
                response,
                ..
            } => match open
                .get_mut(&(*connection, attempt.clone()))
                .and_then(VecDeque::pop_front)
            {
                Some((Some(home), sent)) => {
                    if let Some(i) = sent {
                        world.sent[i].refused = refusal(response);
                    }
                    by_home
                        .get_mut(&home)
                        .expect("a listed home")
                        .push(ev.clone())
                }
                Some((None, _)) => {}
                None => reject(
                    &mut v,
                    Check::Delivery,
                    seq,
                    format!(
                        "a reply on connection {connection} for attempt {attempt}, which no \
                         unanswered delivery carried there (§1.4: each connection carries the \
                         response to its own delivery)"
                    ),
                ),
            },
            Body::Entry(e) => {
                if hd.version >= 4 {
                    let g = e.group.unwrap_or_default();
                    if !groups.contains(&g) {
                        let msg = format!(
                            "an entry of group {g}, which the header's groups do not list \
                             {groups:?} (the format, 'Several groups')"
                        );
                        reject(&mut v, Check::LogOrder, seq, msg);
                        continue;
                    }
                    if let Some(&(_, hg, _)) = homes.iter().find(|(s, _, _)| s.home == e.home)
                        && hg != e.group
                    {
                        let msg = format!(
                            "an entry of home {} in group {g}'s log, where the header lists the \
                             home in group {}: a home is served by one group, whose log holds its \
                             entries (§1.1.2)",
                            e.home,
                            hg.unwrap_or_default()
                        );
                        reject(&mut v, Check::LogOrder, seq, msg);
                        continue;
                    }
                }
                if let Some(p) = prev.get(&e.group)
                    && p.home != e.home
                {
                    // Within one home the oracle of that home checks the order; here, between
                    // entries of two homes of a group: one index sequence, one term and one home
                    // at each index.
                    let mut wrong = Vec::new();
                    if e.index < p.index {
                        wrong.push(format!(
                            "index {} of home {} after index {} of home {}: the group's log is \
                             one sequence of indices",
                            e.index, e.home, p.index, p.home
                        ));
                    } else if e.index == p.index {
                        wrong.push(format!(
                            "index {} holds entries of homes {} and {}: an entry carries \
                             transitions of one home (§1.2 'Home batches')",
                            e.index, p.home, e.home
                        ));
                    }
                    if e.term < p.term {
                        wrong.push(format!(
                            "term {} after term {}: the group's terms do not decrease along \
                             its log",
                            e.term, p.term
                        ));
                    }
                    for msg in wrong {
                        reject(&mut v, Check::LogOrder, seq, msg);
                    }
                }
                prev.insert(e.group, e);
                let Some(events) = by_home.get_mut(&e.home) else {
                    let msg = format!(
                        "an entry of home {}, which the header's homes do not list {listed:?}",
                        e.home
                    );
                    reject(&mut v, Check::LogOrder, seq, msg);
                    continue;
                };
                events.push(ev.clone());
                if hd.version >= 6 {
                    for msg in authority.entry(seq, e) {
                        reject(&mut v, Check::Reservation, seq, msg);
                    }
                }
                let (oids, effects) = ids_of(e);
                world.add(seq, e, &oids);
                world.outbox.add(seq, e);
                for (ids, first_by, what) in [
                    (oids, &mut publisher, "OID"),
                    (effects, &mut recorder, "effect ID"),
                ] {
                    for id in ids {
                        match first_by.get(&id) {
                            Some(&(other, r)) if other != e.home => {
                                let msg = format!(
                                    "{what} {id} at home {} (revision {}), which home {other} \
                                     has at revision {r}: the identity authority reserves \
                                     disjoint ranges to homes, no ID is allocated twice across \
                                     homes, and an object belongs to the one home whose commit \
                                     published it (§1.1.1, §1.1.2)",
                                    e.home, e.revision
                                );
                                reject(&mut v, Check::Allocation, seq, msg);
                            }
                            Some(_) => {}
                            None => {
                                first_by.insert(id, (e.home, e.revision));
                            }
                        }
                    }
                }
            }
            // Version 9: the leader's calls to the test journal and recipient are the outbox
            // lifecycle's, which [`outbox::check`] judges over the whole history.
            Body::Dropped { .. }
            | Body::Fault
            | Body::Lineage(_)
            | Body::Journal { .. }
            | Body::Recipient { .. } => {}
        }
    }
    if hd.version >= 6 {
        world.authority = Some(authority.oids());
    }
    for (home, past) in pasts.into_iter().flatten() {
        past.show(&mut world, *home);
    }
    if hd.version >= 9 && pasts.is_none() {
        let found = outbox::check(h);
        v.rejections.extend(found.rejections);
        v.notes.extend(found.notes);
    }
    let subs: Vec<(u64, Option<u64>, History)> = homes
        .iter()
        .map(|&(spec, group, voters)| {
            let sub = History {
                header: Header {
                    version: hd.version,
                    operations: spec.operations.clone(),
                    timeline: hd.timeline,
                    home: spec.home,
                    initial: spec.initial.clone(),
                    voters,
                    max_batch: hd.max_batch,
                    profile: Profile {
                        oids: Some(spec.oids),
                        effect_ids: Some(spec.effect_ids),
                        ..hd.profile.clone()
                    },
                    homes: Vec::new(),
                    groups: Vec::new(),
                },
                events: by_home.remove(&spec.home).unwrap_or_default(),
            };
            (spec.home, group, sub)
        })
        .collect();
    // `shop-2`: a result at one home may name an object of a graph that another home reads, so
    // the homes are checked again while results bind more objects to OIDs; the last round's
    // findings stand (the format, 'Shelves': an object is known from a result that names it).
    let mut found;
    let mut lineages: Vec<(u64, u64)>;
    let mut ends;
    let mut round = 0;
    loop {
        round += 1;
        found = Verdict::default();
        lineages = Vec::new();
        ends = HashMap::new();
        let mut learned: Vec<(NodeKey, Oid)> = Vec::new();
        for (home, group, sub) in &subs {
            let mut o = Oracle::new(sub);
            o.foreign = publisher
                .iter()
                .filter(|(_, (h, _))| h != home)
                .map(|(oid, (h, _))| (*oid, *h))
                .collect();
            o.facts = Some(&world);
            o.group = *group;
            o.past = pasts.and_then(|p| p.get(home));
            if o.specification() {
                o.run();
            }
            if pasts.is_some() {
                let outcomes = o.completions.iter();
                ends.insert(
                    *home,
                    End {
                        outcomes: outcomes
                            .map(|(k, c)| (k.clone(), c.outcome.clone()))
                            .collect(),
                        states: std::mem::take(&mut o.states),
                    },
                );
            }
            lineages.extend(o.lineages.first().copied());
            learned.extend(o.learned.iter().map(|(n, oid, _)| (n.clone(), *oid)));
            let at_home = |f: Finding| Finding {
                message: format!("home {home}: {}", f.message),
                ..f
            };
            found
                .rejections
                .extend(o.v.rejections.into_iter().map(at_home));
            found.notes.extend(o.v.notes.into_iter().map(at_home));
        }
        let mut grew = false;
        for (n, oid) in learned {
            if !world.bound.contains_key(&n) && !world.by_oid.contains_key(&oid) {
                world.bound.insert(n.clone(), oid);
                world.by_oid.insert(oid, n);
                grew = true;
            }
        }
        if !grew || round >= ROUNDS {
            break;
        }
    }
    v.rejections.extend(found.rejections);
    v.notes.extend(found.notes);
    if pasts.is_some() {
        v.rejections.retain(|f| f.seq != Some(0));
        v.notes.retain(|f| f.seq != Some(0));
        let mut names = std::mem::take(&mut world.bound);
        names.extend(world.roots.iter().map(|(oid, n)| (n.clone(), *oid)));
        return Checked { v, ends, names };
    }
    // Each home's oracle holds its own stale answers to one lineage; across homes, the first of
    // each home to the first of the history (the run restores nothing, §2.3).
    lineages.sort_unstable();
    if let Some(&(_, first)) = lineages.first() {
        for &(seq, lineage) in &lineages[1..] {
            if lineage != first {
                let msg = format!(
                    "a stale read names recovery lineage {lineage}, a stale read of another home \
                     {first}: the history is of one lineage, and a reply names the lineage it read \
                     (§2.3)"
                );
                reject(&mut v, Check::StaleRead, seq, msg);
            }
        }
    }
    Checked {
        v,
        ends,
        names: BTreeMap::new(),
    }
}

/// The OIDs an entry publishes (a home's creation or installation its root with them) and the
/// effect IDs it records.
fn ids_of(e: &Entry) -> (Vec<Oid>, Vec<Oid>) {
    match &e.record {
        Record::HomeCreate { root, published } | Record::Installation { root, published } => (
            std::iter::once(*root)
                .chain(published.iter().copied())
                .collect(),
            Vec::new(),
        ),
        Record::MutationCompletion {
            published, effects, ..
        } => (
            published.clone(),
            effects.iter().map(|x| x.effect_id).collect(),
        ),
        _ => (Vec::new(), Vec::new()),
    }
}

/// The most rounds of [`check_group`] that bind objects of graphs to OIDs.
const ROUNDS: u32 = 8;

/// The reasons of R7 that §1.4 requires recorded where they decide an attempt: never a refusal.
const RECORDED_REASONS: &[&str] = &[
    "applicationFailure",
    "failedPrecondition",
    "CrossHomeTransaction",
    "UndeclaredRead",
    "ImmutabilityViolation",
    "UnpublishedForkObject",
    "MergeConflict",
    "OverlappingMerge",
    "ForkClosed",
    "NotYetPublished",
    "ObjectGone",
];

struct Delivery {
    seq: u64,
    caller: String,
    attempt: String,
    op: Op,
    reply: Option<(u64, Response)>,
    /// Version 13: what stands beside the reply.
    beside: Beside,
}

impl Delivery {
    fn key(&self) -> Option<(&Key, &Binding, bool)> {
        match &self.op {
            Op::Request { key, binding } => Some((key, binding, false)),
            Op::Lookup { key, binding } => Some((key, binding, true)),
            Op::Query(_) | Op::ReadStale { .. } | Op::Close { .. } => None,
        }
    }

    /// Answered with a refusal that says this delivery proposed nothing and will not run (§1.4,
    /// rule 6; §6.2): it is not the delivery that ran its key.
    fn refused(&self) -> bool {
        self.reply.as_ref().is_some_and(|(_, r)| refusal(r))
    }
}

/// A response that says its delivery proposed nothing and will not run (§1.4, rule 6; §6.2).
fn refusal(r: &Response) -> bool {
    matches!(
        r,
        Response::NotAdmitted { .. }
            | Response::Redirect
            | Response::BindingNotRetained
            | Response::Malformed
            | Response::Unauthorized
    )
}

/// Version 3: a delivery of a keyed request to a home of the group, as [`check_group`] reads it:
/// its invocation's `seq`, the home it is addressed to, its caller and `connection`, its key and
/// binding, and whether a refusal answered it ([`refusal`]).
pub(super) struct Sent {
    seq: u64,
    home: u64,
    caller: String,
    connection: u64,
    key: Key,
    binding: Binding,
    refused: bool,
}

#[derive(Clone, Copy)]
struct Block {
    revision: u64,
    term: u64,
    serials: Option<(u64, u64)>,
    effects: Option<(u64, u64)>,
}

/// Whether `serial` lies in an allocation block committed at or below `position` in a term
/// earlier than `term`, the term of the entry at the position: one of the three ways in which the
/// committed prefix through a position shows an OID spent (§1.1.1 'Spent OIDs', step 1 of 'After
/// an abort that left no record').
fn in_earlier_block(blocks: &[Block], serial: u64, position: u64, term: u64) -> bool {
    blocks.iter().any(|b| {
        b.revision <= position
            && b.term < term
            && b.serials
                .is_some_and(|(lo, hi)| (lo..=hi).contains(&serial))
    })
}

/// Version 3: one entry of a home, as a rejection at another home that names its revision needs
/// it (§1.2 rule 5).
#[derive(Clone, Copy)]
struct FactEntry {
    seq: u64,
    index: u64,
    term: u64,
    record: &'static str,
    publication: bool,
}

/// Version 3 (TM5's slice 5e2): what a home's log shows of publication, from which the oracle of
/// another home decides a `NotYetPublished` or `ObjectGone` that names this home and the position
/// of an observation of publication here (§1.2 rule 5, §2.3 'What it records': "a checker that
/// holds the log finds the same answers from the revision").
#[derive(Default)]
struct HomeFacts {
    /// The home's entries by revision, the first one where a revision comes twice.
    entries: BTreeMap<u64, FactEntry>,
    /// Each OID the home publishes, with the revision and the `seq` of the entry that first does.
    published: HashMap<Oid, (u64, u64)>,
    /// The home's allocation blocks.
    blocks: Vec<Block>,
    /// The ranges of OIDs reserved to the home that the history shows: the header's first and
    /// those its `rangeReservation`s add, in order of number.
    ranges: Vec<Reserved>,
    /// Each key's first completion at the home: its binding, and its entry's index and term.
    completed: HashMap<Key, (Binding, u64, u64)>,
    /// Version 13: what earlier lineages had reserved to the home.
    earlier: Earlier,
}

/// Version 13: the OIDs reserved to a home in earlier lineages, whose allocation nothing goes on
/// from (§1.1.1), seen from the revisions after `began`, the last one that the home inherited.
/// What is not published there is spent: "it lies in a range of an allocation incarnation that has
/// been abandoned". Of a range that the home's inherited state does not hold (`unseen`: reserved
/// after the backup, or in a lineage that the backup does not come from) the committed prefix shows
/// nothing, though the format calls it spent too; either answer is taken.
#[derive(Clone, Default)]
struct Earlier {
    began: u64,
    held: Vec<(u64, u64)>,
    unseen: Vec<(u64, u64)>,
}

impl Earlier {
    fn spent(&self, serial: u64, position: u64) -> bool {
        position > self.began && holds(&self.held, serial)
    }

    fn open(&self, serial: u64, position: u64) -> bool {
        position > self.began && !holds(&self.held, serial) && holds(&self.unseen, serial)
    }
}

/// A range of OIDs that the identity authority reserved to a home, by serial: the format writes a
/// home's reservations as serials of that home, whose OIDs name it in their upper half (the
/// format's 'Several homes'). TESSERA v1.6 §1.1.2: "the range reservation record resolves any OID
/// to its home"; §1.1.1: a reservation is never withdrawn, moved or given out again.
#[derive(Clone, Copy, Debug)]
struct Reserved {
    number: u64,
    lo: u64,
    hi: u64,
    /// The `seq` of the home's first entry seen committed that holds the range (its
    /// `rangeReservation`) or allocates from it (a block): the authority had reserved it by then,
    /// since it "records it durably before the home that it names allocates from it" (§1.1.1),
    /// and before the home's state holds it. `None` where no entry shows it. In version 6, of a
    /// range a `reservation` event made, that event's `seq`, which shows it exactly.
    shown: Option<u64>,
    /// Version 6: the `seq` of the identity authority's `reservation` event that made the range;
    /// `None` for the header's first and before version 6.
    event: Option<u64>,
}

impl HomeFacts {
    /// A home whose first reservation of OIDs is `first` (the header's, number 1).
    fn reserving(first: (u64, u64)) -> HomeFacts {
        HomeFacts {
            ranges: vec![Reserved {
                number: 1,
                lo: first.0,
                hi: first.1,
                shown: None,
                event: None,
            }],
            ..HomeFacts::default()
        }
    }

    fn add(&mut self, seq: u64, e: &Entry, published: &[Oid]) {
        match &e.record {
            Record::RangeReservation {
                kind: RangeKind::Oids,
                number,
                range: (lo, hi),
            } => match self.ranges.iter_mut().find(|r| r.number == *number) {
                Some(r) => {
                    r.shown.get_or_insert(seq);
                }
                None => self.ranges.push(Reserved {
                    number: *number,
                    lo: *lo,
                    hi: *hi,
                    shown: Some(seq),
                    event: None,
                }),
            },
            Record::AllocationBlock {
                serials: Some((lo, hi)),
                ..
            } => {
                for r in self.ranges.iter_mut() {
                    if r.lo <= *hi && *lo <= r.hi {
                        r.shown.get_or_insert(seq);
                    }
                }
            }
            Record::MutationCompletion { key, binding, .. } => {
                self.completed
                    .entry(key.clone())
                    .or_insert_with(|| (binding.clone(), e.index, e.term));
            }
            _ => {}
        }
        self.entries.entry(e.revision).or_insert(FactEntry {
            seq,
            index: e.index,
            term: e.term,
            record: record_type(&e.record),
            publication: matches!(
                e.record,
                Record::StrictObservation(Observation::Publication)
            ),
        });
        for oid in published {
            self.published.entry(*oid).or_insert((e.revision, seq));
        }
        if let Record::AllocationBlock { term, serials, .. } = &e.record {
            self.blocks.push(Block {
                revision: e.revision,
                term: *term,
                serials: *serials,
                effects: None,
            });
        }
    }
}

/// The home an OID names in its upper 64 bits (the format's 'Several homes', 'OIDs and
/// reservations': "an OID's home is read from its upper half"): the home whose ranges, written as
/// its serials, are to hold it ([`range_of`]; TESSERA v1.6 §1.1.2 resolves an OID's home from the
/// range reservation record alone).
fn home_of(oid: &Oid) -> u64 {
    u64::from_be_bytes(oid.0[..8].try_into().expect("8 bytes"))
}

/// The home of the history and its range that hold `oid`, where one does: TESSERA v1.6 §1.1.2,
/// "the range reservation record resolves any OID to its home". The format gives each home's
/// ranges as serials of that home, so a range of home `H` holds the OIDs whose upper half is `H`
/// and whose serial lies in it; an OID's bits alone do not name its home (the administrator's
/// answer to the port's finding 10), its serial outside every range of `H` being in none. Before
/// version 6 the ranges are those the history shows of a listed home (the header's first and its
/// `rangeReservation`s); from version 6 the header's first and those of the identity authority's
/// `reservation` events, whatever its home's log holds ([`range_before`]).
fn range_of(w: &World, oid: &Oid) -> Option<(u64, Reserved)> {
    range_before(w, oid, None)
}

/// [`range_of`], and in version 6 among the header's first reservations and those whose event
/// comes before `before` where it is given: the format's 'OIDs and reservations', "an OID is of
/// the home a reservation with a smaller `seq` than the reply that records a decision about it
/// reserved it to". The header's first ranges carry no time and hold at every position, as in
/// versions 3 to 5.
fn range_before(w: &World, oid: &Oid, before: Option<u64>) -> Option<(u64, Reserved)> {
    let home = home_of(oid);
    let serial = oid.serial();
    reserved_to(w, home)
        .iter()
        .filter(|r| match (&w.authority, before) {
            (Some(_), Some(b)) => r.number == 1 || r.event.is_some_and(|s| s < b),
            _ => true,
        })
        .find(|r| (r.lo..=r.hi).contains(&serial))
        .map(|r| (home, *r))
}

/// The ranges of OIDs reserved to `home` that the history shows: in version 6 the header's first
/// and the identity authority's events, before it the home's header and log.
fn reserved_to(w: &World, home: u64) -> &[Reserved] {
    match &w.authority {
        Some(a) => a.get(&home).map_or(&[], Vec::as_slice),
        None => w.homes.get(&home).map_or(&[], |f| f.ranges.as_slice()),
    }
}

/// Version 6 (slice tessera-checker-gaps): the identity authority's reservations, by home and
/// kind, in order of number: a listed home's first (number 1) the header's, and the further ones
/// as the history's `reservation` events show them, each with its event's `seq` (the format's
/// 'Events', 'OIDs and reservations'; TESSERA v1.6 §1.1.1 'Reservations are monotone').
/// [`check_group`] checks the events and the log's `rangeReservation` entries against them.
#[derive(Default)]
struct Authority {
    by: HashMap<(u64, RangeKind), Vec<Reserved>>,
}

impl Authority {
    /// A listed home's first reservations, number 1 of each kind, the header's `oids` and
    /// `effectIds` (the format: "the first is the header's"). The time of their reservation is
    /// shown, as in versions 3 to 5, by the home's first entry seen committed that allocates from
    /// one ([`Authority::entry`]).
    fn first(&mut self, home: u64, oids: (u64, u64), effect_ids: (u64, u64)) {
        for (kind, (lo, hi)) in [(RangeKind::Oids, oids), (RangeKind::EffectIds, effect_ids)] {
            self.by.entry((home, kind)).or_default().push(Reserved {
                number: 1,
                lo,
                hi,
                shown: None,
                event: None,
            });
        }
    }

    /// The reservation of `home`'s kind `kind` numbered `number`, the header's or an event's.
    fn numbered(&self, home: u64, kind: RangeKind, number: u64) -> Option<Reserved> {
        self.by
            .get(&(home, kind))?
            .iter()
            .find(|r| r.number == number)
            .copied()
    }

    /// An event reserving `range` to `home` under `number`, 2 or more (the reader refuses 1), and
    /// why it is wrong, if it is: a number the home holds already, the header's first or an
    /// earlier event's (the format: "One event per range: the authority answering a number it
    /// already reserved again ... writes none"; §1.1.1: a reservation is never withdrawn, shrunk,
    /// moved or given out again); its number not the next of the home's of that kind (the
    /// format: numbered "2 or more", "as a `rangeReservation` entry numbers it", 2, 3, … in
    /// order); a range overlapping another of the home's key of that kind (§1.1.1: the authority
    /// reserves disjoint ranges). A home the header does not list has no first known, so its
    /// events are numbered from 2.
    fn reserve(
        &mut self,
        seq: u64,
        home: u64,
        kind: RangeKind,
        number: u64,
        range: (u64, u64),
    ) -> Vec<String> {
        let name = kind_name(kind);
        let held = self.by.entry((home, kind)).or_default();
        let (lo, hi) = range;
        let mut out = Vec::new();
        if let Some(r) = held.iter().find(|r| r.number == number) {
            let by = match r.event {
                Some(at) => format!("the event at seq {at}"),
                None => "the header".to_string(),
            };
            let moved = if (r.lo, r.hi) == range {
                String::new()
            } else {
                format!(
                    " as [{}, {}] (§1.1.1: a reservation is never withdrawn, shrunk, moved or \
                     given out again)",
                    r.lo, r.hi
                )
            };
            out.push(format!(
                "reservation {number} of {name} to home {home}, {range:?}, which {by} reserved \
                 already{moved}: the format writes one event per range, none where the identity \
                 authority answers a number it already reserved again"
            ));
            return out;
        }
        let last = held.iter().map(|r| r.number).max().unwrap_or(1);
        if number != last + 1 {
            out.push(format!(
                "reservation {number} of {name} to home {home}, where the reservations before it \
                 end at number {last}: a home's further reservations of a kind are numbered 2, \
                 3, … in order, the header's first being 1 (the format's 'Events')"
            ));
            return out;
        }
        if let Some(r) = held.iter().find(|r| r.lo <= hi && lo <= r.hi) {
            out.push(format!(
                "reservation {number} of {name} to home {home}, {range:?}, overlaps its \
                 reservation {}, [{}, {}]: the identity authority reserves disjoint ranges \
                 (§1.1.1)",
                r.number, r.lo, r.hi
            ));
            return out;
        }
        held.push(Reserved {
            number,
            lo,
            hi,
            shown: Some(seq),
            event: Some(seq),
        });
        out
    }

    /// An entry of the log, seen committed at `seq`, against the reservations: why it is wrong, if
    /// it is. A `rangeReservation` names a range that the header gives (number 1) or that an event
    /// with a smaller `seq` reserved to its home under the same number (the format's 'Events'; a
    /// home takes a range the authority has reserved to it, §1.1.1). An allocation block, or the
    /// `rangeReservation` that names it, shows the header's first range of its home reserved by
    /// its `seq`. That a block lies in ranges reserved before it follows: the home's oracle holds
    /// every block inside the ranges its log took before it ([`Oracle::block_reserved`]), each of
    /// which an event before it reserved.
    fn entry(&mut self, seq: u64, e: &Entry) -> Vec<String> {
        let mut out = Vec::new();
        match &e.record {
            Record::RangeReservation {
                kind,
                number,
                range,
            } => {
                let name = kind_name(*kind);
                match self.numbered(e.home, *kind, *number) {
                    Some(r) if (r.lo, r.hi) == *range => self.show(seq, e.home, *kind, *range),
                    Some(r) => out.push(format!(
                        "a rangeReservation of home {} names reservation {number} of {name} as \
                         {range:?}, which {} reserved as [{}, {}]: the entry names the range \
                         reserved to its home under the same number (the format's 'Events'; \
                         §1.1.1)",
                        e.home,
                        match r.event {
                            Some(at) => format!("the identity authority's event at seq {at}"),
                            None => "the header".to_string(),
                        },
                        r.lo,
                        r.hi
                    )),
                    None => out.push(format!(
                        "a rangeReservation of home {} names reservation {number} of {name}, \
                         {range:?}, which no reservation event before it reserved to the home: a \
                         home takes a range the identity authority has reserved to it, and the \
                         entry names one that an event with a smaller seq reserved under the same \
                         number (the format's 'Events'; §1.1.1)",
                        e.home
                    )),
                }
            }
            Record::AllocationBlock {
                serials, effects, ..
            } => {
                for (part, kind) in [(serials, RangeKind::Oids), (effects, RangeKind::EffectIds)] {
                    if let Some(range) = *part {
                        self.show(seq, e.home, kind, range);
                    }
                }
            }
            _ => {}
        }
        out
    }

    /// Marks each range of `home`'s kind `kind` overlapping `range`, whose reservation no entry
    /// had shown yet, shown reserved by `seq` (§1.1.1: the authority records a reservation before
    /// the home's state holds it and before the home allocates from it).
    fn show(&mut self, seq: u64, home: u64, kind: RangeKind, (lo, hi): (u64, u64)) {
        for r in self.by.entry((home, kind)).or_default() {
            if r.lo <= hi && lo <= r.hi {
                r.shown.get_or_insert(seq);
            }
        }
    }

    /// The ranges of OIDs by home, for [`World::authority`].
    fn oids(&self) -> BTreeMap<u64, Vec<Reserved>> {
        self.by
            .iter()
            .filter(|((_, kind), _)| *kind == RangeKind::Oids)
            .map(|((home, _), v)| (*home, v.clone()))
            .collect()
    }
}

struct Completion {
    seq: u64,
    index: u64,
    revision: u64,
    binding: Binding,
    /// The outcome the operation specification gives (where the oracle could compute one; with the
    /// recorded part where the specification leaves one open), else the recorded one.
    outcome: Outcome,
    effects: Vec<EffectRecord>,
    /// Version 13: of a `late` entry, what the lineage that completed the key recorded; `revision`
    /// and `index` are then the entry's.
    late: Option<LateAt>,
}

/// A completion's record as [`Oracle::dependency_set`] reads it beside its dependencies.
struct Completed<'a> {
    key: &'a Key,
    binding: &'a Binding,
    recorded: &'a Outcome,
    published: &'a [Oid],
    changed: &'a [Oid],
}

/// The `stock-1` requests that read the count in every outcome: a sale (the block form one too,
/// the format's reading) and a replenishment, from version 9 also one that reorders below a
/// threshold, and from version 10 two sales in one request.
const STOCK_READS: &[&str] = &[
    "replenish:",
    "sellOneFor:",
    "<block>",
    "replenish:reorderingBelow:",
    "sellOneFor:andOneFor:",
];

/// Version 9's `stock-1` request `replenish: n reorderingBelow: t` (the format; §7.3 L2507).
const REORDERING: &str = "replenish:reorderingBelow:";

/// Version 10's `stock-1` request `sellOneFor: a andOneFor: b`, two sales in one request (the
/// format; TM6's slice 6j, §7.6 L2674: "two effects in one request").
const TWO_SALES: &str = "sellOneFor:andOneFor:";

/// Version 12's `shop-2` request `countOf: label` (a query of `shop-1` and `shop-2` in every
/// version).
const COUNT_OF: &str = "countOf:";

/// Version 12's `shop-2` request `enqueueMany: n`, `n` effects of one request, at most
/// [`MOST_EFFECTS`].
const ENQUEUE_MANY: &str = "enqueueMany:";

/// Version 12's `shop-2` request `keepItems: c`, which publishes a list and its `c` items, mutable.
const KEEP_ITEMS: &str = "keepItems:";

/// `shop-1`'s `publishPriceList: c of: s`, which publishes `c + 1` objects from version 12.
const PRICE_LIST: &str = "publishPriceList:of:";

/// The most effects of one request (Appendix A L3336), and the largest `n` of `enqueueMany: n`.
const MOST_EFFECTS: i128 = 16;

/// The `shop-1` and `shop-2` requests that read the items in every outcome.
const SHOP_READS: &[&str] = &["stock:count:", "ship:of:"];

/// The `shop-2` requests that read what is kept in every outcome (§1.2 rule 7: the shop's own
/// state chooses).
const KEPT_READS: &[&str] = &[
    "labelOfKept",
    "keptLabelsAnd:",
    "sumOfKept",
    "isKeptImmutable",
    "countOfKept:",
    "relabelKept",
    "testIfMarked:",
];

/// The `shop-2` requests that store into what is kept where they commit.
const KEPT_STORES: &[&str] = &[
    "keep:",
    "keepFirstOf:",
    "keepNewShelf",
    "publishMarkedShelf",
];

/// The `shop-2` requests that read their argument `x` first, a shelf.
const X_READS: &[&str] = &[
    "labelOf:",
    "sumOfLabelsIn:",
    "firstOf:",
    "sumAlong:",
    "relabel:",
    "publishHolderOf:",
    "keepFirstOf:",
];

/// The state of the home's root as its operation specification states it, the outbox apart.
#[derive(Clone, Debug, PartialEq, Eq)]
enum State {
    /// `stock-1`: the count.
    Stock(i128),
    /// `shop-1`: each label's count.
    Shop(BTreeMap<String, i128>),
    /// `shop-2`: `shop-1`'s counts and what the shop keeps.
    Shop2 {
        items: BTreeMap<String, i128>,
        kept: Kept,
    },
}

/// A key's durable status at a position (§1.4), as the log's prefix before it establishes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Unrecorded,
    Completed {
        committed: bool,
    },
    ClosedSession,
    RetiredRequest(Retired),
    SessionRetired(Disposition),
    /// Version 13: none of them is established (`FencedIncomplete`, §1.4 'What a restored table
    /// does not determine').
    Incomplete,
}

impl Status {
    fn name(&self) -> &'static str {
        match self {
            Status::Unrecorded => "Unrecorded",
            Status::Completed { committed: true } => "Committed",
            Status::Completed { committed: false } => "Rejected",
            Status::ClosedSession => "ClosedSession",
            Status::RetiredRequest(_) => "RetiredRequest",
            Status::SessionRetired(_) => "SessionRetired",
            Status::Incomplete => "FencedIncomplete",
        }
    }

    /// R8's `OBS` answers this status may be logged as: a compaction's record may since have
    /// been dropped, so `SessionRetired` may also be logged with no disposition; `RetiredRequest`
    /// as edition 18's 4, which carries no disposition, or as the port's edition MT-1's 8 or 9,
    /// which carry it (decision T40).
    fn codes(&self) -> &'static [u8] {
        match self {
            Status::Unrecorded => &[0],
            Status::Completed { committed: true } => &[1],
            Status::Completed { committed: false } => &[2],
            Status::ClosedSession => &[3],
            Status::RetiredRequest(Retired::WasCommitted) => &[8, 4],
            Status::RetiredRequest(Retired::WasRejected) => &[9, 4],
            Status::SessionRetired(Disposition::NoAdmissions) => &[6, 5],
            Status::SessionRetired(Disposition::HadAdmissions) => &[7, 5],
            Status::Incomplete => &[],
        }
    }
}

/// What the operation specification gives a strict query at a position.
#[derive(Clone, Debug, PartialEq, Eq)]
enum QueryOutcome {
    Read(Value),
    Fails {
        reason: u32,
        detail: Value,
    },
    /// The query fails, its answer not fixed by the specification (`shop-1`'s `countOf:` of an
    /// absent label).
    FailsAnyDetail,
    /// The object is not published: `NotYetPublished` or `ObjectGone`, by the position named.
    Unpublished(Oid),
    MutationRequiresRequest,
    Unsupported(String),
    /// `shop-2`: a live reference to an object of a graph whose OID no result has shown.
    ReadsNode(NodeKey),
    /// `shop-2`: fails with the reason, naming an object of a graph whose OID no result has shown.
    FailsNamingNode(u32, NodeKey),
    /// `shop-2`: staging could only have found an object not published; why.
    MustBeUnpublished(String),
    /// `shop-2`: the answer rests on what the format leaves open; why.
    Open(String),
}

/// What the operation specification gives a keyed request at a position.
enum RequestOutcome {
    /// The outcome, and the state after it.
    Outcome(Outcome, State),
    /// Rejected with this reason, the detail not fixed by the specification (`shop-1`'s `ship:of:`
    /// of an absent label); nothing changes.
    RejectedAnyDetail(u32),
    /// Committed with no instruction and the state unchanged, publishing exactly `objects` new
    /// objects; the result is `result`, or without one a live reference to the one object
    /// published (`shop-1`'s `publishPriceList:of:` and `publishNew:count:`, `shop-2`'s
    /// `keepItems:`, whose list no operation reads).
    Publishes {
        objects: usize,
        result: Option<Value>,
    },
    /// Nothing is published under the OID: of the receiver, or (`shop-2`) of an object the turn
    /// reaches.
    Unpublished(Oid),
    Unsupported(String),
    /// `shop-2`: rejected with the reason, naming an object of a graph whose OID no result has
    /// shown; nothing changes.
    RejectedNamingNode(u32, NodeKey),
    /// `shop-2`: committed with a live reference to an object of a graph whose OID no result has
    /// shown, and the state after.
    NamesNode(NodeKey, State),
    /// `shop-2`: a publication of a graph of shelves; `keep_root` keeps its root.
    Graph {
        keep_root: bool,
    },
    /// `shop-2`'s `keepNewShelf`.
    NewKept,
    /// `shop-2`: committed with no instruction, the result left open, and the state after.
    CommittedAnyResult(State),
    /// `shop-2`: staging could only have found an object not published; why.
    MustBeUnpublished(String),
    /// `shop-2`: the outcome rests on what the format leaves open; why.
    Open(String),
}

/// The largest result `shop-1`'s `bytesOfSize:` is evaluated for: an entry's bound of 1 MiB
/// (Appendix A), beyond which no entry can record the result.
const LARGEST_BYTES: i128 = 1 << 20;

fn sold_out() -> Value {
    Value::Array(vec![
        Value::Sym("signal".into()),
        Value::Sym("TesseraSoldOut".into()),
        Value::Str("sold out".into()),
    ])
}

fn changed_mind() -> Value {
    Value::Array(vec![
        Value::Sym("signal".into()),
        Value::Sym("Error".into()),
        Value::Str("the buyer changed their mind".into()),
    ])
}

fn ship(order: &Value) -> Value {
    Value::Array(vec![Value::Sym("shipOrder".into()), order.clone()])
}

/// `shop-1`'s detail of a shipment of more than is held.
fn not_enough(label: &str) -> Value {
    Value::Array(vec![
        Value::Sym("signal".into()),
        Value::Sym("Error".into()),
        Value::Str(format!("not enough {label}")),
    ])
}

/// `shop-1`'s instruction of a shipment.
fn shipment(label: &str, n: i128) -> Value {
    Value::Array(vec![
        Value::Sym("ship".into()),
        Value::Str(label.into()),
        Value::Int(n),
    ])
}

/// What an operation specification does not define, for a finding.
fn unsupported(spec: &str, what: &str, selector: &str, args: &[Value]) -> String {
    format!(
        "{spec} defines no {what} {selector} with {} argument(s) {:?}",
        args.len(),
        args.iter().map(ToString::to_string).collect::<Vec<_>>()
    )
}

/// The format's name of an entry's type, for a finding.
fn record_type(r: &Record) -> &'static str {
    match r {
        Record::AllocationBlock { .. } => "allocationBlock",
        Record::Installation { .. } => "installation",
        Record::HomeCreate { .. } => "placementControl",
        Record::MutationCompletion { .. } => "mutationCompletion",
        Record::StrictObservation(_) => "strictObservation",
        Record::NoOp => "noOp",
        Record::Retirement { .. } => "retirement",
        Record::SessionClose { .. }
        | Record::SessionCloseRange { .. }
        | Record::SessionCompactRange { .. }
        | Record::SessionCompact { .. }
        | Record::SessionFence { .. }
        | Record::ReturnToService { .. }
        | Record::ProofOfSessions { .. }
        | Record::ProofOfKey { .. }
        | Record::LateFinding { .. }
        | Record::Decided { .. } => "sessionControl",
        Record::Tick { .. } => "tick",
        Record::CheckpointCut | Record::CheckpointInclusion { .. } => "checkpointControl",
        Record::RangeReservation { .. } => "rangeReservation",
        Record::OutboxControl { .. } => "outboxControl",
    }
}

/// Whether an entry takes its home's slot of serialized admission (§1.2), and so is one of the
/// home's state-dependent entries that §2.3 counts for observations of publication (L966: "The
/// entries counted are the home's state-dependent entries, those that take its slot of serialized
/// admission"): a completion, a strict observation of every kind, a `NoOp` and a session's close,
/// as the format's version 3 lists them, version 7's closure of a range, a `SessionClose` of
/// `[lo, hi]` (§1.5 L865), which version 6 wrote for one session as that session's close,
/// version 8's compaction of a run, `compactRange`, which the format's list names from version 8,
/// and version 9's `outboxControl`, which it names from version 9. A compaction of one session
/// (`compact`), a tick (L966: "Ticks are not counted"), an allocation block, a checkpoint's
/// control, a retirement, a reservation and a home's creation do not take it, as the format's
/// list has them (version 9's own words, that an `outboxControl` takes the slot "as a retirement
/// does", count a retirement in; the list does not, and the oracle keeps the list).
fn takes_the_slot(r: &Record) -> bool {
    matches!(
        r,
        Record::MutationCompletion { .. }
            | Record::StrictObservation(_)
            | Record::NoOp
            | Record::SessionClose { .. }
            | Record::SessionCloseRange { .. }
            | Record::SessionCompactRange { .. }
            | Record::OutboxControl { .. }
    )
}

/// A binding that declares no dependency (§1.2 rule 1): its attempt has nothing to stage.
fn declares_nothing(b: &Binding) -> bool {
    b.declared.as_deref().unwrap_or(&[]).is_empty()
}

/// Among a home's entries that take its slot: its last observation of publication, where only
/// `NoOp`s followed it, with those `NoOp`s, each with its `seq` (§2.3 L966).
type Since<'h> = (&'h Entry, Vec<(u64, &'h Entry)>);

/// The state, for a finding.
fn describe_state(state: &State) -> String {
    match state {
        State::Stock(count) => format!("count {count}"),
        State::Shop(items) => {
            let items: Vec<String> = items.iter().map(|(l, n)| format!("{l:?}: {n}")).collect();
            format!("items {{{}}}", items.join(", "))
        }
        State::Shop2 { items, kept } => {
            let items: Vec<String> = items.iter().map(|(l, n)| format!("{l:?}: {n}")).collect();
            format!("items {{{}}} and kept {kept:?}", items.join(", "))
        }
    }
}

fn describe(o: &Outcome) -> String {
    match o {
        Outcome::Committed { result, effects } => {
            let effects: Vec<String> = effects.iter().map(ToString::to_string).collect();
            format!("Committed({result}, effects [{}])", effects.join(", "))
        }
        Outcome::Rejected { reason, detail } => format!("Rejected({reason}, {detail})"),
    }
}

/// An authoritative response to be placed.
struct Item {
    delivery: usize,
    invoke: u64,
    reply: u64,
    candidates: Vec<u64>,
    what: String,
    /// The key and the status it reports, for a keyed response.
    reports: Option<(Key, Reports)>,
    /// What it reports stands from its first candidate on, so that at a bound past it the response
    /// stands at the bound and raises nothing (`closed`: the session stays closed, §1.5).
    standing: bool,
}

/// The durable status an authoritative response to a keyed delivery reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reports {
    Unrecorded,
    Completed,
    ClosedSession,
    RetiredRequest,
    SessionRetired,
}

impl Reports {
    fn of(r: &Response) -> Option<Reports> {
        Some(match r {
            Response::Unrecorded { .. } => Reports::Unrecorded,
            Response::Committed { .. }
            | Response::Rejected { .. }
            | Response::RequestIdConflict => Reports::Completed,
            Response::ClosedSession => Reports::ClosedSession,
            Response::RetiredRequest { .. } => Reports::RetiredRequest,
            Response::SessionRetired { .. } => Reports::SessionRetired,
            _ => return None,
        })
    }

    fn holds(self, st: Status) -> bool {
        matches!(
            (self, st),
            (Reports::Unrecorded, Status::Unrecorded)
                | (Reports::Completed, Status::Completed { .. })
                | (Reports::ClosedSession, Status::ClosedSession)
                | (Reports::RetiredRequest, Status::RetiredRequest(_))
                | (Reports::SessionRetired, Status::SessionRetired(_))
        )
    }
}

/// The timer's rate bound of Appendix A, 1.01, as a fraction: a credited span is a difference of
/// readings divided by it (§1.5 'Credited time').
const RATE_BOUND: (u128, u128) = (101, 100);

/// The least `T_retire` a gate run may scale to (Appendix A): 60 seconds.
const LEAST_RETIRE_MICROS: u64 = 60_000_000;

/// Appendix A's inclusion lag bound, 1 hour, which a gate run may shorten.
const INCLUSION_LAG_MICROS: u64 = 3_600_000_000;

/// Appendix A: up to 256 records per control entry.
const CONTROL_RECORDS: usize = 256;

/// Appendix A L3332: a dependency set of at most 10,000 objects. The header does not carry it, and
/// the format's version 5 names this bound ("a dependency set past its bound of 10,000 objects").
const DEPENDENCY_SET: usize = 10_000;

/// The last tick in the log (§1.5): its term, index, committed position and reading.
#[derive(Clone, Copy)]
struct TickAt {
    term: u64,
    index: u64,
    committed: u64,
    reading: u64,
}

/// A verified inclusion in a qualifying manifest, which anchors the delays that run from it
/// (§1.5): the last index the checkpoint holds, and the credited time once its tick is applied.
#[derive(Clone, Copy)]
struct Inclusion {
    index: u64,
    cut: u64,
    baseline: u128,
}

/// Whether `delay` microseconds have passed in `credited` microseconds of the timer: the credited
/// time is the timer's span divided by the rate bound (§1.5 'A delay').
fn passed(credited: u128, delay: u64) -> bool {
    credited * RATE_BOUND.1 >= u128::from(delay) * RATE_BOUND.0
}

/// Whether the ranges hold every serial of `[lo, hi]`.
fn covered(ranges: &[(u64, u64)], lo: u64, hi: u64) -> bool {
    let mut sorted = ranges.to_vec();
    sorted.sort_unstable();
    let mut next = lo;
    for (a, b) in sorted {
        if a > next {
            return false;
        }
        if b >= next {
            if b >= hi {
                return true;
            }
            next = b + 1;
        }
    }
    false
}

/// The sessions of `runs` (disjoint sub-runs `[lo, hi]`) less those of `taken`, as sub-runs in
/// ascending order.
fn less(runs: &[(u64, u64)], taken: &[(u64, u64)]) -> Vec<(u64, u64)> {
    let mut out = runs.to_vec();
    for &(a, b) in taken {
        let mut next = Vec::with_capacity(out.len() + 1);
        for (lo, hi) in out {
            if b < lo || hi < a {
                next.push((lo, hi));
                continue;
            }
            if lo < a {
                next.push((lo, a - 1));
            }
            if b < hi {
                next.push((b + 1, hi));
            }
        }
        out = next;
    }
    out.sort_unstable();
    out
}

/// The sessions of `runs` that `[a, b]` holds, as sub-runs.
fn within(runs: &[(u64, u64)], (a, b): (u64, u64)) -> Vec<(u64, u64)> {
    runs.iter()
        .filter_map(|&(lo, hi)| {
            let (x, y) = (lo.max(a), hi.min(b));
            (x <= y).then_some((x, y))
        })
        .collect()
}

/// Whether a sub-run of `runs` holds `session`.
fn holds(runs: &[(u64, u64)], session: u64) -> bool {
    runs.iter().any(|&(lo, hi)| (lo..=hi).contains(&session))
}

/// The lowest session of `runs` that `set`, a finite set, does not hold.
fn first_outside(runs: &[(u64, u64)], set: &BTreeSet<u64>) -> Option<u64> {
    for &(lo, hi) in runs {
        let mut s = lo;
        loop {
            if !set.contains(&s) {
                return Some(s);
            }
            if s == hi {
                break;
            }
            s += 1;
        }
    }
    None
}

/// Version 8: a `compactRange` of the home (SRR; §1.5 L857, L868): its revision, its range, its
/// run (the sessions of the range that no earlier compaction retired, as sub-runs), and the
/// sessions of the run under which a key was admitted at the home, as the home's admissions give
/// them: the record's dispositions, where `admitted` is right.
struct RangeCompaction {
    revision: u64,
    range: (u64, u64),
    run: Vec<(u64, u64)>,
    had: BTreeSet<u64>,
}

fn kind_name(kind: RangeKind) -> &'static str {
    match kind {
        RangeKind::Oids => "oids",
        RangeKind::EffectIds => "effectIds",
    }
}

/// What raised the real-time bound: a placed response, or an entry the harness saw committed.
#[derive(Clone, Copy)]
enum Setter {
    Nothing,
    Response(usize),
    Entry { revision: u64, seq: u64 },
}

struct Oracle<'h> {
    h: &'h History,
    v: Verdict,
    deliveries: Vec<Delivery>,
    /// The log, in order, with each entry's `seq`.
    log: Vec<(u64, &'h Entry)>,
    base: u64,
    /// The state before each entry of the log, in order, and after the last.
    states: Vec<State>,
    root: Option<Oid>,
    published: HashMap<Oid, u64>,
    blocks: Vec<Block>,
    effect_ids: HashMap<Oid, u64>,
    completions: HashMap<Key, Completion>,
    /// `H(TCE(KEY))` of every key completed so far, for the retirements that name a digest alone.
    digests: HashMap<Vec<u8>, Key>,
    retired: HashMap<Key, u64>,
    /// The revision and the index of the `sessionControl` `close` that first closed each session;
    /// [`Oracle::first_close`] weighs them against `range_closes`.
    closed: HashMap<u64, (u64, u64)>,
    /// Version 7: each `closeRange` so far, in log order: its revision, its index and its range of
    /// sessions (§1.5 L865 to L867). Their ranges are the home's certified coverage.
    range_closes: Vec<(u64, u64, (u64, u64))>,
    /// Each session compacted alone (`compact`), with the first such compaction's revision and
    /// the disposition the home's admissions give it.
    compacted: HashMap<u64, (u64, Disposition)>,
    /// Version 8: each `compactRange` so far, in log order (§1.5 L857, L868 to L870).
    range_compactions: Vec<RangeCompaction>,
    /// The ledger of elapsed time (§1.5): the last tick, and the timer's span credited so far,
    /// before division by the rate bound.
    last_tick: Option<TickAt>,
    credited: u128,
    /// The indices of the checkpoint cut entries so far.
    cuts: HashSet<u64>,
    /// The verified inclusions in qualifying manifests so far, in log order.
    inclusions: Vec<Inclusion>,
    /// The home's reservations so far, by kind, in the order its state took them (version 2),
    /// with each one's number: 1, 2, … before version 6; in version 6 the identity authority's
    /// numbers, of which the log need not hold every one (the format's 'Events').
    oid_ranges: Vec<(u64, u64)>,
    effect_ranges: Vec<(u64, u64)>,
    oid_numbers: Vec<u64>,
    effect_numbers: Vec<u64>,
    /// The revision from which the home's state holds each of `oid_ranges`: 0 for the header's,
    /// a `rangeReservation`'s own revision for the others (TESSERA v1.6 §1.2 rule 5 'The
    /// decision': "Where the home's applied state there holds a range that contains the OID").
    oid_ranges_from: Vec<u64>,
    /// Version 3: the home's observations of publication in a row among the entries of its slot,
    /// in one term: the first's revision, the second's, their term, and the second's `seq` (§2.3
    /// L966).
    in_a_row: Vec<(u64, u64, u64, u64)>,
    status_obs: HashMap<Key, Vec<u64>>,
    read_obs: HashMap<u64, (QueryRef, Value)>,
    noops: Vec<u64>,
    outbox: Vec<(u64, Value)>,
    /// Version 3: the OIDs other homes of the group publish, with each one's home.
    foreign: HashMap<Oid, u64>,
    /// Version 3: what each home's log shows of publication, for a rejection here that names
    /// another home (§1.2 rule 5), and (`shop-2`) what each published; `None` in versions 1 and 2.
    facts: Option<&'h World>,
    /// Version 4: the home's group.
    group: Option<u64>,
    /// `shop-2`: the objects of graphs that results here bound to OIDs, with each result's `seq`.
    learned: Vec<(NodeKey, Oid, u64)>,
    /// Version 5: each object's version that the last completion naming it among its dependencies
    /// read, with that completion's revision, until a completion changes the object (TESSERA v1.6
    /// §2.1 L923, L925).
    versions_read: HashMap<Oid, ([u8; 16], u64)>,
    /// The stale answers' recovery lineages, with each reply's `seq`.
    lineages: Vec<(u64, u64)>,
    /// Version 13: what the home inherited and what earlier lineages did ([`Past`]); and where the
    /// replay stands: the segment of the log it reads and whether that is the lineage's own; the
    /// segment's `fence` (its revision and index) and `inService`; every `fence` of the log, with
    /// the session it closes up to; the sessions that a `complete` covers, one of an
    /// earlier segment as well; every
    /// proof for one key, by its digest; the keys' digests a person has decided about; and the
    /// first of [`Oracle::blocks`] that the segment allocates from.
    past: Option<&'h Past>,
    segment: usize,
    own: bool,
    fence: Option<(u64, u64)>,
    service: Option<u64>,
    fences: Vec<(u64, u64, u64)>,
    complete: Vec<(u64, (u64, u64))>,
    proofs: HashMap<Vec<u8>, u64>,
    decided: HashSet<Vec<u8>>,
    block_from: usize,
}

impl<'h> Oracle<'h> {
    fn new(h: &'h History) -> Self {
        Oracle {
            h,
            v: Verdict::default(),
            deliveries: Vec::new(),
            log: Vec::new(),
            base: 0,
            states: Vec::new(),
            root: None,
            published: HashMap::new(),
            blocks: Vec::new(),
            effect_ids: HashMap::new(),
            completions: HashMap::new(),
            digests: HashMap::new(),
            retired: HashMap::new(),
            closed: HashMap::new(),
            range_closes: Vec::new(),
            compacted: HashMap::new(),
            range_compactions: Vec::new(),
            last_tick: None,
            credited: 0,
            cuts: HashSet::new(),
            inclusions: Vec::new(),
            oid_ranges: h.header.profile.oids.into_iter().collect(),
            effect_ranges: h.header.profile.effect_ids.into_iter().collect(),
            oid_ranges_from: h.header.profile.oids.iter().map(|_| 0).collect(),
            oid_numbers: h.header.profile.oids.iter().map(|_| 1).collect(),
            effect_numbers: h.header.profile.effect_ids.iter().map(|_| 1).collect(),
            in_a_row: Vec::new(),
            status_obs: HashMap::new(),
            read_obs: HashMap::new(),
            noops: Vec::new(),
            outbox: Vec::new(),
            foreign: HashMap::new(),
            facts: None,
            group: None,
            learned: Vec::new(),
            versions_read: HashMap::new(),
            lineages: Vec::new(),
            past: None,
            segment: 0,
            own: true,
            fence: None,
            service: None,
            fences: Vec::new(),
            complete: Vec::new(),
            proofs: HashMap::new(),
            decided: HashSet::new(),
            block_from: 0,
        }
    }

    fn reject(&mut self, check: Check, seq: Option<u64>, message: String) {
        self.v.rejections.push(Finding {
            check,
            seq,
            message,
        });
    }

    fn note(&mut self, check: Check, seq: Option<u64>, message: String) {
        self.v.notes.push(Finding {
            check,
            seq,
            message,
        });
    }

    /// The checks of the home, once the header allows them.
    fn run(&mut self) {
        self.deliveries();
        self.replay();
        self.observations_in_a_row();
        self.observations();
        self.responses();
    }

    /// Whether the checker knows the home's operation specification; refused as unsupported
    /// otherwise.
    fn specification(&mut self) -> bool {
        let hd = &self.h.header;
        if matches!(hd.initial, Initial::Unknown) {
            let msg = format!(
                "the operation specification {:?} is not one the checker knows (stock-1, shop-1, \
                 shop-2): it cannot compute the results again (§7.2, L2144)",
                hd.operations
            );
            self.reject(Check::Unsupported, None, msg);
            return false;
        }
        true
    }

    /// The header's values for the group (Appendix A): `false` where the oracle cannot go on.
    fn profile(&mut self) -> bool {
        let hd = &self.h.header;
        let voters = if hd.version >= 4 {
            hd.groups.iter().all(|g| g.voters >= 1)
        } else {
            hd.voters >= 1
        };
        if !voters || hd.max_batch == 0 {
            self.reject(
                Check::Header,
                None,
                "\"voters\" and \"maxBatch\" are at least 1".into(),
            );
            return false;
        }
        if let Some(t) = hd.profile.retire_micros
            && t < LEAST_RETIRE_MICROS
        {
            let msg = format!(
                "T_retire of {t} µs, below the 60 seconds a gate run may scale it to (Appendix A)"
            );
            self.reject(Check::Header, None, msg);
        }
        if let Some(l) = hd.profile.inclusion_lag_micros
            && l > INCLUSION_LAG_MICROS
        {
            let msg = format!(
                "an inclusion lag bound of {l} µs, above Appendix A's 1 hour, which a gate run may only shorten"
            );
            self.reject(Check::Header, None, msg);
        }
        true
    }

    // ----- deliveries -------------------------------------------------------------------------

    fn deliveries(&mut self) {
        let mut open: HashMap<(u64, String), VecDeque<usize>> = HashMap::new();
        for ev in &self.h.events {
            match &ev.body {
                Body::Invoke {
                    caller,
                    connection,
                    attempt,
                    op,
                    ..
                } => {
                    open.entry((*connection, attempt.clone()))
                        .or_default()
                        .push_back(self.deliveries.len());
                    self.deliveries.push(Delivery {
                        seq: ev.seq,
                        caller: caller.clone(),
                        attempt: attempt.clone(),
                        op: op.clone(),
                        reply: None,
                        beside: Beside::default(),
                    });
                }
                Body::Reply {
                    connection,
                    attempt,
                    response,
                    beside,
                } => match open.get_mut(&(*connection, attempt.clone())).and_then(VecDeque::pop_front) {
                    Some(i) => {
                        self.deliveries[i].reply = Some((ev.seq, response.clone()));
                        self.deliveries[i].beside = beside.clone();
                    }
                    None => self.reject(
                        Check::Delivery,
                        Some(ev.seq),
                        format!(
                            "a reply on connection {connection} for attempt {attempt}, which no unanswered \
                             delivery carried there (§1.4: each connection carries the response to its own \
                             delivery)"
                        ),
                    ),
                },
                Body::Entry(e) => self.log.push((ev.seq, e)),
                // Version 6: the identity authority's reservations are the group's to check
                // ([`check_group`]), and version 9's calls to the journal and the recipient the
                // outbox lifecycle's ([`outbox::check`]); a home's history holds none.
                Body::Dropped { .. }
                | Body::Fault
                | Body::Lineage(_)
                | Body::Reservation { .. }
                | Body::Journal { .. }
                | Body::Recipient { .. } => {}
            }
        }
        let mut wrong = Vec::new();
        for d in &self.deliveries {
            if let Some((key, _, _)) = d.key()
                && key.caller != d.caller
            {
                wrong.push((
                    d.seq,
                    format!(
                        "the key names caller {:?}, the delivery came from {:?}",
                        key.caller, d.caller
                    ),
                ));
            }
        }
        for (seq, msg) in wrong {
            self.reject(Check::Delivery, Some(seq), msg);
        }
        // A sender that reused an attempt ID for two deliveries of one key (L2161, L2208): the
        // sender's fault, not the home's.
        let mut by_attempt: HashMap<(&Key, &str), Vec<&Delivery>> = HashMap::new();
        for d in &self.deliveries {
            if let Some((key, _, _)) = d.key() {
                by_attempt
                    .entry((key, d.attempt.as_str()))
                    .or_default()
                    .push(d);
            }
        }
        let mut notes: Vec<(u64, String)> = by_attempt
            .into_iter()
            .filter(|(_, ds)| ds.len() > 1)
            .map(|((key, attempt), ds)| {
                (
                    ds[1].seq,
                    format!(
                        "the sender reused attempt ID {attempt:?} for {} deliveries of key {key} (§1.4: the \
                         sender's fault, not the home's)",
                        ds.len()
                    ),
                )
            })
            .collect();
        notes.sort();
        for (seq, msg) in notes {
            self.note(Check::Delivery, Some(seq), msg);
        }
    }

    // ----- the log ----------------------------------------------------------------------------

    fn entry_at(&self, revision: u64) -> Option<&'h Entry> {
        let i = revision.checked_sub(self.base)?;
        self.log.get(usize::try_from(i).ok()?).map(|(_, e)| *e)
    }

    /// The state before the entry at `revision`, which a strict observation there reads; for the
    /// revision after the last, the state after the log.
    fn state_before(&self, revision: u64) -> Option<&State> {
        let i = revision.checked_sub(self.base)?;
        self.states.get(usize::try_from(i).ok()?)
    }

    /// The last revision of the log, if it has an entry.
    fn last_revision(&self) -> Option<u64> {
        self.log.last().map(|(_, e)| e.revision)
    }

    fn published_at(&self, oid: &Oid, position: u64) -> bool {
        self.published.get(oid).is_some_and(|r| *r <= position)
    }

    /// Spent at a position (§1.1.1), from the committed prefix through it alone: published at or
    /// below it, or in an allocation block committed at or below it in a term earlier than the
    /// term of the entry at the position. Abandoned incarnations do not appear in the format;
    /// nothing of a leader's allocation is used (L2091, L2162). `None` where the position is
    /// outside the log. From version 3 a block holds the OIDs of the home's own ranges alone,
    /// those whose upper half names the home (the format's 'Several homes'): an OID of another
    /// home's range, or of none, is in no block of this home whatever its serial.
    fn spent_at(&self, oid: &Oid, position: u64) -> Option<bool> {
        let term = self.entry_at(position)?.term;
        let own = self.h.header.version < 3 || home_of(oid) == self.h.header.home;
        Some(
            self.published_at(oid, position)
                || (own && in_earlier_block(&self.blocks, oid.serial(), position, term))
                || (own
                    && self
                        .past
                        .is_some_and(|p| p.earlier.spent(oid.serial(), position))),
        )
    }

    /// Version 3: whether the home's state at revision `position` holds a range of OIDs that
    /// contains `oid`: the header's first or one its `rangeReservation`s added at or below the
    /// revision, the OID's upper half naming the home (TESSERA v1.6 §1.1.1: "A home's reserved
    /// ranges are home state"; §1.2 rule 5 'The decision').
    fn holds_range(&self, oid: &Oid, position: u64) -> bool {
        let serial = oid.serial();
        home_of(oid) == self.h.header.home
            && self
                .oid_ranges
                .iter()
                .zip(&self.oid_ranges_from)
                .any(|(&(lo, hi), &from)| from <= position && (lo..=hi).contains(&serial))
    }

    /// The revision and the index of the transition that first closed `session` at the home so
    /// far: its own `close`, or from version 7 the first `closeRange` whose range holds it (§1.5
    /// L865 to L867: a range closes the sessions of the range that are not already closed, "and no
    /// others"; a session already closed "keeps that closure and the delay that runs from it").
    /// A session that the home never saw is closed by a range that holds it like any other.
    fn first_close(&self, session: u64) -> Option<(u64, u64)> {
        let by_range = self
            .range_closes
            .iter()
            .find(|(_, _, (lo, hi))| (*lo..=*hi).contains(&session))
            .map(|&(r, i, _)| (r, i));
        // Version 13: "Every session at or below the last fence is closed at the home from here on."
        let by_fence = self
            .fences
            .iter()
            .find(|(_, _, s)| session <= *s)
            .map(|&(r, i, _)| (r, i));
        [self.closed.get(&session).copied(), by_range, by_fence]
            .into_iter()
            .flatten()
            .min_by_key(|c| c.0)
    }

    /// The compaction that retired `session` at the home so far, its revision and the
    /// disposition its record gives, as the home's admissions give it: the first `compact` of the
    /// session, or from version 8 the `compactRange` whose run holds it, whichever came first
    /// (§1.5 L857: "A disposition is read only from the record of the compaction that retired the
    /// session, which is the one record whose run holds it"). A range that absorbs the session's
    /// marker or range later leaves it out of its run, so the session keeps this disposition.
    fn retired_at(&self, session: u64) -> Option<(u64, Disposition)> {
        let alone = self.compacted.get(&session).copied();
        let by_range = self
            .range_compactions
            .iter()
            .find(|c| holds(&c.run, session))
            .map(|c| {
                let d = if c.had.contains(&session) {
                    Disposition::HadAdmissions
                } else {
                    Disposition::NoAdmissions
                };
                (c.revision, d)
            });
        match (alone, by_range) {
            (Some(a), Some(b)) => Some(if a.0 <= b.0 { a } else { b }),
            (a, b) => a.or(b),
        }
    }

    fn status_at(&self, key: &Key, position: u64) -> Status {
        if let Some((r, d)) = self.retired_at(key.session)
            && r < position
        {
            return Status::SessionRetired(d);
        }
        let completion = self.completions.get(key).filter(|c| c.revision < position);
        if let (Some(r), Some(c)) = (self.retired.get(key), completion)
            && *r < position
        {
            return Status::RetiredRequest(match c.outcome {
                Outcome::Committed { .. } => Retired::WasCommitted,
                Outcome::Rejected { .. } => Retired::WasRejected,
            });
        }
        if let Some(c) = completion {
            return Status::Completed {
                committed: matches!(c.outcome, Outcome::Committed { .. }),
            };
        }
        if let Some(st) = self.fenced_status(key, position) {
            return st;
        }
        if self
            .first_close(key.session)
            .is_some_and(|(r, _)| r < position)
        {
            return Status::ClosedSession;
        }
        Status::Unrecorded
    }

    /// Whether a key of `session` was admitted at the home (committed or recorded as rejected)
    /// below `position` (§1.5's disposition).
    fn admitted_below(&self, session: u64, position: u64) -> bool {
        self.completions
            .iter()
            .any(|(k, c)| k.session == session && c.revision < position)
    }

    fn replay(&mut self) {
        let hd = &self.h.header;
        let mut state = match &hd.initial {
            Initial::Count(n) => State::Stock(*n),
            Initial::Items(items) if hd.operations == "shop-2" => State::Shop2 {
                items: items.clone(),
                kept: Kept::Nil,
            },
            Initial::Items(items) => State::Shop(items.clone()),
            Initial::Unknown | Initial::Inherited => {
                unreachable!(
                    "the header refuses an unknown specification, and a lineage's gives one"
                )
            }
        };
        let mut prev: Option<&Entry> = None;
        let mut batch_requests = 0u64;
        // Version 3: the revision of the home's creation, and of its first entry before it other
        // than its allocation blocks.
        let mut created: Option<u64> = None;
        // Among the home's entries that take its slot of serialized admission: its last
        // observation of publication, where only NoOps followed it, with those NoOps and their
        // `seq` (§2.3 L966).
        let mut since_publication: Option<Since<'h>> = None;
        let log = self.log.clone();
        let past = self.past;
        for (at, (raw, e)) in log.into_iter().enumerate() {
            let seq = Some(raw);
            if let Some(p) = past
                && self.cross(p, at)
            {
                since_publication = None;
            }
            if hd.version >= 3 {
                self.placement(raw, e, prev.is_none(), &mut created);
            }
            if e.home != hd.home {
                self.reject(
                    Check::LogOrder,
                    seq,
                    format!("an entry of home {}, not of home {}", e.home, hd.home),
                );
            }
            match prev {
                None => self.base = e.revision,
                Some(p) => {
                    if e.revision != p.revision + 1 {
                        let msg = format!(
                            "revision {} follows revision {}: every entry advances the home by one",
                            e.revision, p.revision
                        );
                        self.reject(Check::LogOrder, seq, msg);
                    }
                    if e.term < p.term {
                        self.reject(
                            Check::LogOrder,
                            seq,
                            format!("term {} after term {}", e.term, p.term),
                        );
                    }
                    if e.index < p.index || (e.index == p.index && e.term != p.term) {
                        let msg = format!(
                            "index {} (term {}) after index {} (term {})",
                            e.index, e.term, p.index, p.term
                        );
                        self.reject(Check::LogOrder, seq, msg);
                    }
                    if e.index != p.index {
                        batch_requests = 0;
                    }
                }
            }
            if matches!(
                e.record,
                Record::MutationCompletion { .. } | Record::StrictObservation(_) | Record::NoOp
            ) {
                batch_requests += 1;
                if batch_requests > hd.max_batch {
                    let msg = format!(
                        "{batch_requests} transitions in entry {}, above maxBatch {}",
                        e.index, hd.max_batch
                    );
                    self.reject(Check::LogOrder, seq, msg);
                }
            }
            self.states.push(state.clone());
            let r = e.revision;
            self.before_service(raw, e);
            if takes_the_slot(&e.record) {
                since_publication = self.within_two_entries(raw, e, since_publication);
            }
            match &e.record {
                Record::AllocationBlock {
                    term,
                    serials,
                    effects,
                } => {
                    if *term != e.term {
                        let msg = format!(
                            "a block of term {term} committed in term {}: a leader commits its own (§1.1.1)",
                            e.term
                        );
                        self.reject(Check::Allocation, seq, msg);
                    }
                    let before = self.blocks[self.block_from..].to_vec();
                    for b in before {
                        let below =
                            |new: Option<(u64, u64)>, old: Option<(u64, u64)>| match (new, old) {
                                (Some((lo, _)), Some((_, hi))) => lo <= hi,
                                _ => false,
                            };
                        if below(*serials, b.serials) || below(*effects, b.effects) {
                            let msg = format!(
                                "a block that is not above the block of revision {}: a block takes the next unused \
                                 part of the reservation (§1.1.1)",
                                b.revision
                            );
                            self.reject(Check::Allocation, seq, msg);
                        }
                    }
                    if hd.version >= 2 {
                        self.block_reserved(raw, "serials", *serials, RangeKind::Oids);
                        self.block_reserved(raw, "effects", *effects, RangeKind::EffectIds);
                    }
                    self.blocks.push(Block {
                        revision: r,
                        term: *term,
                        serials: *serials,
                        effects: *effects,
                    });
                }
                Record::Installation { root, published }
                | Record::HomeCreate { root, published } => {
                    if self.root.is_none() {
                        self.root = Some(*root);
                    }
                    // The format does not say whether `published` names the root again; one
                    // transition publishes each of its OIDs once.
                    let mut once: Vec<Oid> = std::iter::once(*root)
                        .chain(published.iter().copied())
                        .collect();
                    once.sort_unstable();
                    once.dedup();
                    for oid in once {
                        self.publish(seq, oid, r);
                    }
                }
                Record::MutationCompletion {
                    key,
                    binding,
                    outcome,
                    published,
                    changed,
                    effects,
                    dependencies,
                } => {
                    if let Some(deps) = dependencies {
                        let at = Completed {
                            key,
                            binding,
                            recorded: outcome,
                            published,
                            changed,
                        };
                        self.dependency_set(raw, e, &at, deps, &state);
                    }
                    state = self.completion(
                        raw, e, key, binding, outcome, published, changed, effects, &state,
                    );
                }
                Record::StrictObservation(Observation::Status { key, .. }) => {
                    self.status_obs.entry(key.clone()).or_default().push(r);
                }
                Record::StrictObservation(Observation::Read { query, result }) => {
                    self.read_obs.insert(r, (query.clone(), result.clone()));
                }
                // Version 3: an observation of publication records its revision alone (§2.1 L921)
                // and changes no state. Its answers, read from the state at its revision and the
                // committed prefix through it (§2.3 L968, §1.1.1 'Spent OIDs'), go to the homes
                // that asked and are in no entry and no reply of this home, so no response of the
                // home is placed at it.
                Record::StrictObservation(Observation::Publication) => {}
                Record::NoOp => self.noops.push(r),
                Record::Retirement { keys } => {
                    if keys.len() > CONTROL_RECORDS {
                        let msg = format!(
                            "a retirement of {} keys, above Appendix A's {CONTROL_RECORDS} records per control entry",
                            keys.len()
                        );
                        self.reject(Check::LogOrder, seq, msg);
                    }
                    for rk in keys {
                        self.retirement(raw, e, rk);
                    }
                }
                Record::SessionClose { session } => {
                    // A later close that covers the session again changes nothing (§1.5).
                    self.closed.entry(*session).or_insert((r, e.index));
                }
                Record::SessionCloseRange { range } => self.close_range(raw, e, *range),
                Record::SessionCompactRange { range, admitted } => {
                    self.compact_range(raw, e, *range, admitted);
                }
                Record::SessionCompact {
                    session,
                    disposition,
                } => self.compaction(raw, e, *session, *disposition),
                Record::Tick { committed, reading } => self.tick(raw, e, *committed, *reading),
                Record::CheckpointCut => {
                    self.cuts.insert(e.index);
                }
                Record::CheckpointInclusion {
                    cut,
                    holders,
                    committed,
                    reading,
                } => self.inclusion(raw, e, *cut, holders, *committed, *reading),
                Record::RangeReservation {
                    kind,
                    number,
                    range,
                } => self.reservation(raw, r, *kind, *number, *range),
                // Version 9: the outbox's control transitions change no state of the operation
                // specification; their lifecycle is [`outbox::check`]'s. L546: "A control entry
                // MAY likewise carry several records of one type, for example many retirements or
                // many outbox state changes", up to Appendix A's 256.
                Record::OutboxControl { changes } => {
                    if changes.len() > CONTROL_RECORDS {
                        let msg = format!(
                            "an outboxControl of {} changes, above Appendix A's {CONTROL_RECORDS} \
                             records per control entry",
                            changes.len()
                        );
                        self.reject(Check::LogOrder, seq, msg);
                    }
                }
                // Version 13: what a restored home records of its fence, its return to service and
                // what reconciliation found ([`lineages`]).
                Record::SessionFence { .. }
                | Record::ReturnToService { .. }
                | Record::ProofOfSessions { .. }
                | Record::ProofOfKey { .. }
                | Record::LateFinding { .. }
                | Record::Decided { .. } => self.restoration(raw, e),
            }
            // Version 13: what the home inherited is what the earlier lineage's oracle found there.
            if let Some(before) = past.and_then(|p| self.inherited(p, at, e)) {
                state = before;
            }
            prev = Some(e);
        }
        self.states.push(state);
        if let Some(p) = past {
            self.cross(p, self.log.len());
        }
    }

    /// Version 3, for one entry of the home: a home's revision is its own, 1 at its first entry
    /// (the format: "an entry of a home advances that home's revision by one, and leaves the
    /// others'"); and its creation, `homeCreate`, is its first entry other than its allocation
    /// blocks, once (§1.1.2 'Creating a home': the group commits `HomeCreate`, which establishes
    /// its control state and its root), so that no completion or observation of the home precedes
    /// it.
    fn placement(&mut self, seq: u64, e: &Entry, first: bool, created: &mut Option<u64>) {
        let s = Some(seq);
        let home = self.h.header.home;
        if first && e.revision != 1 {
            let msg = format!(
                "the home's first entry is at revision {}: a home's revision is its own, 1 at its \
                 first entry and advanced by each entry of the home alone (the format, version 3)",
                e.revision
            );
            self.reject(Check::LogOrder, s, msg);
        }
        match (&e.record, *created) {
            // Version 13: a home that begins in a restored group commits its fence and its inService
            // before its creation (the format).
            (
                Record::AllocationBlock { .. }
                | Record::SessionFence { .. }
                | Record::ReturnToService { .. },
                _,
            ) => {}
            (Record::HomeCreate { .. }, None) => *created = Some(e.revision),
            (Record::HomeCreate { .. }, Some(first)) => {
                let msg = format!(
                    "home {home} created again at revision {}, first at revision {first} (§1.1.2)",
                    e.revision
                );
                self.reject(Check::Placement, s, msg);
            }
            (record, None) => {
                let msg = format!(
                    "an entry of type {} of home {home} at revision {} before the home's creation: \
                     homeCreate is its first entry other than its allocation blocks, and no \
                     completion or observation of the home precedes it (§1.1.2, §2.1)",
                    self.type_name(record),
                    e.revision
                );
                self.reject(Check::Placement, s, msg);
            }
            (_, Some(_)) => {}
        }
    }

    /// Version 3, for an entry of the home that takes its slot of serialized admission (a
    /// completion, a strict observation of any kind, a `NoOp`, a session's close: the format's
    /// list). TESSERA v1.6 §2.3 L966 'Within two entries': the leader's next state-dependent entry,
    /// while it holds a request, is an observation of publication "unless its preceding
    /// state-dependent entry was one and other work waits for the slot: a ready attempt, or a
    /// transition of the home's own control work, which then goes first. Where no other work
    /// waits, an observation follows an observation, and the leader makes no entry between them
    /// to make room for it." Two observations in a row are therefore legal where nothing waited,
    /// and the history shows neither when a delivery reached the leader, nor when an attempt was
    /// ready, nor when the leader chose an entry: they are kept for a note
    /// ([`Self::observations_in_a_row`]), not rejected. What the log does show is an entry made to
    /// make room: a `NoOp` between two observations of the home, in the term of both (so no
    /// leader's first entry of its term), that confirms no strict query of the home. A `NoOp` is
    /// proposed where a failing query's observation would stand (§2.3 'A failure is ordered as a
    /// result is'), and none could answer a query invoked after it was seen committed; with
    /// batches (`maxBatch` above 1) one may confirm the members of a batch, and nothing is
    /// checked. Ticks and the entries of other homes are not counted (L966). Returns what follows
    /// for the next entry of the slot.
    fn within_two_entries(
        &mut self,
        seq: u64,
        e: &'h Entry,
        since: Option<Since<'h>>,
    ) -> Option<Since<'h>> {
        match &e.record {
            Record::StrictObservation(Observation::Publication) => {
                if let Some((first, noops)) = since
                    && first.term == e.term
                    && noops.iter().all(|(_, n)| n.term == e.term)
                {
                    if noops.is_empty() {
                        self.in_a_row
                            .push((first.revision, e.revision, e.term, seq));
                    } else if self.h.header.max_batch == 1 {
                        for (nseq, n) in noops {
                            if self.query_invoked_before(nseq) {
                                continue;
                            }
                            let msg = format!(
                                "a NoOp of home {} at revision {}, between its observations of \
                                 publication at revisions {} and {} in term {}, confirms no \
                                 strict query of the home (none was invoked before it that it \
                                 could answer, §2.3 'A failure is ordered as a result is'): an \
                                 entry made to make room for the second observation, which the \
                                 leader does not make (§2.3 L966 'Within two entries': \"Where \
                                 no other work waits, an observation follows an observation, and \
                                 the leader makes no entry between them to make room for it\"; \
                                 §7.2 L2306)",
                                self.h.header.home, n.revision, first.revision, e.revision, e.term
                            );
                            self.reject(Check::Publication, Some(nseq), msg);
                        }
                    }
                }
                Some((e, Vec::new()))
            }
            Record::NoOp => since.map(|(first, mut noops)| {
                noops.push((seq, e));
                (first, noops)
            }),
            _ => None,
        }
    }

    /// Whether a strict query of the home was invoked before `seq` that a `NoOp` there could
    /// answer: its reply a failure, `MutationRequiresRequest` or `Unavailable` (§2.3: a `NoOp`
    /// that does not commit under its leader leaves its query `Unavailable`), or none in the
    /// history.
    fn query_invoked_before(&self, seq: u64) -> bool {
        self.deliveries.iter().any(|d| {
            matches!(d.op, Op::Query(_))
                && d.seq < seq
                && matches!(
                    d.reply,
                    None | Some((
                        _,
                        Response::QueryFailed { .. }
                            | Response::MutationRequiresRequest
                            | Response::Unavailable
                    ))
                )
        })
    }

    /// Version 3: two observations of publication of the home in a row, in one term (TESSERA
    /// v1.6 §2.3 L966; §7.2 L2305), while a ready attempt of the home waited for the slot, which
    /// would then have gone first. The leader chose the second once the first was committed and
    /// applied (§1.2 'Serialized admission': "The next entry waits until its predecessor is
    /// committed and applied"), so after the evaluation of every entry of the group's log before
    /// the first, each completion among them following the arrival of a delivery of its key. An
    /// attempt that declares nothing is ready once queued (§2.5 'Service in order': it "never
    /// waits on a staging"). The format shows no delivery's arrival; it shows one order of
    /// arrival, that of the records of one channel (§6.5.4 'Records': "A replayed or reordered
    /// record is refused"), which the history names by its caller and `connection`
    /// ([`Self::waited_on_one_channel`]): a finding. Where only the order of invocation suggests
    /// it, across channels, a note.
    fn observations_in_a_row(&mut self) {
        let here = self.h.header.home;
        let term_of = |o: &Self, r: u64| o.entry_at(r).map(|e| e.term);
        let mut found = Vec::new();
        let mut notes = Vec::new();
        for &(p1, p2, term, seq2) in &self.in_a_row {
            if let Some(msg) = self.waited_on_one_channel(p1, p2, term) {
                found.push((seq2, msg));
                continue;
            }
            let before = self
                .completions
                .iter()
                .filter(|(_, c)| c.revision <= p1 && term_of(self, c.revision) == Some(term))
                .filter_map(|(k, c)| {
                    self.first_runnable_invocation(k, &c.binding)
                        .map(|f| (f, k.clone()))
                })
                .max();
            let Some((bound, known)) = before else {
                continue;
            };
            let waiting = self
                .completions
                .iter()
                .filter(|(_, c)| c.revision > p2 && term_of(self, c.revision) == Some(term))
                .filter(|(_, c)| declares_nothing(&c.binding))
                .filter_map(|(k, c)| {
                    self.deliveries
                        .iter()
                        .filter(|d| match &d.op {
                            Op::Request { key, binding } => {
                                key == k && *binding == c.binding && !d.refused()
                            }
                            _ => false,
                        })
                        .map(|d| d.seq)
                        .filter(|&s| s < bound)
                        .max()
                        .map(|s| (c.revision, s, k.clone()))
                })
                .min();
            if let Some((r3, s, k)) = waiting {
                notes.push((
                    s,
                    format!(
                        "home {here} made observations of publication at revisions {p1} and {p2} \
                         in a row (term {term}); key {k}, which declares nothing and was decided \
                         at revision {r3}, had a delivery invoked at seq {s}, before the first \
                         delivery of key {known} (seq {bound}), which a completion at or before \
                         revision {p1} answered: unless its delivery reached the leader later \
                         than that one, its attempt was ready when the leader chose the second \
                         observation, and went first (TESSERA v1.6 §2.3 L966 'Within two \
                         entries'). The format shows no delivery's arrival."
                    ),
                ));
            }
        }
        for (s, msg) in found {
            self.reject(Check::Publication, Some(s), msg);
        }
        for (s, msg) in notes {
            self.note(Check::Publication, Some(s), msg);
        }
    }

    /// Why a ready attempt of the home waited for the slot when the leader chose the second of
    /// its observations of publication at revisions `p1` and `p2`, in `term`, where the history
    /// shows it: a key `K2` of the home, decided after the second in that term, declaring nothing,
    /// with one delivery `d2` that could run it (any other refused, so `d2` reached the leader and
    /// ran it); and a key `K1` of a home of the group, decided in that term at an index below the
    /// first's, every delivery of which that could run it came after `d2` on `d2`'s channel (its
    /// caller and `connection`). Whichever of them ran `K1`, `d2` reached the same leader before
    /// it (§6.5.4 'Records'), and so before the first observation was chosen; and it was answered
    /// only after the second.
    fn waited_on_one_channel(&self, p1: u64, p2: u64, term: u64) -> Option<String> {
        let w = self.facts?;
        let here = self.h.header.home;
        let group = w.group_of(here);
        let (i1, i2) = (self.entry_at(p1)?.index, self.entry_at(p2)?.index);
        let runnable = |home: u64, k: &Key, b: &Binding| -> Vec<&Sent> {
            w.sent
                .iter()
                .filter(|s| s.home == home && s.key == *k && s.binding == *b && !s.refused)
                .collect()
        };
        let mut waiting: Vec<_> = w
            .homes
            .get(&here)?
            .completed
            .iter()
            .filter(|(_, (b, i, t))| *t == term && *i > i2 && declares_nothing(b))
            .collect();
        waiting.sort_by_key(|(_, (_, i, _))| *i);
        for (k2, (b2, _, _)) in waiting {
            let [d2] = runnable(here, k2, b2)[..] else {
                continue;
            };
            let channel = |s: &Sent| s.caller == d2.caller && s.connection == d2.connection;
            for d1 in w.sent.iter().filter(|s| channel(s) && s.seq > d2.seq) {
                let Some((b1, idx, t1)) =
                    w.homes.get(&d1.home).and_then(|f| f.completed.get(&d1.key))
                else {
                    continue;
                };
                if w.group_of(d1.home) != group || *b1 != d1.binding || *t1 != term || *idx >= i1 {
                    continue;
                }
                if !runnable(d1.home, &d1.key, b1)
                    .iter()
                    .all(|s| channel(s) && s.seq > d2.seq)
                {
                    continue;
                }
                return Some(format!(
                    "home {here} made observations of publication at revisions {p1} and {p2} in \
                     a row (term {term}) while the attempt of key {k2}, which declares nothing \
                     (ready once queued, §2.5 'Service in order'), waited for the slot: its one \
                     delivery that could run it (seq {}) and every such delivery of key {} at \
                     home {} (from seq {}) came from caller {:?} on connection {}, whose records \
                     arrive in order (§6.5.4 'Records'), so it reached the leader first; key {}'s \
                     completion, at index {idx}, precedes the first observation (index {i1}), \
                     and the leader chose the second only once the first was committed and \
                     applied (§1.2 'Serialized admission'); key {k2} was decided only after the \
                     second. A ready attempt goes first (TESSERA v1.6 §2.3 L966 'Within two \
                     entries': the next entry is an observation \"unless its preceding \
                     state-dependent entry was one and other work waits for the slot\")",
                    d2.seq, d1.key, d1.home, d1.seq, d2.caller, d2.connection, d1.key
                ));
            }
        }
        None
    }

    /// `H(TCE(KEY))` of a key at the header's timeline and home (R0, R6).
    fn key_digest(&self, k: &Key) -> Option<Vec<u8>> {
        let hd = &self.h.header;
        tce::key(k, hd.timeline, hd.home).map(|t| sha384(&tce::encode(&t)).to_vec())
    }

    /// The earliest verified inclusion so far in a qualifying manifest that holds the entry at
    /// `index`: the anchor of a delay that runs from that entry's inclusion (§1.5 'Anchors').
    fn inclusion_of(&self, index: u64) -> Option<Inclusion> {
        self.inclusions.iter().find(|i| i.cut >= index).copied()
    }

    /// Why `T_retire` has not elapsed since the inclusion of the entry at `index`, if it has not:
    /// no inclusion holds it yet (a delay whose anchor has not committed has not begun), or the
    /// time credited since the anchor's baseline is below `T_retire` (§1.5 'A delay').
    fn retire_delay_unmet(&self, index: u64) -> Option<String> {
        let t = self.h.header.profile.retire_micros?;
        let Some(inc) = self.inclusion_of(index) else {
            return Some(format!(
                "no verified inclusion of the entry at index {index} in a qualifying manifest precedes it"
            ));
        };
        let span = self.credited - inc.baseline;
        (!passed(span, t)).then(|| {
            format!(
                "since the verified inclusion at index {} the ledger credits {span} µs of the timer, {} µs after the \
                 rate bound 1.01, below T_retire of {t} µs",
                inc.index,
                span * RATE_BOUND.1 / RATE_BOUND.0
            )
        })
    }

    /// One key of a retirement (§1.5 'Retirement'): (1) its completion is committed before it,
    /// (2) a verified checkpoint manifest includes the completion, (3) `T_retire` has elapsed
    /// since that verified inclusion, by the ledger, (4) the retirement names the key, by
    /// `H(TCE(KEY))`; and the disposition it records is the completion's (§1.4: `WasCommitted`
    /// or `WasRejected`).
    fn retirement(&mut self, seq: u64, e: &Entry, rk: &RetiredKey) {
        let s = Some(seq);
        let r = e.revision;
        let key = match &rk.key {
            Some(k) => {
                if self.key_digest(k).as_deref() != Some(rk.digest.as_slice()) {
                    let msg = format!(
                        "the retirement names key {k} with the digest {}, which is not H(TCE(KEY)) of that key (R0, R6)",
                        hex(&rk.digest)
                    );
                    self.reject(Check::Retirement, s, msg);
                }
                k.clone()
            }
            None => match self.digests.get(&rk.digest) {
                Some(k) => k.clone(),
                None => {
                    let msg = format!(
                        "a retirement of the key whose digest is {}, the digest of no key completed before it (§1.5, \
                         condition 1: the completion is committed and present at the home)",
                        hex(&rk.digest)
                    );
                    self.reject(Check::Retirement, s, msg);
                    return;
                }
            },
        };
        let Some(c) = self.completions.get(&key) else {
            let msg = format!(
                "a retirement of key {key}, which has no completion before it (§1.5, condition 1)"
            );
            self.reject(Check::Retirement, s, msg);
            return;
        };
        let (cindex, crev) = (c.index, c.revision);
        let truth = match c.outcome {
            Outcome::Committed { .. } => Retired::WasCommitted,
            Outcome::Rejected { .. } => Retired::WasRejected,
        };
        if let Some(first) = self.retired.get(&key) {
            let msg = format!(
                "key {key} retired at revision {first} and again at revision {r}: its completion is no longer \
                 present (§1.5, condition 1)"
            );
            self.reject(Check::Retirement, s, msg);
            return;
        }
        if rk.disposition != truth {
            let msg = format!(
                "the retirement records key {key} as {:?}, whose completion at revision {crev} is {truth:?} (§1.4, \
                 §1.5: the per-key evidence distinguishes retired-committed from retired-rejected)",
                rk.disposition
            );
            self.reject(Check::Disposition, s, msg);
        }
        if let Some(why) = self.retire_delay_unmet(cindex) {
            let msg = format!(
                "key {key}, completed at index {cindex}, retired at revision {r}: {why} (§1.5, conditions 2 and 3)"
            );
            self.reject(Check::Retirement, s, msg);
        }
        self.retired.insert(key, r);
    }

    /// A compaction (§1.5 'Compacting a closed session'): (1) the session's `SessionClose` is
    /// committed, (2) every completion under it is retired, (4) `T_retire` has elapsed since the
    /// verified inclusion of the `SessionClose` that first closed it; and the disposition is the
    /// one the home's admissions give. Condition 3 concerns merges (disabled, Appendix A), and
    /// condition 5 a restored home ([`Oracle::table_incomplete`]), which only version 13 has.
    fn compaction(&mut self, seq: u64, e: &Entry, session: u64, disposition: Disposition) {
        let s = Some(seq);
        let r = e.revision;
        match self.first_close(session) {
            None => {
                let msg =
                    format!("session {session} compacted before it was closed (§1.5, condition 1)");
                self.reject(Check::Compaction, s, msg);
            }
            Some((_, close_index)) => {
                if let Some(why) = self.retire_delay_unmet(close_index) {
                    let msg = format!(
                        "session {session}, first closed at index {close_index}, compacted at revision {r}: {why} (§1.5, \
                         condition 4)"
                    );
                    self.reject(Check::Compaction, s, msg);
                }
            }
        }
        if let Some(why) = self.table_incomplete(&[(session, session)]) {
            let msg = format!("session {session} compacted at revision {r}: {why}");
            self.reject(Check::Compaction, s, msg);
        }
        let mut unretired: Vec<String> = self
            .completions
            .keys()
            .filter(|k| k.session == session && !self.retired.contains_key(*k))
            .map(ToString::to_string)
            .collect();
        unretired.sort();
        if !unretired.is_empty() {
            let msg = format!(
                "session {session} compacted with completions not retired: {} (§1.5, condition 2)",
                unretired.join(", ")
            );
            self.reject(Check::Compaction, s, msg);
        }
        let truth = if self.admitted_below(session, r) {
            Disposition::HadAdmissions
        } else {
            Disposition::NoAdmissions
        };
        if disposition != truth {
            let msg = format!(
                "session {session} compacted as {disposition:?}, but it had {truth:?} at the home (§1.5)"
            );
            self.reject(Check::Disposition, s, msg);
        }
        self.compacted.entry(session).or_insert((r, truth));
    }

    /// Version 7: the closure of a certified range of sessions (RSC; §1.5 L865 to L867). It closes
    /// the sessions of the range that are not already closed or compacted ([`Oracle::first_close`]
    /// finds the first closure of each), and records the whole range as certified coverage, which
    /// changes no closure and starts or restarts no delay. A range that the coverage already holds
    /// therefore changes nothing: TESSERA v1.6 allows it ("Closing a certified range again, or a
    /// wider range that contains it, therefore restarts nothing", L866; condition 4: "A later
    /// `SessionClose` that covers the session again changes nothing"; §7.3 step 10, L2550: "Present
    /// the same certification again: nothing may change"), and the format says that the same
    /// range again is not committed: a note.
    fn close_range(&mut self, seq: u64, e: &Entry, (lo, hi): (u64, u64)) {
        let coverage: Vec<(u64, u64)> = self.range_closes.iter().map(|&(_, _, g)| g).collect();
        if covered(&coverage, lo, hi) {
            let at: Vec<u64> = self
                .range_closes
                .iter()
                .filter(|(_, _, (a, b))| *a <= hi && lo <= *b)
                .map(|&(r, _, _)| r)
                .collect();
            let msg = format!(
                "a closure of the sessions [{lo}, {hi}] at revision {}, which the certified \
                 coverage of the closures at revisions {at:?} already holds: it closes nothing \
                 and changes no delay, which §1.5 allows (L866: \"Closing a certified range \
                 again, or a wider range that contains it, therefore restarts nothing\"; §7.3 \
                 step 10, L2550), where the format says that the same range again is not \
                 committed",
                e.revision
            );
            self.note(Check::Closure, Some(seq), msg);
        }
        self.range_closes.push((e.revision, e.index, (lo, hi)));
    }

    /// Version 8: the compaction of a run of sessions to the retired range `[lo, hi]` (SRR;
    /// TESSERA v1.6 §1.5 L857 to L860, L868 to L870, 'Pinned sessions' L875 to L878). Its run is
    /// the sessions of the range that no earlier compaction retired, those the home never saw
    /// among them (L857: "those of its range that were not already retired when it commits";
    /// L869); the earlier compactions inside the range are absorbed and keep their records.
    /// Checked:
    ///
    /// - the range lies within the home's certified coverage, its `closeRange` entries before it,
    ///   together with the ranges retired before (the format; L875: no retired range may contain
    ///   a pinned session; L877: a session open at the authority pins "because no certified range
    ///   can contain it"; L2884's broken variant, a retired range "committed without the
    ///   authority's certification");
    /// - every session of the run is closed at the home, by its own `close` or under a
    ///   `closeRange` (condition 1; a session still open pins, L875);
    /// - every completion under a session of the run is retired (condition 2);
    /// - `T_retire` is credited since the verified inclusion of the closure that first closed each
    ///   session of the run (condition 4; L868: "each measured from verified inclusion of the
    ///   `SessionClose` that first covered that ID"), its own `close` where that came first;
    /// - `admitted` names exactly the sessions of the run under which a key was admitted at the
    ///   home (L851, L852, L857): none outside the run, so none of the range that an earlier
    ///   compaction retired (§7.3 step 12, L2552: the records of the ranges that absorbed B's
    ///   marker "do not hold B in their runs"), none without an admission, and none left out.
    ///
    /// A run that retires no session keeps no record (L857); the entry is still a retired range.
    /// Condition 3 is not in the format, as for a `compact`, and condition 5 is judged as for one.
    /// Version 13: a `fence` closes every session up to it, and stands among the closures and the
    /// coverage as a range from the lowest session: the identity authority closed them all as it
    /// recorded the fence (§6.4.3 step 2). A run that rests on that coverage alone is noted, since
    /// the format names the `closeRange` entries and nothing else.
    fn compact_range(&mut self, seq: u64, e: &Entry, (lo, hi): (u64, u64), admitted: &[u64]) {
        let s = Some(seq);
        let r = e.revision;
        let mut findings: Vec<(Check, String)> = Vec::new();
        // What earlier compactions retired: the ranges retired before (their runs and what they
        // absorbed) and the sessions compacted alone.
        let mut before: Vec<(u64, u64)> = self.range_compactions.iter().map(|c| c.range).collect();
        before.extend(self.compacted.keys().map(|&x| (x, x)));
        let run = less(&[(lo, hi)], &before);
        let mut closures = self.range_closes.clone();
        closures.extend(self.fences.iter().map(|&(rf, i, s)| (rf, i, (0, s))));
        closures.sort_by_key(|c| c.0);
        let mut certified: Vec<(u64, u64)> = self.range_closes.iter().map(|&(_, _, g)| g).collect();
        certified.extend(self.range_compactions.iter().map(|c| c.range));
        let named = less(&[(lo, hi)], &certified).is_empty();
        certified.extend(closures.iter().map(|&(_, _, g)| g));
        if !named && less(&[(lo, hi)], &certified).is_empty() {
            let msg = format!(
                "the retired range [{lo}, {hi}] at revision {r} lies outside the home's closeRange \
                 entries, in what its fence closed: taken as covered, since the identity authority \
                 closed every session up to a fence as it recorded it (§6.4.3 step 2)"
            );
            self.note(Check::Compaction, s, msg);
        }
        if let Some(why) = self.table_incomplete(&run) {
            findings.push((
                Check::Compaction,
                format!("the run of [{lo}, {hi}] compacted at revision {r}: {why}"),
            ));
        }
        if let Some(&(a, b)) = less(&[(lo, hi)], &certified).first() {
            findings.push((
                Check::Compaction,
                format!(
                    "the retired range [{lo}, {hi}] at revision {r} holds the sessions [{a}, {b}], \
                     outside the home's certified coverage (its closeRange entries) and the ranges \
                     retired before: a retired range is committed only on the identity \
                     authority's certification (§1.5 L865, L875; L877: a session still open at \
                     the authority pins, \"because no certified range can contain it\"; L2884: \
                     a retired range \"committed without the authority's certification\")"
                ),
            ));
        }
        // Conditions 1 and 4, by the closure that first closed each session of the run: the
        // first closeRange that holds it, unless its own close came first; its own close where
        // no range holds it.
        let mut rest = run.clone();
        for &(rc, ic, g) in &closures {
            let part = within(&rest, g);
            if part.is_empty() {
                continue;
            }
            rest = less(&rest, &[g]);
            let alone_before: BTreeSet<u64> = self
                .closed
                .iter()
                .filter(|&(&x, &(rv, _))| rv < rc && holds(&part, x))
                .map(|(&x, _)| x)
                .collect();
            if let Some(first) = first_outside(&part, &alone_before)
                && let Some(why) = self.retire_delay_unmet(ic)
            {
                findings.push((
                    Check::Compaction,
                    format!(
                        "session {first} of the run of [{lo}, {hi}], first closed by the range \
                         [{}, {}] at index {ic}, compacted at revision {r}: {why} (§1.5, \
                         condition 4; L868: \"each measured from verified inclusion of the \
                         SessionClose that first covered that ID\")",
                        g.0, g.1
                    ),
                ));
            }
        }
        let closed_alone: BTreeSet<u64> = self
            .closed
            .keys()
            .copied()
            .filter(|&x| holds(&rest, x))
            .collect();
        if let Some(open) = first_outside(&rest, &closed_alone) {
            findings.push((
                Check::Compaction,
                format!(
                    "session {open} of the run of [{lo}, {hi}] compacted at revision {r} while \
                     open at the home: no close of its own and no closeRange closed it (§1.5, \
                     condition 1; 'Pinned sessions', L875: a session still open pins, and \"no \
                     retired range may contain it\")"
                ),
            ));
        }
        let mut alone_first: Vec<(u64, u64)> = self
            .closed
            .iter()
            .filter(|&(&x, &c)| holds(&run, x) && self.first_close(x) == Some(c))
            .map(|(&x, &(_, i))| (x, i))
            .collect();
        alone_first.sort_unstable();
        for (x, i) in alone_first {
            if let Some(why) = self.retire_delay_unmet(i) {
                findings.push((
                    Check::Compaction,
                    format!(
                        "session {x} of the run of [{lo}, {hi}], first closed by its own close at \
                         index {i}, compacted at revision {r}: {why} (§1.5, condition 4)"
                    ),
                ));
            }
        }
        // Condition 2.
        let mut unretired: Vec<String> = self
            .completions
            .keys()
            .filter(|k| holds(&run, k.session) && !self.retired.contains_key(*k))
            .map(ToString::to_string)
            .collect();
        unretired.sort();
        if !unretired.is_empty() {
            findings.push((
                Check::Compaction,
                format!(
                    "the run of [{lo}, {hi}] compacted at revision {r} with completions not \
                     retired: {} (§1.5, condition 2)",
                    unretired.join(", ")
                ),
            ));
        }
        // The record's dispositions (§1.5 L851, L852, L857).
        let had: BTreeSet<u64> = self
            .completions
            .iter()
            .filter(|(k, c)| c.revision < r && holds(&run, k.session))
            .map(|(k, _)| k.session)
            .collect();
        for &x in admitted {
            let why = if !(lo..=hi).contains(&x) {
                format!("outside its range [{lo}, {hi}]")
            } else if !holds(&run, x) {
                let at = self.retired_at(x).map_or(0, |(rv, _)| rv);
                format!(
                    "which the compaction at revision {at} retired: the run leaves it out, and its \
                     disposition is read only from that compaction's record (§7.3 step 12, L2552)"
                )
            } else if !had.contains(&x) {
                "a session of its run under which no key was admitted at the home, which has \
                 NoAdmissions (L851)"
                    .to_string()
            } else {
                continue;
            };
            findings.push((
                Check::Disposition,
                format!(
                    "the retired range [{lo}, {hi}] at revision {r} names session {x} admitted, \
                     {why}: a record names the sessions of its run under which a key was \
                     admitted (§1.5 L857)"
                ),
            ));
        }
        for &x in had.iter().filter(|x| !admitted.contains(x)) {
            findings.push((
                Check::Disposition,
                format!(
                    "the retired range [{lo}, {hi}] at revision {r} leaves session {x} of its run \
                     out of \"admitted\", though a key was admitted under it at the home: it would \
                     read NoAdmissions, which proves that no key of it ran there (§1.5 L851, L852, \
                     L857)"
                ),
            ));
        }
        for (check, msg) in findings {
            self.reject(check, s, msg);
        }
        self.range_compactions.push(RangeCompaction {
            revision: r,
            range: (lo, hi),
            run,
            had,
        });
    }

    /// A tick of the ledger (§1.5 'Ticks', 'Credited time'): its leader takes its committed
    /// position as it proposes it, before the tick itself can be known committed, so the position
    /// is below the tick's index; one leader's timer cannot be set or stepped (Appendix A), and
    /// what it knows committed does not shrink, so within one term neither the readings nor the
    /// committed positions decrease in log order. A tick that follows a tick of its own term
    /// credits the difference of their readings; the first of a term credits nothing.
    fn tick(&mut self, seq: u64, e: &Entry, committed: u64, reading: u64) {
        let s = Some(seq);
        if committed >= e.index {
            let msg = format!(
                "a tick at index {} carries the committed position {committed}: its leader takes it as it proposes the \
                 tick, which is not then known committed (§1.5 'Ticks')",
                e.index
            );
            self.reject(Check::Ledger, s, msg);
        }
        if let Some(last) = self.last_tick
            && last.term == e.term
        {
            if reading < last.reading {
                let msg = format!(
                    "the reading {reading} after the reading {} of the tick at index {} of term {}: one leader's timer, \
                     which cannot be set or stepped (§1.5 'Ticks', Appendix A)",
                    last.reading, last.index, last.term
                );
                self.reject(Check::Ledger, s, msg);
            } else {
                self.credited += u128::from(reading - last.reading);
            }
            if committed < last.committed {
                let msg = format!(
                    "the committed position {committed} after {} of the tick at index {} of term {}: what its leader \
                     knows committed does not shrink (§1.5 'Ticks')",
                    last.committed, last.index, last.term
                );
                self.reject(Check::Ledger, s, msg);
            }
        }
        self.last_tick = Some(TickAt {
            term: e.term,
            index: e.index,
            committed,
            reading,
        });
    }

    /// A verified inclusion (§1.5): it names the checkpoint by its cut, the last index the
    /// checkpoint holds, whose cut entry is at the next index and precedes it; the leader records
    /// it only once the manifest qualifies, on at least two voters (Appendix A, 'Checkpoints');
    /// and it carries a tick, which is the anchor of the delays that run from the inclusion. Version
    /// 13: the state that a restored group began with is its first checkpoint, "its cut the
    /// position's index, and no `cut` entry tells of it" ([`Oracle::first_checkpoint`]).
    fn inclusion(
        &mut self,
        seq: u64,
        e: &Entry,
        cut: u64,
        holders: &[u64],
        committed: u64,
        reading: u64,
    ) {
        let s = Some(seq);
        let mut ok = true;
        if !self.own {
            // Inherited: the earlier lineage's oracle judged it, by that group's voters.
        } else if cut >= e.index {
            let msg = format!(
                "an inclusion at index {} of a checkpoint cut at {cut}, not below it",
                e.index
            );
            self.reject(Check::Checkpoint, s, msg);
            ok = false;
        } else if !self.cuts.contains(&(cut + 1)) && self.first_checkpoint() != Some(cut) {
            let msg = format!(
                "an inclusion of a checkpoint cut at {cut}, with no checkpoint cut entry at index {} before it",
                cut + 1
            );
            self.reject(Check::Checkpoint, s, msg);
            ok = false;
        }
        let distinct: BTreeSet<u64> = holders.iter().copied().collect();
        let voters = self.h.header.voters;
        if self.own
            && (distinct.len() != holders.len()
                || (distinct.len() as u64) < voters.min(2)
                || distinct.len() as u64 > voters)
        {
            let msg = format!(
                "an inclusion on the voters {holders:?} of {voters}: a manifest qualifies on verified copies on at least \
                 two voters, and the leader records an inclusion only once it qualifies (§1.5, Appendix A)"
            );
            self.reject(Check::Checkpoint, s, msg);
            ok = false;
        }
        self.tick(seq, e, committed, reading);
        if ok {
            self.inclusions.push(Inclusion {
                index: e.index,
                cut,
                baseline: self.credited,
            });
        }
    }

    /// A further range of the home's reservations (§1.1.1: reservations are monotone, disjoint,
    /// never withdrawn, moved or given out again). The format numbers them per kind from 2, the
    /// header's first range being 1; a repeat of a held number changes nothing and names the
    /// same range. In version 6 the number is the identity authority's, whose event the group's
    /// check matches ([`Authority::entry`]), and the log need not hold every range reserved to
    /// the home (the format's 'Events'), so a number may be passed over.
    fn reservation(
        &mut self,
        seq: u64,
        revision: u64,
        kind: RangeKind,
        number: u64,
        range: (u64, u64),
    ) {
        let s = Some(seq);
        let (held, numbers) = match kind {
            RangeKind::Oids => (&self.oid_ranges, &self.oid_numbers),
            RangeKind::EffectIds => (&self.effect_ranges, &self.effect_numbers),
        };
        let n = held.len() as u64;
        let name = kind_name(kind);
        let in_order = self.h.header.version < 6;
        let finding = if let Some(i) = numbers.iter().position(|&m| m == number) {
            let existing = held[i];
            (existing != range).then(|| {
                format!(
                    "reservation {number} of {name} as {range:?}, held as {existing:?}: a reservation is never withdrawn, \
                     shrunk, moved or given out again (§1.1.1)"
                )
            })
        } else if number == n + 1 || !in_order {
            let overlapping = held
                .iter()
                .position(|&(lo, hi)| range.0 <= hi && lo <= range.1);
            match overlapping {
                Some(m) => Some(format!(
                    "reservation {number} of {name}, {range:?}, overlaps reservation {}, {:?}: the identity authority \
                     reserves disjoint ranges (§1.1.1)",
                    numbers[m], held[m]
                )),
                None => {
                    match kind {
                        RangeKind::Oids => {
                            self.oid_ranges.push(range);
                            self.oid_numbers.push(number);
                            self.oid_ranges_from.push(revision);
                        }
                        RangeKind::EffectIds => {
                            self.effect_ranges.push(range);
                            self.effect_numbers.push(number);
                        }
                    }
                    None
                }
            }
        } else {
            Some(format!(
                "reservation {number} of {name} where {n} are held: the format numbers them 2, 3, … in order, the \
                 header's first range being 1"
            ))
        };
        if let Some(msg) = finding {
            self.reject(Check::Reservation, s, msg);
        }
    }

    /// Whether an allocation block's part of one kind lies inside the home's reservations held
    /// when it commits: the header's first range and those reserved before it (§1.1.1: a block
    /// takes the next unused part of the home's reservation; the authority records a reservation
    /// before the home allocates from it).
    fn block_reserved(&mut self, seq: u64, what: &str, part: Option<(u64, u64)>, kind: RangeKind) {
        let held = match kind {
            RangeKind::Oids => &self.oid_ranges,
            RangeKind::EffectIds => &self.effect_ranges,
        };
        if let Some((lo, hi)) = part
            && !covered(held, lo, hi)
        {
            let msg = format!(
                "a block's {what} [{lo}, {hi}] outside the home's reservations of {} held when it commits, {held:?} \
                 (§1.1.1: a block takes the next unused part of the home's reservation)",
                kind_name(kind)
            );
            self.reject(Check::Reservation, Some(seq), msg);
        }
    }

    fn publish(&mut self, seq: Option<u64>, oid: Oid, revision: u64) {
        if let Some(r) = self.published.get(&oid) {
            let msg = format!("OID {oid} published again, first at revision {r}");
            self.reject(Check::Allocation, seq, msg);
        } else {
            self.published.insert(oid, revision);
        }
    }

    /// Whether an ID was allocated from a block of `term` committed below `revision` (§1.1.1).
    fn in_own_block(&self, serial: u64, term: u64, revision: u64, effects: bool) -> bool {
        self.blocks[self.block_from..].iter().any(|b| {
            b.term == term
                && b.revision < revision
                && (if effects { b.effects } else { b.serials })
                    .is_some_and(|(lo, hi)| (lo..=hi).contains(&serial))
        })
    }

    /// A key admitted under a session that the home had compacted or closed.
    fn closed_to(&mut self, s: Option<u64>, key: &Key, r: u64) {
        if let Some((rr, _)) = self.retired_at(key.session) {
            // §1.5: "After compaction, every request bearing sessionId returns
            // SessionRetired(sessionId, disposition)"; a session of a retired range that the home
            // never saw is thereby retired at that home (L869).
            let msg = format!(
                "key {key} admitted at revision {r} under session {}, retired at revision {rr} \
                 (§1.5 'Compacting a closed session', L869)",
                key.session
            );
            self.reject(Check::Admission, s, msg);
        } else if let Some((rc, _)) = self.first_close(key.session) {
            let msg = format!(
                "key {key} admitted at revision {r} under session {}, closed at revision {rc} (§1.5)",
                key.session
            );
            self.reject(Check::Admission, s, msg);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn completion(
        &mut self,
        seq: u64,
        e: &Entry,
        key: &Key,
        binding: &Binding,
        recorded: &Outcome,
        published: &[Oid],
        changed: &[Oid],
        effects: &[EffectRecord],
        state: &State,
    ) -> State {
        let r = e.revision;
        let s = Some(seq);
        let spec = self.h.header.operations.clone();
        if let Some(c) = self.completions.get(key) {
            let msg = format!(
                "key {key} applied at revision {} and again at revision {r}",
                c.revision
            );
            self.reject(Check::DuplicateApplication, s, msg);
            if let Some(rr) = self.retired.get(key) {
                let msg = format!(
                    "key {key} completes again at revision {r} after its retirement at revision {rr}: a retired key is \
                     never executed as new (§1.5)"
                );
                self.reject(Check::Retirement, s, msg);
            }
            return state.clone();
        }
        // Version 13: what earlier lineages carried out, and whose session it is.
        match self.of_earlier_lineages(seq, key, r) {
            Some(true) => return state.clone(),
            Some(false) => {}
            None => self.closed_to(s, key, r),
        }
        if binding
            .receiver_timeline
            .is_some_and(|t| t != self.h.header.timeline)
        {
            let msg = "a binding whose live reference carries another timeline than its key's is malformed (§1.1.1)";
            self.reject(Check::Admission, s, msg.into());
        }
        let elsewhere = self.home_named_elsewhere(recorded);
        let shop2 = matches!(state, State::Shop2 { .. });
        let evaluated = self.evaluate_request(binding, state, r - 1, e.index, recorded);
        let (outcome, after) = match evaluated {
            RequestOutcome::Outcome(expected, after) => {
                if expected != *recorded
                    && (shop2 || !self.unpublished_where_published(s, binding, recorded))
                {
                    let msg = format!(
                        "the log records {} for key {key} at revision {r}; {spec} gives {} with {}",
                        describe(recorded),
                        describe(&expected),
                        describe_state(state)
                    );
                    self.reject(Check::Outcome, s, msg);
                }
                (expected, after)
            }
            RequestOutcome::RejectedAnyDetail(reason) => {
                let expected = match recorded {
                    Outcome::Rejected { reason: q, .. } if *q == reason => recorded.clone(),
                    _ => {
                        if !self.unpublished_where_published(s, binding, recorded) {
                            let msg = format!(
                                "the log records {} for key {key} at revision {r}; {spec} gives a rejection with reason \
                                 {reason}, its detail not fixed, with {}",
                                describe(recorded),
                                describe_state(state)
                            );
                            self.reject(Check::Outcome, s, msg);
                        }
                        Outcome::Rejected {
                            reason,
                            detail: Value::Nil,
                        }
                    }
                };
                (expected, state.clone())
            }
            RequestOutcome::Publishes { objects, result } => {
                let expected =
                    self.publication(s, r, key, binding, recorded, published, objects, result);
                (expected, state.clone())
            }
            RequestOutcome::Unpublished(x) => {
                let expected = match (recorded, elsewhere) {
                    // Version 3: a rejection naming another home rests on that home's log, which
                    // decides it; the oracle has no other outcome to put in its place.
                    (Outcome::Rejected { reason, detail }, Some(named)) => {
                        self.rejection_naming_another_home(
                            seq, e, key, binding, x, *reason, detail, named,
                        );
                        recorded.clone()
                    }
                    (Outcome::Rejected { reason, detail }, None) if matches!(reason, 10 | 11) => {
                        let start = self.first_runnable_invocation(key, binding);
                        let what = "the completion";
                        if self.unpublished_rejection(s, x, r, *reason, detail, what, start) {
                            recorded.clone()
                        } else {
                            self.expected_unpublished(x, r)
                        }
                    }
                    _ => {
                        let msg = format!(
                            "nothing is published under {x} at revision {}: the send is recorded \
                             as NotYetPublished or ObjectGone (§1.2, rule 5; §1.4), not as {}",
                            r - 1,
                            describe(recorded)
                        );
                        self.reject(Check::Outcome, s, msg);
                        self.expected_unpublished(x, r)
                    }
                };
                (expected, state.clone())
            }
            RequestOutcome::RejectedNamingNode(reason, n) => {
                match recorded {
                    Outcome::Rejected { reason: q, detail } if *q == reason => {
                        self.bind(seq, &n, detail, "the completion's detail");
                    }
                    _ => {
                        let msg = format!(
                            "the log records {} for key {key} at revision {r}; {spec} gives a \
                             rejection with reason {reason} naming {n}",
                            describe(recorded)
                        );
                        self.reject(Check::Outcome, s, msg);
                    }
                }
                (recorded.clone(), state.clone())
            }
            RequestOutcome::NamesNode(n, after) => {
                match recorded {
                    Outcome::Committed { result, effects } if effects.is_empty() => {
                        self.bind(seq, &n, result, "the completion's result");
                    }
                    _ => {
                        let msg = format!(
                            "the log records {} for key {key} at revision {r}; {spec} commits \
                             with a live reference to {n}",
                            describe(recorded)
                        );
                        self.reject(Check::Outcome, s, msg);
                    }
                }
                (recorded.clone(), after)
            }
            RequestOutcome::Graph { keep_root } => {
                self.graph_completion(s, r, key, binding, recorded, published, keep_root, state)
            }
            RequestOutcome::NewKept => self.new_kept(s, r, key, recorded, state),
            RequestOutcome::CommittedAnyResult(after) => {
                if !matches!(recorded, Outcome::Committed { effects, .. } if effects.is_empty()) {
                    let msg = format!(
                        "the log records {} for key {key} at revision {r}; {spec} commits with \
                         no instruction, its result left open",
                        describe(recorded)
                    );
                    self.reject(Check::Outcome, s, msg);
                }
                (recorded.clone(), after)
            }
            RequestOutcome::Open(why) => self.open_completion(s, binding, recorded, state, why),
            RequestOutcome::MustBeUnpublished(why) => {
                let msg = format!(
                    "the log records {} for key {key} at revision {r}; {why}, so staging found \
                     nothing published under its OID and the turn is rejected NotYetPublished or \
                     ObjectGone naming it (§1.1.4; §1.2 rules 4 and 5)",
                    describe(recorded)
                );
                self.reject(Check::Outcome, s, msg);
                (recorded.clone(), state.clone())
            }
            RequestOutcome::Unsupported(why) => {
                self.reject(Check::Unsupported, s, why);
                (recorded.clone(), state.clone())
            }
        };
        if shop2
            && matches!(recorded, Outcome::Committed { .. })
            && shop2::ALLOCATE_NOTHING.contains(&binding.selector.as_str())
            && !published.is_empty()
        {
            let msg = format!(
                "key {key} at revision {r} publishes {} object(s); {spec}'s {} reads and \
                 publishes nothing",
                published.len(),
                binding.selector
            );
            self.reject(Check::Outcome, s, msg);
        }
        if matches!(recorded, Outcome::Committed { .. }) {
            self.changes(s, r, key, binding, published, changed);
        }
        match recorded {
            Outcome::Rejected { .. } => {
                if !published.is_empty() || !changed.is_empty() || !effects.is_empty() {
                    let msg = "a rejection that publishes, changes or enqueues (§1.4: it installs no tentative write)";
                    self.reject(Check::Outcome, s, msg.into());
                }
            }
            Outcome::Committed {
                effects: instructions,
                ..
            } => {
                let shape_ok = effects.len() == instructions.len()
                    && effects
                        .iter()
                        .zip(instructions)
                        .enumerate()
                        .all(|(i, (e, ins))| e.ordinal == i as u64 + 1 && e.instruction == *ins);
                if !shape_ok {
                    let msg = "the completion's effects are not its outcome's instructions, ordinals from 1 in order";
                    self.reject(Check::Outbox, s, msg.into());
                }
            }
        }
        if let Outcome::Committed {
            effects: expected_effects,
            ..
        } = &outcome
            && let Outcome::Committed {
                effects: recorded_effects,
                ..
            } = recorded
            && expected_effects.len() != recorded_effects.len()
        {
            let msg = format!(
                "{} instructions recorded where {spec} gives {}",
                recorded_effects.len(),
                expected_effects.len()
            );
            self.reject(Check::Outbox, s, msg);
        }
        for eff in effects {
            if let Some(first) = self.effect_ids.insert(eff.effect_id, r) {
                let msg = format!(
                    "effect ID {} allocated twice, first at revision {first}",
                    eff.effect_id
                );
                self.reject(Check::Allocation, s, msg);
            }
            if !self.in_own_block(eff.effect_id.serial(), e.term, r, true) {
                let msg = format!(
                    "effect ID {} (serial {}) from no block of term {} committed before revision {r} (§1.1.1)",
                    eff.effect_id,
                    eff.effect_id.serial(),
                    e.term
                );
                self.reject(Check::Allocation, s, msg);
            }
        }
        for oid in published {
            if !self.in_own_block(oid.serial(), e.term, r, false) {
                let msg = format!(
                    "OID {oid} published from no block of term {} committed before revision {r} (§1.1.1)",
                    e.term
                );
                self.reject(Check::Allocation, s, msg);
            }
            self.publish(s, *oid, r);
        }
        if let Outcome::Committed { effects: ins, .. } = &outcome {
            self.outbox.extend(ins.iter().map(|i| (r, i.clone())));
        }
        if let Some(d) = self.key_digest(key) {
            self.digests.insert(d, key.clone());
        }
        self.completions.insert(
            key.clone(),
            Completion {
                seq,
                index: e.index,
                revision: r,
                binding: binding.clone(),
                outcome,
                effects: effects.to_vec(),
                late: None,
            },
        );
        after
    }

    /// The format's name of an entry's type in this history: version 5 types an observation of
    /// publication `publicationObservation` (TESSERA v1.6 L918).
    fn type_name(&self, r: &Record) -> &'static str {
        match r {
            Record::StrictObservation(Observation::Publication) if self.h.header.version >= 5 => {
                "publicationObservation"
            }
            _ => record_type(r),
        }
    }

    /// Version 5 (TM5's slice 5q): a completion's dependency set, its `dependencies` (TESSERA
    /// v1.6 §1.3 L582: "each published object of the turn's own home that it read, tested, or
    /// stored into, counted once, which its entry records with the version that it read"; §2.1
    /// L923: a mutation completion records its dependencies, which are its dependency set,
    /// expected versions and changes; L583: a rejection bears them as a commit does). Checked:
    ///
    /// - each object once, in the order of the OIDs' bytes (the format), and no more than
    ///   Appendix A's 10,000 objects (L3332; a turn past it is refused, nothing recorded);
    /// - each a published object of the home in the state the evaluation read, the prefix before
    ///   the completion's revision: not one the completion publishes, nor an object of another
    ///   home ("An object staged from another home is not in it"), nor an OID under which nothing
    ///   is published there yet;
    /// - every object of `changed` among them, since the evaluation stored into it;
    /// - its version the one the home's prefix gave the object: the version an earlier completion
    ///   read of it, where no completion between them (the earlier one included) changed it
    ///   (§2.1 L925: an unexpected version mismatch is a consistency fault). The format records
    ///   no version at a publication, so a first read is not compared;
    /// - what the operation specification reads or tests, where the receiver is the home's root:
    ///   a published object of the home in every outcome of a request that reads the home's own
    ///   state (`stock-1`'s count, `shop-1`'s items, `shop-2`'s kept) or, committed, stores into
    ///   it; and `shop-2`'s argument `x`, a published object of the home at the serialization
    ///   point, where the request reads it (a shelf of a publication, or the kept shelf) or tests
    ///   its flag (`isImmutable:`, and `testIfMarked:` once something is kept). Which object holds
    ///   the count, the items or what is kept the format leaves open, so only that one is named.
    fn dependency_set(
        &mut self,
        seq: u64,
        e: &Entry,
        c: &Completed,
        deps: &[Dependency],
        before: &State,
    ) {
        let r = e.revision;
        let key = c.key;
        let home = self.h.header.home;
        let mut findings: Vec<String> = Vec::new();
        for w in deps.windows(2) {
            if w[0].oid == w[1].oid {
                findings.push(format!(
                    "the dependencies of key {key} at revision {r} name {} twice: the dependency \
                     set counts each object once (§1.3 L582; the format)",
                    w[1].oid
                ));
            } else if w[0].oid > w[1].oid {
                findings.push(format!(
                    "the dependencies of key {key} at revision {r} name {} after {}: the format \
                     writes them in the order of their OIDs' bytes",
                    w[1].oid, w[0].oid
                ));
            }
        }
        if deps.len() > DEPENDENCY_SET {
            findings.push(format!(
                "key {key} at revision {r} records a dependency set of {} objects, past \
                 Appendix A's bound of {DEPENDENCY_SET} (L3332): the turn is refused with \
                 LimitExceeded(dependencySet) and nothing is recorded (§1.3)",
                deps.len()
            ));
        }
        for d in deps {
            let x = d.oid;
            if self.published_at(&x, r - 1) {
                continue;
            }
            let other_range = self
                .facts
                .and_then(|w| range_of(w, &x))
                .map(|(h, _)| h)
                .filter(|h| *h != home);
            let why = if c.published.contains(&x) {
                "an object the completion publishes: what the evaluation published is not in its \
                 dependency set (the format; §1.3 L582: a published object that it read, tested \
                 or stored into)"
                    .to_string()
            } else if let Some(other) = self.foreign.get(&x).copied().or(other_range) {
                format!(
                    "an object of home {other}: the dependency set holds objects of the turn's own \
                     home, and \"an object staged from another home is not in it\" (§1.3 L582)"
                )
            } else if let Some(p) = self.published.get(&x) {
                format!(
                    "published at revision {p} of the home, after the state the evaluation read \
                     (through revision {}): the dependency set holds published objects (§1.3 \
                     L582)",
                    r - 1
                )
            } else {
                format!(
                    "nothing is published under it at the home through revision {}: the \
                     dependency set holds published objects of the home (§1.3 L582)",
                    r - 1
                )
            };
            findings.push(format!(
                "dependency {x} of key {key} at revision {r}: {why}"
            ));
        }
        for x in c.changed {
            if !deps.iter().any(|d| d.oid == *x) {
                findings.push(format!(
                    "key {key} at revision {r} changes {x}, which its dependencies do not name: \
                     an object that the evaluation stored into is in its dependency set, with \
                     the version it read (§1.3 L582, §2.1 L923; the format: \"Every object of \
                     changed is in it\")"
                ));
            }
        }
        for d in deps {
            if let Some((v, at)) = self.versions_read.get(&d.oid)
                && *v != d.version
            {
                findings.push(format!(
                    "dependency {} of key {key} at revision {r} names version {}; the completion \
                     at revision {at} read version {} of it, and no completion between them \
                     changed it: the version of an object is the one the home's prefix gave it \
                     (the format; §2.1 L923, L925: an unexpected version mismatch is a \
                     consistency fault)",
                    d.oid,
                    hex(&d.version),
                    hex(v)
                ));
            }
            self.versions_read.insert(d.oid, (d.version, r));
        }
        for x in c.changed {
            self.versions_read.remove(x);
        }
        let (reads, required) = self.required_dependencies(c, before, r);
        if let Some(what) = reads
            && deps.is_empty()
        {
            findings.push(format!(
                "key {key} at revision {r} records no dependency; {}'s {} {what}, held by a \
                 published object of the home's own, which is in the dependency set (§1.3 L582)",
                self.h.header.operations, c.binding.selector
            ));
        }
        for (x, what) in required {
            if !deps.iter().any(|d| d.oid == x) {
                findings.push(format!(
                    "key {key} at revision {r}: {}'s {} {what} {x}, a published object of the \
                     home's own at the serialization point, which its dependencies do not name \
                     (§1.3 L582: each published object of the turn's own home that it read, \
                     tested or stored into)",
                    self.h.header.operations, c.binding.selector
                ));
            }
        }
        for msg in findings {
            self.reject(Check::Dependencies, Some(seq), msg);
        }
    }

    /// What the operation specification lets the oracle require of a completion's dependency
    /// set ([`Self::dependency_set`]): why it is not empty, where the request reads or stores into
    /// the home's own state; and the objects it must name, each with why.
    fn required_dependencies(
        &self,
        c: &Completed,
        before: &State,
        r: u64,
    ) -> (Option<&'static str>, Vec<(Oid, &'static str)>) {
        let b = c.binding;
        if self.root != Some(b.receiver) {
            return (None, Vec::new());
        }
        let selector = b.selector.as_str();
        let committed = matches!(c.recorded, Outcome::Committed { .. });
        let spec = self.h.header.operations.as_str();
        let reads = match spec {
            "stock-1" if STOCK_READS.contains(&selector) => Some("reads the count"),
            "shop-1" | "shop-2" if SHOP_READS.contains(&selector) => Some("reads the items"),
            "shop-2" if selector == COUNT_OF && self.h.header.version >= 12 => {
                Some("reads the items")
            }
            "shop-2" if KEPT_READS.contains(&selector) => Some("reads what is kept"),
            "shop-2" if committed && KEPT_STORES.contains(&selector) => {
                Some("stores into what is kept")
            }
            _ => None,
        };
        let mut required = Vec::new();
        if spec == "shop-2"
            && let Some(Value::Ref { oid, .. }) = b.args.first()
            && self.published_at(oid, r - 1)
        {
            let shelf = self
                .facts
                .is_some_and(|w| w.roots.contains_key(oid) || w.by_oid.contains_key(oid));
            let something_kept = matches!(
                before,
                State::Shop2 { kept, .. } if !matches!(kept, Kept::Nil | Kept::Unknown)
            );
            // Version 6's republish: sends publishDeeplyImmutable to `x`, which tests its flag
            // (§1.2 rule 2: a turn "tests the object when it ... sends publishDeeplyImmutable to
            // it").
            if shelf && X_READS.contains(&selector) {
                required.push((*oid, "reads"));
            } else if matches!(selector, "isImmutable:" | "republish:")
                || (selector == "testIfMarked:" && something_kept)
            {
                required.push((*oid, "tests the flag of"));
            }
        }
        (reads, required)
    }

    /// `NotYetPublished` or `ObjectGone` recorded for a receiver the prefix shows published, if it
    /// is: reported as a fact the committed prefix contradicts (§1.1.1, L2162).
    fn unpublished_where_published(
        &mut self,
        s: Option<u64>,
        binding: &Binding,
        recorded: &Outcome,
    ) -> bool {
        let Outcome::Rejected {
            reason: reason @ (10 | 11),
            ..
        } = recorded
        else {
            return false;
        };
        let name = if *reason == 10 {
            "NotYetPublished"
        } else {
            "ObjectGone"
        };
        let msg = format!(
            "{name} for the receiver {}, which the prefix shows published at revision {} (§1.1.1, L2162)",
            binding.receiver,
            self.published
                .get(&binding.receiver)
                .copied()
                .unwrap_or_default()
        );
        self.reject(Check::Spent, s, msg);
        true
    }

    /// Version 12: what a committed request of the home's root publishes and changes, where the
    /// format says it of an operation the version gives or restates: `countOf:` ("nothing changes")
    /// and `enqueueMany:` ("the rest of the state does not change") publish and change nothing,
    /// `publishPriceList:of:` changes nothing ("the state does not change"), and `keepItems:`
    /// "changes the home's root, which holds the list". How many objects the last two publish is
    /// [`Oracle::publication`]'s.
    fn changes(
        &mut self,
        s: Option<u64>,
        r: u64,
        key: &Key,
        binding: &Binding,
        published: &[Oid],
        changed: &[Oid],
    ) {
        let hd = &self.h.header;
        let root = binding.receiver;
        if hd.version < 12 || self.root != Some(root) {
            return;
        }
        let shop2 = hd.operations == "shop-2";
        let selector = binding.selector.as_str();
        let mut findings = Vec::new();
        match selector {
            COUNT_OF | ENQUEUE_MANY | PRICE_LIST
                if shop2 || (selector == PRICE_LIST && hd.operations == "shop-1") =>
            {
                if selector != PRICE_LIST && !published.is_empty() {
                    findings.push(format!(
                        "key {key} at revision {r} publishes {} object(s); shop-2's {selector} \
                         publishes nothing (the format, version 12)",
                        published.len()
                    ));
                }
                if !changed.is_empty() {
                    findings.push(format!(
                        "key {key} at revision {r} changes {} object(s) of the home; {}'s \
                         {selector} changes none (the format, version 12)",
                        changed.len(),
                        hd.operations
                    ));
                }
            }
            KEEP_ITEMS if shop2 && !changed.contains(&root) => findings.push(format!(
                "key {key} at revision {r} does not change the home's root {root}; shop-2's \
                 {selector} stores the new list there (the format, version 12)"
            )),
            _ => {}
        }
        for msg in findings {
            self.reject(Check::Outcome, s, msg);
        }
    }

    /// A completion of a request that publishes `objects` new objects and changes no state that a
    /// later request reads (`shop-1`'s `publishNew:count:` and `publishPriceList:of:`, and
    /// `shop-2`'s `keepItems:`): it commits with no instruction,
    /// publishes exactly that many, and answers `result`, or without one a live reference to the
    /// one object it publishes, in the home's timeline, under an OID that no earlier transition
    /// published and that lies inside the home's reservations held when it commits (§1.1.1). The
    /// outcome returned is the one the specification gives, with the OID the completion publishes.
    #[allow(clippy::too_many_arguments)]
    fn publication(
        &mut self,
        s: Option<u64>,
        r: u64,
        key: &Key,
        binding: &Binding,
        recorded: &Outcome,
        published: &[Oid],
        objects: usize,
        result: Option<Value>,
    ) -> Outcome {
        let hd = &self.h.header;
        let (spec, timeline, version) = (hd.operations.clone(), hd.timeline, hd.version);
        let op = binding.selector.clone();
        let mut findings: Vec<String> = Vec::new();
        if published.len() != objects {
            findings.push(format!(
                "key {key} at revision {r} publishes {} object(s); {spec}'s {op} publishes {objects} new one(s)",
                published.len()
            ));
        }
        let truth = match (&result, published) {
            (Some(v), _) => v.clone(),
            (None, [one]) => Value::Ref {
                oid: *one,
                timeline,
            },
            (None, _) => match recorded {
                Outcome::Committed { result, .. } => result.clone(),
                Outcome::Rejected { .. } => Value::Nil,
            },
        };
        match (recorded, &result) {
            (Outcome::Rejected { .. }, _) => findings.push(format!(
                "the log records {} for key {key} at revision {r}; {spec}'s {op} always commits",
                describe(recorded)
            )),
            (Outcome::Committed { result: got, .. }, Some(want)) => {
                if got != want {
                    findings.push(format!(
                        "the log records the result {got} for key {key} at revision {r}; {spec}'s {op} gives {want}"
                    ));
                }
            }
            (
                Outcome::Committed {
                    result: Value::Ref { oid, timeline: t },
                    ..
                },
                None,
            ) => {
                if *t != timeline {
                    findings.push(format!(
                        "the result of key {key} is a live reference of timeline {t}, not the home's timeline {timeline} \
                         (§1.1.1)"
                    ));
                }
                if !published.contains(oid) {
                    findings.push(format!(
                        "the result of key {key} names OID {oid}, which its transition does not publish: {spec}'s {op} \
                         answers a reference to the object it publishes"
                    ));
                }
                if let Some(first) = self.published.get(oid) {
                    findings.push(format!(
                        "the result of key {key} names OID {oid}, published by the transition of revision {first}: \
                         {spec}'s {op} publishes its object under a fresh OID (§1.1.1)"
                    ));
                }
                let serial = oid.serial();
                if version >= 2 && !covered(&self.oid_ranges, serial, serial) {
                    findings.push(format!(
                        "the result of key {key} names OID {oid} (serial {serial}), outside the home's reservations of \
                         OIDs held when its transition commits, {:?} (§1.1.1)",
                        self.oid_ranges
                    ));
                }
            }
            (Outcome::Committed { result: got, .. }, None) => findings.push(format!(
                "the log records the result {got} for key {key} at revision {r}; {spec}'s {op} answers a live reference \
                 to the object it publishes"
            )),
        }
        for msg in findings {
            self.reject(Check::Outcome, s, msg);
        }
        Outcome::Committed {
            result: truth,
            effects: Vec::new(),
        }
    }

    /// Whether the operation allocates nothing, so that it is never refused with
    /// `AllocationExhausted` (§1.1.1, §2.5): `stock-1`'s `replenish:` and
    /// `sellOneThenChangeMindFor:`, and `shop-1`'s `bytesOfSize:`. `shop-1`'s `stock:count:` may
    /// publish an object of the map's representation for a new label, which `shop-1` leaves open.
    fn allocates_nothing(&self, b: &Binding) -> bool {
        match self.h.header.initial {
            Initial::Count(_) => matches!(
                b.selector.as_str(),
                "replenish:" | "sellOneThenChangeMindFor:"
            ),
            Initial::Items(_) if self.h.header.operations == "shop-2" => {
                b.selector == "bytesOfSize:"
                    || shop2::ALLOCATE_NOTHING.contains(&b.selector.as_str())
                    // Version 12: `countOf:` "allocates nothing"; `enqueueMany: n` takes `n`
                    // effect IDs and no OID.
                    || (self.h.header.version >= 12
                        && (b.selector == COUNT_OF
                            || (b.selector == ENQUEUE_MANY && b.args == [Value::Int(0)])))
            }
            Initial::Items(_) => b.selector == "bytesOfSize:",
            Initial::Unknown | Initial::Inherited => false,
        }
    }

    /// Whether the request enqueues an instruction where its evaluation reads `state`: `Some` as
    /// the operation specification says it (a `stock-1` sale, the block form among them, while the
    /// count is 1 or more, version 9's `replenish: n reorderingBelow: t` while the count plus `n`
    /// is below `t`, and version 10's two sales in one request while the count is 2 or more; a
    /// `shop-1` or `shop-2` shipment of `n` of a label held `n` times or more, and version 12's
    /// `enqueueMany: n` of `shop-2` where `n` is 1 or more; every other request never), `None`
    /// where the oracle cannot say (such a request sent to an object other than the root, or with
    /// other arguments).
    fn may_enqueue(&self, b: &Binding, state: &State) -> Option<bool> {
        let selector = b.selector.as_str();
        let effectful = match self.h.header.operations.as_str() {
            "stock-1" => {
                matches!(selector, "sellOneFor:" | "<block>")
                    || (selector == REORDERING && self.h.header.version >= 9)
                    || (selector == TWO_SALES && self.h.header.version >= 10)
            }
            "shop-2" if selector == ENQUEUE_MANY => self.h.header.version >= 12,
            "shop-1" | "shop-2" => selector == "ship:of:",
            _ => return None,
        };
        if !effectful {
            return Some(false);
        }
        if Some(b.receiver) != self.root {
            return None;
        }
        match (state, b.args.as_slice()) {
            (State::Shop2 { .. }, [Value::Int(n)]) if selector == ENQUEUE_MANY => {
                (0..=MOST_EFFECTS).contains(n).then_some(*n >= 1)
            }
            (State::Stock(count), [_]) if selector == "sellOneFor:" => Some(*count >= 1),
            (State::Stock(count), [.., _]) if selector == "<block>" => Some(*count >= 1),
            (State::Stock(count), [_, _]) if selector == TWO_SALES => Some(*count >= 2),
            (State::Stock(count), [Value::Int(n), Value::Int(t)])
                if selector == REORDERING && *n >= 0 =>
            {
                Some(count + n < *t)
            }
            (
                State::Shop(items) | State::Shop2 { items, .. },
                [Value::Int(n), Value::Str(label)],
            ) if *n >= 0 => Some(items.get(label).is_some_and(|held| held >= n)),
            _ => None,
        }
    }

    /// Version 9: a request refused `OutboxBacklogExceeded` (§2.4 L1033: "The leader MUST refuse
    /// an effect-producing mutation with `NotAdmitted(id, attemptId, OutboxBacklogExceeded)` once
    /// its evaluation shows that the items its transition adds do not fit what is left of the
    /// quota"; L1034: "Non-effectful mutations ... MUST remain eligible"; §7.3 item 3, "a mutation
    /// whose turn enqueues an effect only on a condition that it finds false"). Its evaluation
    /// read the home's state after the entries seen committed before its invocation, or a later
    /// one, up to the log's end (the format writes an entry once it is known committed, so its
    /// `seq` bounds its commit from above only). Rejected:
    ///
    /// - a request that enqueues nothing in any of those states ([`Oracle::may_enqueue`]);
    /// - a refusal while the group's outbox held no item from the group's last entry seen
    ///   committed before the invocation on: every item of every home of the group (§2.4: "When
    ///   a home or group reaches its outbox quota") enqueued in its log was compacted by then.
    ///   The header carries no quota and no item's size, so this is all of the quota that the
    ///   history lets the oracle judge: an empty outbox leaves the whole quota, which holds any
    ///   request's items under Appendix A (32 MiB per home and 256 MiB per group; an outbox
    ///   record at most 256 KiB per request). A proposal of another home of the group that held
    ///   quota and was then excluded from the log is not in the history, and is taken to be none.
    fn outbox_refusal(&mut self, rseq: u64, invoke: u64, b: &Binding) {
        let s = Some(rseq);
        let spec = self.h.header.operations.clone();
        let from = self.log.iter().filter(|(seq, _)| *seq < invoke).count();
        let never =
            (from..self.states.len()).all(|k| self.may_enqueue(b, &self.states[k]) == Some(false));
        if never {
            let msg = format!(
                "NotAdmitted({OUTBOX_REFUSAL}) for {} with {} argument(s), which enqueues no \
                 instruction in {spec} at any state from the last entry seen committed before \
                 its invocation to the log's end: the refusal is for an effect-producing \
                 mutation whose evaluation shows that its items do not fit (§2.4 L1033), and a \
                 non-effectful one, or one that enqueues only on a condition it finds false, \
                 remains eligible (L1034; §7.3 item 3)",
                b.selector,
                b.args.len()
            );
            self.reject(Check::NotAdmitted, s, msg);
        }
        if let Some(w) = self.facts
            && !w.outbox.held_after(self.group, invoke)
        {
            let msg = format!(
                "NotAdmitted({OUTBOX_REFUSAL}) while no home of the group held an outbox item \
                 from the group's last entry seen committed before the invocation on: what is \
                 left of the quota is all of it, which holds any request's items under Appendix \
                 A (32 MiB per home, 256 MiB per group; an outbox record of at most 256 KiB per \
                 request), and the header carries no other quota (§2.4 L1033, §1.5)"
            );
            self.reject(Check::NotAdmitted, s, msg);
        }
    }

    /// The operation specification for a keyed request, against `state`, the state after revision
    /// `prior`. A receiver that is not published at the home is `Unpublished`, unless another
    /// home of the group publishes it (a send to another home's object, §1.1.4, is Phase 0b's)
    /// and the recorded outcome is not a rejection naming another home (`elsewhere`), which that
    /// home's log decides (§1.2 rule 5), nor one naming the receiver at this home, which the
    /// home's state and the ranges reserved decide (TESSERA v1.6 §1.2 rule 5 'The decision').
    fn evaluate_request(
        &self,
        b: &Binding,
        state: &State,
        prior: u64,
        index: u64,
        recorded: &Outcome,
    ) -> RequestOutcome {
        let claim = match recorded {
            Outcome::Rejected { reason, detail } => self.claim_any(*reason, detail),
            Outcome::Committed { .. } => None,
        };
        if !self.published_at(&b.receiver, prior) {
            let claimed = claim.is_some_and(|(o, _)| o == b.receiver);
            if self.home_named_elsewhere(recorded).is_none()
                && !claimed
                && let Some(why) = self.of_another_home(&b.receiver)
            {
                return RequestOutcome::Unsupported(why);
            }
            return RequestOutcome::Unpublished(b.receiver);
        }
        if Some(b.receiver) != self.root {
            return RequestOutcome::Unsupported(format!(
                "{} defines no object {} beside its root",
                self.h.header.operations, b.receiver
            ));
        }
        match state {
            State::Stock(count) => Self::stock_request(b, *count, self.h.header.version),
            State::Shop(items) => Self::shop_request(b, items, self.h.header.version),
            State::Shop2 { items, kept } => {
                let turn = Turn {
                    declared: b.declared.as_deref().unwrap_or(&[]),
                    prior,
                    index: Some(index),
                    claim,
                    query: false,
                };
                self.shop2_request(b, items, kept, &turn)
            }
        }
    }

    /// The object and the home that a recorded `NotYetPublished` or `ObjectGone` names, where the
    /// home is another (version 3): what staging found, which that home's log decides.
    fn claim_of(&self, reason: u32, detail: &Value) -> Option<(Oid, u64)> {
        self.claim_any(reason, detail)
            .filter(|(_, home)| *home != self.h.header.home)
    }

    /// The object and the home, this one or another, that a recorded `NotYetPublished` or
    /// `ObjectGone` names (version 3): what staging found at another home, or what the home's
    /// state, or a lookup at the identity authority that found the OID in no reserved range,
    /// decided at this one (TESSERA v1.6 §1.2 rule 5 'The decision').
    fn claim_any(&self, reason: u32, detail: &Value) -> Option<(Oid, u64)> {
        self.facts?;
        if self.h.header.version < 3 {
            return None;
        }
        shop2::claim(reason, detail)
    }

    /// `stock-1` for a keyed request, with the count `count`, in a history of `version`: from
    /// version 9 also `replenish: n reorderingBelow: t`, which adds `n` and then, only while the
    /// count is below `t`, enqueues `[#shipOrder, 'reorder']` (the format; §7.3 L2507, "a mutation
    /// whose turn enqueues an effect only on a condition that it finds false"); from version 10
    /// also `sellOneFor: a andOneFor: b`, sold out below a count of 2 with `sellOneFor:`'s failure
    /// and nothing changed, otherwise the count less 2 and `[#shipOrder, a]` and `[#shipOrder, b]`
    /// enqueued in that order, ordinals 1 and 2 (the format; §7.6 L2674).
    fn stock_request(b: &Binding, count: i128, version: u64) -> RequestOutcome {
        let sale = |order: &Value| {
            if count < 1 {
                RequestOutcome::Outcome(
                    Outcome::Rejected {
                        reason: 1,
                        detail: sold_out(),
                    },
                    State::Stock(count),
                )
            } else {
                RequestOutcome::Outcome(
                    Outcome::Committed {
                        result: Value::Int(count - 1),
                        effects: vec![ship(order)],
                    },
                    State::Stock(count - 1),
                )
            }
        };
        match (b.selector.as_str(), b.args.as_slice()) {
            ("replenish:", [Value::Int(n)]) if *n >= 0 => RequestOutcome::Outcome(
                Outcome::Committed {
                    result: Value::Int(count + n),
                    effects: Vec::new(),
                },
                State::Stock(count + n),
            ),
            ("sellOneFor:", [order]) => sale(order),
            ("<block>", [.., order]) => sale(order),
            (TWO_SALES, [a, b]) if version >= 10 => {
                if count < 2 {
                    RequestOutcome::Outcome(
                        Outcome::Rejected {
                            reason: 1,
                            detail: sold_out(),
                        },
                        State::Stock(count),
                    )
                } else {
                    RequestOutcome::Outcome(
                        Outcome::Committed {
                            result: Value::Int(count - 2),
                            effects: vec![ship(a), ship(b)],
                        },
                        State::Stock(count - 2),
                    )
                }
            }
            (REORDERING, [Value::Int(n), Value::Int(t)]) if version >= 9 && *n >= 0 => {
                let after = count + n;
                let effects = if after < *t {
                    vec![ship(&Value::Str("reorder".into()))]
                } else {
                    Vec::new()
                };
                RequestOutcome::Outcome(
                    Outcome::Committed {
                        result: Value::Int(after),
                        effects,
                    },
                    State::Stock(after),
                )
            }
            ("sellOneThenChangeMindFor:", [_]) => RequestOutcome::Outcome(
                Outcome::Rejected {
                    reason: 1,
                    detail: changed_mind(),
                },
                State::Stock(count),
            ),
            (sel, args) => {
                RequestOutcome::Unsupported(unsupported("stock-1", "request", sel, args))
            }
        }
    }

    /// Version 3: why a send to `oid` is outside what the oracle decides, where another home of the
    /// group published it: a send to an object of another home is §1.1.4's, Phase 0b's.
    fn of_another_home(&self, oid: &Oid) -> Option<String> {
        self.foreign.get(oid).map(|home| {
            format!(
                "a send to {oid}, an object of home {home}: what a send to another home's object \
                 gives (§1.1.4) is Phase 0b's, which the oracle does not decide"
            )
        })
    }

    /// `shop-1` for a keyed request, with the counts `items`: `stock: label count: n` adds `n` to
    /// the label's count (an absent label from 0) and answers the count afterwards; `ship: n of:
    /// label` is rejected with reason 1 for an absent label (its detail not fixed) or a count below
    /// `n` (detail `not enough <label>`), and otherwise takes `n`, enqueues `[#ship, label, n]` and
    /// answers its ordinal, 1; `publishNew: label count: n` publishes one new object and answers a
    /// live reference to it; `publishPriceList: c of: s` publishes `c` new objects, from version 12
    /// `c + 1` (the list and its `c` entries), and answers `c`; `bytesOfSize: n` answers `n` zero
    /// bytes. Only `stock:count:` and `ship:of:` change the state.
    fn shop_request(b: &Binding, items: &BTreeMap<String, i128>, version: u64) -> RequestOutcome {
        let state = || State::Shop(items.clone());
        let with = |label: &str, count: i128| {
            let mut next = items.clone();
            next.insert(label.to_string(), count);
            State::Shop(next)
        };
        match (b.selector.as_str(), b.args.as_slice()) {
            ("stock:count:", [Value::Str(label), Value::Int(n)]) if *n >= 0 => {
                let after = items.get(label).copied().unwrap_or(0) + n;
                RequestOutcome::Outcome(
                    Outcome::Committed {
                        result: Value::Int(after),
                        effects: Vec::new(),
                    },
                    with(label, after),
                )
            }
            ("ship:of:", [Value::Int(n), Value::Str(label)]) if *n >= 0 => match items.get(label) {
                None => RequestOutcome::RejectedAnyDetail(1),
                Some(held) if held < n => RequestOutcome::Outcome(
                    Outcome::Rejected {
                        reason: 1,
                        detail: not_enough(label),
                    },
                    state(),
                ),
                Some(held) => RequestOutcome::Outcome(
                    Outcome::Committed {
                        result: Value::Int(1),
                        effects: vec![shipment(label, *n)],
                    },
                    with(label, held - n),
                ),
            },
            ("publishNew:count:", [Value::Str(_), Value::Int(_)]) => RequestOutcome::Publishes {
                objects: 1,
                result: None,
            },
            (PRICE_LIST, [Value::Int(c), Value::Int(size)])
                if *c >= 0 && *size >= 0 && usize::try_from(*c).is_ok_and(|c| c < usize::MAX) =>
            {
                RequestOutcome::Publishes {
                    objects: *c as usize + usize::from(version >= 12),
                    result: Some(Value::Int(*c)),
                }
            }
            ("bytesOfSize:", [Value::Int(n)]) if (0..=LARGEST_BYTES).contains(n) => {
                RequestOutcome::Outcome(
                    Outcome::Committed {
                        result: Value::Bytes(vec![0; *n as usize]),
                        effects: Vec::new(),
                    },
                    state(),
                )
            }
            (sel, args) => RequestOutcome::Unsupported(unsupported("shop-1", "request", sel, args)),
        }
    }

    /// The operation specification for a strict query at the position `p` of its observation or
    /// `NoOp`, against the state before the entry at `p`; a stale read at revision `r` is
    /// evaluated so at `r + 1`.
    ///
    /// A stale read (`stale`) declares nothing and stages nothing (§2.3 'Only its home'); a strict
    /// query's recorded failure may say what staging found (`claim`, `shop-2`).
    fn evaluate_query(
        &self,
        q: &Query,
        p: u64,
        stale: bool,
        claim: Option<(Oid, u64)>,
    ) -> QueryOutcome {
        let Some(state) = self.state_before(p) else {
            return QueryOutcome::Unsupported(format!("revision {p} is outside the committed log"));
        };
        if !self.published_at(&q.receiver, p - 1) {
            if !claim.is_some_and(|(o, _)| o == q.receiver)
                && let Some(why) = self.of_another_home(&q.receiver)
            {
                return QueryOutcome::Unsupported(why);
            }
            return QueryOutcome::Unpublished(q.receiver);
        }
        if Some(q.receiver) != self.root {
            if matches!(state, State::Shop2 { .. })
                && q.selector == "isDeeplyImmutable"
                && q.args.is_empty()
            {
                return self.flag_query(&q.receiver);
            }
            return QueryOutcome::Unsupported(format!(
                "{} defines no object {} beside its root",
                self.h.header.operations, q.receiver
            ));
        }
        match state {
            State::Stock(count) => Self::stock_query(q, *count, self.h.header.version),
            State::Shop(items) => Self::shop_query(q, items, self.h.header.version),
            State::Shop2 { items, kept } => {
                let turn = Turn {
                    declared: if stale {
                        &[]
                    } else {
                        q.declared.as_deref().unwrap_or(&[])
                    },
                    prior: p - 1,
                    index: if stale {
                        None
                    } else {
                        self.entry_at(p).map(|e| e.index)
                    },
                    claim,
                    query: true,
                };
                self.shop2_query(q, items, kept, &turn)
            }
        }
    }

    /// `shop-1` for a strict query: `countOf: label` answers the label's count and fails for an
    /// absent label (its answer not fixed); a request that would store fails where its evaluation
    /// fails before storing, and stops with `MutationRequiresRequest` otherwise (§2.3). A price
    /// list of no entry publishes an object, the list, from version 12 on.
    fn shop_query(q: &Query, items: &BTreeMap<String, i128>, version: u64) -> QueryOutcome {
        match (q.selector.as_str(), q.args.as_slice()) {
            ("countOf:", [Value::Str(label)]) => match items.get(label) {
                Some(n) => QueryOutcome::Read(Value::Int(*n)),
                None => QueryOutcome::FailsAnyDetail,
            },
            ("stock:count:", [Value::Str(_), Value::Int(n)]) if *n >= 0 => {
                QueryOutcome::MutationRequiresRequest
            }
            ("ship:of:", [Value::Int(n), Value::Str(label)]) if *n >= 0 => match items.get(label) {
                None => QueryOutcome::FailsAnyDetail,
                Some(held) if held < n => QueryOutcome::Fails {
                    reason: 1,
                    detail: not_enough(label),
                },
                Some(_) => QueryOutcome::MutationRequiresRequest,
            },
            ("publishNew:count:", [Value::Str(_), Value::Int(_)]) => {
                QueryOutcome::MutationRequiresRequest
            }
            (PRICE_LIST, [Value::Int(c), Value::Int(size)])
                if *c >= i128::from(version < 12) && *size >= 0 =>
            {
                QueryOutcome::MutationRequiresRequest
            }
            (sel, args) => QueryOutcome::Unsupported(unsupported("shop-1", "query", sel, args)),
        }
    }

    /// `stock-1` for a strict query, with the count `count`, in a history of `version`. A sale
    /// sent as a query fails as its request is rejected, sold out, and otherwise would store
    /// (§2.3); so do version 10's two sales in one request, below a count of 2.
    fn stock_query(q: &Query, count: i128, version: u64) -> QueryOutcome {
        match (q.selector.as_str(), q.args.as_slice()) {
            ("count", []) => QueryOutcome::Read(Value::Int(count)),
            ("replenish:", [_]) => QueryOutcome::MutationRequiresRequest,
            (REORDERING, [_, _]) if version >= 9 => QueryOutcome::MutationRequiresRequest,
            (TWO_SALES, [_, _]) if version >= 10 && count < 2 => QueryOutcome::Fails {
                reason: 1,
                detail: sold_out(),
            },
            (TWO_SALES, [_, _]) if version >= 10 => QueryOutcome::MutationRequiresRequest,
            ("sellOneFor:", [_]) if count < 1 => QueryOutcome::Fails {
                reason: 1,
                detail: sold_out(),
            },
            ("sellOneFor:", [_]) => QueryOutcome::MutationRequiresRequest,
            ("sellOneThenChangeMindFor:", [_]) => QueryOutcome::Fails {
                reason: 1,
                detail: changed_mind(),
            },
            (sel, args) => QueryOutcome::Unsupported(unsupported("stock-1", "query", sel, args)),
        }
    }

    /// The rejection a send to an unpublished `oid` gets in an entry at revision `r`, naming `r`.
    fn expected_unpublished(&self, oid: Oid, r: u64) -> Outcome {
        let spent = self.spent_at(&oid, r).unwrap_or(false);
        Outcome::Rejected {
            reason: if spent { 11 } else { 10 },
            detail: self.unpublished_detail(oid, r),
        }
    }

    fn unpublished_detail(&self, oid: Oid, position: u64) -> Value {
        Value::Array(vec![
            Value::Ref {
                oid,
                timeline: self.h.header.timeline,
            },
            Value::Int(i128::from(self.h.header.home)),
            Value::Int(i128::from(position)),
        ])
    }

    /// Why `NotYetPublished` or `ObjectGone` at an entry of revision `r`, naming the home itself,
    /// is wrong, if it is: its detail names the OID qualified by the timeline, the home, and the
    /// position of the fact, which is the home's state at the serialization point (§1.2, rule 5),
    /// the revision before the entry or the entry's own; the prefix through that position decides
    /// spent (§1.1.1, L2162). From version 3 an OID of no range that the state there holds is in
    /// none of the home's blocks, so it is `NotYetPublished`, and it is not of a range that the
    /// history shows reserved to another home before `start`, the first invocation of a delivery
    /// that could run the key (TESSERA v1.6 §1.2 rule 5 'An OID that no home holds';
    /// [`Self::own_range_error`]).
    fn unpublished_error(
        &self,
        oid: Oid,
        r: u64,
        reason: u32,
        detail: &Value,
        start: Option<u64>,
    ) -> Option<(Check, String)> {
        let Value::Array(items) = detail else {
            return Some((
                Check::Outcome,
                format!("the detail {detail} is not [reference, home, position] (R7)"),
            ));
        };
        let position = match items.as_slice() {
            [
                Value::Ref { oid: o, timeline },
                Value::Int(home),
                Value::Int(p),
            ] if *o == oid
                && *timeline == self.h.header.timeline
                && *home == i128::from(self.h.header.home) =>
            {
                *p
            }
            _ => {
                let expected = self.unpublished_detail(oid, r);
                return Some((
                    Check::Outcome,
                    format!("the detail {detail} does not name {expected}'s object and home (R7)"),
                ));
            }
        };
        if position != i128::from(r) && position != i128::from(r) - 1 {
            return Some((
                Check::Spent,
                format!(
                    "the fact names revision {position}; for the home's own OID it is the state at the serialization \
                     point, revision {} or {r}",
                    r - 1
                ),
            ));
        }
        let p = position as u64;
        if self.published_at(&oid, p) {
            return Some((
                Check::Spent,
                format!(
                    "OID {oid} is published at revision {p}, where the rejection says nothing is"
                ),
            ));
        }
        if let Some(found) = self.own_range_error(oid, p, start) {
            return Some(found);
        }
        if home_of(&oid) == self.h.header.home
            && self
                .past
                .is_some_and(|past| past.earlier.open(oid.serial(), p))
        {
            return None;
        }
        match (reason, self.spent_at(&oid, p)) {
            (_, None) => Some((
                Check::Spent,
                format!("revision {p} is outside the committed log"),
            )),
            (11, Some(false)) => Some((
                Check::Spent,
                format!(
                    "ObjectGone for OID {oid}, which the prefix through revision {p} does not show spent (§1.1.1)"
                ),
            )),
            (10, Some(true)) => Some((
                Check::Spent,
                format!(
                    "NotYetPublished for OID {oid}, which the prefix through revision {p} shows spent (§1.1.1)"
                ),
            )),
            _ => None,
        }
    }

    /// Version 3 (TESSERA v1.6 §1.2 rule 5 'An OID that no home holds'): why a `NotYetPublished`
    /// or `ObjectGone` naming the turn's own home for `oid`, at the revision `position` of its
    /// state at the serialization point, is wrong where that state holds no range containing the
    /// OID, if it is. The leader learns the home of a declared OID from the range reservation
    /// record, which it may cache (§1.1.2), and the ranges of its own home from its state; where
    /// neither holds one, from a lookup at the identity authority made after the attempt's staging
    /// began. Only "an answer that finds the OID in no reserved range" decides it at the turn's
    /// own home ('The decision'). So the OID must not lie in a range of another home that the
    /// identity authority had reserved before the key's first delivery that could run it was
    /// invoked (`start`), as an entry of that home seen committed before then shows: its
    /// `rangeReservation`, or a block from it (§1.1.1: the authority records a reservation
    /// before the home allocates from it, and a reservation is never withdrawn). A range that no
    /// entry shows so early may have been reserved after the lookup, and is not judged. In
    /// version 6 the identity authority's `reservation` event shows when it was reserved, whether
    /// or not that home's log holds the range.
    fn own_range_error(
        &self,
        oid: Oid,
        position: u64,
        start: Option<u64>,
    ) -> Option<(Check, String)> {
        if self.h.header.version < 3 || self.holds_range(&oid, position) {
            return None;
        }
        let here = self.h.header.home;
        let w = self.facts?;
        let (home, range) = range_of(w, &oid)?;
        let (shown, start) = (range.shown?, start?);
        if home == here || shown >= start {
            return None;
        }
        let evidence = if range.event.is_some() {
            format!("its reservation event is at seq {shown}")
        } else {
            format!(
                "home {home}'s entry seen committed at seq {shown} holds that range or allocates \
                 from it (§1.1.1)"
            )
        };
        Some((
            Check::Range,
            format!(
                "it names the turn's own home {here} for OID {oid}, of range {} [{}, {}] of home \
                 {home}, which the identity authority had reserved before the key's first \
                 delivery that could run it was invoked (seq {start}): {evidence}. The \
                 leader finds the OID's home from the range reservation record or a lookup made \
                 after the attempt's staging began, so the rejection names home {home} and rests \
                 on its observation of publication; only an OID in no range reserved to any home \
                 is decided at the turn's own home (§1.2 rule 5 'An OID that no home holds', 'The \
                 decision'; §1.1.2)",
                range.number, range.lo, range.hi
            ),
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn unpublished_rejection(
        &mut self,
        seq: Option<u64>,
        oid: Oid,
        r: u64,
        reason: u32,
        detail: &Value,
        what: &str,
        start: Option<u64>,
    ) -> bool {
        match self.unpublished_error(oid, r, reason, detail, start) {
            None => true,
            Some((check, msg)) => {
                self.reject(check, seq, format!("{what}: {msg}"));
                false
            }
        }
    }

    /// Version 3: the home that a recorded `NotYetPublished` or `ObjectGone` names in its detail
    /// (R7: `[qualified reference, homeId, position]`), where it is not this home. A rejection
    /// naming this home keeps the rule of the home's own state at the serialization point.
    fn home_named_elsewhere(&self, recorded: &Outcome) -> Option<i128> {
        self.facts?;
        match recorded {
            Outcome::Rejected {
                reason: 10 | 11,
                detail: Value::Array(items),
            } => match items.as_slice() {
                [_, Value::Int(home), _] if *home != i128::from(self.h.header.home) => Some(*home),
                _ => None,
            },
            _ => None,
        }
    }

    /// The earliest invocation of a delivery that could have run `key` presenting `binding`: a
    /// request presenting it, not refused.
    fn first_runnable_invocation(&self, key: &Key, binding: &Binding) -> Option<u64> {
        self.deliveries
            .iter()
            .filter(|d| match &d.op {
                Op::Request { key: k, binding: b } => k == key && b == binding && !d.refused(),
                _ => false,
            })
            .map(|d| d.seq)
            .min()
    }

    /// Version 3 (TM5's slice 5e2): `NotYetPublished` or `ObjectGone` recorded at this home for
    /// the send to `x` (the binding's receiver, or in `shop-2` an object the turn reaches), its
    /// detail naming another home `B` (`named`) and a position `p`, which [`Self::foreign_claim`]
    /// decides from `B`'s log.
    #[allow(clippy::too_many_arguments)]
    fn rejection_naming_another_home(
        &mut self,
        seq: u64,
        e: &Entry,
        key: &Key,
        binding: &Binding,
        x: Oid,
        reason: u32,
        detail: &Value,
        named: i128,
    ) {
        let start = self.first_runnable_invocation(key, binding);
        let declared = binding.declared.as_deref().unwrap_or(&[]);
        let what = format!("the completion of key {key} at seq {seq}");
        let decided = Some(self.decision_seen(key, seq));
        let found = self.foreign_claim(
            x,
            reason,
            detail,
            named,
            declared,
            Some(e.index),
            start,
            decided,
            &what,
        );
        for (check, at, msg) in found {
            self.reject(check, at.or(Some(seq)), msg);
        }
    }

    /// Version 6: the `seq` of the reply that records the decision of `key`, completed at the
    /// entry of `seq`: the first reply to a delivery of the key answered `Committed` or
    /// `Rejected`, and where none was received, the completion's own entry, which also follows the
    /// decision (the format's 'OIDs and reservations': "an OID is of the home a reservation with a
    /// smaller `seq` than the reply that records a decision about it reserved it to").
    fn decision_seen(&self, key: &Key, seq: u64) -> u64 {
        self.deliveries
            .iter()
            .filter(|d| d.key().is_some_and(|(k, _, _)| k == key))
            .filter_map(|d| match &d.reply {
                Some((s, Response::Committed { .. } | Response::Rejected { .. })) => Some(*s),
                _ => None,
            })
            .min()
            .unwrap_or(seq)
    }

    /// Why a `NotYetPublished` or `ObjectGone` (`reason`) for `x`, its detail naming another home
    /// `B` (`named`) and a position `p`, is wrong, if it is; each finding with its `seq` where it
    /// is not the rejection's or failure's own. Such an answer rests on an observation of
    /// publication at `B` (§1.2 rule 5 'By an observation of publication at its home'; §2.3),
    /// whose answers are in no entry, and `B`'s log decides it, since "a checker that holds the
    /// log finds the same answers from the revision" (§2.3 'What it records'), whatever group
    /// holds it (version 4, the format's 'Several groups'). It holds where: the detail names `x`
    /// in the turn's timeline (R7); the request declares `x` (`declared`: rule 5 stages the fact
    /// only for an OID that the request declares, and a send to an undeclared cross-home object
    /// is `UndeclaredRead`, rule 7); `B` is a home of the history, whose log the oracle holds;
    /// `x` lies in a range reserved to `B` ([`range_of`]: TESSERA v1.6 §1.2 rule 5, the decision
    /// names `B` "only where the OID lies in a range reserved to it"), the header's first or one
    /// that a `rangeReservation` of `B` shows wherever it stands in `B`'s log, since the identity
    /// authority records a reservation before `B`'s state holds it, and may have before the
    /// lookup that named `B` (§1.1.1), and in version 6 one that a `reservation` event made
    /// before `decided`, the reply that records the decision (the format's 'OIDs and
    /// reservations': the lookup that names `B` is answered before the evaluation); `B`'s
    /// entry at revision `p` is an observation of publication, committed before the turn's entry
    /// (at `index`) where the two homes share a group's log, and seen committed after a delivery
    /// that could have run the key was invoked (at `start`: its request is sent after the
    /// attempt's staging began); nothing is published under `x` in `B`'s state through `p`; and
    /// the reason is 11 exactly where the prefix of `B` through `p` shows `x` spent (§1.1.1,
    /// L2162). An OID spent there is never published at `B` afterwards (§1.1.1 'Spent OIDs',
    /// L2281).
    #[allow(clippy::too_many_arguments)]
    fn foreign_claim(
        &self,
        x: Oid,
        reason: u32,
        detail: &Value,
        named: i128,
        declared: &[Declared],
        index: Option<u64>,
        start: Option<u64>,
        decided: Option<u64>,
        what: &str,
    ) -> Vec<(Check, Option<u64>, String)> {
        let mut out = Vec::new();
        let Some(w) = self.facts else {
            return out;
        };
        let timeline = self.h.header.timeline;
        let name = if reason == 10 {
            "NotYetPublished"
        } else {
            "ObjectGone"
        };
        let position = match detail {
            Value::Array(items) => match items.as_slice() {
                [Value::Ref { oid, timeline: t }, _, Value::Int(p)]
                    if *oid == x && *t == timeline =>
                {
                    u64::try_from(*p).ok()
                }
                _ => None,
            },
            _ => None,
        };
        let (Some(p), Ok(home)) = (position, u64::try_from(named)) else {
            let msg = format!(
                "{what}: {name}'s detail {detail} is not [{x} in timeline {timeline}, its home, a \
                 revision of that home] (R7)"
            );
            out.push((Check::Outcome, None, msg));
            return out;
        };
        let is_declared = declared
            .iter()
            .any(|d| d.oid == x && d.timeline == timeline && d.revision.is_none());
        if !is_declared {
            let msg = format!(
                "{what}: {name} for OID {x} of home {home}, which the request does not declare: a \
                 turn that sends to a cross-home object its request does not declare is recorded \
                 Rejected(UndeclaredRead), naming it (§1.2 rule 7), and the fact that nothing is \
                 published is staged only for an OID the request declares (rule 5)"
            );
            out.push((Check::Outcome, None, msg));
            return out;
        }
        let Some(there) = w.homes.get(&home) else {
            let msg = format!(
                "{what}: {name} names home {home}, which the header does not list: the fact rests \
                 on that home's log (§1.2 rule 5, §2.3), which the history does not hold"
            );
            out.push((Check::Unsupported, None, msg));
            return out;
        };
        if range_before(w, &x, decided).is_none_or(|(of, _)| of != home) {
            let ranges: Vec<String> = reserved_to(w, home)
                .iter()
                .map(|r| format!("{} [{}, {}]", r.number, r.lo, r.hi))
                .collect();
            // Version 6: reserved to `B`, but by an event after the decision's reply.
            if let (Some(d), Some(_)) = (decided, &w.authority)
                && let Some((of, r)) = range_of(w, &x)
                && of == home
                && let Some(at) = r.event
            {
                let msg = format!(
                    "{what}: {name} names home {home} for OID {x}, of its reservation {} [{}, {}], \
                     which the identity authority's event at seq {} made after the reply that \
                     records the decision (seq {d}): an OID is of the home that a reservation with \
                     a smaller seq than that reply reserved it to (the format's 'OIDs and \
                     reservations'), and the lookup that names a home is answered before the \
                     evaluation that uses it (§1.2 rule 5 'The lookup', 'Looked up at once')",
                    r.number, r.lo, r.hi, at
                );
                out.push((Check::Range, None, msg));
                return out;
            }
            let shown = if w.authority.is_some() {
                "the header's first and the identity authority's reservation events"
            } else {
                "the header's first and its rangeReservations"
            };
            let msg = format!(
                "{what}: {name} names home {home} for OID {x} (upper half {}, serial {}), which \
                 lies in no range reserved to that home that the history shows ({}; {shown}, as \
                 serials of home {home}): the rejection names \
                 the home whose reserved range holds the OID, which the range reservation record \
                 resolves, and an OID in no range reserved to any home is decided as \
                 NotYetPublished naming the turn's own home (TESSERA v1.6 §1.1.2; §1.2 rule 5 'An \
                 OID that no home holds', 'The decision')",
                home_of(&x),
                x.serial(),
                ranges.join(", ")
            );
            out.push((Check::Range, None, msg));
            return out;
        }
        let Some(at) = there.entries.get(&p).copied() else {
            let msg = format!(
                "{what}: {name} names revision {p} of home {home}, which its log does not hold: \
                 the position is the revision of an observation of publication there (§1.2 rule \
                 5)"
            );
            out.push((Check::Observed, None, msg));
            return out;
        };
        if !at.publication {
            let msg = format!(
                "{what}: {name} names revision {p} of home {home}, whose entry there (index {}) \
                 is a {}, not an observation of publication: a rejection that names another home \
                 rests on the answer of an observation of publication at it, and names that \
                 observation's revision (§1.2 rule 5, §2.3)",
                at.index, at.record
            );
            out.push((Check::Observed, None, msg));
            return out;
        }
        // The order of two groups' entries says nothing (the format, 'Several groups').
        if let Some(i) = index
            && w.group_of(home) == self.group
            && at.index >= i
        {
            let msg = format!(
                "{what}, at index {i}, rests on home {home}'s observation of publication at index \
                 {}, which follows it in the log: the leader holds the observation's answers \
                 until its entry is applied (§2.3 'What it records'), and the turn that uses one \
                 is evaluated after (§1.2 rule 5)",
                at.index
            );
            out.push((Check::Observed, None, msg));
        }
        if let Some(start) = start
            && start > at.seq
        {
            let msg = format!(
                "{what} rests on home {home}'s observation of publication at revision {p}, seen \
                 committed at seq {}, before any delivery that could run it was invoked (the \
                 first at seq {start}): its request is sent after the attempt's staging began, \
                 and an observation answers no request received after its evaluation (§1.2 rule \
                 5; §2.3 'Coalesced')",
                at.seq
            );
            out.push((Check::Observed, None, msg));
        }
        let later = match there.published.get(&x) {
            Some(&(q, _)) if q <= p => {
                let msg = format!(
                    "{what}: {name} for OID {x}, which home {home} published at revision {q}, at \
                     or before the observation's revision {p}, where the rejection says nothing \
                     is published (§1.1.1, L2162)"
                );
                out.push((Check::Spent, None, msg));
                return out;
            }
            Some(&(q, pseq)) => Some((q, pseq)),
            None => None,
        };
        let spent = in_earlier_block(&there.blocks, x.serial(), p, at.term)
            || there.earlier.spent(x.serial(), p);
        let wrong = match (reason, spent) {
            _ if there.earlier.open(x.serial(), p) => None,
            (11, false) => Some("does not show it spent: it lies in no block of a term before"),
            (10, true) => Some("shows it spent: it lies in a block of a term before"),
            _ => None,
        };
        if let Some(why) = wrong {
            let msg = format!(
                "{what}: {name} for OID {x}, under which nothing is published at home {home} \
                 through revision {p}; the prefix through it {why} term {}, the term of the \
                 observation (§1.1.1 'Spent OIDs', L2162)",
                at.term
            );
            out.push((Check::Spent, None, msg));
        }
        if let (true, Some((q, pseq))) = (spent, later) {
            let msg = format!(
                "OID {x}, which {what} found spent at home {home} at revision {p}, published there \
                 at revision {q}: if nothing is published under an OID at a position where it is \
                 spent, nothing ever will be (§1.1.1 'Spent OIDs'; §7.2 L2281)"
            );
            out.push((Check::NeverPublished, Some(pseq), msg));
        }
        out
    }

    // ----- logged observations ----------------------------------------------------------------

    fn observations(&mut self) {
        let log = self.log.clone();
        for (seq, e) in log {
            // Version 13: inherited, and judged where it was logged.
            if seq == 0 {
                continue;
            }
            let r = e.revision;
            match &e.record {
                Record::StrictObservation(Observation::Status { key, answer }) => {
                    if self.observed_across_lineages(seq, key, r, answer.0) {
                        continue;
                    }
                    let status = self.status_at(key, r);
                    if !status.codes().contains(&answer.0) {
                        let msg = format!(
                            "a status observation of key {key} at revision {r} logs answer {}, where the status is {} (R8; the port's edition MT-1 for 8 and 9)",
                            answer.0,
                            status.name()
                        );
                        self.reject(Check::Observation, Some(seq), msg);
                    }
                }
                Record::StrictObservation(Observation::Read { query, result }) => {
                    let invoked = self.deliveries.iter().find_map(|d| match &d.op {
                        Op::Query(q) if self.names(query, q) => Some(q.clone()),
                        _ => None,
                    });
                    let query = match (query, invoked) {
                        (QueryRef::Query(q), _) => q.clone(),
                        (QueryRef::Digest(_), Some(q)) => q,
                        (QueryRef::Digest(d), None) => {
                            let msg = format!(
                                "a read observation at revision {r} of the query {}, which no delivery invoked",
                                hex(d)
                            );
                            self.reject(Check::Observation, Some(seq), msg);
                            continue;
                        }
                    };
                    match self.evaluate_query(&query, r, false, None) {
                        QueryOutcome::Read(v) if v == *result => {}
                        QueryOutcome::ReadsNode(n) => {
                            self.bind(seq, &n, result, "the read observation");
                        }
                        QueryOutcome::Open(why) => {
                            let msg = format!("the read taken as logged: it rests on {why}");
                            self.note(Check::Observation, Some(seq), msg);
                        }
                        QueryOutcome::Unsupported(why) => {
                            self.reject(Check::Unsupported, Some(seq), why)
                        }
                        other => {
                            let msg = format!(
                                "a read observation at revision {r} logs {result}; {} gives {other:?}",
                                self.h.header.operations
                            );
                            self.reject(Check::Observation, Some(seq), msg);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // ----- responses --------------------------------------------------------------------------

    /// The positions where `key`'s status satisfies `want`: its status observations, and its
    /// completion's own revision where `at_completion`.
    fn positions(&self, key: &Key, at_completion: bool, want: impl Fn(Status) -> bool) -> Vec<u64> {
        let mut out: BTreeSet<u64> = BTreeSet::new();
        if at_completion && let Some(c) = self.completions.get(key) {
            out.insert(c.revision);
        }
        for &p in self.status_obs.get(key).map(Vec::as_slice).unwrap_or(&[]) {
            if want(self.status_at(key, p)) {
                out.insert(p);
            }
        }
        out.into_iter().collect()
    }

    fn responses(&mut self) {
        let mut items: Vec<Item> = Vec::new();
        let mut receipts: HashMap<Key, Vec<(u64, Vec<u8>)>> = HashMap::new();
        let mut retired_sessions: HashMap<u64, Vec<(u64, u64, Option<Disposition>)>> =
            HashMap::new();
        let mut lineages: Vec<(u64, u64)> = Vec::new();
        for i in 0..self.deliveries.len() {
            let d = &self.deliveries[i];
            let Some((rseq, resp)) = d.reply.clone() else {
                continue;
            };
            if self.across_lineages(i) {
                continue;
            }
            let d = &self.deliveries[i];
            let s = Some(rseq);
            let invoke = d.seq;
            let requester = d.caller.clone();
            let mut standing = false;
            let candidates: Option<(Vec<u64>, String)> = match d.op.clone() {
                Op::Request { key, binding } | Op::Lookup { key, binding } => {
                    let lookup = matches!(d.op, Op::Lookup { .. });
                    match &resp {
                        Response::Committed { receipt, .. }
                        | Response::Rejected { receipt, .. } => {
                            receipts
                                .entry(key.clone())
                                .or_default()
                                .push((rseq, receipt.clone()));
                            self.completed_response(rseq, &key, &binding, &resp)
                        }
                        Response::RequestIdConflict => match self.completions.get(&key) {
                            None => {
                                let msg = format!(
                                    "RequestIdConflict for key {key}, which has no completion"
                                );
                                self.reject(Check::Unexplained, s, msg);
                                None
                            }
                            Some(c) if c.binding == binding => {
                                let msg = format!(
                                    "RequestIdConflict for key {key} presenting the binding that ran (§1.4)"
                                );
                                self.reject(Check::Binding, s, msg);
                                None
                            }
                            Some(_) => Some((
                                self.positions(&key, true, |st| {
                                    matches!(st, Status::Completed { .. })
                                }),
                                format!("RequestIdConflict for key {key}"),
                            )),
                        },
                        Response::Unrecorded { revision } => {
                            let r = *revision;
                            if !lookup {
                                let msg = format!(
                                    "a mutating attempt of key {key} answered Unrecorded (§1.4)"
                                );
                                self.reject(Check::Unrecorded, s, msg);
                                None
                            } else if !self.status_obs.get(&key).is_some_and(|v| v.contains(&r)) {
                                let msg = format!(
                                    "Unrecorded names revision {r}, where the log holds no status observation of key {key}"
                                );
                                self.reject(Check::Unrecorded, s, msg);
                                None
                            } else {
                                let st = self.status_at(&key, r);
                                if st == Status::Unrecorded {
                                    Some((vec![r], format!("Unrecorded({r}) for key {key}")))
                                } else {
                                    let msg = format!(
                                        "Unrecorded at revision {r}, where key {key} is {} (§1.4's order)",
                                        st.name()
                                    );
                                    self.reject(Self::misplaced(st), s, msg);
                                    None
                                }
                            }
                        }
                        Response::ClosedSession => {
                            let p = self.positions(&key, false, |st| st == Status::ClosedSession);
                            if p.is_empty() {
                                let end = self.last_revision().unwrap_or_default() + 1;
                                let st = self.status_at(&key, end);
                                let why = if let Some(c) = self.completions.get(&key) {
                                    format!("key {key} has a completion at revision {}", c.revision)
                                } else if st == Status::Incomplete {
                                    format!(
                                        "its session {} is at or below the home's fence, the table \
                                         is not complete for it, and no proof of non-admission of \
                                         the key is committed (§1.4 rule 4)",
                                        key.session
                                    )
                                } else if self.first_close(key.session).is_none() {
                                    format!("session {} is not closed", key.session)
                                } else {
                                    "no status observation of the key stands there".into()
                                };
                                let msg =
                                    format!("ClosedSession for key {key}: {why} (§1.4's order)");
                                self.reject(Self::misplaced(st), s, msg);
                                None
                            } else {
                                Some((p, format!("ClosedSession for key {key}")))
                            }
                        }
                        Response::RetiredRequest { disposition } => {
                            let truth = self.completions.get(&key).map(|c| match c.outcome {
                                Outcome::Committed { .. } => Retired::WasCommitted,
                                Outcome::Rejected { .. } => Retired::WasRejected,
                            });
                            if truth.is_some_and(|t| t != *disposition) {
                                let msg = format!(
                                    "RetiredRequest({disposition:?}) for key {key}, whose completion is {truth:?} (§1.4)"
                                );
                                self.reject(Check::Disposition, s, msg);
                                None
                            } else {
                                let p = self.positions(&key, false, |st| {
                                    matches!(st, Status::RetiredRequest(_))
                                });
                                if p.is_empty() {
                                    let msg = format!(
                                        "RetiredRequest for key {key}, which is retired at no observation of it"
                                    );
                                    self.reject(Check::StatusOrder, s, msg);
                                    None
                                } else {
                                    Some((p, format!("RetiredRequest for key {key}")))
                                }
                            }
                        }
                        Response::SessionRetired { disposition } => {
                            retired_sessions.entry(key.session).or_default().push((
                                invoke,
                                rseq,
                                *disposition,
                            ));
                            let truth = self.retired_at(key.session).map(|(_, d)| d);
                            if let (Some(d), Some(t)) = (disposition, truth)
                                && *d != t
                            {
                                let msg = format!(
                                    "SessionRetired({d:?}) for session {}, which had {t:?} at the home (§1.5)",
                                    key.session
                                );
                                self.reject(Check::Disposition, s, msg);
                                None
                            } else {
                                let p = self.positions(&key, false, |st| {
                                    matches!(st, Status::SessionRetired(_))
                                });
                                if p.is_empty() {
                                    let msg = format!(
                                        "SessionRetired for key {key}, whose session is compacted at no observation of it"
                                    );
                                    self.reject(Check::StatusOrder, s, msg);
                                    None
                                } else {
                                    Some((p, format!("SessionRetired for key {key}")))
                                }
                            }
                        }
                        Response::NotAdmitted { reason } => {
                            let name = reason.split('(').next().unwrap_or(reason);
                            if name == "AllocationExhausted" && self.allocates_nothing(&binding) {
                                let msg = format!(
                                    "NotAdmitted(AllocationExhausted) for {}, which allocates nothing in {} (§2.5: work \
                                     that allocates nothing is never refused with it)",
                                    binding.selector, self.h.header.operations
                                );
                                self.reject(Check::NotAdmitted, s, msg);
                            }
                            // Version 5: a dependency set holds published objects of the home
                            // alone, read from a prefix of its committed log, which the history
                            // holds whole (the format).
                            let objects = self.published.len();
                            if reason == DEPENDENCY_SET_REFUSAL && objects <= DEPENDENCY_SET {
                                let msg = format!(
                                    "NotAdmitted({reason}) at a home whose whole log publishes \
                                     {objects} object(s): a dependency set holds published \
                                     objects of the turn's own home (§1.3 L582), so none here \
                                     passes Appendix A's bound of {DEPENDENCY_SET} (L3332), and a \
                                     request is refused with LimitExceeded naming a bound it \
                                     passes (§2.5, row 1)"
                                );
                                self.reject(Check::NotAdmitted, s, msg);
                            }
                            if RECORDED_REASONS.contains(&name) {
                                let msg = format!(
                                    "NotAdmitted({reason}): a reason that §1.4 requires recorded where it decides an attempt, \
                                     reported as a refusal"
                                );
                                self.reject(Check::NotAdmitted, s, msg);
                            }
                            // Version 9 (§2.4 L1033, L1034): the refusal for the outbox quota,
                            // which the format defines from version 9 and earlier versions'
                            // histories may hold as a reason it did not list.
                            if reason == OUTBOX_REFUSAL && self.h.header.version >= 9 {
                                if lookup {
                                    let msg = format!(
                                        "NotAdmitted({reason}) to a status lookup of key {key}: \
                                         a lookup enqueues nothing, and retry lookups remain \
                                         eligible for admission at the outbox quota (§2.4 \
                                         L1034)"
                                    );
                                    self.reject(Check::NotAdmitted, s, msg);
                                } else {
                                    self.outbox_refusal(rseq, invoke, &binding);
                                }
                            }
                            None
                        }
                        Response::OutcomeUnknown
                        | Response::BindingNotRetained
                        | Response::Malformed
                        | Response::Unauthorized
                        | Response::Redirect => None,
                        Response::Unavailable => {
                            let what = if lookup { "status lookup" } else { "request" };
                            let msg = format!(
                                "Unavailable to a {what} of key {key}: a response to an attempt or a lookup is \
                                 authoritative, OutcomeUnknown or NotAdmitted, and one whose authoritative lookup cannot \
                                 be completed is answered OutcomeUnknown (§1.4, 'One meaning per response', rule 5); \
                                 Unavailable is a read's or a facility's, and no substitute for OutcomeUnknown (§1.4)"
                            );
                            self.reject(Check::Response, s, msg);
                            None
                        }
                        other => {
                            let msg = format!(
                                "the response {} to a keyed delivery, which its op cannot have",
                                other.name()
                            );
                            self.reject(Check::Response, s, msg);
                            None
                        }
                    }
                }
                Op::Query(q) => match &resp {
                    Response::Read { result, revision } => {
                        self.read_response(rseq, &q, result, *revision)
                    }
                    Response::QueryFailed { .. } | Response::MutationRequiresRequest => {
                        let all: Vec<u64> = if self.h.header.max_batch > 1 {
                            // A failing member of a batch is confirmed by the batch's entry (§2.3).
                            self.log.iter().map(|(_, e)| e.revision).collect()
                        } else {
                            self.noops.clone()
                        };
                        let p: Vec<u64> = all
                            .into_iter()
                            .filter(|p| self.query_fails_so(&q, *p, &resp, false, Some(invoke), s))
                            .collect();
                        if p.is_empty() {
                            // What makes a failure naming another home wrong, where it is so
                            // wherever it stands (§1.2 rule 5, as a turn's rejection).
                            let claimed = match &resp {
                                Response::QueryFailed { reason, detail } => self
                                    .claim_of(*reason, detail)
                                    .map(|(x, named)| {
                                        let declared = q.declared.as_deref().unwrap_or(&[]);
                                        self.foreign_claim(
                                            x,
                                            *reason,
                                            detail,
                                            i128::from(named),
                                            declared,
                                            None,
                                            None,
                                            s,
                                            "the query's failure",
                                        )
                                    })
                                    .unwrap_or_default(),
                                _ => Vec::new(),
                            };
                            if claimed.is_empty() {
                                let msg = format!(
                                    "{} for the query {}, which fails so at no NoOp of the log \
                                     (§2.3)",
                                    resp.name(),
                                    q.selector
                                );
                                self.reject(Check::Unexplained, s, msg);
                            }
                            for (check, at, msg) in claimed {
                                self.reject(check, at.or(s), msg);
                            }
                            None
                        } else {
                            Some((p, format!("{} for query {}", resp.name(), q.selector)))
                        }
                    }
                    Response::Unavailable
                    | Response::Redirect
                    | Response::Malformed
                    | Response::Unauthorized => None,
                    other => {
                        let msg = format!(
                            "the response {} to a strict query, which its op cannot have",
                            other.name()
                        );
                        self.reject(Check::Response, s, msg);
                        None
                    }
                },
                Op::ReadStale { query: q, minimum } => {
                    match &resp {
                        Response::Stale {
                            result,
                            revision,
                            timeline,
                            lineage,
                        } => {
                            lineages.push((rseq, *lineage));
                            self.stale_answer(
                                rseq, &q, minimum, result, *revision, *timeline, *lineage,
                            );
                        }
                        Response::QueryFailed { .. } | Response::MutationRequiresRequest => {
                            self.stale_failure(rseq, &q, minimum, &resp);
                        }
                        Response::NoCachedValue
                        | Response::Unavailable
                        | Response::Redirect
                        | Response::Malformed
                        | Response::Unauthorized => {}
                        other => {
                            let msg = format!(
                                "the response {} to a stale read, which its op cannot have (§2.3: a stale read proposes \
                                 no entry and is not an authoritative response)",
                                other.name()
                            );
                            self.reject(Check::Response, s, msg);
                        }
                    }
                    None
                }
                Op::Close { session, certified } => match &resp {
                    Response::Closed => {
                        let closes = self.closes_of(session);
                        if closes.is_empty() {
                            let msg = format!(
                                "closed for session {session}, which no close in the committed log closes (§1.5 'Closing a \
                                 session')"
                            );
                            self.reject(Check::Unexplained, s, msg);
                            None
                        } else {
                            if !certified {
                                self.close_evidence(rseq, &requester, session, closes[0]);
                            }
                            standing = true;
                            Some((closes, format!("closed for session {session}")))
                        }
                    }
                    Response::NotAdmitted { reason }
                        if reason == OUTBOX_REFUSAL && self.h.header.version >= 9 =>
                    {
                        let msg = format!(
                            "NotAdmitted({reason}) to a close of session {session}: a close \
                             enqueues nothing, and control transitions remain eligible for \
                             admission at the outbox quota (§2.4 L1034)"
                        );
                        self.reject(Check::NotAdmitted, s, msg);
                        None
                    }
                    Response::NotAdmitted { .. }
                    | Response::OutcomeUnknown
                    | Response::Unavailable
                    | Response::Redirect
                    | Response::Malformed
                    | Response::Unauthorized => None,
                    other => {
                        let msg = format!(
                            "the response {} to a close, which its op cannot have",
                            other.name()
                        );
                        self.reject(Check::Response, s, msg);
                        None
                    }
                },
            };
            if let Some((candidates, what)) = candidates {
                if candidates.is_empty() {
                    self.reject(
                        Check::Unexplained,
                        s,
                        format!("{what}: no position of the serial history explains it"),
                    );
                } else {
                    let reports = self.deliveries[i]
                        .key()
                        .and_then(|(key, _, _)| Reports::of(&resp).map(|r| (key.clone(), r)));
                    items.push(Item {
                        delivery: i,
                        invoke,
                        reply: rseq,
                        candidates,
                        what,
                        reports,
                        standing,
                    });
                }
            }
        }
        // The format's history is of one recovery lineage: the run restores nothing (§2.3: a stale
        // reply names the lineage it read).
        if self.past.is_none()
            && let Some(&(_, first)) = lineages.first()
        {
            for &(seq, lineage) in &lineages {
                if lineage != first {
                    let msg = format!(
                        "a stale read names recovery lineage {lineage}, an earlier one {first}: the history is of one \
                         lineage, and a reply names the lineage it read (§2.3)"
                    );
                    self.reject(Check::StaleRead, Some(seq), msg);
                }
            }
        }
        self.lineages = lineages;
        self.receipts(receipts);
        for (session, list) in retired_sessions {
            for (_, none_reply, _) in list.iter().filter(|(_, _, d)| d.is_none()) {
                for (later_invoke, later_reply, d) in &list {
                    if d.is_some() && later_invoke > none_reply {
                        let msg = format!(
                            "SessionRetired of session {session} with a disposition, after one with none: a record once \
                             dropped is not given again (§1.5)"
                        );
                        self.reject(Check::Disposition, Some(*later_reply), msg);
                    }
                }
            }
        }
        self.real_time(items);
    }

    fn completed_response(
        &mut self,
        rseq: u64,
        key: &Key,
        binding: &Binding,
        resp: &Response,
    ) -> Option<(Vec<u64>, String)> {
        let s = Some(rseq);
        let Some(c) = self.completions.get(key) else {
            let msg = format!(
                "{} for key {key}, which has no completion in the committed log",
                resp.name()
            );
            self.reject(Check::Unexplained, s, msg);
            return None;
        };
        let (crev, cbinding, coutcome) = (c.revision, c.binding.clone(), c.outcome.clone());
        let mut ok = true;
        if cbinding != *binding {
            let msg = format!(
                "{} for key {key} to a binding other than the one that ran: RequestIdConflict (§1.4)",
                resp.name()
            );
            self.reject(Check::Binding, s, msg);
            ok = false;
        }
        let (revision, matches) = match (resp, &coutcome) {
            (
                Response::Committed {
                    revision,
                    result,
                    effects,
                    ..
                },
                Outcome::Committed {
                    result: r2,
                    effects: e2,
                },
            ) => (
                *revision,
                result == r2 && effects.as_ref().is_none_or(|e| e == e2),
            ),
            (
                Response::Rejected {
                    revision,
                    reason,
                    detail,
                    ..
                },
                Outcome::Rejected {
                    reason: q2,
                    detail: d2,
                },
            ) => (*revision, reason == q2 && detail == d2),
            (Response::Committed { revision, .. } | Response::Rejected { revision, .. }, _) => {
                (*revision, false)
            }
            _ => unreachable!("a completed response"),
        };
        if !matches {
            let msg = format!(
                "{} for key {key}, where {} gives {} at revision {crev}",
                resp.name(),
                self.h.header.operations,
                describe(&coutcome)
            );
            self.reject(Check::Response, s, msg);
            ok = false;
        }
        if revision != crev {
            let msg = format!(
                "{} for key {key} names revision {revision}; its completion is at revision {crev}",
                resp.name()
            );
            self.reject(Check::Response, s, msg);
            ok = false;
        }
        ok.then(|| {
            (
                self.positions(key, true, |st| matches!(st, Status::Completed { .. })),
                format!("{}({crev}) for key {key}", resp.name()),
            )
        })
    }

    /// Whether a read observation names `q`: as the query, or as `H(TCE(QUERY))` (R8).
    fn names(&self, logged: &QueryRef, q: &Query) -> bool {
        match logged {
            QueryRef::Query(l) => l == q,
            QueryRef::Digest(d) => {
                *d == sha384(&tce::encode(&tce::query(q, self.h.header.timeline)))
            }
        }
    }

    fn read_response(
        &mut self,
        rseq: u64,
        q: &Query,
        result: &Value,
        r: u64,
    ) -> Option<(Vec<u64>, String)> {
        let s = Some(rseq);
        match self.read_obs.get(&r) {
            Some((logged, _)) if self.names(logged, q) => {}
            _ => {
                let msg = format!(
                    "a read at revision {r}, where the log holds no read observation of the query"
                );
                self.reject(Check::Unexplained, s, msg);
                return None;
            }
        }
        match self.evaluate_query(q, r, false, None) {
            QueryOutcome::Read(v) if v == *result => {
                Some((vec![r], format!("read({r}) of {}", q.selector)))
            }
            QueryOutcome::ReadsNode(n) => self
                .bind(rseq, &n, result, "the read")
                .then(|| (vec![r], format!("read({r}) of {}", q.selector))),
            QueryOutcome::Open(_) => Some((vec![r], format!("read({r}) of {}", q.selector))),
            QueryOutcome::Unsupported(why) => {
                self.reject(Check::Unsupported, s, why);
                None
            }
            other => {
                let msg = format!(
                    "a read at revision {r} answered {result}; {} gives {other:?} there",
                    self.h.header.operations
                );
                self.reject(Check::Read, s, msg);
                None
            }
        }
    }

    /// The revisions of the log's closes of `session`, in order (§1.5 'Closing a session'): its
    /// own, and from version 7 each `closeRange` whose range holds it (the format: `closed` answers
    /// a close where the log holds "a `closeRange` entry whose range holds the session").
    /// Version 13: and each `fence` at or above it.
    fn closes_of(&self, session: u64) -> Vec<u64> {
        self.log
            .iter()
            .filter(|(_, e)| match &e.record {
                Record::SessionClose { session: s } => *s == session,
                Record::SessionCloseRange { range: (lo, hi) } => (*lo..=*hi).contains(&session),
                Record::SessionFence { .. } => self
                    .fences
                    .iter()
                    .any(|(r, _, s)| *r == e.revision && session <= *s),
                _ => false,
            })
            .map(|(_, e)| e.revision)
            .collect()
    }

    /// A close answered `closed` that the requester asks for without the identity authority's
    /// certification: it needs the home's session record, or a verified statement of the
    /// session's issuance, naming the requester (§1.4 'A caller's close'; §1.5 'Evidence for
    /// closing a session at a home': a request to close from any other caller is refused as
    /// unauthorized). The record is committed with the first outcome under the session (§1.4 'A
    /// session at a home'); the format carries no statement of issuance, so a close of a session
    /// the home has no record of before its first close is taken to rest on one.
    fn close_evidence(&mut self, rseq: u64, requester: &str, session: u64, first_close: u64) {
        let record = self
            .completions
            .iter()
            .filter(|(k, c)| k.session == session && c.revision < first_close)
            .min_by_key(|(_, c)| c.revision)
            .map(|(k, c)| (k.caller.clone(), c.revision));
        if let Some((owner, revision)) = record
            && owner != requester
        {
            let msg = format!(
                "closed for session {session} at the request of {requester:?}, without the authority's certification, \
                 where the home's session record, committed at revision {revision}, names {owner:?}: a request to close \
                 from any other caller is refused as unauthorized (§1.4 'A caller's close', §1.5)"
            );
            self.reject(Check::Closure, Some(rseq), msg);
        }
    }

    /// A stale read's answer (§2.3, 'Stale reads'): the query's result against the home's state at
    /// one revision `r`, committed and applied, so held by the committed log, in the home's
    /// timeline; with a minimum position, in its lineage and timeline at a revision no lower than
    /// its revision (otherwise the replica answers `NoCachedValue`). A stale read stores nothing: a
    /// query that would store is answered `MutationRequiresRequest`, never a result.
    #[allow(clippy::too_many_arguments)]
    fn stale_answer(
        &mut self,
        rseq: u64,
        q: &Query,
        minimum: Option<Position>,
        result: &Value,
        r: u64,
        timeline: u64,
        lineage: u64,
    ) {
        let s = Some(rseq);
        let home_timeline = self.h.header.timeline;
        if timeline != home_timeline {
            let msg = format!(
                "a stale read of timeline {timeline}, where the home's state is of timeline {home_timeline} (§2.3)"
            );
            self.reject(Check::StaleRead, s, msg);
        }
        if let Some(m) = minimum {
            if m.lineage != lineage || m.timeline != timeline {
                let msg = format!(
                    "a stale read answered in lineage {lineage} and timeline {timeline}, where its minimum position is of \
                     lineage {} and timeline {}: a replica answers only in that lineage and timeline, and otherwise \
                     NoCachedValue (§2.3)",
                    m.lineage, m.timeline
                );
                self.reject(Check::StaleRead, s, msg);
            }
            if r < m.revision {
                let msg = format!(
                    "a stale read answered at revision {r}, below its minimum revision {}: a replica answers at a \
                     revision no lower, and otherwise NoCachedValue (§2.3)",
                    m.revision
                );
                self.reject(Check::StaleRead, s, msg);
            }
        }
        let held = self
            .last_revision()
            .is_some_and(|last| (self.base..=last).contains(&r));
        if !held {
            let msg = format!(
                "a stale read at revision {r}, which the committed log does not hold: the state read is at a revision \
                 committed and applied (§2.3)"
            );
            self.reject(Check::StaleRead, s, msg);
            return;
        }
        match self.evaluate_query(q, r + 1, true, None) {
            QueryOutcome::Read(v) if v == *result => {}
            QueryOutcome::ReadsNode(n) => {
                self.bind(rseq, &n, result, "the stale read");
            }
            QueryOutcome::Open(why) => {
                let msg = format!("the stale read taken as answered: it rests on {why}");
                self.note(Check::StaleRead, s, msg);
            }
            QueryOutcome::Unsupported(why) => self.reject(Check::Unsupported, s, why),
            other => {
                let msg = format!(
                    "a stale read at revision {r} answered {result}; {} gives {other:?} at that revision (§2.3: the \
                     query's result against the state at one revision)",
                    self.h.header.operations
                );
                self.reject(Check::StaleRead, s, msg);
            }
        }
    }

    /// A stale read answered with a failure or `MutationRequiresRequest`: the query fails so at a
    /// revision the committed log holds, no lower than the minimum revision given (§2.3); a
    /// minimum of another timeline is answered `NoCachedValue`.
    fn stale_failure(&mut self, rseq: u64, q: &Query, minimum: Option<Position>, resp: &Response) {
        let s = Some(rseq);
        let home_timeline = self.h.header.timeline;
        if let Some(m) = minimum
            && m.timeline != home_timeline
        {
            let msg = format!(
                "{} for a stale read whose minimum position is of timeline {}, not the home's {home_timeline}: a replica \
                 answers it NoCachedValue (§2.3)",
                resp.name(),
                m.timeline
            );
            self.reject(Check::StaleRead, s, msg);
            return;
        }
        let low = self
            .base
            .max(minimum.map_or(0, |m| m.revision))
            .max(self.fence_floor());
        let fails = self.last_revision().is_some_and(|last| {
            (low..=last).any(|r| self.query_fails_so(q, r + 1, resp, true, None, None))
        });
        if !fails {
            let msg = format!(
                "{} for the stale read of {}, which fails so at no revision of the committed log from revision {low} on \
                 (§2.3: the query's answer against the state at one revision, no lower than a minimum given)",
                resp.name(),
                q.selector
            );
            self.reject(Check::StaleRead, s, msg);
        }
    }

    /// Whether the query fails as `resp` says at the `NoOp` of revision `p` (or a stale read at
    /// the revision before it); `start`, the query's invocation, for a failure naming the home;
    /// `decided`, its reply, for one naming another home (version 6: the reservations before it
    /// resolve the OID, [`Self::foreign_claim`]).
    fn query_fails_so(
        &self,
        q: &Query,
        p: u64,
        resp: &Response,
        stale: bool,
        start: Option<u64>,
        decided: Option<u64>,
    ) -> bool {
        let claim = match resp {
            Response::QueryFailed { reason, detail } if !stale => self.claim_any(*reason, detail),
            _ => None,
        };
        let here = self.h.header.home;
        match (self.evaluate_query(q, p, stale, claim), resp) {
            (QueryOutcome::MutationRequiresRequest, Response::MutationRequiresRequest) => true,
            (QueryOutcome::FailsAnyDetail, Response::QueryFailed { .. }) => true,
            (
                QueryOutcome::Fails { reason, detail },
                Response::QueryFailed {
                    reason: r2,
                    detail: d2,
                },
            ) => reason == *r2 && detail == *d2,
            (QueryOutcome::Unpublished(x), Response::QueryFailed { reason, detail }) => {
                matches!(reason, 10 | 11)
                    && match claim {
                        Some((c, named)) if c == x && named != here => {
                            let declared = q.declared.as_deref().unwrap_or(&[]);
                            let index = self.entry_at(p).map(|e| e.index);
                            self.foreign_claim(
                                x,
                                *reason,
                                detail,
                                i128::from(named),
                                declared,
                                index,
                                None,
                                decided,
                                "the query's failure",
                            )
                            .is_empty()
                        }
                        _ => self
                            .unpublished_error(x, p, *reason, detail, start)
                            .is_none(),
                    }
            }
            (
                QueryOutcome::FailsNamingNode(reason, n),
                Response::QueryFailed { reason: r2, detail },
            ) => reason == *r2 && self.names_node(&n, detail).is_ok(),
            (QueryOutcome::Open(_), Response::QueryFailed { .. })
            | (QueryOutcome::Open(_), Response::MutationRequiresRequest) => true,
            _ => false,
        }
    }

    fn receipts(&mut self, receipts: HashMap<Key, Vec<(u64, Vec<u8>)>>) {
        let mut keys: Vec<&Key> = receipts.keys().collect();
        keys.sort();
        for key in keys {
            let list = &receipts[key];
            let (first_seq, first) = &list[0];
            for (seq, bytes) in &list[1..] {
                if bytes != first {
                    let msg = format!(
                        "the receipt of key {key} differs from the one received at seq {first_seq} (§1.4: byte for byte)"
                    );
                    self.reject(Check::Receipt, Some(*seq), msg);
                }
            }
            let mut wrong = Vec::new();
            if let Some((seq, earlier)) = self.past.and_then(|p| p.receipts.get(key))
                && earlier != first
            {
                wrong.push((
                    *first_seq,
                    format!(
                        "the receipt of key {key} differs from the one that a machine of an \
                         earlier lineage gave at seq {seq} (§1.4 'Across restoration'; finding 48: \
                         the receipt keeps its bytes)"
                    ),
                ));
            }
            if let Some(c) = self.completions.get(key) {
                let mut distinct: Vec<&(u64, Vec<u8>)> = Vec::new();
                for item in list {
                    if !distinct.iter().any(|d| d.1 == item.1) {
                        distinct.push(item);
                    }
                }
                for (seq, bytes) in distinct {
                    if let Err(why) = self.receipt_holds(key, c, bytes) {
                        wrong.push((*seq, format!("the receipt of key {key}: {why}")));
                    }
                }
            }
            for (seq, msg) in wrong {
                self.reject(Check::Receipt, Some(seq), msg);
            }
        }
    }

    /// R7's `RCPT = [22, KEY, H(TCE(BIND)), homeRevision, manifestIdentity, outcome, effects]`:
    /// the key's timeline, home, session and token (a String as its UTF-8 bytes), in version 2
    /// its caller identity (the UTF-8 of `caller`), the binding's digest, the completion's
    /// revision, the outcome the operation specification gives, and the completion's effect IDs in
    /// order. The manifest identity is checked for its length only.
    fn receipt_holds(&self, key: &Key, c: &Completion, bytes: &[u8]) -> Result<(), String> {
        let t = tce::decode(bytes).map_err(|e| format!("not canonical TCE-1 ({e})"))?;
        let Tce::Array(parts) = &t else {
            return Err("not an array".into());
        };
        let [ty, k, digest, revision, manifest, outcome, effects] = parts.as_slice() else {
            return Err(format!("{} elements, not 7", parts.len()));
        };
        if *ty != Tce::Int(22) {
            return Err("type code is not 22 (RCPT)".into());
        }
        let hd = &self.h.header;
        match k {
            Tce::Array(kp) if kp.len() == 6 => {
                let token: Option<Vec<u8>> = match &key.token {
                    Value::Str(s) => Some(s.as_bytes().to_vec()),
                    Value::Bytes(b) => Some(b.clone()),
                    _ => None,
                };
                // Version 2 fixes the caller identity as the UTF-8 of the key's `caller`.
                let caller_ok = if hd.version >= 2 {
                    kp[3] == Tce::Bytes(key.caller.as_bytes().to_vec())
                } else {
                    matches!(kp[3], Tce::Bytes(_))
                };
                if kp[0] != Tce::Int(10)
                    || kp[1] != Tce::Int(i128::from(hd.timeline))
                    || kp[2] != Tce::Int(i128::from(hd.home))
                    || !caller_ok
                    || kp[4] != Tce::Int(i128::from(key.session))
                    || token.is_some_and(|tk| kp[5] != Tce::Bytes(tk))
                {
                    return Err(format!(
                        "its KEY {kp:?} is not key {key} at timeline {}, home {}",
                        hd.timeline, hd.home
                    ));
                }
            }
            _ => return Err("its KEY is not [10, timeline, home, caller, session, token]".into()),
        }
        let bind_digest = sha384(&tce::encode(&tce::bind(&c.binding, hd.timeline)));
        if *digest != Tce::Bytes(bind_digest.to_vec()) {
            return Err(
                "its binding digest is not H(TCE(BIND)) of the binding that ran (R6, R7)".into(),
            );
        }
        if !matches!(manifest, Tce::Bytes(b) if b.len() == 48) {
            return Err("the manifest identity is 48 bytes (H, R4)".into());
        }
        // Version 13: of a late finding, the revision that the completion had in its own lineage.
        let completed = c.late.as_ref().map_or(c.revision, |l| l.completed.1);
        if *revision != Tce::Int(i128::from(completed)) {
            return Err(format!(
                "it names revision {revision:?}; the completion is at revision {completed}"
            ));
        }
        let expected = match &c.outcome {
            Outcome::Committed { result, .. } => Tce::Array(vec![
                Tce::Int(20),
                Tce::Int(1),
                Tce::Int(1),
                tce::of_value(result),
            ]),
            Outcome::Rejected { reason, detail } => Tce::Array(vec![
                Tce::Int(21),
                Tce::Int(i128::from(*reason)),
                tce::of_detail(*reason, detail),
            ]),
        };
        if *outcome != expected {
            return Err(format!(
                "its outcome {outcome:?} is not {} as R7 encodes it",
                describe(&c.outcome)
            ));
        }
        let expected_effects = Tce::Array(
            c.effects
                .iter()
                .map(|e| {
                    Tce::Array(vec![
                        Tce::Int(i128::from(e.ordinal)),
                        Tce::Bytes(e.effect_id.0.to_vec()),
                    ])
                })
                .collect(),
        );
        if *effects != expected_effects {
            return Err("its effects are not the completion's [ordinal, effectId] in order".into());
        }
        Ok(())
    }

    /// Places every authoritative response, in order of invocation, at its earliest candidate
    /// position after every response received before it was invoked and every entry the harness
    /// saw committed before it was invoked (§0.1; an observation answers no delivery received
    /// after it was evaluated, §2.3); and checks that no key ran before what was received before
    /// any delivery that could run it was invoked. A response that cannot be placed is a
    /// regression of §1.4's order where its key's status after the bound is another than it
    /// reports, and a failure of real time otherwise.
    fn real_time(&mut self, items: Vec<Item>) {
        enum Point {
            Invoke(usize),
            Start(Key),
            Entry(u64),
            Reply(usize),
        }
        let mut points: Vec<(u64, Point)> = Vec::new();
        for (n, it) in items.iter().enumerate() {
            points.push((it.invoke, Point::Invoke(n)));
            points.push((it.reply, Point::Reply(n)));
        }
        for (seq, e) in &self.log {
            points.push((*seq, Point::Entry(e.revision)));
        }
        let mut keys: Vec<Key> = self.completions.keys().cloned().collect();
        keys.sort();
        for key in keys {
            // Version 13: what the home inherited, and what a late finding tells of, ran in an
            // earlier lineage.
            let c = &self.completions[&key];
            if c.seq == 0 || c.late.is_some() {
                continue;
            }
            if let Some(start) = self.execution_start(&key) {
                self.executed_in_time(&key, start);
                points.push((start, Point::Start(key)));
            }
        }
        points.sort_by_key(|(seq, p)| (*seq, matches!(p, Point::Reply(_) | Point::Entry(_))));
        let mut bound = vec![(0u64, Setter::Nothing); items.len()];
        let mut maxpos = 0u64;
        let mut setter = Setter::Nothing;
        let describe = |setter: Setter, items: &[Item], deliveries: &[Delivery]| match setter {
            Setter::Response(n) => format!(
                "{} (invoked at seq {}, received at seq {})",
                items[n].what, deliveries[items[n].delivery].seq, items[n].reply
            ),
            Setter::Entry { revision, seq: 0 } => format!(
                "the state that the home began with in its lineage (through revision {revision})"
            ),
            Setter::Entry { revision, seq } => {
                format!("the entry of revision {revision} (seen committed at seq {seq})")
            }
            Setter::Nothing => "nothing".into(),
        };
        for (seq, p) in points {
            match p {
                Point::Invoke(n) => bound[n] = (maxpos, setter),
                Point::Entry(revision) => {
                    if revision > maxpos {
                        maxpos = revision;
                        setter = Setter::Entry { revision, seq };
                    }
                }
                Point::Start(key) => {
                    let c = &self.completions[&key];
                    if maxpos > 0 && c.revision <= maxpos {
                        let msg = format!(
                            "key {key} ran at revision {}, not after {}, at revision {maxpos}, which came before any \
                             delivery that could run the key was invoked (seq {seq}; §0.1)",
                            c.revision,
                            describe(setter, &items, &self.deliveries)
                        );
                        self.reject(Check::RealTime, Some(c.seq), msg);
                    }
                }
                Point::Reply(n) => {
                    let it = &items[n];
                    match it.candidates.iter().find(|&&c| c > bound[n].0) {
                        Some(&pos) => {
                            if pos > maxpos {
                                maxpos = pos;
                                setter = Setter::Response(n);
                            }
                        }
                        None if it.standing => {}
                        None => {
                            let after = bound[n].0 + 1;
                            let regressed = it
                                .reports
                                .as_ref()
                                .map(|(key, rep)| (key, *rep, self.status_at(key, after)))
                                .filter(|(_, rep, st)| !rep.holds(*st));
                            let (check, why) = match regressed {
                                Some((key, _, st)) => (
                                    Check::StatusOrder,
                                    format!("where key {key} is {} (§1.4's order)", st.name()),
                                ),
                                None => (
                                    Check::RealTime,
                                    "no entry after it answers it (§0.1; §2.3, §6.2: a retry or a lookup received \
                                     after an entry's evaluation is answered by a further logged observation)"
                                        .to_string(),
                                ),
                            };
                            let msg = format!(
                                "{} can stand only at revision(s) {:?}, none after revision {} of {}, which came before it \
                                 was invoked: {why}",
                                it.what,
                                it.candidates,
                                bound[n].0,
                                describe(bound[n].1, &items, &self.deliveries)
                            );
                            self.reject(check, Some(it.reply), msg);
                        }
                    }
                }
            }
        }
    }

    /// The earliest invocation of a delivery that could have run `key`'s completion: a request
    /// presenting the binding that ran and not refused. A completion with none is reported.
    fn execution_start(&mut self, key: &Key) -> Option<u64> {
        let c = &self.completions[key];
        let (crev, cseq, cbinding) = (c.revision, c.seq, c.binding.clone());
        let start = self.first_runnable_invocation(key, &cbinding);
        if start.is_none() {
            let (mut requests_with_binding, mut lookups) = (0, 0);
            for d in &self.deliveries {
                match &d.op {
                    Op::Request { key: k, binding } if k == key && *binding == cbinding => {
                        requests_with_binding += 1;
                    }
                    Op::Lookup { key: k, binding } if k == key && *binding == cbinding => {
                        lookups += 1;
                    }
                    _ => {}
                }
            }
            let msg = if requests_with_binding > 0 {
                format!(
                    "every delivery of key {key} presenting its binding was refused, and the key is recorded at revision \
                     {crev} (§1.4, rule 6; §7.2, L2161)"
                )
            } else if lookups > 0 {
                format!(
                    "only status lookups of key {key} presented its binding, and the key ran at revision {crev}: a lookup executed its request (§1.4)"
                )
            } else {
                format!(
                    "no delivery of key {key} presented the binding that ran at revision {crev}"
                )
            };
            self.reject(Check::Admission, Some(cseq), msg);
        }
        start
    }
}
