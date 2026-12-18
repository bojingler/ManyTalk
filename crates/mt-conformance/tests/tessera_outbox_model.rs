//! The executable model of TESSERA's outbox lifecycle under §7.8 on `stateright` (TM6's slice 6l;
//! the branch's decision T27), beside the 0a model `tessera_model.rs`, the staging model and the
//! query model: the quotas, an item's life from its enqueue to its compaction, the test journal
//! and the test recipient with their faults, reconciliation, and the deliberate faults of §7.8
//! that concern them. Written from the specification alone (v1.6, its fourth draft), never from
//! the implementation.
//!
//! # What is modelled
//!
//! One home, or two homes of one group, each with its outbox and its leader. A home's callers
//! send keyed requests, which the leader admits, evaluates and commits (§1.2): an effect-producing
//! request whose completion enqueues one or two items (§6.4.1 L1590–L1594: one transition records
//! a key's complete association), a mutation whose turn enqueues an effect only on a condition
//! that it finds false (§7.3 L2488), and a mutation without effects; a strict read and a retry
//! answered from a key's record. Each item is charged at its full size, in bytes, to the outbox
//! quota of its home and of the group when its transition is admitted, and the charge is released
//! when the item is compacted (§1.5 L876; §2.4 L1009, L1020). An effect-producing request whose
//! items do not fit what is left of either quota is refused with `NotAdmitted(…,
//! OutboxBacklogExceeded)` after its evaluation, and nothing is recorded against its key (§2.4
//! L1022). A general normal budget, apart from the outbox quota (§2.4 L1009: "strictly smaller"),
//! holds each completion until it is retired, and a read, a retry and an admission need room in it.
//!
//! The leader takes an item through the home-side lifecycle of §6.4.1 L1608–L1616, each change an
//! `OutboxControl` transition of its own, except that a key's items are registered in one entry
//! and a change that follows the journal past `Dispatching` carries `Dispatching` with it: it
//! registers the key's complete association with the test journal from the outbox item alone
//! (§1.5 L873–L875; §6.4.1 L1596), commits `Registered`, alone, and only once that change is
//! committed asks the journal to authorize an attempt (L1616: "No attempt is authorized for an
//! item until the home has committed its change to `Registered`"), dispatches it to the
//! test recipient (`createIfAbsent`, or a recipient without idempotency, §6.4.2), reports the
//! recipient's answer, or that it is unknown, to the journal, asks the journal to acknowledge the
//! resolution, and compacts the item on that acknowledgement, the compaction evidence of §6.4.5
//! L1776. The journal and the recipient are abstract dependencies: the journal's rules are
//! modelled, and what it keeps, and the recipient's contract, are assumptions (L2796, below).
//! Their faults are events: the journal or the recipient unavailable
//! for a while (§6.4.5 L1778), a journal call whose answer is lost or ambiguous (it took effect;
//! the leader learns nothing, so the two are one event here), a dispatch lost before it arrives,
//! a dispatch handled whose reply is lost or ambiguous (L1779), a timer that fires while a dispatch
//! may still arrive (§6.4.2 L1636: "A worker lease expiring does not prove its earlier packet
//! cannot arrive"), and, for the recipient that marks an effect ID seen before it creates the
//! order, a crash between the two (§6.4.2 L1634; §7.6 L2654). Where the journal answers an
//! unknown outcome at a recipient without idempotency it records `UnresolvedDelivery`, and only
//! the operator's reconciliation, through the test journal's interface (§6.4.5 L1781), leaves it:
//! it resolves the effect where the recipient holds its order, and otherwise authorizes one
//! further attempt (L1616). The gate's attempt to replace a journaled key's effect set is an event
//! (§7.6 L2656). Raft is abstract: each home's committed log is its state, a change commits when
//! the leader takes it, and a change of leader is an event that loses what the leader had learned
//! and not committed; a new leader resumes from the committed state, looking each item up at the
//! journal. A dispatch in flight survives its sender's deposition. Retirement of a completion,
//! closure of a session once its keys are decided, and its compaction once its completions are
//! retired are events whose conditions of §1.5 (checkpoints, delays, the ledger) are abstracted;
//! they never inspect the outbox (§1.5 L877).
//!
//! **A journal that does not know an item** (§6.4.1 L1620, v1.6's fourth draft). The journal's
//! loss of a key's registration, its association and everything under it (authorizations,
//! reports, the resolution and its acknowledgement), is an event, at any point after the
//! registration took effect while an item of the key is still at its home. From then the journal
//! answers for the key as for one it never registered: a lookup finds no registration, an
//! authorization, a report and an acknowledgement are refused, and a registration of the key
//! takes effect as a first one. The leader notices at its next call or lookup for an item of the
//! key, or at a lookup it makes while it holds an authorization unsent: a lookup that finds no
//! registration for an item its home holds `Registered` or later. It never registers the key
//! again on its own (L1620: "an attempt may have been authorized and dispatched under the
//! registration that was lost"). From then on it sends no attempt under an authorization of the
//! lost registration, and reports to reconciliation those it holds unsent, for each of the key's
//! items (L1620: "From then on its leader sends no attempt under an authorization of that
//! registration, and reports to reconciliation those that it holds"). It takes an item not yet
//! `Resolved` to `UnresolvedDelivery`, from `Registered` under no attempt (L1616: "An item enters
//! it from `Registered` as well") and from `Dispatching(n)` under n; it holds a `Resolved` item as
//! it is, and compacts it only if it already holds the journal's acknowledgement (L1618, L1620: "A
//! leader that already holds the journal's acknowledgement compacts it as above"). An item its
//! home still holds `Pending` it registers as any pending item: it has had no attempt (L1616).
//! Only the operator's reconciliation, through the test journal's interface (§6.4.5 L1781), takes
//! the key's items further. It reconciles the key once its home holds each of its items
//! `UnresolvedDelivery`, `Resolved` or compacted, and, at a recipient without idempotency, once no
//! dispatch of them is in flight and none can still be made under an authorization that the lost
//! registration gave: the journal no longer shows those, and the home may not have recorded them,
//! so the operator takes the leader's reports, and waits while a leader holds one unsent that it
//! has not reported (L1620: "one that a leader or a worker holds and has not sent, and one in
//! flight"). It records the key's complete association anew, from the outbox item (the new
//! registration), and with it, for each item, what it found: an unresolved item whose order the
//! recipient holds is resolved (§6.4.4 L1770: "confirming an existing order"); one whose order it
//! does not hold is allowed one further attempt under the new registration at an idempotent
//! recipient, whatever may still arrive, `createIfAbsent` making it safe, and at a recipient
//! without idempotency only where no attempt under the lost registration was dispatched (L1620:
//! "it proves that no attempt under the lost registration was dispatched and that none can still
//! be"; L1770: "proving an undispatched instruction may safely be sent"); otherwise it stays
//! quarantined, for ever (L1620: "What the recipient holds does not prove it ... Without either,
//! the item stays quarantined"). The model takes the text's letter: an attempt dispatched under
//! the lost registration and lost on its way, with no order and nothing in flight, leaves no
//! proof, although a further attempt would make one order. A `Resolved` item that the journal had
//! not acknowledged is given the compaction evidence in place of the journal's acknowledgement
//! (L1618, L1620).
//!
//! # What is checked
//!
//! In every reachable state (`stateright`'s breadth-first search), each a property of its own:
//!
//! - **(G)** the association the journal holds for a key is the key's complete association, its
//!   items and no others (§6.4.1 L1596, L1598): a replacement is quarantined;
//! - **(B)** an item is dispatched only once the journal has registered the key's complete
//!   association and authorized the attempt, which is open (no answer of the journal has closed
//!   it since), and after its home has committed `Registered` (§6.4.1 L1600–L1606: "durable
//!   registration of complete association → authorized external dispatch"; L1616; §7.6 L2726: "no
//!   dispatch before registration");
//! - **(N)** at a recipient without idempotency, at most one attempt outstanding: no dispatch while
//!   another of the effect is in flight, no more dispatches than one and one for each
//!   reconciliation that authorized a further attempt, and no automatic authorization of a
//!   replacement attempt (§6.4.2 L1636);
//! - **(O)** at most one order for an effect ID at the recipient (§6.4.2 L1631–L1634);
//! - **(V)** the journal resolves an effect only while the recipient holds its order: "one durable
//!   recipient order" (§6.4.2 L1634; §6.4.5 L1785: an instruction leaves only by being resolved);
//! - **(U)** a home leaves `UnresolvedDelivery` only after a reconciliation of that attempt, and,
//!   where it entered it on a lost registration, only after a reconciliation of the loss (§6.4.1
//!   L1616, L1620; §6.4.2 L1636);
//! - **(C)** an item is compacted only after its resolution is acknowledged: by the journal, or,
//!   where the journal lost the registration before it acknowledged it, by the evidence that
//!   reconciliation records in its place (§1.5 L878; §6.4.5 L1776; §2.4 L1020; §6.4.1 L1620);
//! - **(L)** each home-side change follows the lifecycle of L1611–L1614 and an answer of the
//!   journal that allows it: `Registered` once the journal holds the association, `Dispatching(n)`
//!   once it authorized attempt n, `UnresolvedDelivery(n)` once it answered n unresolved, or, on a
//!   lookup that found no registration, while the journal has lost it (L1620), `Resolved` once it
//!   resolved the effect;
//! - **(Q)** the outbox quota of each home and of the group is never exceeded (§2.4 L1009, L1022;
//!   §1.5 L876);
//! - **(K)** `OutboxBacklogExceeded` only after evaluation, and only for a request whose items do
//!   not fit what is left of a quota (§2.4 L1022, L1079); a mutation that adds no item is never
//!   refused for the quota (L1023; L2867);
//! - **(R)** a registration of a key takes effect at a journal that holds none for it (none yet,
//!   or one it lost) only while the home holds the key's items `Pending`: a key whose items the
//!   home holds `Registered` or later is registered again only by a reconciliation (§6.4.1 L1620:
//!   "The home MUST NOT register the item again on its own");
//! - **(P)** the journal authorizes an attempt for an item only once its home has committed
//!   `Registered`, so that an item its home holds `Pending` has had no attempt (§6.4.1 L1616), on
//!   which (R)'s registration of a pending key again rests.
//!
//! A lost registration is the journal's failure (§6.3), not the home's: a leader acts on answers
//! the journal gave before it lost them. The model keeps what the journal held when it lost a key
//! (its association, and each item's state) as the record by which (G), (B), (C) and (L) judge
//! what the home did, until a registration of the key takes effect again; the journal itself
//! answers from it no longer. An authorization stays open for (B) until an answer of the journal
//! closes it (a report of its outcome), which a loss is not.
//!
//! And **progress**, over the reachable graph that the same model enumerates, for each obligation
//! a configuration owes: in every strongly connected component in which the obligation stays
//! undischarged, some fair action enabled throughout is never taken inside, so no weakly fair
//! behaviour leaves it undischarged (every obligation is monotone, so a component is wholly owed
//! or not; exact under weak fairness, as in the staging model). The obligations are a key decided
//! (rows 1 and 2 of §2.5), a strict read and a retry lookup answered (row 1), an item compacted
//! (row 3: outbox headroom returns), a completion retired and a session compacted (row 5). Each
//! configuration states which it owes: where a delivery is left unresolved for ever, or an item of
//! a lost registration may stay quarantined, row 3 is suspended for its item and row 2 for a key
//! that the full quota refuses, and nothing else is (L1078, L2800). Witnesses (`stateright`'s
//! `sometimes`) show each configuration reaching the case it is for: §7.3's drain test
//! (L2484–L2491: a refusal, work without effects going on while the quota is full, admission
//! resumed once items drain, retirement and compaction while an item is pending or unresolved),
//! §7.6's two effects in one request (L2655: the complete association registered after the result
//! is retired, the session compacted and the leader replaced), a new leader that finds at the
//! journal an attempt it did not get, an item left `UnresolvedDelivery` and resolved after a
//! further attempt that a reconciliation allowed; and, for a lost registration (L1620), an item
//! taken to `UnresolvedDelivery` from `Registered` and from `Dispatching`, one resolved on the
//! order that reconciliation found, one resolved under the new registration that reconciliation
//! made, one resolved so after its leader withheld and reported an authorization it held, a
//! `Resolved` item compacted on reconciliation's evidence, and one compacted on the
//! acknowledgement its leader held from before the loss, at each recipient; and, at a recipient
//! without idempotency where a dispatch may be lost, an item that reconciliation keeps
//! quarantined. Where reconciliation never comes, an item whose registration
//! was lost is never compacted, even at an idempotent recipient (row 3 suspended for it, as for an
//! `UnresolvedDelivery`), and L2800's scoped progress holds with the loss as well.
//!
//! # Fairness and dependencies, published (§7.8, L2794–L2798)
//!
//! **Fairness.** These are weakly fair: every step of a home's leader (a caller's delivery and its
//! admission, evaluation and commit or refusal; each call to the journal; each dispatch; each
//! `OutboxControl` change; a lookup at the journal; the timer that fires once a dispatch and its
//! reply can no longer arrive); the recipient's handling of a dispatch in flight while it is up;
//! the journal's and the recipient's recovery from unavailability; a strict read and a retry;
//! retirement, session closure and compaction once their conditions hold; and, where a
//! configuration says so, the operator's reconciliation of an `UnresolvedDelivery` and of a lost
//! registration. Not assumed, and bounded in number by each configuration, so that leadership and
//! the dependencies are stable after the last of them (the point that L2794 asks to publish): a
//! change of leader, the journal or the recipient going down, a journal answer lost or ambiguous,
//! a dispatch lost, a reply lost or ambiguous, a timer that fires early, a crash between seen and
//! create, the gate's replacement attempt, and the journal's loss of an authorization or of a
//! registration. No premise says that a key is admitted, an item resolved or a delivery
//! reconciled (L2794): the model asserts what is owed, and a configuration in which the operator
//! never reconciles owes no resolution of an unresolved item, nor the compaction of an item whose
//! registration was lost. The model has no clock: the retry delays, the staging deadline,
//! `T_retire` and the other delays of the profile (§1.3, §1.5) are events that come.
//!
//! **Dependencies, as assumptions** (L2796, by name). *The journal* keeps what it has registered:
//! the association and with it the dispatch and reconciliation state (§6.4.1 L1596), outside image
//! rollback (L1783). Its rules are modelled, and the faults that break them are checked: it is
//! keyed by the request key, re-registration of the same association is idempotent and another
//! one is quarantined (L1598); it authorizes a further attempt of an effect only from a state that
//! allows one (registered, an unknown outcome at an idempotent recipient, or a reconciliation that
//! allowed another), records `UnresolvedDelivery` for an unknown outcome at a recipient without
//! idempotency (L1636), resolves on a definite outcome of the latest attempt, and acknowledges a
//! resolved effect. What is assumed is that it keeps all of it:
//! `the_journal_assumption_and_its_failing_variant` runs the journal that loses an authorization
//! it gave, and shows (N) and (O) falling ("An effect is dispatched twice", §6.3 L1542). A journal
//! that loses a key's whole registration fails the same assumption in a way the home can see: a
//! lookup finds no registration (§6.4.1 L1620). The model runs it as an event with the home's
//! and the operator's answers that L1620 prescribes, under which no property falls, and row 3
//! waits for reconciliation; the tests `a_lost_registration_*` and the sweep run it, and five
//! faults of the home or the operator show (R), (B), (N), (O) and (C) falling without those
//! answers. A sixth, an attempt authorized while the home holds its item `Pending` (L1616, L2857),
//! shows (P) and (B) falling, and with the loss (N) and (O) as well.
//! *The recipient*: `createIfAbsent` atomically creates one order or recognizes it (§6.4.2), a
//! recipient without idempotency makes one order for each dispatch it handles (a crash of it is a
//! dispatch lost, with no order, or handled with its reply lost or ambiguous), and a dispatch in
//! flight may arrive at any time until it is handled or lost.
//! `the_recipient_assumption_and_its_failing_variant` runs the recipient that writes "seen" before
//! it creates the order and crashes between, and shows (V) falling (§7.6 L2654). *The operator*,
//! through the reconciliation interface, sees the recipient's orders and decides only once no
//! dispatch of the effect is in flight (L1636, L1770); `fault_a_reconciliation_on_a_timeout` runs
//! one that does not. Where the journal has lost the registration, at a recipient without
//! idempotency, it decides only once no dispatch can still be made under an authorization that
//! the lost registration gave as well: the journal no longer shows those, and the home has not
//! recorded one that its leader got and has not yet sent, so the finding rests on the leader's
//! reports of those it holds (L1620): one that a leader holds unsent and has not reported, not
//! having found the loss, holds the operator back, and one it has reported it sends no more. It
//! allows a further attempt there only where no attempt under the lost registration was
//! dispatched; the model's knowledge of the dispatches stands for the means that the deployment
//! states (L1620: "the deployment states how its reconciliation does (§6.3)"), and the
//! recipient's orders resolve an item, but their absence proves nothing.
//! `fault_a_new_registration_over_an_unseen_authorization` runs an operator on a finding of what
//! the recipient holds and what is in flight alone (L2856),
//! `fault_a_new_registration_on_no_finding` one that looks at nothing, and
//! `fault_a_send_after_the_loss_was_found` a leader that reports an authorization it holds and
//! still sends it. *The identity
//! authority*: effect IDs are unique and given with each item (allocation from reservations is
//! the 0a model's). *The directory* names one group for the homes
//! and a caller's delivery reaches the current leader. *A voter's storage* keeps what it
//! acknowledged: a home's committed state is never lost. *The old lineage is fenced*: there is one
//! lineage and no restoration. *The timer* plays no part (no delay is measured). *Machine trust*
//! (L2798): every answer comes from the true journal, recipient or leader.
//!
//! # Not modelled
//!
//! `Production` mode and the dispatch mode an item records (§6.4.5 L1774): every item is
//! `NonProduction`, with the test journal and recipient. Restoration, and dispatch after it
//! (§6.4.1 L1624; §6.4.3, §6.4.4; §7.6's restoration cases, L2684): `P0-default-22` enables
//! none. Moves (§3): an item moves with its home's state, and L2800's "a move" is left to a
//! model of migration. The allocation of effect IDs from reservations and `AllocationExhausted`
//! (§6.4.1 L1590): the 0a model's. Raft, readiness and batching (the 0a model's), and the
//! batching of several `OutboxControl` changes beyond a key's registration, which L1616 allows
//! except for `Registered` with a change that follows an authorization (the fault of L2857). A
//! deposed leader that still dispatches: its dispatch is one sent before the change of leader and
//! still in flight, which may arrive at any time. Workers apart from the leader: the leader and
//! the workers that dispatch for it are one actor, what a worker holds and has not sent is what
//! the leader holds, and a change of leader ends both, as above; L1620's "one that a leader or a
//! worker holds and has not sent" is the leader's held authorization here, and its "one in
//! flight" a dispatch in flight. A worker that sends after its leader's term has ended, which
//! L1636's reconciliation would have to cover as well, is left to a model with workers of their
//! own. Staging, the attempt queue and `QueueFull` (the staging
//! model's). The binding inside an association (another binding under the same effect set is
//! another association, as a replacement is). Dispatch order and the triple `(homeId, revision,
//! ordinal)` (L1624). Object references in instruction data as GC roots (§1.5 L878). The
//! checkpoint, the ledger, `T_retire`, inclusion and the session records of §1.5 (the reclamation
//! model's, `tessera_reclaim_model.rs`), here abstracted as retirement, closure and compaction
//! that come. The answers of §2.4 L1025–L1029 when the general budget is full (a home that has no
//! room makes the delivery wait for it here). A recipient's `rejected` answer (other instruction
//! data under an ID): no instruction is ever presented twice with other data.
//!
//! Of a lost registration (L1620): a loss once every item of the key is compacted (nothing at the
//! home acts on it; the unsafe reuse that the journal's record refuses, L1618 and L1622, is not
//! modelled: no instruction is presented again); the gate's replacement attempt on a key the
//! journal has lost (L2656 names a journaled key); the reconciliation of one item of a lost key
//! apart from the others (the operator reconciles the key's items together, with one new
//! registration); the journal's numbering of attempts after a loss: attempts keep their numbers
//! across it, the model naming each attempt by its number; and the content of the leader's
//! reports to reconciliation, which the model's operator reads as the true state of what the
//! leader holds.
//!
//! # Deliberate faults
//!
//! Each [`Fault`] is a switch whose run yields a counterexample, each asserted by a test of its own
//! (`fails`, naming the properties it breaks, or `stuck`, finding the obligation that a fair
//! behaviour leaves undischarged): L2854 (a pending item that blocks retirement and session
//! compaction, by progress alone); L2867 (a refusal for the outbox quota at the slot's checks); a
//! second automatic authorization at a recipient without idempotency (§6.4.2 L1636); a dispatch
//! before registration (L1602, L2726); compaction before the journal's acknowledgement; a home
//! that leaves `UnresolvedDelivery` without a reconciliation (L1616); the quota check skipped, at
//! the home and at the group (§2.4 L1018, L1022); a new leader that dispatches under an attempt it
//! found at the journal (L1636; §7.6 L2654's concurrent dispatch); a reconciliation on a timeout
//! (L1636); a registration of each item on its own, which is not the complete association (L1596);
//! a journal that accepts a replacement association (L1598, L2656); outbox items charged to
//! the general budget (§2.4 L1006–L1009, L1023: no isolation; by progress alone, L2800); and, for
//! a journal that has lost a registration (§6.4.1 L1620), a home that registers the key again on
//! its own, a home that compacts a `Resolved` item on no evidence, a leader that still sends an
//! attempt it holds under the lost registration after it found the loss and reported it, a
//! reconciliation that makes a new registration at a recipient without idempotency on no
//! finding, and L2856's, which makes it on a finding of what the recipient holds and what is in
//! flight alone, leaving out an attempt that a leader holds unsent (L1636); and L2857's attempt
//! authorized while the home holds its item `Pending` (L1616), which a loss turns into a second
//! order once the home registers the item again as any pending item. Of the other
//! faults of L2835–L2975 none involves an outbox item: they concern staging and queries, the
//! session records and the ledger, allocation, restoration and fences, and are left to the models
//! of those (the staging, query, 0a and reclamation models). L2852's second half (work that
//! allocates nothing refused for a spent reservation) touches effect-ID reservations (§6.4.1
//! L1590), which the 0a model's allocation covers; L2965–L2969 and §7.6 L2684 (no dispatch after a
//! restoration) need a restoration, which this model has not.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};
use std::time::Instant;

use stateright::{Checker, HasDiscoveries, Model, Property};

// ----- the properties ----------------------------------------------------------------------------

const PG: u16 = 1;
const PB: u16 = 1 << 1;
const PN: u16 = 1 << 2;
const PO: u16 = 1 << 3;
const PV: u16 = 1 << 4;
const PU: u16 = 1 << 5;
const PC: u16 = 1 << 6;
const PL: u16 = 1 << 7;
const PQ: u16 = 1 << 8;
const PK: u16 = 1 << 9;
const PR: u16 = 1 << 10;
const PP: u16 = 1 << 11;

const G_: &str = "(G) the journal holds each key's complete association and no other";
const B_: &str = "(B) a dispatch only of a registered item, under its open authorization";
const N_: &str = "(N) one attempt outstanding at a time for a recipient without idempotency";
const O_: &str = "(O) at most one order for an effect ID at the recipient";
const V_: &str = "(V) an effect resolved only with its order at the recipient";
const U_: &str = "(U) UnresolvedDelivery left only after a reconciliation";
const C_: &str = "(C) an item compacted only after an acknowledged resolution";
const L_: &str = "(L) the home's changes follow the lifecycle and the journal's answers";
const Q_: &str = "(Q) the outbox quotas of each home and of the group never exceeded";
const K_: &str = "(K) OutboxBacklogExceeded only after evaluation, for items that do not fit";
const R_: &str = "(R) a key past Pending registered again only by a reconciliation";
const P_: &str = "(P) an attempt authorized only once the home has committed Registered";

const WB_REFUSED: u8 = 1;
const WB_GOES_ON: u8 = 1 << 1;
const WB_RESTORED: u8 = 1 << 2;
const WB_REG_AFTER: u8 = 1 << 3;
const WB_RESUMED: u8 = 1 << 4;

const W_REFUSED: &str = "witness: an effect-producing request refused OutboxBacklogExceeded";
const W_GOES_ON: &str = "witness: a mutation without items committed while the quota is full";
const W_RESTORED: &str = "witness: an effect-producing request committed after a refusal";
const W_REG_AFTER: &str =
    "witness: the complete association registered after compaction, by a later leader";
const W_RESUMED: &str = "witness: a leader finds at the journal an attempt it did not get";
const W_RETIRED_PENDING: &str = "witness: a completion retired while its item is pending";
const W_COMPACTED_PENDING: &str = "witness: a session compacted while its item is pending";
const W_COMPACTED_UNRESOLVED: &str = "witness: a session compacted while its item is unresolved";
const W_UNRESOLVED: &str = "witness: an item left UnresolvedDelivery at its home";
const W_ANOTHER: &str = "witness: an item resolved after a reconciliation allowed another attempt";
const W_TWO: &str = "witness: both items of one key compacted";
const W_LOST_REGISTERED: &str =
    "witness: an item taken from Registered to UnresolvedDelivery on a lost registration";
const W_LOST_DISPATCHING: &str =
    "witness: an item taken from Dispatching to UnresolvedDelivery on a lost registration";
const W_LOST_FOUND: &str =
    "witness: an item of a lost registration resolved on the order reconciliation found";
const W_LOST_ANOTHER: &str =
    "witness: an item of a lost registration resolved under a new one reconciliation made";
const W_LOST_EVIDENCE: &str =
    "witness: a Resolved item of a lost registration compacted on reconciliation's evidence";
const W_LOST_HELD_ACK: &str =
    "witness: a Resolved item compacted after the loss on the acknowledgement its leader held";
const W_LOST_WITHHELD: &str =
    "witness: an authorization withheld on a lost registration, then a further attempt resolved";
const W_LOST_QUARANTINED: &str =
    "witness: an item of a lost registration kept quarantined by reconciliation";

// An item's ghosts of a registration that the journal lost (`Item::loss`).

/// The home entered `UnresolvedDelivery` on the loss, and no reconciliation of it has come since.
const LG_NEED: u8 = 1;
/// Reconciliation resolved it on finding its order at the recipient.
const LG_FOUND: u8 = 1 << 1;
/// Reconciliation allowed one further attempt under the new registration it made.
const LG_ANOTHER: u8 = 1 << 2;
/// Reconciliation gave the compaction evidence of a `Resolved` item that the journal had not
/// acknowledged before it lost it.
const LG_EVIDENCE: u8 = 1 << 3;
/// The leader that found the loss held an authorization of the lost registration that it had not
/// sent: it sends none under it, and reports it to reconciliation (§6.4.1 L1620).
const LG_WITHHELD: u8 = 1 << 4;
/// Reconciliation found no order and no proof that no attempt was dispatched, at a recipient
/// without idempotency: the item stays quarantined (L1620; §6.4.4 L1770: "maintaining
/// quarantine").
const LG_QUARANTINED: u8 = 1 << 5;
/// The leader compacted the `Resolved` item after the loss on the journal's acknowledgement that
/// it held from before it (L1620: "compacts it as above", L1618).
const LG_HELD_ACK: u8 = 1 << 6;

// ----- the fault budgets -------------------------------------------------------------------------

/// A change of leader at a home.
const ELECT: usize = 0;
/// The journal goes down (§6.4.5 L1778).
const JDOWN: usize = 1;
/// The recipient goes down.
const RDOWN: usize = 2;
/// A journal call takes effect and its answer is lost or ambiguous (L1779).
const JLOST: usize = 3;
/// A dispatch is handled and its reply lost.
const RLOST: usize = 4;
/// A dispatch is handled and its reply ambiguous.
const AMBIG: usize = 5;
/// A dispatch is lost before it arrives.
const PLOST: usize = 6;
/// The leader's timer fires while a dispatch may still arrive (L1636).
const EARLY: usize = 7;
/// The recipient that writes "seen" first crashes before it creates the order (L1634).
const CRASH: usize = 8;
/// The gate's attempt to replace a journaled key's effect set (§7.6 L2656).
const REPLACE: usize = 9;
/// The journal loses an authorization it gave (the failing variant of L2796).
const FORGET: usize = 10;
/// The journal loses a key's whole registration (§6.4.1 L1620).
const LOSE: usize = 11;
const BUDGETS: usize = 12;

// ----- the configuration -------------------------------------------------------------------------

/// What a key's request does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    /// Its completion enqueues one item for each of its sizes.
    Effect,
    /// A mutation whose turn enqueues an effect only on a condition that it finds false (§7.3
    /// L2488): nothing shows before its evaluation that it adds no item.
    Conditional,
    /// A mutation without effects.
    Plain,
}

/// The test recipient (§6.4.2, §6.4.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Recipient {
    /// `createIfAbsent`: one order created, or the same one recognized, atomically.
    Idempotent,
    /// Each dispatch it handles makes an order (§6.4.5 L1780: "a non-idempotent mode").
    NonIdempotent,
    /// The broken recipient of §7.6 L2654: it offers `createIfAbsent`, but writes the effect ID
    /// seen before it creates the order (§6.4.2 L1634: "not equivalent"), and answers `exists` for
    /// an ID it has seen.
    SeenBeforeCreate,
}

/// A deliberate fault (the module's comment, 'Deliberate faults').
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Fault {
    /// L2854: retirement and session compaction wait until the completion's items have left the
    /// outbox (an item that is not self-contained, §1.5 L873–L877).
    PendingBlocksRetirement,
    /// The journal answers an unknown outcome at a recipient without idempotency as retryable and
    /// authorizes a replacement attempt automatically (§6.4.2 L1636).
    SecondAuthorization,
    /// The leader dispatches an item as soon as it is committed, before its registration
    /// (§6.4.1 L1600–L1606; §7.6 L2726).
    DispatchBeforeRegistration,
    /// The leader compacts a resolved item without the journal's acknowledgement (§1.5 L878;
    /// §6.4.5 L1776).
    CompactBeforeAcknowledgement,
    /// The leader leaves `UnresolvedDelivery` on its own and dispatches the attempt again
    /// (§6.4.1 L1616: "left only by reconciliation"; L1636: "suspends blind retry").
    LeaveUnresolved,
    /// The evaluation admits an effect-producing request whatever is left of the quotas (§2.4
    /// L1022; §1.5 L876).
    QuotaUnchecked,
    /// The evaluation checks the home's quota and not the group's (§2.4 L1008, L1018:
    /// "Accounting must include concurrent work across homes in the group").
    GroupQuotaUnchecked,
    /// L2867: the quota checked at the slot, before the evaluation: a mutation that may add items
    /// is refused while the quota is exhausted.
    QuotaAtTheSlot,
    /// A leader that finds at the journal an open attempt it did not get takes it for its own and
    /// dispatches under it (L1636: a predecessor's dispatch may still arrive).
    ResumeAsOwn,
    /// The operator reconciles an `UnresolvedDelivery` while a dispatch may still arrive, on a
    /// timeout (L1636: "A worker lease expiring does not prove its earlier packet cannot
    /// arrive").
    BlindReconciliation,
    /// Each item registered on its own, not the key's complete association (§6.4.1 L1596).
    PartialAssociation,
    /// A journal that accepts another association for a journaled key (L1598: "it cannot
    /// authorize a second set"; §7.6 L2656).
    ReplacementAccepted,
    /// Outbox items charged to the general normal budget, with no quota of their own (§2.4
    /// L1006–L1009, L1023).
    NoIsolation,
    /// A leader that finds no registration at the journal for an item its home holds
    /// `Registered` or later registers the key again on its own and goes on (§6.4.1 L1620: "The
    /// home MUST NOT register the item again on its own").
    RegisterAgain,
    /// A leader that finds no registration at the journal for a `Resolved` item compacts it
    /// on no evidence (L1620: "compacted only on evidence that reconciliation gives in place of
    /// the journal's").
    CompactWithoutEvidence,
    /// The operator's reconciliation of a lost registration at a recipient without idempotency
    /// allows a further attempt under a new registration on no finding: without looking at the
    /// recipient's orders, while a dispatch may still arrive (L1620: "where the recipient's
    /// idempotency makes a repeated attempt safe"; §6.4.2 L1636).
    BlindReregistration,
    /// L2856: the same reconciliation on a finding of what the recipient holds and what is in
    /// flight alone. It does not look for an attempt that the lost registration authorized and a
    /// leader holds unsent and unreported, which the journal no longer shows and its leader may
    /// still dispatch, and it takes no order for proof that no attempt was dispatched (L1620: "That
    /// proof covers every attempt authorized under the lost registration ... What the recipient
    /// holds does not prove it").
    UnseenAuthorization,
    /// L2857: the leader asks for an authorization while its home still holds the item `Pending`:
    /// its change to `Registered` is batched with the `Dispatching` change that follows the
    /// authorization, and it dispatches before that batch commits (§6.4.1 L1616: "No attempt is
    /// authorized for an item until the home has committed its change to `Registered`").
    AuthorizeWhilePending,
    /// A leader that has found the registration lost still sends, later, an attempt it holds under
    /// an authorization of it, which it has reported to reconciliation (L1620: "From then on its
    /// leader sends no attempt under an authorization of that registration").
    SendAfterLoss,
}

#[derive(Clone, Debug)]
struct KeyCfg {
    home: u8,
    kind: Kind,
    /// The size of each item an effect-producing request enqueues.
    sizes: Vec<u8>,
    /// The key's session, where its retirement and its session's compaction are modelled.
    session: Option<u8>,
    /// A key whose caller sends only once this one is decided.
    after: Option<u8>,
}

fn effect(home: u8, sizes: &[u8], session: Option<u8>) -> KeyCfg {
    KeyCfg {
        home,
        kind: Kind::Effect,
        sizes: sizes.to_vec(),
        session,
        after: None,
    }
}

fn without(kind: Kind, home: u8, session: Option<u8>) -> KeyCfg {
    KeyCfg {
        home,
        kind,
        sizes: Vec::new(),
        session,
        after: None,
    }
}

#[derive(Clone, Debug)]
struct Config {
    homes: u8,
    keys: Vec<KeyCfg>,
    recipient: Recipient,
    /// Each home's outbox quota, in bytes (§2.4 L1009).
    home_quota: u8,
    /// The group's outbox quota, in bytes.
    group_quota: u8,
    /// Each home's general normal budget, in completions not yet retired.
    general: u8,
    /// A strict read at home 0.
    read: bool,
    /// A retry of this key, answered from its record once it is decided.
    lookup: Option<u8>,
    /// Whether the operator reconciles an `UnresolvedDelivery` (fair) or never does.
    reconcile: bool,
    /// Whether the journal is up at the start.
    journal_up: bool,
    budget: [u8; BUDGETS],
    fault: Option<Fault>,
}

impl Config {
    fn new(recipient: Recipient, keys: Vec<KeyCfg>) -> Config {
        Config {
            homes: 1,
            keys,
            recipient,
            home_quota: 4,
            group_quota: 4,
            general: 8,
            read: false,
            lookup: None,
            reconcile: true,
            journal_up: true,
            budget: [0; BUDGETS],
            fault: None,
        }
    }

    fn with(mut self, budget: usize, n: u8) -> Config {
        self.budget[budget] = n;
        self
    }

    fn faulty(mut self, fault: Fault) -> Config {
        self.fault = Some(fault);
        self
    }
}

// ----- the state ---------------------------------------------------------------------------------

/// An item's home-side state (§6.4.1 L1611–L1614), `None` before its completion commits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Life {
    None,
    Pending,
    Registered,
    Dispatching(u8),
    Unresolved(u8),
    Resolved,
    Compacted,
}

impl Life {
    /// Charged to the outbox quota: enqueued and not compacted (§2.4 L1020).
    fn charged(self) -> bool {
        !matches!(self, Life::None | Life::Compacted)
    }

    /// Past `Registered` and before `Resolved`, at an attempt below `n`, or `Registered`.
    fn below(self, n: u8) -> bool {
        match self {
            Life::Registered => true,
            Life::Dispatching(m) | Life::Unresolved(m) => m < n,
            _ => false,
        }
    }

    fn in_flight(self) -> bool {
        matches!(
            self,
            Life::Registered | Life::Dispatching(_) | Life::Unresolved(_)
        )
    }
}

/// The journal's state of an effect (§6.4.1 L1596: "dispatch and reconciliation state").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum J {
    None,
    Registered,
    /// Attempt n authorized, and no outcome reported.
    Open(u8),
    /// Attempt n's outcome unknown at an idempotent recipient: another may be authorized.
    Retryable(u8),
    /// Attempt n's outcome unknown at a recipient without idempotency (§6.4.2 L1636).
    Unresolved(u8),
    /// A reconciliation of attempt n authorized one further attempt (L1616).
    Another(u8),
    Resolved,
    /// The resolution acknowledged: the compaction evidence (§6.4.5 L1776).
    Acked,
    /// The reconciliation of a lost registration kept the effect quarantined: no order found, and
    /// no proof that no attempt under the lost registration was dispatched (§6.4.1 L1620; §6.4.4
    /// L1770). Nothing leaves it.
    Quarantined,
}

/// What the leader of an item's home has learned of it in its term and not yet acted on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Know {
    Nothing,
    /// The key's complete association registered.
    Reg,
    /// Attempt n authorized to this leader: it may dispatch under it, once.
    Auth(u8),
    /// Dispatched under n, awaiting the recipient's reply.
    Sent(u8),
    /// The recipient's definite answer under n: the order created, or found.
    Done(u8),
    /// The outcome under n unknown: a timeout, an ambiguous reply, or an attempt found open at the
    /// journal that this leader did not get.
    Unknown(u8),
    Retry(u8),
    Unres(u8),
    Again(u8),
    Resolved,
    Acked,
    /// The journal quarantined the key's registration (another association, L1598), or keeps
    /// the effect quarantined after the loss of its registration (L1620): nothing further.
    Quarantined,
    /// A lookup found no registration of an item its home holds `Registered` or later: the
    /// journal has lost it (§6.4.1 L1620).
    Lost,
}

impl Know {
    /// The attempt this leader knows authorized at the journal, from its own authorization or its
    /// outcome.
    fn attempt(self) -> Option<u8> {
        match self {
            Know::Auth(n) | Know::Sent(n) | Know::Done(n) | Know::Unknown(n) => Some(n),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Item {
    home: Life,
    journal: J,
    /// The journal's last attempt (0 before any).
    last: u8,
    /// The attempt the journal last authorized, while no answer of the journal has closed it
    /// (0: none). A loss of the registration closes nothing: the authorization was given.
    open: u8,
    /// The highest attempt the journal answered unresolved (0: none).
    unresolved: u8,
    /// The highest attempt a reconciliation closed (0: none).
    reconciled: u8,
    know: Know,
    /// Dispatches in flight to the recipient: (attempt, the sender's term), sorted.
    packets: Vec<(u8, u8)>,
    /// Orders at the recipient.
    orders: u8,
    /// The broken recipient's mark.
    seen: bool,
    /// Dispatches ever sent.
    sent: u8,
    /// Reconciliations that authorized another attempt.
    again: u8,
    /// Ghosts of a lost registration (`LG_*`).
    loss: u8,
    /// An attempt dispatched under the key's registration that the journal holds, or lost last:
    /// what the operator's proof of §6.4.1 L1620 must exclude at a recipient without idempotency
    /// (the deployment's means of it, §6.3, are the model's knowledge of the dispatches).
    dispatched: bool,
    /// The `SendAfterLoss` fault only: an attempt that the leader held when it found the
    /// registration lost, reported to reconciliation, and still sends (0: none).
    held: u8,
}

impl Item {
    /// The home holds the item `UnresolvedDelivery` and no reconciliation has answered it: none
    /// of the attempt it entered under, or none since it entered on a lost registration (§6.4.1
    /// L1616, L1620).
    fn unreconciled(&self) -> bool {
        matches!(self.home, Life::Unresolved(m) if self.reconciled < m || self.loss & LG_NEED != 0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct State {
    /// Each home's leader's term.
    term: Vec<u8>,
    journal_up: bool,
    recipient_up: bool,
    /// Each key committed.
    done: Vec<bool>,
    retired: Vec<bool>,
    /// Each session closed, and compacted.
    closed: Vec<bool>,
    compacted: Vec<bool>,
    /// The association the journal holds for each key: a mask of items, bit 7 an effect of no
    /// item (0: none).
    assoc: Vec<u8>,
    /// Each key whose registration the journal has lost (§6.4.1 L1620): it answers for the key as
    /// for one it never registered. `assoc` and each item's `journal` keep what it held when it
    /// lost them, which the properties judge the home's earlier steps by.
    lost: Vec<bool>,
    items: Vec<Item>,
    read: bool,
    lookup: bool,
    budget: [u8; BUDGETS],
    witness: u8,
    broke: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Action {
    Admit(u8),
    Read,
    Lookup,
    Register(u8),
    RegisterLost(u8),
    CommitRegistered(u8),
    Authorize(u8),
    AuthorizeLost(u8),
    Send(u8),
    SendEarly(u8),
    SendHeld(u8),
    Deliver(u8, u8, u8),
    DeliverReplyLost(u8, u8, u8),
    DeliverAmbiguous(u8, u8, u8),
    PacketLost(u8, u8, u8),
    Crash(u8, u8, u8),
    Timeout(u8),
    EarlyTimeout(u8),
    CommitDispatching(u8),
    Report(u8),
    ReportLost(u8),
    CommitUnresolved(u8),
    CommitResolved(u8),
    Acknowledge(u8),
    AcknowledgeLost(u8),
    CommitCompacted(u8),
    JournalLookup(u8),
    Redispatch(u8),
    Reconcile(u8),
    Retire(u8),
    Close(u8),
    CompactSession(u8),
    JournalDown,
    JournalUp,
    RecipientDown,
    RecipientUp,
    Elect(u8),
    Replace(u8),
    Forget(u8),
    Lose(u8),
    ReconcileLost(u8),
}

impl Action {
    /// Weakly fair (the module's comment, 'Fairness'); the faults are not.
    fn fair(&self) -> bool {
        !matches!(
            self,
            Action::RegisterLost(_)
                | Action::AuthorizeLost(_)
                | Action::ReportLost(_)
                | Action::AcknowledgeLost(_)
                | Action::DeliverReplyLost(..)
                | Action::DeliverAmbiguous(..)
                | Action::PacketLost(..)
                | Action::Crash(..)
                | Action::EarlyTimeout(_)
                | Action::JournalDown
                | Action::RecipientDown
                | Action::Elect(_)
                | Action::Replace(_)
                | Action::Forget(_)
                | Action::Lose(_)
        )
    }
}

// ----- the model ---------------------------------------------------------------------------------

struct Outbox {
    cfg: Config,
    /// Each item's key.
    item_key: Vec<usize>,
    /// Each item's size.
    item_size: Vec<u8>,
    /// Each key's items, as a mask: its complete association.
    key_mask: Vec<u8>,
    sessions: usize,
}

impl Outbox {
    fn new(cfg: Config) -> Outbox {
        let mut item_key = Vec::new();
        let mut item_size = Vec::new();
        let mut key_mask = Vec::new();
        for (k, kc) in cfg.keys.iter().enumerate() {
            let mut mask = 0u8;
            if kc.kind == Kind::Effect {
                for &size in &kc.sizes {
                    mask |= 1 << item_key.len();
                    item_key.push(k);
                    item_size.push(size);
                }
            }
            key_mask.push(mask);
        }
        assert!(
            item_key.len() < 7,
            "bit 7 of a mask is an effect of no item"
        );
        let sessions = cfg
            .keys
            .iter()
            .filter_map(|k| k.session)
            .map(|x| usize::from(x) + 1)
            .max()
            .unwrap_or(0);
        Outbox {
            cfg,
            item_key,
            item_size,
            key_mask,
            sessions,
        }
    }

    fn home(&self, i: usize) -> u8 {
        self.cfg.keys[self.item_key[i]].home
    }

    fn items_of(&self, k: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.item_key.len()).filter(move |&i| self.item_key[i] == k)
    }

    fn keys_of(&self, x: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.cfg.keys.len()).filter(move |&k| self.cfg.keys[k].session == Some(x as u8))
    }

    /// Bytes charged to the outbox quota of home `h`.
    fn used(&self, s: &State, h: u8) -> u8 {
        s.items
            .iter()
            .enumerate()
            .filter(|(i, it)| self.home(*i) == h && it.home.charged())
            .map(|(i, _)| self.item_size[i])
            .sum()
    }

    /// Bytes charged to the group's outbox quota.
    fn group_used(&self, s: &State) -> u8 {
        s.items
            .iter()
            .enumerate()
            .filter(|(_, it)| it.home.charged())
            .map(|(i, _)| self.item_size[i])
            .sum()
    }

    /// The bytes that key `k`'s transition adds to the outbox.
    fn adds(&self, k: usize) -> u8 {
        self.items_of(k).map(|i| self.item_size[i]).sum()
    }

    /// Whether key `k`'s items fit what is left of its home's quota and of the group's.
    fn fits(&self, s: &State, k: usize) -> bool {
        let h = self.cfg.keys[k].home;
        let adds = self.adds(k);
        self.used(s, h) + adds <= self.cfg.home_quota
            && self.group_used(s) + adds <= self.cfg.group_quota
    }

    /// The quota check that the leader's evaluation makes, faults included.
    fn admits(&self, s: &State, k: usize) -> bool {
        match self.cfg.fault {
            Some(Fault::QuotaUnchecked) => true,
            Some(Fault::GroupQuotaUnchecked) => {
                self.used(s, self.cfg.keys[k].home) + self.adds(k) <= self.cfg.home_quota
            }
            _ => self.fits(s, k),
        }
    }

    /// No room left for a byte at home `h` or in the group.
    fn full(&self, s: &State, h: u8) -> bool {
        self.used(s, h) >= self.cfg.home_quota || self.group_used(s) >= self.cfg.group_quota
    }

    fn over_quota(&self, s: &State) -> bool {
        (0..self.cfg.homes).any(|h| self.used(s, h) > self.cfg.home_quota)
            || self.group_used(s) > self.cfg.group_quota
    }

    /// Room in home `h`'s general normal budget for one more entry: completions not yet retired
    /// take it, and, without isolation, the outbox's bytes.
    fn general_room(&self, s: &State, h: u8) -> bool {
        let completions = self
            .cfg
            .keys
            .iter()
            .enumerate()
            .filter(|(k, kc)| kc.home == h && s.done[*k] && !s.retired[*k])
            .count() as u8;
        let outbox = if self.cfg.fault == Some(Fault::NoIsolation) {
            self.used(s, h)
        } else {
            0
        };
        completions + outbox < self.cfg.general
    }

    /// The recipient taken for idempotent: an unknown outcome is retryable.
    fn retryable(&self) -> bool {
        self.cfg.recipient != Recipient::NonIdempotent
            || self.cfg.fault == Some(Fault::SecondAuthorization)
    }

    /// What the leader learns from the journal's state of an effect.
    fn learned(&self, j: J) -> Know {
        match j {
            J::None => Know::Nothing,
            J::Registered => Know::Reg,
            J::Open(n) if self.cfg.fault == Some(Fault::ResumeAsOwn) => Know::Auth(n),
            J::Open(n) => Know::Unknown(n),
            J::Retryable(n) => Know::Retry(n),
            J::Unresolved(n) => Know::Unres(n),
            J::Another(n) => Know::Again(n),
            J::Resolved => Know::Resolved,
            J::Acked => Know::Acked,
            J::Quarantined => Know::Quarantined,
        }
    }

    /// The association the leader registers for key `k`, if it has a pending item to register:
    /// the complete association, taken from the outbox item alone (§1.5 L873–L875).
    fn registrable(&self, s: &State, k: usize) -> Option<u8> {
        if self.cfg.fault == Some(Fault::RegisterAgain)
            && s.lost[k]
            && self.items_of(k).any(|i| s.items[i].know == Know::Lost)
        {
            // The fault: the leader registers a key the journal lost, its items past `Pending`.
            return Some(self.key_mask[k]);
        }
        // A pending item that the leader has not registered in its term. It knows nothing else of
        // a pending item, which has had no attempt (L1616), but under the faults that dispatch it.
        let first = self
            .items_of(k)
            .find(|&i| s.items[i].home == Life::Pending && s.items[i].know == Know::Nothing)?;
        if self.cfg.fault == Some(Fault::PartialAssociation) {
            Some(1 << first)
        } else {
            Some(self.key_mask[k])
        }
    }

    /// Every item of key `k` compacted.
    fn drained(&self, s: &State, k: usize) -> bool {
        self.items_of(k).all(|i| s.items[i].home == Life::Compacted)
    }

    fn session_compacted(&self, s: &State, k: usize) -> bool {
        self.cfg.keys[k]
            .session
            .is_some_and(|x| s.compacted[usize::from(x)])
    }

    fn blocks(&self) -> bool {
        self.cfg.fault == Some(Fault::PendingBlocksRetirement)
    }

    /// Whether the operator reconciles key `k`, whose registration the journal lost (§6.4.1
    /// L1620): once its home holds each of its items `UnresolvedDelivery`, `Resolved` or
    /// compacted, one of them not compacted, and, at a recipient without idempotency, once no
    /// dispatch of them is in flight and none can still be made under an authorization that the
    /// lost registration gave, which the journal no longer shows: no leader holds one unsent that
    /// it has not reported (L1620: "one that a leader or a worker holds and has not sent, and one
    /// in flight"). A reported one its leader sends no more. The faults do not look for it.
    fn lost_reconcilable(&self, s: &State, k: usize) -> bool {
        let fault = self.cfg.fault;
        let looks = self.cfg.recipient == Recipient::NonIdempotent
            && fault != Some(Fault::BlindReregistration);
        let sees = fault != Some(Fault::UnseenAuthorization);
        let mut owed = false;
        for i in self.items_of(k) {
            let it = &s.items[i];
            match it.home {
                Life::Unresolved(_) | Life::Resolved => owed = true,
                Life::Compacted => {}
                _ => return false,
            }
            if looks && (!it.packets.is_empty() || (sees && matches!(it.know, Know::Auth(_)))) {
                return false;
            }
        }
        owed
    }

    fn item_actions(&self, s: &State, i: usize, out: &mut Vec<Action>) {
        let cfg = &self.cfg;
        let fault = cfg.fault;
        let it = &s.items[i];
        let i8 = i as u8;
        let term = s.term[usize::from(self.home(i))];
        let lost = s.lost[self.item_key[i]];
        // The leader's calls to the journal.
        if s.journal_up {
            // L1616: an authorization only once the home has committed `Registered`; the fault
            // asks for it while the home still holds the item `Pending` (L2857).
            if (it.home.in_flight()
                && matches!(it.know, Know::Reg | Know::Retry(_) | Know::Again(_)))
                || (fault == Some(Fault::AuthorizeWhilePending)
                    && it.home == Life::Pending
                    && it.know == Know::Reg)
            {
                out.push(Action::Authorize(i8));
                if s.budget[JLOST] > 0 {
                    out.push(Action::AuthorizeLost(i8));
                }
            }
            if matches!(it.know, Know::Done(_) | Know::Unknown(_)) {
                out.push(Action::Report(i8));
                if s.budget[JLOST] > 0 {
                    out.push(Action::ReportLost(i8));
                }
            }
            if it.home == Life::Resolved && it.know == Know::Resolved {
                out.push(Action::Acknowledge(i8));
                if s.budget[JLOST] > 0 {
                    out.push(Action::AcknowledgeLost(i8));
                }
            }
            // A lookup while the leader holds an authorization unsent finds the registration as the
            // leader holds it and changes nothing, unless the journal has lost it: the model takes
            // it only then.
            if (it.home.in_flight() || it.home == Life::Resolved)
                && (matches!(it.know, Know::Nothing | Know::Unres(_) | Know::Lost)
                    || (lost && matches!(it.know, Know::Auth(_))))
            {
                out.push(Action::JournalLookup(i8));
            }
            if cfg.reconcile
                && !lost
                && matches!(it.journal, J::Unresolved(_))
                && (it.packets.is_empty() || fault == Some(Fault::BlindReconciliation))
            {
                out.push(Action::Reconcile(i8));
            }
            if s.budget[FORGET] > 0 && !lost && it.journal == J::Open(1) {
                out.push(Action::Forget(i8));
            }
        }
        // Dispatch, and the timer.
        if let Know::Auth(_) = it.know {
            out.push(Action::Send(i8));
        }
        if it.held > 0 {
            out.push(Action::SendHeld(i8));
        }
        if fault == Some(Fault::DispatchBeforeRegistration)
            && it.home == Life::Pending
            && it.sent == 0
        {
            out.push(Action::SendEarly(i8));
        }
        if let Know::Sent(n) = it.know {
            if it.packets.contains(&(n, term)) {
                if s.budget[EARLY] > 0 {
                    out.push(Action::EarlyTimeout(i8));
                }
            } else {
                out.push(Action::Timeout(i8));
            }
        }
        // The recipient.
        let mut prev = None;
        for &(n, t) in &it.packets {
            if prev == Some((n, t)) {
                continue;
            }
            prev = Some((n, t));
            if s.recipient_up {
                out.push(Action::Deliver(i8, n, t));
                if s.budget[RLOST] > 0 {
                    out.push(Action::DeliverReplyLost(i8, n, t));
                }
                if s.budget[AMBIG] > 0 {
                    out.push(Action::DeliverAmbiguous(i8, n, t));
                }
                if s.budget[CRASH] > 0 && cfg.recipient == Recipient::SeenBeforeCreate && !it.seen {
                    out.push(Action::Crash(i8, n, t));
                }
            }
            if s.budget[PLOST] > 0 {
                out.push(Action::PacketLost(i8, n, t));
            }
        }
        // The home's `OutboxControl` changes.
        // The fault's batch: `Registered` committed with the `Dispatching` that follows the
        // authorization.
        if let Some(n) = it.know.attempt()
            && (it.home.below(n)
                || (fault == Some(Fault::AuthorizeWhilePending) && it.home == Life::Pending))
        {
            out.push(Action::CommitDispatching(i8));
        }
        if let Know::Unres(n) = it.know
            && (it.home == Life::Registered || matches!(it.home, Life::Dispatching(m) if m <= n))
        {
            out.push(Action::CommitUnresolved(i8));
        }
        // L1620: "An item not yet `Resolved` goes to `UnresolvedDelivery`".
        if it.know == Know::Lost && matches!(it.home, Life::Registered | Life::Dispatching(_)) {
            out.push(Action::CommitUnresolved(i8));
        }
        if matches!(it.know, Know::Resolved | Know::Acked) && it.home.in_flight() {
            out.push(Action::CommitResolved(i8));
        }
        if it.home == Life::Resolved
            && (it.know == Know::Acked
                || (fault == Some(Fault::CompactBeforeAcknowledgement)
                    && it.know == Know::Resolved)
                || (fault == Some(Fault::CompactWithoutEvidence) && it.know == Know::Lost))
        {
            out.push(Action::CommitCompacted(i8));
        }
        if fault == Some(Fault::LeaveUnresolved)
            && let Life::Unresolved(n) = it.home
            && it.know == Know::Unres(n)
        {
            out.push(Action::Redispatch(i8));
        }
    }

    /// Admission of key `k`'s delivery: evaluated and committed, or refused for the quota.
    fn admit(&self, s: &mut State, k: usize) {
        let kc = &self.cfg.keys[k];
        let h = kc.home;
        let at_slot = self.cfg.fault == Some(Fault::QuotaAtTheSlot)
            && kc.kind != Kind::Plain
            && self.full(s, h);
        if at_slot || (kc.kind == Kind::Effect && !self.admits(s, k)) {
            // `NotAdmitted(…, OutboxBacklogExceeded)`: nothing recorded against the key (L1022),
            // conforming only after the evaluation, and only while its items do not fit (L1079).
            if kc.kind != Kind::Effect || self.fits(s, k) {
                s.broke |= PK;
            }
            s.witness |= WB_REFUSED;
            return;
        }
        let full = self.full(s, h);
        s.done[k] = true;
        for i in self.items_of(k) {
            s.items[i].home = Life::Pending;
        }
        if kc.kind == Kind::Effect {
            if s.witness & WB_REFUSED != 0 {
                s.witness |= WB_RESTORED;
            }
        } else if full {
            s.witness |= WB_GOES_ON;
        }
        if self.over_quota(s) {
            s.broke |= PQ;
        }
    }

    /// A registration of key `k`'s association at the journal; `lost`: its answer is lost.
    fn register(&self, s: &mut State, k: usize, lost: bool) -> Option<()> {
        let mask = self.registrable(s, k)?;
        if lost {
            s.budget[JLOST] -= 1;
        }
        let took = if s.assoc[k] == 0 || s.lost[k] {
            // (R): a journal that holds no registration of the key takes one from the home only
            // while the home holds the key's items `Pending`; once it holds them `Registered` or
            // later, only reconciliation registers the key again (§6.4.1 L1620).
            if self
                .items_of(k)
                .any(|i| !matches!(s.items[i].home, Life::None | Life::Pending))
            {
                s.broke |= PR;
            }
            s.assoc[k] = mask;
            s.lost[k] = false;
            for (i, it) in s.items.iter_mut().enumerate() {
                if mask & (1 << i) != 0 {
                    it.journal = J::Registered;
                    it.dispatched = false;
                }
            }
            // (G): the first association that takes effect is the key's (§6.4.1 L1596).
            if mask != self.key_mask[k] {
                s.broke |= PG;
            }
            let h = usize::from(self.cfg.keys[k].home);
            if self.session_compacted(s, k) && s.term[h] > 0 {
                s.witness |= WB_REG_AFTER;
            }
            true
        } else {
            // The same association again is idempotent; another is quarantined (L1598).
            s.assoc[k] == mask
        };
        if !lost {
            let again = self.cfg.fault == Some(Fault::RegisterAgain);
            for (i, it) in s.items.iter_mut().enumerate() {
                if mask & (1 << i) != 0
                    && (it.home == Life::Pending || (again && it.know == Know::Lost))
                {
                    it.know = if took { Know::Reg } else { Know::Quarantined };
                }
            }
        }
        Some(())
    }

    /// The leader of item `i`'s home dispatches it under attempt `n` (0: under none).
    fn dispatch(&self, s: &mut State, i: usize, n: u8) {
        let k = self.item_key[i];
        let t = s.term[usize::from(self.home(i))];
        let it = &mut s.items[i];
        // (B): registered, under the open authorization of this attempt, after the home committed
        // `Registered` (L1602, L1616).
        if s.assoc[k] != self.key_mask[k]
            || n == 0
            || it.open != n
            || matches!(it.home, Life::None | Life::Pending)
        {
            s.broke |= PB;
        }
        // (N): one attempt outstanding (L1636).
        if self.cfg.recipient == Recipient::NonIdempotent
            && (it.sent > it.again || !it.packets.is_empty())
        {
            s.broke |= PN;
        }
        it.sent = (it.sent + 1).min(3);
        it.dispatched = true;
        it.packets.push((n, t));
        it.packets.sort_unstable();
    }

    /// The recipient handles a dispatch of item `i` under `(n, t)`; `reply` is what reaches the
    /// sender, if it still awaits it.
    fn deliver(&self, s: &mut State, i: usize, n: u8, t: u8, reply: Option<Know>) {
        let term = s.term[usize::from(self.home(i))];
        let it = &mut s.items[i];
        match self.cfg.recipient {
            Recipient::Idempotent => {
                if it.orders == 0 {
                    it.orders = 1;
                }
            }
            Recipient::NonIdempotent => it.orders = (it.orders + 1).min(2),
            Recipient::SeenBeforeCreate => {
                if !it.seen {
                    it.seen = true;
                    it.orders = 1;
                }
            }
        }
        if it.orders > 1 {
            s.broke |= PO;
        }
        if let Some(answer) = reply
            && term == t
            && it.know == Know::Sent(n)
        {
            it.know = answer;
        }
    }

    fn report(&self, s: &mut State, i: usize, lost: bool) -> Option<()> {
        let unknown = s.lost[self.item_key[i]];
        let it = &mut s.items[i];
        let (n, definite) = match it.know {
            Know::Done(n) => (n, true),
            Know::Unknown(n) => (n, false),
            _ => return None,
        };
        let answer = if unknown {
            // A journal that does not know the effect records nothing and answers that it does
            // not: the leader looks it up (§6.4.1 L1620).
            Know::Nothing
        } else if it.journal == J::Open(n) {
            it.open = 0;
            if definite {
                // (V): resolved on the recipient's answer that it made or found the order.
                if it.orders == 0 {
                    s.broke |= PV;
                }
                it.journal = J::Resolved;
                Know::Resolved
            } else if self.retryable() {
                it.journal = J::Retryable(n);
                Know::Retry(n)
            } else {
                it.journal = J::Unresolved(n);
                it.unresolved = n;
                Know::Unres(n)
            }
        } else {
            // Not the latest attempt, or no longer open: the journal answers its state.
            self.learned(it.journal)
        };
        it.know = if lost { Know::Nothing } else { answer };
        if lost {
            s.budget[JLOST] -= 1;
        }
        Some(())
    }
}

impl Model for Outbox {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> {
        let keys = self.cfg.keys.len();
        let item = Item {
            home: Life::None,
            journal: J::None,
            last: 0,
            open: 0,
            unresolved: 0,
            reconciled: 0,
            know: Know::Nothing,
            packets: Vec::new(),
            orders: 0,
            seen: false,
            sent: 0,
            again: 0,
            loss: 0,
            dispatched: false,
            held: 0,
        };
        vec![State {
            term: vec![0; usize::from(self.cfg.homes)],
            journal_up: self.cfg.journal_up,
            recipient_up: true,
            done: vec![false; keys],
            retired: vec![false; keys],
            closed: vec![false; self.sessions],
            compacted: vec![false; self.sessions],
            assoc: vec![0; keys],
            lost: vec![false; keys],
            items: vec![item; self.item_key.len()],
            read: false,
            lookup: false,
            budget: self.cfg.budget,
            witness: 0,
            broke: 0,
        }]
    }

    fn actions(&self, s: &State, out: &mut Vec<Action>) {
        let cfg = &self.cfg;
        for (k, kc) in cfg.keys.iter().enumerate() {
            let k8 = k as u8;
            if !s.done[k]
                && kc.after.is_none_or(|a| s.done[usize::from(a)])
                && self.general_room(s, kc.home)
            {
                out.push(Action::Admit(k8));
            }
            if s.journal_up && self.registrable(s, k).is_some() {
                out.push(Action::Register(k8));
                if s.budget[JLOST] > 0 {
                    out.push(Action::RegisterLost(k8));
                }
            }
            if self
                .items_of(k)
                .any(|i| s.items[i].home == Life::Pending && s.items[i].know == Know::Reg)
            {
                out.push(Action::CommitRegistered(k8));
            }
            if s.budget[REPLACE] > 0
                && s.journal_up
                && self.key_mask[k] != 0
                && !s.lost[k]
                && s.assoc[k] == self.key_mask[k]
            {
                out.push(Action::Replace(k8));
            }
            // §6.4.1 L1620: the journal loses the key's registration, at any point after it took
            // effect while an item of the key is still at its home.
            if s.budget[LOSE] > 0 && s.assoc[k] != 0 && !s.lost[k] && !self.drained(s, k) {
                out.push(Action::Lose(k8));
            }
            if cfg.reconcile && s.journal_up && s.lost[k] && self.lost_reconcilable(s, k) {
                out.push(Action::ReconcileLost(k8));
            }
            if kc.session.is_some()
                && s.done[k]
                && !s.retired[k]
                && (!self.blocks() || self.drained(s, k))
            {
                out.push(Action::Retire(k8));
            }
        }
        for x in 0..self.sessions {
            if !s.closed[x] && self.keys_of(x).all(|k| s.done[k]) {
                out.push(Action::Close(x as u8));
            }
            if s.closed[x]
                && !s.compacted[x]
                && self.keys_of(x).all(|k| s.retired[k])
                && (!self.blocks() || self.keys_of(x).all(|k| self.drained(s, k)))
            {
                out.push(Action::CompactSession(x as u8));
            }
        }
        if cfg.read && !s.read && self.general_room(s, 0) {
            out.push(Action::Read);
        }
        if let Some(k) = cfg.lookup {
            let k = usize::from(k);
            if s.done[k] && !s.lookup && self.general_room(s, cfg.keys[k].home) {
                out.push(Action::Lookup);
            }
        }
        for i in 0..s.items.len() {
            self.item_actions(s, i, out);
        }
        if s.journal_up {
            if s.budget[JDOWN] > 0 {
                out.push(Action::JournalDown);
            }
        } else {
            out.push(Action::JournalUp);
        }
        if s.recipient_up {
            if s.budget[RDOWN] > 0 {
                out.push(Action::RecipientDown);
            }
        } else {
            out.push(Action::RecipientUp);
        }
        if s.budget[ELECT] > 0 {
            for h in 0..cfg.homes {
                out.push(Action::Elect(h));
            }
        }
    }

    fn next_state(&self, last: &State, action: Action) -> Option<State> {
        let mut s = last.clone();
        let fault = self.cfg.fault;
        match action {
            Action::Admit(k) => self.admit(&mut s, usize::from(k)),
            Action::Read => s.read = true,
            Action::Lookup => s.lookup = true,
            Action::Register(k) => self.register(&mut s, usize::from(k), false)?,
            Action::RegisterLost(k) => self.register(&mut s, usize::from(k), true)?,
            Action::CommitRegistered(k) => {
                let k = usize::from(k);
                for i in self.items_of(k) {
                    let it = &mut s.items[i];
                    if it.home == Life::Pending && it.know == Know::Reg {
                        if s.assoc[k] & (1 << i) == 0 || it.journal == J::None {
                            s.broke |= PL;
                        }
                        it.home = Life::Registered;
                    }
                }
            }
            Action::Authorize(i) | Action::AuthorizeLost(i) => {
                let lost = matches!(action, Action::AuthorizeLost(_));
                let i = usize::from(i);
                let k = self.item_key[i];
                if lost {
                    s.budget[JLOST] -= 1;
                }
                let known = !s.lost[k];
                let it = &mut s.items[i];
                let allowed = known
                    && s.assoc[k] & (1 << i) != 0
                    && matches!(it.journal, J::Registered | J::Retryable(_) | J::Another(_));
                if allowed {
                    // (N): no automatic replacement attempt without idempotency (L1636).
                    if self.cfg.recipient == Recipient::NonIdempotent
                        && matches!(it.journal, J::Retryable(_))
                    {
                        s.broke |= PN;
                    }
                    // (P): no attempt before the home has committed `Registered` (L1616).
                    if matches!(it.home, Life::None | Life::Pending) {
                        s.broke |= PP;
                    }
                    it.last += 1;
                    it.journal = J::Open(it.last);
                    it.open = it.last;
                }
                it.know = if allowed && !lost {
                    Know::Auth(it.last)
                } else {
                    Know::Nothing
                };
            }
            Action::Send(i) | Action::SendEarly(i) => {
                let i = usize::from(i);
                let n = match s.items[i].know {
                    Know::Auth(n) => n,
                    _ => 0,
                };
                self.dispatch(&mut s, i, n);
                s.items[i].know = Know::Sent(n);
            }
            Action::SendHeld(i) => {
                // The fault: an attempt under an authorization of the lost registration, sent
                // after the leader found the loss and reported it (L1620).
                let i = usize::from(i);
                let n = s.items[i].held;
                s.items[i].held = 0;
                self.dispatch(&mut s, i, n);
            }
            Action::Deliver(i, n, t)
            | Action::DeliverReplyLost(i, n, t)
            | Action::DeliverAmbiguous(i, n, t)
            | Action::PacketLost(i, n, t)
            | Action::Crash(i, n, t) => {
                let i = usize::from(i);
                let pos = s.items[i].packets.iter().position(|&p| p == (n, t))?;
                s.items[i].packets.remove(pos);
                match action {
                    Action::Deliver(..) => self.deliver(&mut s, i, n, t, Some(Know::Done(n))),
                    Action::DeliverReplyLost(..) => {
                        s.budget[RLOST] -= 1;
                        self.deliver(&mut s, i, n, t, None);
                    }
                    Action::DeliverAmbiguous(..) => {
                        s.budget[AMBIG] -= 1;
                        self.deliver(&mut s, i, n, t, Some(Know::Unknown(n)));
                    }
                    Action::PacketLost(..) => s.budget[PLOST] -= 1,
                    _ => {
                        // Seen written, and no order: the crash between the two (L1634).
                        s.budget[CRASH] -= 1;
                        s.items[i].seen = true;
                    }
                }
            }
            Action::Timeout(i) | Action::EarlyTimeout(i) => {
                if matches!(action, Action::EarlyTimeout(_)) {
                    s.budget[EARLY] -= 1;
                }
                let it = &mut s.items[usize::from(i)];
                let Know::Sent(n) = it.know else {
                    return None;
                };
                it.know = Know::Unknown(n);
            }
            Action::CommitDispatching(i) => {
                let it = &mut s.items[usize::from(i)];
                let n = it.know.attempt()?;
                if it.last < n {
                    s.broke |= PL;
                }
                if it.unreconciled() {
                    s.broke |= PU;
                }
                it.home = Life::Dispatching(n);
            }
            Action::Report(i) => self.report(&mut s, usize::from(i), false)?,
            Action::ReportLost(i) => self.report(&mut s, usize::from(i), true)?,
            Action::CommitUnresolved(i) => {
                let i = usize::from(i);
                let known = !s.lost[self.item_key[i]];
                let it = &mut s.items[i];
                match it.know {
                    Know::Unres(n) => {
                        if it.unresolved < n {
                            s.broke |= PL;
                        }
                        it.home = Life::Unresolved(n);
                    }
                    Know::Lost => {
                        // §6.4.1 L1620 (and L1616: "An item enters it from `Registered` as
                        // well"): under the last attempt the home recorded, 0 for none.
                        let n = match it.home {
                            Life::Registered => 0,
                            Life::Dispatching(n) => n,
                            _ => return None,
                        };
                        if known {
                            s.broke |= PL;
                        }
                        it.home = Life::Unresolved(n);
                        it.loss |= LG_NEED;
                    }
                    _ => return None,
                }
            }
            Action::CommitResolved(i) => {
                let it = &mut s.items[usize::from(i)];
                if !matches!(it.journal, J::Resolved | J::Acked) {
                    s.broke |= PL;
                }
                if it.unreconciled() {
                    s.broke |= PU;
                }
                it.home = Life::Resolved;
            }
            Action::Acknowledge(i) | Action::AcknowledgeLost(i) => {
                let lost = matches!(action, Action::AcknowledgeLost(_));
                if lost {
                    s.budget[JLOST] -= 1;
                }
                let i = usize::from(i);
                let known = !s.lost[self.item_key[i]];
                let it = &mut s.items[i];
                let acked = known && matches!(it.journal, J::Resolved | J::Acked);
                if acked {
                    it.journal = J::Acked;
                }
                it.know = if acked && !lost {
                    Know::Acked
                } else {
                    Know::Nothing
                };
            }
            Action::CommitCompacted(i) => {
                let i = usize::from(i);
                let lost = s.lost[self.item_key[i]];
                let it = &mut s.items[i];
                if it.journal != J::Acked {
                    s.broke |= PC;
                }
                if lost && it.know == Know::Acked {
                    it.loss |= LG_HELD_ACK;
                }
                it.home = Life::Compacted;
            }
            Action::JournalLookup(i) => {
                let i = usize::from(i);
                let k = self.item_key[i];
                let resumed = s.term[usize::from(self.home(i))] > 0;
                let lost = s.lost[k];
                if lost {
                    // `unknown`: no registration for an item its home holds `Registered` or later
                    // (§6.4.1 L1620). "From then on its leader sends no attempt under an
                    // authorization of that registration, and reports to reconciliation those
                    // that it holds": each of the key's items, this one included.
                    for j in self.items_of(k) {
                        let it = &mut s.items[j];
                        if let Know::Auth(n) = it.know {
                            it.know = Know::Lost;
                            it.loss |= LG_WITHHELD;
                            if fault == Some(Fault::SendAfterLoss) {
                                it.held = n;
                            }
                        }
                    }
                    s.items[i].know = Know::Lost;
                } else {
                    let it = &mut s.items[i];
                    if resumed && matches!(it.journal, J::Open(_)) {
                        s.witness |= WB_RESUMED;
                    }
                    it.know = self.learned(it.journal);
                }
            }
            Action::Redispatch(i) => {
                // The fault: the home leaves `UnresolvedDelivery` by itself and retries blind.
                let it = &mut s.items[usize::from(i)];
                let Life::Unresolved(n) = it.home else {
                    return None;
                };
                if it.unreconciled() {
                    s.broke |= PU;
                }
                s.broke |= PL;
                it.home = Life::Dispatching(n);
                it.know = Know::Auth(n);
            }
            Action::Reconcile(i) => {
                let it = &mut s.items[usize::from(i)];
                let J::Unresolved(n) = it.journal else {
                    return None;
                };
                it.reconciled = n;
                if it.orders > 0 {
                    it.journal = J::Resolved;
                } else {
                    it.journal = J::Another(n);
                    it.again = (it.again + 1).min(3);
                }
            }
            Action::Retire(k) => s.retired[usize::from(k)] = true,
            Action::Close(x) => s.closed[usize::from(x)] = true,
            Action::CompactSession(x) => s.compacted[usize::from(x)] = true,
            Action::JournalDown => {
                s.budget[JDOWN] -= 1;
                s.journal_up = false;
            }
            Action::JournalUp => s.journal_up = true,
            Action::RecipientDown => {
                s.budget[RDOWN] -= 1;
                s.recipient_up = false;
            }
            Action::RecipientUp => s.recipient_up = true,
            Action::Elect(h) => {
                s.budget[ELECT] -= 1;
                s.term[usize::from(h)] += 1;
                for (i, it) in s.items.iter_mut().enumerate() {
                    if self.home(i) == h {
                        it.know = Know::Nothing;
                        it.held = 0;
                    }
                }
            }
            Action::Replace(k) => {
                s.budget[REPLACE] -= 1;
                let k = usize::from(k);
                if fault == Some(Fault::ReplacementAccepted) {
                    s.assoc[k] = self.key_mask[k] | 0x80;
                    s.broke |= PG;
                }
            }
            Action::Forget(i) => {
                // The journal loses the authorization it gave (L2796's failing variant).
                s.budget[FORGET] -= 1;
                let it = &mut s.items[usize::from(i)];
                it.journal = J::Registered;
                it.last = 0;
            }
            Action::Lose(k) => {
                // The journal loses the key's registration and everything under it (§6.4.1
                // L1620): from now on it answers for the key as for one it never registered.
                s.budget[LOSE] -= 1;
                s.lost[usize::from(k)] = true;
            }
            Action::ReconcileLost(k) => {
                // The operator, through the test journal's reconciliation interface (§6.4.5
                // L1781), records the key's complete association anew from the outbox item, and
                // for each item what reconciliation found (§6.4.1 L1620).
                let k = usize::from(k);
                s.lost[k] = false;
                s.assoc[k] = self.key_mask[k];
                let blind = fault == Some(Fault::BlindReregistration);
                // L1620: "What the recipient holds does not prove it"; the fault of L2856 takes it
                // for proof.
                let proof_from_orders = blind || fault == Some(Fault::UnseenAuthorization);
                let idempotent = self.cfg.recipient != Recipient::NonIdempotent;
                for i in self.items_of(k) {
                    let it = &mut s.items[i];
                    match it.home {
                        Life::Resolved => {
                            // The compaction evidence in place of the journal's acknowledgement.
                            if it.journal != J::Acked {
                                it.loss |= LG_EVIDENCE;
                            }
                            it.journal = J::Acked;
                        }
                        Life::Unresolved(_) => {
                            it.reconciled = it.last;
                            it.loss &= !LG_NEED;
                            if it.orders > 0 && !blind {
                                // The order found at the recipient: resolved (§6.4.4 L1770:
                                // "confirming an existing order").
                                it.journal = J::Resolved;
                                it.loss |= LG_FOUND;
                            } else if idempotent || !it.dispatched || proof_from_orders {
                                // One further attempt under the new registration: the
                                // recipient's idempotency makes it safe, or no attempt under the
                                // lost registration was dispatched and none can still be
                                // (`lost_reconcilable`); or, the faults, on a finding of no order
                                // or on none.
                                it.journal = J::Another(it.last);
                                it.again = (it.again + 1).min(3);
                                it.loss |= LG_ANOTHER;
                            } else {
                                // An attempt was dispatched and made no order that the
                                // recipient holds: without either ground, the item stays
                                // quarantined (L1620).
                                it.journal = J::Quarantined;
                                it.loss |= LG_QUARANTINED;
                            }
                        }
                        _ => {}
                    }
                    it.dispatched = false;
                }
            }
        }
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always(G_, |_, s: &State| s.broke & PG == 0),
            Property::always(B_, |_, s: &State| s.broke & PB == 0),
            Property::always(N_, |_, s: &State| s.broke & PN == 0),
            Property::always(O_, |_, s: &State| s.broke & PO == 0),
            Property::always(V_, |_, s: &State| s.broke & PV == 0),
            Property::always(U_, |_, s: &State| s.broke & PU == 0),
            Property::always(C_, |_, s: &State| s.broke & PC == 0),
            Property::always(L_, |_, s: &State| s.broke & PL == 0),
            Property::always(Q_, |_, s: &State| s.broke & PQ == 0),
            Property::always(K_, |_, s: &State| s.broke & PK == 0),
            Property::always(R_, |_, s: &State| s.broke & PR == 0),
            Property::always(P_, |_, s: &State| s.broke & PP == 0),
            Property::sometimes(W_REFUSED, |_, s: &State| s.witness & WB_REFUSED != 0),
            Property::sometimes(W_GOES_ON, |_, s: &State| s.witness & WB_GOES_ON != 0),
            Property::sometimes(W_RESTORED, |_, s: &State| s.witness & WB_RESTORED != 0),
            Property::sometimes(W_REG_AFTER, |_, s: &State| s.witness & WB_REG_AFTER != 0),
            Property::sometimes(W_RESUMED, |_, s: &State| s.witness & WB_RESUMED != 0),
            Property::sometimes(W_RETIRED_PENDING, |m: &Outbox, s: &State| {
                s.items
                    .iter()
                    .enumerate()
                    .any(|(i, it)| s.retired[m.item_key[i]] && it.home == Life::Pending)
            }),
            Property::sometimes(W_COMPACTED_PENDING, |m: &Outbox, s: &State| {
                s.items.iter().enumerate().any(|(i, it)| {
                    m.session_compacted(s, m.item_key[i]) && it.home == Life::Pending
                })
            }),
            Property::sometimes(W_COMPACTED_UNRESOLVED, |m: &Outbox, s: &State| {
                s.items.iter().enumerate().any(|(i, it)| {
                    m.session_compacted(s, m.item_key[i]) && matches!(it.home, Life::Unresolved(_))
                })
            }),
            Property::sometimes(W_UNRESOLVED, |_, s: &State| {
                s.items
                    .iter()
                    .any(|it| matches!(it.home, Life::Unresolved(_)))
            }),
            Property::sometimes(W_ANOTHER, |_, s: &State| {
                s.items
                    .iter()
                    .any(|it| it.again > 0 && matches!(it.home, Life::Resolved | Life::Compacted))
            }),
            Property::sometimes(W_TWO, |m: &Outbox, s: &State| {
                (0..m.cfg.keys.len()).any(|k| m.items_of(k).count() == 2 && m.drained(s, k))
            }),
            // Only a lost registration takes an item to `UnresolvedDelivery` under no attempt.
            Property::sometimes(W_LOST_REGISTERED, |_, s: &State| {
                s.items.iter().any(|it| it.home == Life::Unresolved(0))
            }),
            Property::sometimes(W_LOST_DISPATCHING, |_, s: &State| {
                s.items.iter().any(|it| {
                    it.loss & LG_NEED != 0 && matches!(it.home, Life::Unresolved(n) if n > 0)
                })
            }),
            Property::sometimes(W_LOST_FOUND, |_, s: &State| {
                s.items.iter().any(|it| {
                    it.loss & LG_FOUND != 0 && matches!(it.home, Life::Resolved | Life::Compacted)
                })
            }),
            Property::sometimes(W_LOST_ANOTHER, |_, s: &State| {
                s.items.iter().any(|it| {
                    it.loss & LG_ANOTHER != 0 && matches!(it.home, Life::Resolved | Life::Compacted)
                })
            }),
            Property::sometimes(W_LOST_EVIDENCE, |_, s: &State| {
                s.items
                    .iter()
                    .any(|it| it.loss & LG_EVIDENCE != 0 && it.home == Life::Compacted)
            }),
            Property::sometimes(W_LOST_HELD_ACK, |_, s: &State| {
                s.items.iter().any(|it| it.loss & LG_HELD_ACK != 0)
            }),
            Property::sometimes(W_LOST_WITHHELD, |_, s: &State| {
                s.items.iter().any(|it| {
                    it.loss & (LG_WITHHELD | LG_ANOTHER) == LG_WITHHELD | LG_ANOTHER
                        && matches!(it.home, Life::Resolved | Life::Compacted)
                })
            }),
            Property::sometimes(W_LOST_QUARANTINED, |_, s: &State| {
                s.items.iter().any(|it| {
                    it.loss & LG_QUARANTINED != 0 && matches!(it.home, Life::Unresolved(_))
                })
            }),
        ]
    }
}

// ----- progress ----------------------------------------------------------------------------------

/// An obligation of §2.5 that a configuration owes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Owed {
    /// Key decided (rows 1 and 2).
    Decided(u8),
    /// The strict read answered (row 1).
    Read,
    /// The retry answered from its key's record (row 1).
    Lookup,
    /// Item compacted: outbox headroom returns (row 3).
    Compacted(u8),
    /// Key's completion retired (row 5).
    Retired(u8),
    /// Session compacted (row 5).
    SessionCompacted(u8),
}

impl Outbox {
    fn discharged(&self, s: &State, o: Owed) -> bool {
        match o {
            Owed::Decided(k) => s.done[usize::from(k)],
            Owed::Read => s.read,
            Owed::Lookup => s.lookup,
            Owed::Compacted(i) => s.items[usize::from(i)].home == Life::Compacted,
            Owed::Retired(k) => s.retired[usize::from(k)],
            Owed::SessionCompacted(x) => s.compacted[usize::from(x)],
        }
    }

    /// Every obligation of the configuration: each key decided, each item compacted, each key
    /// with a session retired, each session compacted, the read and the retry answered.
    fn every_obligation(&self) -> Vec<Owed> {
        let mut owed = Vec::new();
        for (k, kc) in self.cfg.keys.iter().enumerate() {
            owed.push(Owed::Decided(k as u8));
            if kc.session.is_some() {
                owed.push(Owed::Retired(k as u8));
            }
        }
        for i in 0..self.item_key.len() {
            owed.push(Owed::Compacted(i as u8));
        }
        for x in 0..self.sessions {
            owed.push(Owed::SessionCompacted(x as u8));
        }
        if self.cfg.read {
            owed.push(Owed::Read);
        }
        if self.cfg.lookup.is_some() {
            owed.push(Owed::Lookup);
        }
        owed
    }
}

struct Progress {
    states: usize,
    stuck: Vec<String>,
}

fn fingerprint(s: &State) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// The reachable graph, and for each obligation owed every strongly connected component in which
/// it stays undischarged while every fair action enabled throughout is taken inside: a weakly fair
/// behaviour that never discharges it.
fn progress(model: &Outbox, owed: &[Owed]) -> Progress {
    let mut ids: HashMap<u64, u32> = HashMap::new();
    let mut states: Vec<State> = Vec::new();
    let mut edges: Vec<Vec<(Action, u32)>> = Vec::new();
    let mut queue = VecDeque::new();
    for s in model.init_states() {
        ids.insert(fingerprint(&s), states.len() as u32);
        queue.push_back(states.len() as u32);
        states.push(s);
    }
    let mut actions = Vec::new();
    while let Some(id) = queue.pop_front() {
        actions.clear();
        let s = states[id as usize].clone();
        model.actions(&s, &mut actions);
        let mut out = Vec::new();
        for a in actions.drain(..) {
            let Some(t) = model.next_state(&s, a.clone()) else {
                continue;
            };
            let f = fingerprint(&t);
            let next = match ids.get(&f) {
                Some(&n) => n,
                None => {
                    let n = states.len() as u32;
                    ids.insert(f, n);
                    states.push(t);
                    queue.push_back(n);
                    n
                }
            };
            out.push((a, next));
        }
        let at = id as usize;
        if edges.len() <= at {
            edges.resize_with(at + 1, Vec::new);
        }
        edges[at] = out;
    }
    edges.resize_with(states.len(), Vec::new);
    let mut stuck = Vec::new();
    for comp in tarjan(&edges) {
        let left: Vec<Owed> = owed
            .iter()
            .copied()
            .filter(|&o| {
                comp.iter()
                    .all(|&v| !model.discharged(&states[v as usize], o))
            })
            .collect();
        if left.is_empty() {
            continue;
        }
        let members: HashSet<u32> = comp.iter().copied().collect();
        let mut always: Option<HashSet<Action>> = None;
        for &v in &comp {
            let here: HashSet<Action> = edges[v as usize]
                .iter()
                .filter(|(a, _)| a.fair())
                .map(|(a, _)| a.clone())
                .collect();
            always = Some(match always {
                None => here,
                Some(prev) => prev.intersection(&here).cloned().collect(),
            });
        }
        let always = always.unwrap_or_default();
        let inside: HashSet<&Action> = comp
            .iter()
            .flat_map(|&v| {
                edges[v as usize]
                    .iter()
                    .filter(|(_, t)| members.contains(t))
                    .map(|(a, _)| a)
            })
            .collect();
        if always.iter().all(|a| inside.contains(a)) {
            stuck.push(format!(
                "{left:?} undischarged in a fair component of {} state(s), e.g. {:?}",
                comp.len(),
                states[comp[0] as usize]
            ));
        }
    }
    Progress {
        states: states.len(),
        stuck,
    }
}

/// Tarjan's strongly connected components, iteratively.
fn tarjan(edges: &[Vec<(Action, u32)>]) -> Vec<Vec<u32>> {
    let n = edges.len();
    let mut index = vec![u32::MAX; n];
    let mut low = vec![0u32; n];
    let mut on_stack = vec![false; n];
    let mut stack: Vec<u32> = Vec::new();
    let mut out = Vec::new();
    let mut next = 0u32;
    for root in 0..n {
        if index[root] != u32::MAX {
            continue;
        }
        let mut call: Vec<(u32, usize)> = vec![(root as u32, 0)];
        index[root] = next;
        low[root] = next;
        next += 1;
        stack.push(root as u32);
        on_stack[root] = true;
        while let Some(&mut (v, ref mut i)) = call.last_mut() {
            let vu = v as usize;
            if *i < edges[vu].len() {
                let w = edges[vu][*i].1 as usize;
                *i += 1;
                if index[w] == u32::MAX {
                    index[w] = next;
                    low[w] = next;
                    next += 1;
                    stack.push(w as u32);
                    on_stack[w] = true;
                    call.push((w as u32, 0));
                } else if on_stack[w] {
                    low[vu] = low[vu].min(index[w]);
                }
            } else {
                call.pop();
                if let Some(&(p, _)) = call.last() {
                    low[p as usize] = low[p as usize].min(low[vu]);
                }
                if low[vu] == index[vu] {
                    let mut comp = Vec::new();
                    loop {
                        let w = stack.pop().expect("on the stack");
                        on_stack[w as usize] = false;
                        comp.push(w);
                        if w == v {
                            break;
                        }
                    }
                    out.push(comp);
                }
            }
        }
    }
    out
}

// ----- the runs ----------------------------------------------------------------------------------

struct Found {
    states: usize,
    broken: Vec<&'static str>,
    witnessed: Vec<&'static str>,
    paths: Vec<String>,
}

fn safety(cfg: Config) -> Found {
    let checker = Outbox::new(cfg).checker().spawn_bfs().join();
    let discoveries = checker.discoveries();
    let mut broken: Vec<&'static str> = discoveries
        .keys()
        .copied()
        .filter(|n| !n.starts_with("witness"))
        .collect();
    broken.sort_unstable();
    let witnessed = discoveries
        .keys()
        .copied()
        .filter(|n| n.starts_with("witness"))
        .collect();
    let paths = broken
        .iter()
        .map(|name| {
            let actions: Vec<String> = discoveries[name]
                .clone()
                .into_actions()
                .iter()
                .map(|a| format!("{a:?}"))
                .collect();
            format!("{name}:\n  {}", actions.join("\n  "))
        })
        .collect();
    Found {
        states: checker.unique_state_count(),
        broken,
        witnessed,
        paths,
    }
}

/// Safety and progress of one configuration with no fault: nothing may break, no obligation of
/// `owed` (every obligation where `None`) be left undischarged by a fair behaviour, and each
/// witness named must be reached.
#[track_caller]
fn holds(name: &str, cfg: Config, owed: Option<&[Owed]>, witnesses: &[&str]) {
    let started = Instant::now();
    let found = safety(cfg.clone());
    assert!(
        found.broken.is_empty(),
        "{name}: {} states, broken: {:?}\n{}",
        found.states,
        found.broken,
        found.paths.join("\n")
    );
    for w in witnesses {
        assert!(
            found.witnessed.contains(w),
            "{name}: {w} not reached ({} states)",
            found.states
        );
    }
    let model = Outbox::new(cfg);
    let owed = owed.map_or_else(|| model.every_obligation(), <[Owed]>::to_vec);
    let p = progress(&model, &owed);
    assert_eq!(
        p.states, found.states,
        "{name}: the enumeration finds the states stateright checked"
    );
    assert!(
        p.stuck.is_empty(),
        "{name}: progress fails:\n{}",
        p.stuck.join("\n")
    );
    eprintln!(
        "{name}: {} states, every property holds, every obligation of {owed:?} discharged \
         ({:.1?})",
        p.states,
        started.elapsed()
    );
}

/// The safety properties by their bits.
const PROPERTIES: [(u16, &str); 12] = [
    (PG, G_),
    (PB, B_),
    (PN, N_),
    (PO, O_),
    (PV, V_),
    (PU, U_),
    (PC, C_),
    (PL, L_),
    (PQ, Q_),
    (PK, K_),
    (PR, R_),
    (PP, P_),
];

/// A counterexample's actions up to the first state that breaks the property: `stateright` keeps
/// the latest state it found breaking it, and the steps after the first are no part of it.
fn trimmed(model: &Outbox, path: Vec<Action>, property: &str) -> Vec<String> {
    let bit = PROPERTIES
        .iter()
        .find(|(_, n)| *n == property)
        .map(|(b, _)| *b)
        .expect("a safety property");
    let mut s = model.init_states().remove(0);
    let mut out = Vec::new();
    for a in path {
        if s.broke & bit != 0 {
            break;
        }
        out.push(format!("{a:?}"));
        s = model.next_state(&s, a).expect("a step of the path");
    }
    out
}

/// A fault's run must break each property named, with a replayable counterexample.
#[track_caller]
fn fails(name: &str, cfg: Config, properties: &[&'static str]) {
    let started = Instant::now();
    let checker = Outbox::new(cfg.clone())
        .checker()
        .finish_when(HasDiscoveries::AllOf(properties.iter().copied().collect()))
        .spawn_bfs()
        .join();
    let replay = Outbox::new(cfg);
    for &property in properties {
        let path = checker.discovery(property);
        assert!(
            path.is_some(),
            "{name} must break {property}; found {:?}",
            checker.discoveries().keys()
        );
        let actions = trimmed(
            &replay,
            path.expect("a counterexample").into_actions(),
            property,
        );
        eprintln!(
            "{name}: {property} broken in {} steps: {}",
            actions.len(),
            actions.join(", ")
        );
    }
    eprintln!(
        "{name}: {} states ({:.1?})",
        checker.unique_state_count(),
        started.elapsed()
    );
}

/// A fault's run must leave an obligation of `owed` undischarged in a fair component; and, where
/// `safe`, break no safety property, so that the progress check alone finds it.
#[track_caller]
fn stuck(name: &str, cfg: Config, owed: &[Owed], safe: bool) {
    let started = Instant::now();
    if safe {
        let found = safety(cfg.clone());
        assert!(
            found.broken.is_empty(),
            "{name} breaks no safety property: {:?}\n{}",
            found.broken,
            found.paths.join("\n")
        );
    }
    let p = progress(&Outbox::new(cfg), owed);
    assert!(
        !p.stuck.is_empty(),
        "{name}: the progress check must find an obligation of {owed:?} left undischarged ({} \
         states)",
        p.states
    );
    eprintln!(
        "{name}: {} fair component(s) among {} states, e.g. {} ({:.1?})",
        p.stuck.len(),
        p.states,
        p.stuck[0],
        started.elapsed()
    );
}

// ----- the configurations ------------------------------------------------------------------------

/// One effect-producing request with one item, its session reclaimed.
fn one_item(recipient: Recipient) -> Config {
    Config::new(recipient, vec![effect(0, &[1], Some(0))])
}

/// §7.3's drain test (L2484–L2489): the journal unavailable at the start, a quota of one item,
/// two effect-producing requests, a mutation that enqueues an effect only on a condition it finds
/// false, a strict read and a retry of the first key.
fn drain(recipient: Recipient) -> Config {
    let mut c = Config::new(
        recipient,
        vec![
            effect(0, &[1], Some(0)),
            effect(0, &[1], Some(1)),
            without(Kind::Conditional, 0, Some(1)),
        ],
    );
    c.home_quota = 1;
    c.group_quota = 1;
    c.journal_up = false;
    c.read = true;
    c.lookup = Some(0);
    c
}

/// L2800: a recipient without idempotency, one ambiguous reply, and no reconciliation ever: the
/// item of key 0 may be left `UnresolvedDelivery` for ever. Its quota (two bytes, one item) is
/// then full, and key 1's item, whose caller sends once key 0 is decided, never fits; key 2
/// enqueues an effect only on a condition it finds false, key 3 has none. A general budget of two
/// completions makes reclamation matter.
fn scoped() -> Config {
    let mut first_full = effect(0, &[2], None);
    first_full.after = Some(0);
    let mut c = Config::new(
        Recipient::NonIdempotent,
        vec![
            effect(0, &[2], Some(0)),
            first_full,
            without(Kind::Conditional, 0, Some(1)),
            without(Kind::Plain, 0, Some(1)),
        ],
    );
    c.home_quota = 2;
    c.group_quota = 2;
    c.general = 2;
    c.read = true;
    c.lookup = Some(0);
    c.reconcile = false;
    c.with(AMBIG, 1)
}

/// What L2800 owes with the delivery unresolved for ever: work without effects, the read, the
/// retry, and the reclamation of the completion that produced the item and of its session. Key
/// 1 (row 2, its quota full) and the items (row 3, no reconciliation) are suspended.
const SCOPED_OWED: [Owed; 10] = [
    Owed::Decided(0),
    Owed::Decided(2),
    Owed::Decided(3),
    Owed::Read,
    Owed::Lookup,
    Owed::Retired(0),
    Owed::SessionCompacted(0),
    Owed::Retired(2),
    Owed::Retired(3),
    Owed::SessionCompacted(1),
];

/// Two homes of one group (L1096): key 0 at home 0 with an item, key 1 at home 1 with an item,
/// key 2 at home 1 without; each home's quota one item, and the group's one item, so that home
/// 0's outbox can refuse home 1's effects.
fn two_homes() -> Config {
    let mut c = Config::new(
        Recipient::NonIdempotent,
        vec![
            effect(0, &[1], Some(0)),
            effect(1, &[1], None),
            without(Kind::Plain, 1, None),
        ],
    );
    c.homes = 2;
    c.home_quota = 1;
    c.group_quota = 1;
    c.with(AMBIG, 1)
}

// ----- the cases that hold -----------------------------------------------------------------------

/// The lifecycle at an idempotent recipient with a change of leader, a lost journal answer, a
/// lost dispatch, an ambiguous reply and a timer that fires early: every retry is safe by
/// `createIfAbsent` (§6.4.2 L1634), and the item is resolved and compacted.
#[test]
fn the_lifecycle_at_an_idempotent_recipient() {
    let cfg = one_item(Recipient::Idempotent)
        .with(ELECT, 1)
        .with(JLOST, 1)
        .with(PLOST, 1)
        .with(AMBIG, 1)
        .with(EARLY, 1);
    holds("idempotent", cfg, None, &[W_RESUMED, W_RETIRED_PENDING]);
}

/// The lifecycle at an idempotent recipient with the journal and the recipient each down for a
/// while, a lost reply and a change of leader (§6.4.5 L1778, L1779).
#[test]
fn the_lifecycle_with_dependencies_down() {
    let cfg = one_item(Recipient::Idempotent)
        .with(ELECT, 1)
        .with(JDOWN, 1)
        .with(RDOWN, 1)
        .with(RLOST, 1);
    holds("dependencies down", cfg, None, &[W_COMPACTED_PENDING]);
}

/// The lifecycle at a recipient without idempotency (§6.4.2 L1636, §7.6 L2654: "an ambiguous
/// non-idempotent recipient"): an unknown outcome leaves the item `UnresolvedDelivery`, which the
/// operator's reconciliation alone resolves, or answers with one further attempt; a change of
/// leader and a lost journal answer, after which a leader finds an attempt it did not get.
#[test]
fn the_lifecycle_at_a_recipient_without_idempotency() {
    let cfg = one_item(Recipient::NonIdempotent)
        .with(ELECT, 1)
        .with(JLOST, 1)
        .with(PLOST, 1)
        .with(AMBIG, 1);
    holds(
        "without idempotency",
        cfg,
        None,
        &[W_UNRESOLVED, W_ANOTHER, W_RESUMED],
    );
    let cfg = one_item(Recipient::NonIdempotent)
        .with(EARLY, 1)
        .with(RLOST, 1)
        .with(JDOWN, 1);
    holds(
        "without idempotency, an early timer",
        cfg,
        None,
        &[W_UNRESOLVED, W_COMPACTED_UNRESOLVED],
    );
    let cfg = one_item(Recipient::NonIdempotent)
        .with(ELECT, 2)
        .with(JLOST, 1)
        .with(EARLY, 1)
        .with(AMBIG, 1);
    holds(
        "without idempotency, two changes of leader",
        cfg,
        None,
        &[W_UNRESOLVED, W_ANOTHER, W_RESUMED],
    );
}

/// §7.6 L2655: two effects in one request committed with the journal unavailable; the result
/// retired and the session compacted; a change of leader; the journal back; then the original
/// complete association registered from the outbox items alone, and both items resolved and
/// compacted. With L2656's attempt to replace the journaled key's effect set, quarantined.
#[test]
fn two_effects_in_one_request() {
    let mut cfg = Config::new(Recipient::Idempotent, vec![effect(0, &[1, 1], Some(0))])
        .with(ELECT, 1)
        .with(REPLACE, 1);
    cfg.journal_up = false;
    holds(
        "two effects",
        cfg,
        None,
        &[W_REG_AFTER, W_RETIRED_PENDING, W_COMPACTED_PENDING, W_TWO],
    );
    let mut cfg =
        Config::new(Recipient::NonIdempotent, vec![effect(0, &[1, 1], Some(0))]).with(AMBIG, 1);
    cfg.journal_up = false;
    holds(
        "two effects without idempotency",
        cfg,
        None,
        &[W_UNRESOLVED, W_TWO],
    );
    let cfg = Config::new(Recipient::NonIdempotent, vec![effect(0, &[1, 1], Some(0))])
        .with(ELECT, 1)
        .with(JLOST, 1)
        .with(EARLY, 1)
        .with(AMBIG, 1);
    holds(
        "two effects without idempotency, a change of leader",
        cfg,
        None,
        &[W_UNRESOLVED, W_ANOTHER, W_RESUMED, W_TWO],
    );
}

/// §7.3's drain test (L2484–L2489): with the journal unavailable, the first item fills the
/// quota; the second effect-producing request is refused `OutboxBacklogExceeded` after its
/// evaluation and nothing is recorded; the conditional mutation, the read and the retry go on;
/// once the journal recovers and the item drains, the second request commits.
#[test]
fn the_drain_test() {
    holds(
        "drain",
        drain(Recipient::Idempotent),
        None,
        &[W_REFUSED, W_GOES_ON, W_RESTORED, W_RETIRED_PENDING],
    );
}

/// §7.3 L2491: the drain test repeated with an `UnresolvedDelivery`, during which completions are
/// retired and sessions compacted, and then resolved through the reconciliation interface,
/// after which admission resumes.
#[test]
fn the_drain_test_with_an_unresolved_delivery() {
    holds(
        "drain, unresolved",
        drain(Recipient::NonIdempotent).with(AMBIG, 1),
        None,
        &[W_REFUSED, W_GOES_ON, W_RESTORED, W_COMPACTED_UNRESOLVED],
    );
}

/// L2800, scoped progress: with one `UnresolvedDelivery` left unresolved for ever, work without
/// effects, the strict read, the retry, and the retirement of the completion that produced the
/// item and the compaction of its session all complete (L1078: it never suspends rows 1 or 5).
#[test]
fn scoped_progress_with_a_delivery_unresolved_for_ever() {
    holds(
        "scoped",
        scoped(),
        Some(&SCOPED_OWED[..]),
        &[W_COMPACTED_UNRESOLVED, W_REFUSED, W_GOES_ON, W_UNRESOLVED],
    );
}

/// Two homes of one group (L1096, §2.4 L1008): home 0's item holds the group's quota, home 1's
/// effect-producing request is refused although its own quota is empty, its request without
/// effects goes on, and the reconciliation of home 0's item restores the capacity.
#[test]
fn a_group_quota_shared_by_two_homes() {
    holds(
        "two homes",
        two_homes().with(ELECT, 1),
        None,
        &[W_REFUSED, W_GOES_ON, W_RESTORED],
    );
    holds(
        "two homes, two changes of leader",
        two_homes().with(ELECT, 2).with(JLOST, 1),
        None,
        &[W_REFUSED, W_GOES_ON, W_RESTORED, W_RESUMED],
    );
}

/// Every fault of the lifecycle at once, once each, at each recipient: a change of leader, the
/// journal and the recipient down, a lost journal answer, a lost and an ambiguous reply, a lost
/// dispatch and a timer that fires early.
#[test]
fn the_lifecycle_under_every_fault_at_once() {
    for recipient in [Recipient::Idempotent, Recipient::NonIdempotent] {
        let cfg = one_item(recipient)
            .with(ELECT, 1)
            .with(JDOWN, 1)
            .with(RDOWN, 1)
            .with(JLOST, 1)
            .with(RLOST, 1)
            .with(AMBIG, 1)
            .with(PLOST, 1)
            .with(EARLY, 1);
        holds(
            &format!("every fault, {recipient:?}"),
            cfg,
            None,
            &[W_RESUMED],
        );
    }
}

/// Every combination of up to three of the lifecycle's nine faults, once each, at each recipient,
/// for a key with one item (130), and of up to two for a key with two items (46): 352
/// configurations, each of which holds, every obligation owed. The journal's loss of a
/// registration (§6.4.1 L1620) is one of them, with the leader's and the operator's answers to
/// it. Where a dispatch may be lost as well, at a recipient without idempotency, row 3 is
/// suspended for the items: reconciliation may keep one quarantined for ever (L1620), and every
/// other obligation is owed.
#[test]
fn every_combination_of_faults_holds() {
    let started = Instant::now();
    let faults = [ELECT, JDOWN, RDOWN, JLOST, RLOST, AMBIG, PLOST, EARLY, LOSE];
    let mut configs = Vec::new();
    for recipient in [Recipient::Idempotent, Recipient::NonIdempotent] {
        for (sizes, most) in [(&[1u8][..], 3), (&[1u8, 1][..], 2)] {
            for mask in 0u32..(1 << faults.len()) {
                if mask.count_ones() > most {
                    continue;
                }
                let mut c = Config::new(recipient, vec![effect(0, sizes, Some(0))]);
                for (b, &f) in faults.iter().enumerate() {
                    if mask & (1 << b) != 0 {
                        c.budget[f] = 1;
                    }
                }
                configs.push(c);
            }
        }
    }
    let n = configs.len();
    let mut states = 0;
    for cfg in configs {
        let name = format!(
            "{:?}, items {:?}, budgets {:?}",
            cfg.recipient, cfg.keys[0].sizes, cfg.budget
        );
        let found = safety(cfg.clone());
        assert!(
            found.broken.is_empty(),
            "{name}: broken: {:?}\n{}",
            found.broken,
            found.paths.join("\n")
        );
        let quarantine = cfg.recipient == Recipient::NonIdempotent
            && cfg.budget[LOSE] > 0
            && cfg.budget[PLOST] > 0;
        let model = Outbox::new(cfg);
        let owed: Vec<Owed> = model
            .every_obligation()
            .into_iter()
            .filter(|o| !(quarantine && matches!(o, Owed::Compacted(_))))
            .collect();
        let p = progress(&model, &owed);
        assert!(
            p.stuck.is_empty(),
            "{name}: progress fails:\n{}",
            p.stuck.join("\n")
        );
        states += p.states;
    }
    assert_eq!(n, 352, "the sweep's count of fault combinations");
    eprintln!(
        "{n} configurations, {states} states in all, every property holds, every obligation \
         discharged ({:.1?})",
        started.elapsed()
    );
}

// ----- the dependencies' assumptions and their failing variants (L2796) --------------------------

/// The journal keeps what it has registered, its dispatch state included (§6.4.1 L1596). A journal
/// that loses an authorization it gave lets a second attempt be authorized and dispatched while the
/// first may still arrive: (N) and (O) fall at a recipient without idempotency, as §6.3's row for
/// the journal (L1542) says: "An effect is dispatched twice".
#[test]
fn the_journal_assumption_and_its_failing_variant() {
    holds(
        "the journal keeps its authorizations",
        one_item(Recipient::NonIdempotent)
            .with(ELECT, 1)
            .with(AMBIG, 1),
        None,
        &[W_UNRESOLVED],
    );
    fails(
        "the journal forgets",
        one_item(Recipient::NonIdempotent).with(FORGET, 1),
        &[N_, O_],
    );
}

/// The recipient's `createIfAbsent` is atomic (§6.4.2 L1631–L1634). The recipient that writes
/// "seen" before it creates the order and crashes between answers the retry `exists`, and the
/// effect is resolved with no order (§7.6 L2654): (V) falls.
#[test]
fn the_recipient_assumption_and_its_failing_variant() {
    holds(
        "seen before create, no crash",
        one_item(Recipient::SeenBeforeCreate)
            .with(ELECT, 1)
            .with(AMBIG, 1)
            .with(EARLY, 1),
        None,
        &[W_RESUMED],
    );
    fails(
        "seen before create",
        one_item(Recipient::SeenBeforeCreate).with(CRASH, 1),
        &[V_],
    );
}

// ----- a journal that does not know an item (§6.4.1 L1620) --------------------------------------

/// L1620 at an idempotent recipient, with a change of leader and a lost journal answer: the
/// journal loses the key's registration once, at any point after it took effect. The home never
/// registers the key again on its own; its leader, once a lookup finds the loss, sends nothing it
/// holds under an authorization of the lost registration and reports it; it takes the item to
/// `UnresolvedDelivery` from `Registered` or from `Dispatching`, and the operator's
/// reconciliation resolves it on the order it finds, or makes a new registration with one
/// further attempt, which `createIfAbsent` makes safe whatever may still arrive; a `Resolved`
/// item the journal had not acknowledged is compacted on reconciliation's evidence, and one whose
/// acknowledgement the leader already held is compacted on that (L1618).
#[test]
fn a_lost_registration_at_an_idempotent_recipient() {
    holds(
        "lost registration, idempotent",
        one_item(Recipient::Idempotent)
            .with(LOSE, 1)
            .with(ELECT, 1)
            .with(JLOST, 1),
        None,
        &[
            W_LOST_REGISTERED,
            W_LOST_DISPATCHING,
            W_LOST_FOUND,
            W_LOST_ANOTHER,
            W_LOST_EVIDENCE,
            W_LOST_HELD_ACK,
            W_LOST_WITHHELD,
        ],
    );
}

/// L1620 at a recipient without idempotency, with an ambiguous reply and a change of leader: as
/// at an idempotent recipient, except that the operator allows a further attempt under a new
/// registration only on its proof that no attempt under the lost registration was dispatched and
/// that none can still be: none in flight, and none that a leader holds unsent and has not
/// reported (§6.4.2 L1636; §6.4.4 L1770: "proving an undispatched instruction may safely be
/// sent"); and the loss meets the journal's own `UnresolvedDelivery`.
#[test]
fn a_lost_registration_at_a_recipient_without_idempotency() {
    holds(
        "lost registration, without idempotency",
        one_item(Recipient::NonIdempotent)
            .with(LOSE, 1)
            .with(ELECT, 1)
            .with(AMBIG, 1),
        None,
        &[
            W_LOST_REGISTERED,
            W_LOST_DISPATCHING,
            W_LOST_FOUND,
            W_LOST_ANOTHER,
            W_LOST_EVIDENCE,
            W_LOST_HELD_ACK,
            W_LOST_WITHHELD,
            W_UNRESOLVED,
        ],
    );
}

/// L1620 at a recipient without idempotency where a dispatch may be lost: an attempt dispatched
/// under the lost registration whose order the recipient does not hold leaves reconciliation no
/// ground for a new attempt ("What the recipient holds does not prove it"), and the item stays
/// quarantined, for ever: row 3 is suspended for it, every other obligation is owed, and nothing
/// breaks. Where nothing was dispatched, or the order is found, the item is resolved as before.
#[test]
fn a_lost_registration_whose_dispatch_was_lost() {
    let cfg = one_item(Recipient::NonIdempotent)
        .with(LOSE, 1)
        .with(PLOST, 1);
    let owed: Vec<Owed> = Outbox::new(cfg.clone())
        .every_obligation()
        .into_iter()
        .filter(|o| !matches!(o, Owed::Compacted(_)))
        .collect();
    holds(
        "lost registration, a lost dispatch",
        cfg.clone(),
        Some(&owed[..]),
        &[
            W_LOST_QUARANTINED,
            W_LOST_FOUND,
            W_LOST_ANOTHER,
            W_LOST_WITHHELD,
        ],
    );
    stuck(
        "lost registration, a lost dispatch, kept quarantined",
        cfg,
        &[Owed::Compacted(0)],
        true,
    );
}

/// L1620 for a key with two items (§7.6 L2655's request), at each recipient, with a change of
/// leader: the journal loses the association of both, each item goes its own way at the home, a
/// lookup that finds the loss withholds what the leader holds unsent for either item, and one
/// reconciliation of the key records the complete association anew with what it found for each.
#[test]
fn a_lost_registration_of_two_effects_in_one_request() {
    for recipient in [Recipient::Idempotent, Recipient::NonIdempotent] {
        let cfg = Config::new(recipient, vec![effect(0, &[1, 1], Some(0))])
            .with(LOSE, 1)
            .with(ELECT, 1);
        holds(
            &format!("lost registration, two effects, {recipient:?}"),
            cfg,
            None,
            &[
                W_TWO,
                W_LOST_REGISTERED,
                W_LOST_DISPATCHING,
                W_LOST_ANOTHER,
                W_LOST_EVIDENCE,
                W_LOST_WITHHELD,
            ],
        );
    }
}

/// L1620 with no reconciliation ever. L2800's scoped progress holds with the journal's loss of
/// the registration as well: work without effects, the read, the retry and the reclamation of
/// the item's completion and session complete. And an item whose registration is lost leaves
/// the outbox only through reconciliation, even at an idempotent recipient: without it, row 3 is
/// suspended for the item (the progress check finds it left for ever), and nothing breaks.
#[test]
fn a_lost_registration_never_reconciled() {
    holds(
        "scoped, a lost registration",
        scoped().with(LOSE, 1),
        Some(&SCOPED_OWED[..]),
        &[
            W_LOST_REGISTERED,
            W_LOST_DISPATCHING,
            W_COMPACTED_UNRESOLVED,
        ],
    );
    let mut cfg = one_item(Recipient::Idempotent).with(LOSE, 1);
    cfg.reconcile = false;
    stuck(
        "lost registration, never reconciled",
        cfg,
        &[Owed::Compacted(0)],
        true,
    );
}

// ----- the deliberate faults ---------------------------------------------------------------------

/// L2854: a pending outbox item that blocks retirement and session compaction. With the delivery
/// unresolved for ever, the completion is never retired and its session never compacted, and no
/// safety property tells it: the progress check finds it.
#[test]
fn fault_l2849_a_pending_item_blocks_retirement() {
    stuck(
        "PendingBlocksRetirement",
        scoped().faulty(Fault::PendingBlocksRetirement),
        &[Owed::Retired(0), Owed::SessionCompacted(0)],
        true,
    );
}

/// L2867: a refusal for the outbox quota at the slot's checks, before the evaluation. The
/// conditional mutation is refused while the quota is full (K), and, with the delivery
/// unresolved for ever, is never decided.
#[test]
fn fault_l2859_a_quota_refusal_at_the_slot() {
    fails(
        "QuotaAtTheSlot",
        scoped().faulty(Fault::QuotaAtTheSlot),
        &[K_],
    );
    stuck(
        "QuotaAtTheSlot",
        scoped().faulty(Fault::QuotaAtTheSlot),
        &[Owed::Decided(2)],
        false,
    );
}

/// A second authorization at a recipient without idempotency (§6.4.2 L1636): an ambiguous reply
/// taken as retryable dispatches the effect twice.
#[test]
fn fault_a_second_authorization() {
    fails(
        "SecondAuthorization",
        one_item(Recipient::NonIdempotent)
            .with(AMBIG, 1)
            .faulty(Fault::SecondAuthorization),
        &[N_, O_],
    );
}

/// A dispatch before registration (L1602, L2726).
#[test]
fn fault_a_dispatch_before_registration() {
    fails(
        "DispatchBeforeRegistration",
        one_item(Recipient::Idempotent).faulty(Fault::DispatchBeforeRegistration),
        &[B_],
    );
}

/// Compaction before the journal's acknowledgement (§1.5 L878, §6.4.5 L1776).
#[test]
fn fault_compaction_before_acknowledgement() {
    fails(
        "CompactBeforeAcknowledgement",
        one_item(Recipient::Idempotent).faulty(Fault::CompactBeforeAcknowledgement),
        &[C_],
    );
}

/// `UnresolvedDelivery` left without reconciliation (L1616): a blind retry, a second dispatch and
/// a second order.
#[test]
fn fault_unresolved_left_without_reconciliation() {
    fails(
        "LeaveUnresolved",
        one_item(Recipient::NonIdempotent)
            .with(AMBIG, 1)
            .faulty(Fault::LeaveUnresolved),
        &[U_, N_, O_],
    );
}

/// The quota check skipped (§2.4 L1022, §1.5 L876): at the home, in the drain test; at the group,
/// with two homes (L1018).
#[test]
fn fault_a_quota_check_skipped() {
    fails(
        "QuotaUnchecked",
        drain(Recipient::Idempotent).faulty(Fault::QuotaUnchecked),
        &[Q_],
    );
    fails(
        "GroupQuotaUnchecked",
        two_homes().faulty(Fault::GroupQuotaUnchecked),
        &[Q_],
    );
}

/// A new leader that takes an open attempt it found at the journal for its own (L1636; §7.6 L2654:
/// concurrent dispatch): its predecessor's dispatch arrives as well.
#[test]
fn fault_a_new_leader_dispatches_under_an_attempt_it_found() {
    fails(
        "ResumeAsOwn",
        one_item(Recipient::NonIdempotent)
            .with(ELECT, 1)
            .faulty(Fault::ResumeAsOwn),
        &[N_, O_],
    );
}

/// A reconciliation on a timeout (L1636): the operator allows another attempt while the first
/// dispatch is in flight, and both arrive.
#[test]
fn fault_a_reconciliation_on_a_timeout() {
    fails(
        "BlindReconciliation",
        one_item(Recipient::NonIdempotent)
            .with(EARLY, 1)
            .faulty(Fault::BlindReconciliation),
        &[N_, O_],
    );
}

/// Each item registered on its own (L1596): the journal holds an association that is not the
/// key's complete one, and the second item's registration is quarantined.
#[test]
fn fault_a_partial_association() {
    fails(
        "PartialAssociation",
        Config::new(Recipient::Idempotent, vec![effect(0, &[1, 1], Some(0))])
            .faulty(Fault::PartialAssociation),
        &[G_],
    );
}

/// A journal that accepts a replacement association for a journaled key (L1598, §7.6 L2656).
#[test]
fn fault_a_replacement_accepted() {
    fails(
        "ReplacementAccepted",
        one_item(Recipient::Idempotent)
            .with(REPLACE, 1)
            .faulty(Fault::ReplacementAccepted),
        &[G_],
    );
}

/// Outbox items charged to the general budget (§2.4 L1006–L1009, L1023): with the delivery
/// unresolved for ever, the read, the retry and work without effects are refused for good, and no
/// safety property tells it (L2800).
#[test]
fn fault_no_isolation_of_the_outbox() {
    stuck(
        "NoIsolation",
        scoped().faulty(Fault::NoIsolation),
        &[Owed::Read, Owed::Lookup, Owed::Decided(2), Owed::Decided(3)],
        true,
    );
}

/// L1620: a home that registers again on its own a key whose registration the journal lost. At
/// a recipient without idempotency it authorizes and dispatches a second attempt while the
/// first, made under the lost registration, may have made its order or may still arrive.
#[test]
fn fault_a_lost_registration_made_again_by_the_home() {
    fails(
        "RegisterAgain",
        one_item(Recipient::NonIdempotent)
            .with(LOSE, 1)
            .faulty(Fault::RegisterAgain),
        &[R_, N_, O_],
    );
}

/// L1620: a home that compacts a `Resolved` item on no evidence, once the journal has lost its
/// registration before it acknowledged the resolution.
#[test]
fn fault_a_lost_item_compacted_on_no_evidence() {
    fails(
        "CompactWithoutEvidence",
        one_item(Recipient::Idempotent)
            .with(LOSE, 1)
            .faulty(Fault::CompactWithoutEvidence),
        &[C_],
    );
}

/// L1620, §6.4.2 L1636: a reconciliation that allows a further attempt under a new registration
/// at a recipient without idempotency on no finding: with the first dispatch in flight after a
/// timer that fired early, or with its order made, and both arrive.
#[test]
fn fault_a_new_registration_on_no_finding() {
    fails(
        "BlindReregistration",
        one_item(Recipient::NonIdempotent)
            .with(LOSE, 1)
            .with(EARLY, 1)
            .faulty(Fault::BlindReregistration),
        &[N_, O_],
    );
}

/// L2856 (§6.4.1 L1620, §6.4.2 L1636): a new registration at a recipient without idempotency on
/// a finding of what the recipient holds and what is in flight alone, and not that no attempt
/// authorized under the lost registration can still be dispatched, which the journal no longer
/// shows. A new leader finds attempt 1 open and unresolved, a reconciliation allows attempt 2,
/// which the leader gets and has not yet sent (nor found the loss) when the journal loses the
/// key; the new registration allows attempt 3 as well, and the two dispatches make two orders.
#[test]
fn fault_a_new_registration_over_an_unseen_authorization() {
    fails(
        "UnseenAuthorization",
        one_item(Recipient::NonIdempotent)
            .with(LOSE, 1)
            .with(ELECT, 1)
            .faulty(Fault::UnseenAuthorization),
        &[O_],
    );
}

/// L2857 (§6.4.1 L1616): an attempt authorized for an item that its home still holds `Pending`,
/// its `Registered` batched with the `Dispatching` that follows, and dispatched before that
/// batch commits. The journal loses the registration; the leader, its report refused, knows the
/// item only as `Pending`, as a new leader would, and registers it again on its own as any
/// pending item, which (R) allows; a second attempt is authorized and a second order follows.
/// Without the loss the journal's record of the first attempt stops the second: (P) and (B)
/// alone fall.
#[test]
fn fault_an_attempt_authorized_while_pending() {
    fails(
        "AuthorizeWhilePending",
        one_item(Recipient::NonIdempotent)
            .with(LOSE, 1)
            .faulty(Fault::AuthorizeWhilePending),
        &[P_, B_, N_, O_],
    );
    let found = safety(
        one_item(Recipient::NonIdempotent)
            .with(ELECT, 1)
            .faulty(Fault::AuthorizeWhilePending),
    );
    assert_eq!(
        found.broken,
        vec![B_, P_],
        "AuthorizeWhilePending without the loss\n{}",
        found.paths.join("\n")
    );
    eprintln!(
        "AuthorizeWhilePending without the loss: {} states, broken: {:?}",
        found.states, found.broken
    );
}

/// L1620: a leader that finds the registration lost while it holds an authorization of it
/// unsent reports it to reconciliation, and still sends it later. The operator, on that report,
/// proves that nothing was dispatched and makes a new registration with a further attempt; the
/// withheld one arrives beside it.
#[test]
fn fault_a_send_after_the_loss_was_found() {
    fails(
        "SendAfterLoss",
        one_item(Recipient::NonIdempotent)
            .with(LOSE, 1)
            .faulty(Fault::SendAfterLoss),
        &[B_, N_, O_],
    );
}
